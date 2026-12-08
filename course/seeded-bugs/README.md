# Seeded bugs

Plausible bugs an agent could write. Each one passes a manual curl check and fails exactly one test.

| Patch | What it does | Test that catches it |
|---|---|---|
| `01-rate-limit-off-by-one.patch` | `>=` becomes `>`: free keys get 31 requests a minute | `free_plan_is_rate_limited` |
| `02-plaintext-keys.patch` | Keys are stored and compared in plain text, so signup and auth still work | `keys_are_stored_hashed` |

```bash
git apply course/seeded-bugs/02-plaintext-keys.patch     # introduce the bug
cargo test                                               # 21 passed, 1 failed
git apply -R course/seeded-bugs/02-plaintext-keys.patch  # remove it
```
