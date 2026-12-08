# Rust API conventions

- Axum 0.8 and SQLx 0.8 on SQLite. Do not add a web framework, ORM, or database server.
- Every handler returns `Result<_, ApiError>`. Errors are JSON `{"error": "..."}` with the right
  status code. Never send database error details to the client.
- No `unwrap()` or `expect()` in request handlers. They are fine in tests.
- All SQL uses bind parameters (`.bind()` or `QueryBuilder::push_bind`). Never `format!` user
  input into a query.
- List endpoints are paginated: `limit` defaults to 50 and is capped at 500.
- A new endpoint is not done until it is in `openapi.yaml`, has tests in `tests/api.rs`, and
  `make verify` passes.
