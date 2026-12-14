#!/usr/bin/env bash
# Build and test the shared starter, approval app, and portfolio on one iOS Simulator.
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
if [[ -e "$results/GeneratedIOS.xcresult" ]]; then
    printf 'Use a new results directory.\n' >&2
    exit 2
fi
scratch=$(mktemp -d "${TMPDIR:-/tmp}/tertium-ios.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
cd "$root"
cargo build --locked -p tertium-cli --target-dir "$root/target"
cli="$root/target/debug/ttm"

# Add shared app cases to a disposable starter. Do not edit a generated Swift file.
(cd "$scratch"; "$cli" new example)
app="$scratch/example"
printf '%s\n' '{"name":"iOS starter","targets":["ios"],"ios":{"bundleId":"org.tertium.generated-check"}}' > "$app/tertium.json"
python3 tests/extend-starter.py "$app"

# All tests use the installed CLI products on the selected simulator, not the probe app.
xcrun simctl bootstatus "$device" -b
for app in "$app" "$root/samples/approval-list" "$root/samples/portfolio"; do
    (cd "$app"; "$cli" check; "$cli" build ios)
    xcrun simctl install "$device" "$app/dist/ios/TertiumApp.app"
done

status=0
xcodebuild -project samples/ios-probe/RendererProbe.xcodeproj -scheme RendererProbe \
    -destination "platform=iOS Simulator,id=$device" -derivedDataPath "$results/DerivedData" \
    -resultBundlePath "$results/GeneratedIOS.xcresult" -parallel-testing-enabled NO -jobs 2 \
    -onlyUsePackageVersionsFromResolvedFile -skipPackagePluginValidation -skipMacroValidation \
    'TERTIUM_TEST_MODE=TERTIUM_GENERATED_TEST TERTIUM_APPROVAL_TEST TERTIUM_PORTFOLIO_TEST' test || status=$?
if [[ -d "$results/GeneratedIOS.xcresult" ]]; then
    xcrun xcresulttool export attachments --path "$results/GeneratedIOS.xcresult" \
        --output-path "$results/screenshots"
fi
exit "$status"
