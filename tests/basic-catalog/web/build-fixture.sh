#!/usr/bin/env bash
# Build the disposable Track A fixture used by checklist.mjs.
#
# A clean checkout only needs the tracked sources in this folder plus the
# repository itself. This script assembles scratch/app from
# `ttm new`, drops in the fixture screen and page from
# fixture/, then runs `ttm check` and `ttm build web`. Re-running it is
# safe: the scratch tree is deleted first. Nothing outside this folder is
# modified; the checkout's target/ and hosts/web/node_modules are only read
# or filled by their standard build steps.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
checkout="$(cd "$here/../../.." && pwd)"

# Prerequisite 1: the pinned host dependencies (vite, @a2ui, Playwright).
if [ ! -d "$checkout/hosts/web/node_modules" ]; then
  echo "installing hosts/web dependencies" >&2
  (cd "$checkout/hosts/web" && npm ci --no-audit --no-fund)
fi

# Prerequisite 2: the Chromium build Playwright drives. The image may already
# provide it under a read-only PLAYWRIGHT_BROWSERS_PATH; only install when absent.
browsers="${PLAYWRIGHT_BROWSERS_PATH:-$HOME/.cache/ms-playwright}"
if ! ls -d "$browsers"/chromium-* >/dev/null 2>&1; then
  "$checkout/hosts/web/node_modules/.bin/playwright" install chromium
fi

# Prerequisite 3: the compiler CLI built from this checkout.
ttm="$checkout/target/debug/ttm"
(cd "$checkout" && cargo build -p tertium-compiler --bin ttm)

# The checklist and the probe resolve @playwright/test and @a2ui through
# these symlinks, so no second package layout is needed.
ln -sfn "$checkout/hosts/web/node_modules" "$here/node_modules"
ln -sfn "$checkout/hosts/web/node_modules" "$here/probe/node_modules"

# Keep the conformance suite independent of every sample application.
rm -rf "$here/scratch"
mkdir -p "$here/scratch"
(cd "$here/scratch" && "$ttm" new app)
cp "$here/../fixture/tertium.json" "$here/scratch/app/tertium.json"
cp "$here/../fixture/"*.t.* "$here/scratch/app/app/"

(cd "$here/scratch/app" && "$ttm" check && "$ttm" build web)
echo "fixture built: $here/scratch/app/dist/web"