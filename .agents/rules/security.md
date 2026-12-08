# Keys and secrets

- API keys are shown to the user once, at signup. Store only the SHA-256 hash.
- Never log, print, or return a stored key. Never put a real key in code, tests, docs, or commits.
- Data endpoints require `x-api-key`: 401 without a valid key, 429 over the plan's rate limit.
- `.env` files and `*.db` files are git-ignored. Do not change that.
- Billing is mocked. Do not add payment code, card fields, or third-party payment SDKs.
