#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
server=${WORMATION_SERVER:-wormation-server}
mkdir -p target/shared
out=$(mktemp -d target/shared/.pack.XXXXXX)
trap 'rm -rf "$out"' EXIT
cargo build --locked --target wasm32-unknown-unknown --target-dir target --release --workspace --lib
wasm-tools component new target/wasm32-unknown-unknown/release/guest.wasm -o "$out/commerce.wasm"
wasm-tools component new target/wasm32-unknown-unknown/release/order_sync.wasm -o "$out/order-sync.wasm"
provider=${PROVIDER_MANIFEST:-provider/manifest.toml}
"$server" plugin pack --manifest "$provider" --output "$out/adobe-commerce-credentials.wormation-plugin" "$@"
"$server" plugin pack --manifest manifest-shared.toml --provider-manifest "$provider" --component "$out/commerce.wasm" --output "$out/adobe-commerce.wormation-plugin" "$@"
"$server" plugin pack --manifest fixtures/order-sync/manifest.toml --provider-manifest "$provider" --component "$out/order-sync.wasm" --output "$out/order-sync.wormation-plugin" "$@"
mv "$out"/* target/shared/
