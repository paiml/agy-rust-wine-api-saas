---
name: smoke-test
description: |
  Check the whole app end to end: the API from the terminal and the frontend with the browser
  subagent. Use after frontend or auth changes, or when the user asks to check the app in the browser.
---

# Smoke-test the app

Defaults: API at http://localhost:3000 (`cargo run`), frontend at http://localhost:8000
(`python3 -m http.server -d docs`). Start whichever isn't running.

1. Run `./deploy/smoke-test.sh http://localhost:3000` and report each line.
2. With the browser subagent, open the frontend and record the session:
   - Open `signup.html`, sign up with a fresh `smoke-<timestamp>@example.com` address, and copy the key.
   - Open `index.html`, paste the key in the try-it widget, and send the "Search bourbon" request.
   - Confirm the status shows `200 OK` and the output lists wines.
   - Clear the key, send again, and confirm `401 Unauthorized`.
3. Take a screenshot of each result and report pass or fail for each step.

Use only keys created during this test.
