# VinoBase wine API: instructions for agents

A SaaS MVP: a Rust HTTP API over 32,000+ wine ratings, plus a static frontend.

## Layout

- `src/`: the API (Axum + SQLx on SQLite). `lib.rs` has the routes, `auth.rs` the API keys, `db.rs` the CSV import.
- `tests/api.rs`: end-to-end tests against the real router and an in-memory database.
- `openapi.yaml`: the API contract. It is the source of truth for every endpoint.
- `docs/`: the static frontend, served by GitHub Pages. No build step and no frameworks.
- `data/wine-ratings.csv`: the dataset, imported into SQLite at startup.
- `deploy/smoke-test.sh`: end-to-end check of a running API (health, 401, signup, 200).

## Commands

- Run: `cargo run` (http://localhost:3000)
- Verify: `make verify` (format, lint, test). Run it before you say a task is done.
- Container: `make docker-smoke`

## Rules

Follow every file in `.agents/rules/`. In short:

1. Tests must pass, and you must never delete, skip, or weaken a test to make them pass.
2. Every endpoint change updates `openapi.yaml` and `tests/api.rs` in the same change.
3. Never commit secrets or API keys, and never store a key in plain text.
4. Keep the MVP small: billing is mocked, and nothing gets added that the task didn't ask for.
