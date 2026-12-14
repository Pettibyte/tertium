#!/bin/sh
# Build both release variants from this workspace. Only the browser transport differs on Web.
set -eu
cd "$(dirname "$0")"
export CARGO_TARGET_DIR=target
for variant in baseline http; do
    out=target/$variant
    mkdir -p "$out"
    set --
    if [ "$variant" = http ]; then set -- --features http; fi
    cargo build --locked --release --bin http-trial "$@"
    cp target/release/http-trial "$out/native"
    cargo build --locked --release --lib --target wasm32-unknown-unknown "$@"
    cp target/wasm32-unknown-unknown/release/http_trial.wasm "$out/app.wasm"
    cp web/index.html web/app.js "$out/"
    cp "web/$variant.js" "$out/transport.js"
done
