//! End-to-end tests against the real router and an in-memory database
//! loaded from `tests/fixtures/sample.csv` (5 valid wines, 1 skipped row).

use std::collections::BTreeMap;
use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use wine_api::{AppState, SignupResponse, VarietyInfo, Wine, app, db};

async fn test_app() -> Router {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    db::migrate(&pool).await.unwrap();
    db::import_csv_if_empty(&pool, Path::new("tests/fixtures/sample.csv"))
        .await
        .unwrap();
    app(AppState::new(pool))
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body)
}

async fn get(app: &Router, uri: &str, key: Option<&str>) -> (StatusCode, Value) {
    let mut builder = Request::get(uri);
    if let Some(key) = key {
        builder = builder.header("x-api-key", key);
    }
    send(app, builder.body(Body::empty()).unwrap()).await
}

async fn signup(app: &Router, body: Value) -> (StatusCode, Value) {
    let request = Request::post("/signup")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    send(app, request).await
}

/// A fresh app plus a valid free-plan key.
async fn keyed_app() -> (Router, String) {
    let app = test_app().await;
    let (status, body) = signup(&app, json!({ "email": "dev@example.com" })).await;
    assert_eq!(status, StatusCode::CREATED);
    let key = body["api_key"].as_str().unwrap().to_string();
    (app, key)
}

fn wines(body: Value) -> Vec<Wine> {
    serde_json::from_value(body).unwrap()
}

// --- import ---------------------------------------------------------------

#[tokio::test]
async fn import_skips_rows_without_a_name() {
    let app = test_app().await;
    let (status, body) = get(&app, "/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok", "wines": 5 }));
}

#[tokio::test]
async fn import_runs_once() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    db::migrate(&pool).await.unwrap();
    let csv = Path::new("tests/fixtures/sample.csv");
    assert_eq!(db::import_csv_if_empty(&pool, csv).await.unwrap(), 5);
    assert_eq!(db::import_csv_if_empty(&pool, csv).await.unwrap(), 0);
}

#[tokio::test]
async fn import_flattens_multiline_notes() {
    let (app, key) = keyed_app().await;
    let (_, body) = get(&app, "/wines/search?q=bourbon", Some(&key)).await;
    let notes = wines(body)[0].notes.clone().unwrap();
    assert!(!notes.contains('\n'), "notes kept a newline: {notes:?}");
}

// --- public endpoints -----------------------------------------------------

#[tokio::test]
async fn openapi_spec_is_public_yaml() {
    let app = test_app().await;
    let response = app
        .oneshot(Request::get("/openapi.yaml").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "application/yaml");
}

#[tokio::test]
async fn openapi_spec_documents_every_route() {
    for path in [
        "/health:",
        "/signup:",
        "/wines:",
        "/wines/search:",
        "/wines/region/{region}:",
        "/regions:",
        "/varieties:",
    ] {
        assert!(
            wine_api::OPENAPI_SPEC.contains(path),
            "{path} is not documented"
        );
    }
}

// --- signup and keys ------------------------------------------------------

#[tokio::test]
async fn signup_issues_a_key_once() {
    let app = test_app().await;
    let (status, body) = signup(&app, json!({ "email": "Dev@Example.com", "plan": "pro" })).await;
    assert_eq!(status, StatusCode::CREATED);
    let response: SignupResponse = serde_json::from_value(body).unwrap();
    assert!(response.api_key.starts_with("wk_"));
    assert_eq!(response.api_key.len(), 35);
    assert_eq!(response.email, "dev@example.com");
    assert_eq!(response.plan, "pro");
    assert_eq!(response.requests_per_minute, 300);
    assert_eq!(response.billing, "mocked");
}

#[tokio::test]
async fn signup_rejects_duplicate_email() {
    let (app, _) = keyed_app().await;
    let (status, _) = signup(&app, json!({ "email": "DEV@example.com" })).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn signup_rejects_bad_input() {
    let app = test_app().await;
    for body in [
        json!({ "email": "not-an-email" }),
        json!({ "email": "@example.com" }),
        json!({ "email": "a@b.com", "plan": "enterprise" }),
    ] {
        let (status, _) = signup(&app, body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "accepted {body}");
    }
}

#[tokio::test]
async fn keys_are_stored_hashed() {
    let pool = db::connect("sqlite::memory:").await.unwrap();
    db::migrate(&pool).await.unwrap();
    let app = app(AppState::new(pool.clone()));
    let (_, body) = signup(&app, json!({ "email": "dev@example.com" })).await;
    let key = body["api_key"].as_str().unwrap();

    let (stored,): (String,) = sqlx::query_as("SELECT key_hash FROM api_keys")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_ne!(stored, key);
    assert_eq!(stored, wine_api::auth::hash_key(key));
}

#[tokio::test]
async fn data_requires_a_key() {
    let app = test_app().await;
    for uri in [
        "/wines",
        "/wines/search?q=red",
        "/wines/region/Oregon",
        "/regions",
        "/varieties",
    ] {
        let (status, body) = get(&app, uri, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(body["error"], "missing x-api-key header");
    }
}

#[tokio::test]
async fn unknown_key_is_rejected() {
    let app = test_app().await;
    let (status, body) = get(&app, "/wines", Some("wk_00000000000000000000000000000000")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "invalid API key");
}

#[tokio::test]
async fn free_plan_is_rate_limited() {
    let (app, key) = keyed_app().await;
    for _ in 0..30 {
        let (status, _) = get(&app, "/regions", Some(&key)).await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, _) = get(&app, "/regions", Some(&key)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

// --- data endpoints -------------------------------------------------------

#[tokio::test]
async fn list_wines_returns_all() {
    let (app, key) = keyed_app().await;
    let (status, body) = get(&app, "/wines", Some(&key)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(wines(body).len(), 5);
}

#[tokio::test]
async fn filter_by_region_and_variety() {
    let (app, key) = keyed_app().await;
    let (_, body) = get(&app, "/wines?region=California&variety=Red", Some(&key)).await;
    let found = wines(body);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "Test Cabernet 2020");
}

#[tokio::test]
async fn filter_by_rating_range() {
    let (app, key) = keyed_app().await;
    let (_, body) = get(&app, "/wines?min_rating=88&max_rating=92.5", Some(&key)).await;
    let found = wines(body);
    assert_eq!(found.len(), 3);
    assert!(
        found
            .iter()
            .all(|w| (88.0..=92.5).contains(&w.rating.unwrap()))
    );
}

#[tokio::test]
async fn filters_are_not_sql() {
    let (app, key) = keyed_app().await;
    let (status, body) = get(&app, "/wines?region=%27%20OR%201%3D1%20--", Some(&key)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(wines(body).is_empty());
}

#[tokio::test]
async fn limit_and_offset_page_results() {
    let (app, key) = keyed_app().await;
    let (_, first) = get(&app, "/wines?limit=2", Some(&key)).await;
    let (_, second) = get(&app, "/wines?limit=2&offset=2", Some(&key)).await;
    let (first, second) = (wines(first), wines(second));
    assert_eq!(first.len(), 2);
    assert_eq!(second.len(), 2);
    assert_ne!(first[0].id, second[0].id);
}

#[tokio::test]
async fn search_matches_name_or_notes_best_first() {
    let (app, key) = keyed_app().await;
    let (_, body) = get(&app, "/wines/search?q=notes", Some(&key)).await;
    let found = wines(body);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].rating, Some(95.0));
}

#[tokio::test]
async fn search_needs_two_characters() {
    let (app, key) = keyed_app().await;
    let (status, _) = get(&app, "/wines/search?q=a", Some(&key)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn wines_by_exact_region() {
    let (app, key) = keyed_app().await;
    let (_, body) = get(&app, "/wines/region/California", Some(&key)).await;
    assert_eq!(wines(body).len(), 2);
    let (_, body) = get(&app, "/wines/region/Nowhere", Some(&key)).await;
    assert!(wines(body).is_empty());
}

#[tokio::test]
async fn regions_are_counted() {
    let (app, key) = keyed_app().await;
    let (_, body) = get(&app, "/regions", Some(&key)).await;
    let regions: BTreeMap<String, i64> = serde_json::from_value(body).unwrap();
    assert_eq!(regions.len(), 4);
    assert_eq!(regions["California"], 2);
}

#[tokio::test]
async fn varieties_have_count_and_average() {
    let (app, key) = keyed_app().await;
    let (_, body) = get(&app, "/varieties", Some(&key)).await;
    let varieties: BTreeMap<String, VarietyInfo> = serde_json::from_value(body).unwrap();
    assert_eq!(varieties["Red Wine"].count, 3);
    assert_eq!(varieties["Red Wine"].avg_rating, 92.5);
}
