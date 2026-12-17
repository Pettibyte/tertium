#!/usr/bin/env bash
# Build the Weather sample and run its Simulator suite against a local
# fixture server. The suite never touches live NWS: the app reaches the
# fixtures through the TERTIUM_NWS_BASE simulator seam.
set -euo pipefail

if [[ $# != 2 ]]; then
    printf 'Usage: bash samples/ios-probe/run-generated-tests.sh SIMULATOR_UDID RESULTS_DIRECTORY\n' >&2
    exit 2
fi
if [[ $(uname -s) != Darwin ]]; then
    printf 'Run this test on macOS with Xcode.\n' >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd)
device=$1
mkdir -p "$2"
results=$(cd "$2" && pwd)
if [[ -e "$results/WeatherIOS.xcresult" ]]; then
    printf 'Use a new results directory.\n' >&2
    exit 2
fi
cd "$root"
cargo build --locked -p tertium-compiler --target-dir "$root/target"
cli="$root/target/debug/ttm"

# Build and install the Weather app. The Apple identifier is a placeholder
# matching the sample bundle; real deployment needs a real Team ID and a
# published apple-app-site-association file.
(cd "$root/samples/weather"
 "$cli" check
 TERTIUM_APPLE_APPLICATION_IDENTIFIER=TERTIUM012.org.tertium.weather "$cli" build ios)
xcrun simctl bootstatus "$device" -b
# Reset the app container so every run starts from empty storage. The suite
# relies on order (the write-error test runs first while storage is empty), and
# stale state from a previous run otherwise breaks each test. Uninstall is
# best-effort: the app is absent on a fresh simulator.
xcrun simctl uninstall "$device" org.tertium.weather >/dev/null 2>&1 || true
xcrun simctl install "$device" "$root/samples/weather/dist/ios/TertiumApp.app"

# Serve the NWS fixtures and icons offline on the port the test suite uses.
# The port is fixed because the Xcode test runner does not inherit this
# environment; fail loudly if it is already taken.
port=4398
python3 "$root/samples/ios-probe/fixture-server.py" --port "$port" &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
ready=0
for _ in $(seq 1 50); do
    if curl -sf "http://127.0.0.1:$port/icons/fixture/seattle-day.png" -o /dev/null; then
        ready=1
        break
    fi
    sleep 0.2
done
if [[ "$ready" != 1 ]]; then
    printf 'The fixture server did not start on port %s.\n' "$port" >&2
    exit 1
fi

status=0
xcodebuild \
    -project samples/ios-probe/RendererProbe.xcodeproj -scheme RendererProbe \
    -destination "platform=iOS Simulator,id=$device" -derivedDataPath "$results/DerivedData" \
    -resultBundlePath "$results/WeatherIOS.xcresult" -parallel-testing-enabled NO -jobs 2 \
    -onlyUsePackageVersionsFromResolvedFile -skipPackagePluginValidation -skipMacroValidation \
    test || status=$?
if [[ -d "$results/WeatherIOS.xcresult" ]]; then
    xcrun xcresulttool export attachments --path "$results/WeatherIOS.xcresult" \
        --output-path "$results/screenshots"
fi
exit "$status"