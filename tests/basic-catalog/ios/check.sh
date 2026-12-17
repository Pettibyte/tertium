#!/usr/bin/env bash
# Test an installed generated app on an already booted iPhone simulator.
set -euo pipefail
: "${UDID:?Set UDID to the booted simulator identifier}"
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
out=$(mktemp -d /tmp/tertium-catalog.XXXXXXXX)
echo "Test artifacts: $out"
cd "$root"
cargo build -p tertium-compiler --bin ttm
ttm="$root/target/debug/ttm"
cd "$out"
"$ttm" new app
cp "$here/../fixture/tertium.json" app/
cp "$here/../fixture/"*.t.* app/app/
(cd app && "$ttm" check && "$ttm" build ios)
xcrun simctl install "$UDID" app/dist/ios/TertiumApp.app

# Do not silently use another process's media server.
python3 "$here/../serve-media.py" >media.log 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
curl -fsSI --retry 4 --retry-connrefused http://127.0.0.1:4399/pattern.png >/dev/null
kill -0 "$server"
xcodebuild -project "$here/xcuitest/CatalogUITests.xcodeproj" -scheme CatalogUITests \
  -destination "platform=iOS Simulator,id=$UDID" -derivedDataPath "$out/Derived" \
  -parallel-testing-enabled NO -resultBundlePath "$out/Catalog.xcresult" "$@" test
