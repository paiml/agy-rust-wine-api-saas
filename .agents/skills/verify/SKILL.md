---
name: verify
description: |
  Verify the wine API before reporting work as done. Use after any change to src/, tests/,
  openapi.yaml, or the Dockerfile, and whenever the user asks "does it work?" or "is it done?".
---

# Verify the wine API

Run these in order and stop at the first failure:

1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test`: report the `test result:` line with the pass count.
4. If `src/lib.rs` routes changed: confirm every route appears in `openapi.yaml`.
5. If the Dockerfile or `src/` changed: `make docker-smoke`.

Report what you ran and paste the key output lines. If anything failed, fix the code, not the test.
