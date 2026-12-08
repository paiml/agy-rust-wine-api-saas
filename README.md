# VinoBase: a full-stack SaaS built with Google Antigravity

Exercise files for the LinkedIn Learning course **Build a Full-Stack App with Google
Antigravity Agents**.

VinoBase is a wine ratings data API (32,780 wines) with a static frontend that calls it live.
Signup issues an API key, and billing is mocked. Everything in this repository was built by
directing Antigravity agents and verifying their work with tests, CI, and the browser.

| Part | Where | Tech |
|---|---|---|
| API | `src/`, `openapi.yaml` | Rust, Axum, SQLx, SQLite |
| Tests | `tests/api.rs` | 22 end-to-end tests through the router |
| Frontend | `docs/` | Static HTML, CSS, and JavaScript on GitHub Pages |
| Container | `Dockerfile` | Distroless, non-root, about 41 MB |
| CI/CD | `.github/workflows/` | Format, lint, test, OpenAPI lint, container smoke test, GHCR publish |
| Smoke test | `deploy/smoke-test.sh` | Health, 401 without a key, signup, 200 with a key |
| Agent setup | `AGENTS.md`, `.agents/` | Antigravity rules and skills |

## Run it

```bash
cargo run                      # http://localhost:3000, imports the CSV on first start
python3 -m http.server -d docs # http://localhost:8000, the frontend
```

Get a key, then call the API:

```bash
curl -s -X POST localhost:3000/signup -H 'content-type: application/json' \
  -d '{"email":"you@example.com"}'
curl -s -H "x-api-key: wk_..." "localhost:3000/wines/search?q=bourbon&limit=3"
```

## Verify it

```bash
make verify        # cargo fmt --check, clippy -D warnings, cargo test
make docker-smoke  # build the image, run it, check health, 401, signup, and 200
```

## API

| Method | Path | Key |
|---|---|---|
| GET | `/health` | no |
| GET | `/openapi.yaml` | no |
| POST | `/signup` | no |
| GET | `/wines?region=&variety=&min_rating=&max_rating=&limit=&offset=` | yes |
| GET | `/wines/search?q=` | yes |
| GET | `/wines/region/{region}` | yes |
| GET | `/regions` | yes |
| GET | `/varieties` | yes |

Send the key in the `x-api-key` header. Free keys get 30 requests per minute and Pro keys get 300.
Keys are stored as SHA-256 hashes and shown once.

## Deploy

- **Frontend:** in the repository settings, set GitHub Pages to deploy from branch `main`, folder `/docs`.
- **API:** every push to `main` publishes the image to the GitHub container registry. Run it anywhere:

  ```bash
  docker run -p 3000:8080 ghcr.io/paiml/agy-rust-wine-api-saas:latest
  ```

  The frontend calls `http://localhost:3000` by default (`docs/assets/config.js`), so the live
  site's try-it widget and signup work against the API running on your machine (the browser may
  ask once for permission to reach local devices).

The database lives inside the container, so API keys reset whenever the container restarts. That
is a deliberate MVP trade-off.

## For the course

- `course/seeded-bugs/`: plausible-looking bugs that the test suite catches (lesson 3.2.3).

## License

MIT
