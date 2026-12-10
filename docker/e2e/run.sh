#!/usr/bin/env bash
# Build the production image, bring up the e2e stack, and run the browser flow.
#
#   docker/e2e/run.sh              build, run, tear down (logs and screenshots kept)
#   KEEP=1 docker/e2e/run.sh       leave the stack up afterwards for inspection
#   SKIP_BUILD=1 docker/e2e/run.sh reuse the campaigns:e2e image already built
#
# Everything runs in Docker; the only host requirements are docker, node and curl.
set -euo pipefail

cd "$(dirname "$0")/../.."
compose=(docker compose -f docker/e2e/docker-compose.e2e.yml)
out=docker/e2e/out
mkdir -p "$out"

export APP_KEY="${APP_KEY:-base64:$(openssl rand -base64 32)}"

cleanup() {
    local status=$?
    "${compose[@]}" ps >"$out/compose-ps.log" 2>&1 || true
    "${compose[@]}" logs --no-color --timestamps >"$out/compose.log" 2>&1 || true

    if [ "$status" -eq 0 ] && [ "${KEEP:-0}" != "1" ]; then
        "${compose[@]}" down -v
    else
        echo "stack left up for inspection (docker compose -f docker/e2e/docker-compose.e2e.yml logs)" >&2
    fi

    exit "$status"
}
trap cleanup EXIT

if [ "${SKIP_BUILD:-0}" != "1" ]; then
    "${compose[@]}" build
fi

"${compose[@]}" up -d --wait --wait-timeout 300

echo "waiting for /up ..."
for _ in $(seq 1 60); do
    if curl -fsS http://localhost:8080/up >/dev/null 2>&1; then
        echo "app is up"
        break
    fi
    sleep 2
done
curl -fsS http://localhost:8080/up >"$out/up.txt"

# Playwright: the browser binary downloads once into ~/.cache/ms-playwright.
if [ ! -d docker/e2e/node_modules/playwright-core ]; then
    npm install --prefix docker/e2e --no-save --no-audit --no-fund playwright-core@1.65.2
fi
if ! node -e "require('./docker/e2e/node_modules/playwright-core').chromium.executablePath()" >/dev/null 2>&1; then
    node docker/e2e/node_modules/playwright-core/cli.js install chromium
fi

node docker/e2e/flow.mjs
