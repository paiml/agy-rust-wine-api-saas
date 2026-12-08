#!/usr/bin/env bash
# Smoke-test the API end to end: health, 401 without a key, signup, 200 with a key.
#
#   ./deploy/smoke-test.sh --local          runs the wine-api:ci (or wine-api:local) image in Docker
#   ./deploy/smoke-test.sh https://...      against a deployed URL
set -euo pipefail

if [[ "${1:-}" == "--local" ]]; then
  image=$(docker image inspect wine-api:ci >/dev/null 2>&1 && echo wine-api:ci || echo wine-api:local)
  docker run -d --rm --name wine-smoke -p 8080:8080 "$image" >/dev/null
  trap 'docker stop wine-smoke >/dev/null' EXIT
  base=http://localhost:8080
else
  base=${1:?usage: smoke-test.sh --local | <base-url>}
  base=${base%/}
fi

for _ in $(seq 1 40); do curl -sf "$base/health" >/dev/null && break; sleep 0.5; done
echo "health:   $(curl -sf "$base/health")"

status=$(curl -s -o /dev/null -w '%{http_code}' "$base/regions")
echo "no key:   $status"
[[ "$status" == 401 ]]

email="smoke-$(date +%s)-$RANDOM@example.com"
key=$(curl -sf -X POST "$base/signup" -H 'content-type: application/json' \
  -d "{\"email\":\"$email\"}" | sed -E 's/.*"api_key":"([^"]+)".*/\1/')
[[ "$key" == wk_* ]]
echo "signup:   key issued"

status=$(curl -s -o /dev/null -w '%{http_code}' -H "x-api-key: $key" "$base/wines/search?q=bourbon&limit=1")
echo "with key: $status"
[[ "$status" == 200 ]]
echo "smoke test passed"
