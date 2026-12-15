# List all available recipes.
default:
    just --list

export WORMATION_SERVER := env('WORMATION_SERVER', `command -v wormation-server || echo ../wormation/target/debug/wormation-server`)

# Build plugin.wasm.
build:
    sh build.sh

# Package the Commerce node with its pinned provider contract.
package: build
    #!/bin/sh
    set -eu
    out=$(mktemp -d .pack.XXXXXX)
    trap 'rm -rf "$out"' EXIT
    bundle=adobe-commerce.wormation-plugin
    "$WORMATION_SERVER" plugin pack --manifest manifest.toml --provider-manifest provider/manifest.toml --component plugin.wasm --output "$out/$bundle"
    mv "$out/$bundle" "$bundle"
    echo "Created $bundle"

# Run native tests against the Magento mock.
test:
    cargo test

# Build and validate the component and package with the host CLI.
validate: build
    python3 check.py
