//! Wine ratings API: routes and handlers.
//!
//! Public:  GET /health, GET /openapi.yaml, POST /signup
//! Keyed:   GET /wines, /wines/search, /wines/region/{region}, /regions, /varieties

pub mod auth;
pub mod db;
pub mod error;

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderName, Method, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};
use tower_http::cors::{Any, CorsLayer};

use auth::Plan;
use error::ApiError;

pub const OPENAPI_SPEC: &str = include_str!("../openapi.yaml");
pub const DEFAULT_LIMIT: i64 = 50;
pub const MAX_LIMIT: i64 = 500;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub limiter: Arc<auth::RateLimiter>,
}

impl AppState {
    pub fn new(pool: SqlitePool) -> Self {
        Self {
            pool,
            limiter: Arc::new(auth::RateLimiter::default()),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Wine {
    pub id: i64,
    pub name: String,
    pub grape: Option<String>,
    pub region: Option<String>,
    pub variety: Option<String>,
    pub rating: Option<f64>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct WineFilters {
    region: Option<String>,
    variety: Option<String>,
    min_rating: Option<f64>,
    max_rating: Option<f64>,
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    q: String,
    limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct Paging {
    limit: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VarietyInfo {
    pub count: i64,
    pub avg_rating: f64,
}

#[derive(Debug, Deserialize)]
pub struct SignupRequest {
    email: String,
    plan: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SignupResponse {
    pub api_key: String,
    pub email: String,
    pub plan: String,
    pub requests_per_minute: u32,
    pub billing: String,
}

const WINE_COLUMNS: &str = "SELECT id, name, grape, region, variety, rating, notes FROM wines";

pub fn app(state: AppState) -> Router {
    let keyed = Router::new()
        .route("/wines", get(list_wines))
        .route("/wines/search", get(search_wines))
        .route("/wines/region/{region}", get(wines_by_region))
        .route("/regions", get(regions))
        .route("/varieties", get(varieties))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_api_key,
        ));

    // The frontend is served from another origin (GitHub Pages), so allow
    // cross-origin calls that carry the key header.
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE, HeaderName::from_static(auth::HEADER)]);

    Router::new()
        .route("/health", get(health))
        .route("/openapi.yaml", get(openapi))
        .route("/signup", post(signup))
        .merge(keyed)
        .layer(cors)
        .with_state(state)
}

fn clamp_limit(limit: Option<i64>) -> i64 {
    limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
}

async fn health(State(state): State<AppState>) -> Result<Json<serde_json::Value>, ApiError> {
    let (wines,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM wines")
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(serde_json::json!({ "status": "ok", "wines": wines })))
}

async fn openapi() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/yaml")], OPENAPI_SPEC)
}

async fn signup(
    State(state): State<AppState>,
    Json(req): Json<SignupRequest>,
) -> Result<(StatusCode, Json<SignupResponse>), ApiError> {
    let email = req.email.trim().to_lowercase();
    let valid = email.len() <= 254
        && email
            .split_once('@')
            .is_some_and(|(user, domain)| !user.is_empty() && domain.contains('.'));
    if !valid {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "a valid email is required",
        ));
    }
    let plan = match req.plan.as_deref() {
        None => Plan::Free,
        Some(p) => Plan::parse(p).ok_or_else(|| {
            ApiError::new(StatusCode::BAD_REQUEST, "plan must be \"free\" or \"pro\"")
        })?,
    };

    let api_key = auth::generate_key();
    let inserted = sqlx::query("INSERT INTO api_keys (key_hash, email, plan) VALUES (?, ?, ?)")
        .bind(auth::hash_key(&api_key))
        .bind(&email)
        .bind(plan.as_str())
        .execute(&state.pool)
        .await;
    match inserted {
        Ok(_) => {}
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(ApiError::new(
                StatusCode::CONFLICT,
                "this email already has a key",
            ));
        }
        Err(e) => return Err(e.into()),
    }

    Ok((
        StatusCode::CREATED,
        Json(SignupResponse {
            api_key,
            email,
            plan: plan.as_str().to_string(),
            requests_per_minute: plan.requests_per_minute(),
            // Billing is out of scope for the MVP: "pro" is granted, never charged.
            billing: "mocked".to_string(),
        }),
    ))
}

async fn list_wines(
    State(state): State<AppState>,
    Query(f): Query<WineFilters>,
) -> Result<Json<Vec<Wine>>, ApiError> {
    let mut query: QueryBuilder<Sqlite> = QueryBuilder::new(WINE_COLUMNS);
    query.push(" WHERE 1 = 1");
    if let Some(region) = &f.region {
        query
            .push(" AND region LIKE ")
            .push_bind(format!("%{region}%"));
    }
    if let Some(variety) = &f.variety {
        query
            .push(" AND variety LIKE ")
            .push_bind(format!("%{variety}%"));
    }
    if let Some(min) = f.min_rating {
        query.push(" AND rating >= ").push_bind(min);
    }
    if let Some(max) = f.max_rating {
        query.push(" AND rating <= ").push_bind(max);
    }
    query
        .push(" ORDER BY id LIMIT ")
        .push_bind(clamp_limit(f.limit))
        .push(" OFFSET ")
        .push_bind(f.offset.unwrap_or(0).max(0));

    let wines = query.build_query_as().fetch_all(&state.pool).await?;
    Ok(Json(wines))
}

async fn search_wines(
    State(state): State<AppState>,
    Query(s): Query<SearchQuery>,
) -> Result<Json<Vec<Wine>>, ApiError> {
    let q = s.q.trim();
    if q.chars().count() < 2 {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "q must be at least 2 characters",
        ));
    }
    let term = format!("%{q}%");
    let wines = sqlx::query_as(&format!(
        "{WINE_COLUMNS} WHERE name LIKE ? OR notes LIKE ? ORDER BY rating DESC LIMIT ?"
    ))
    .bind(&term)
    .bind(&term)
    .bind(clamp_limit(s.limit))
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(wines))
}

async fn wines_by_region(
    State(state): State<AppState>,
    Path(region): Path<String>,
    Query(p): Query<Paging>,
) -> Result<Json<Vec<Wine>>, ApiError> {
    let wines = sqlx::query_as(&format!(
        "{WINE_COLUMNS} WHERE region = ? ORDER BY id LIMIT ?"
    ))
    .bind(region)
    .bind(clamp_limit(p.limit))
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(wines))
}

async fn regions(State(state): State<AppState>) -> Result<Json<BTreeMap<String, i64>>, ApiError> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT region, COUNT(*) FROM wines WHERE region IS NOT NULL GROUP BY region",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(rows.into_iter().collect()))
}

async fn varieties(
    State(state): State<AppState>,
) -> Result<Json<BTreeMap<String, VarietyInfo>>, ApiError> {
    let rows: Vec<(String, i64, f64)> = sqlx::query_as(
        "SELECT variety, COUNT(*), AVG(rating) FROM wines
         WHERE variety IS NOT NULL AND rating IS NOT NULL GROUP BY variety",
    )
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|(variety, count, avg)| {
                let avg_rating = (avg * 10.0).round() / 10.0;
                (variety, VarietyInfo { count, avg_rating })
            })
            .collect(),
    ))
}
