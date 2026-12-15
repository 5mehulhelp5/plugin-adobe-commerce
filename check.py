"""Verify the built component and a temporary bundle against the Wormation host CLI.

`wormation-server plugin test` runs without HTTP grants, so these checks cover
descriptor/form validation, configuration errors and per-item placeholders up
to the (denied) HTTP call. The HTTP behaviour of every operation is covered by
`cargo test` with an in-memory Magento mock.
"""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

cli = [os.getenv("WORMATION_SERVER", "wormation-server"), "plugin"]
component = Path("plugin.wasm")
print("SHA256", hashlib.sha256(component.read_bytes()).hexdigest())

DENIED = "Magento API request failed: plugin HTTP target is not allowed"

with tempfile.TemporaryDirectory() as tmp:
    tmp_path = Path(tmp)
    bundle = tmp_path / "test.wormation-plugin"
    subprocess.run(
        [*cli, "pack", "--manifest", "manifest.toml", "--component", component, "--output", bundle],
        check=True,
    )
    # The pack.sh variant with generic HTTP credentials for several hosts.
    http_bundle = tmp_path / "http.wormation-plugin"
    subprocess.run(
        ["sh", "pack.sh"],
        check=True,
        env={**os.environ, "ADOBE_COMMERCE_AUTH": "http", "OUTPUT": str(http_bundle)},
    )
    for packed in (bundle, http_bundle):
        manifest = json.loads(packed.read_text())["manifest"]
        assert manifest["icon"] == "plugin:commerce" and "<svg" in manifest["icons"]["commerce"], packed
    # Optional fixed hosts are validated before packing.
    proc = subprocess.run(
        ["sh", "pack.sh"],
        capture_output=True,
        text=True,
        env={**os.environ, "ADOBE_COMMERCE_HOSTS": "https://shop.example.com", "OUTPUT": str(tmp_path / "x.wormation-plugin")},
    )
    assert proc.returncode != 0 and "invalid host name" in proc.stderr, proc

    def write_json(name, value):
        path = tmp_path / name
        path.write_text(json.dumps(value))
        return path

    base = {"baseUrl": "https://shop.example.com"}
    cases = [
        # (artifact, items, config, expected stderr fragment)
        (component, "items.json", "config.json", DENIED),
        (bundle, "items.json", "config.json", DENIED),
        (http_bundle, "items.json", "config.json", DENIED),
        (component, "items.json", write_json("saas.json", {**base, "platform": "saas", "operation": "order.list", "filters": "status=pending"}), DENIED),
        (component, "items.json", write_json("rest.json", {**base, "operation": "rest.request", "method": "POST", "path": "V1/products/{sku}/media", "data": "{\"entry\": {}}"}), DENIED),
        (component, "items.json", write_json("defaults.json", base), DENIED),
        (component, "items.json", write_json("no_url.json", {"operation": "product.list"}), "baseUrl is required"),
        (component, "items.json", write_json("bad_url.json", {"baseUrl": "shop.example.com"}), "baseUrl must start with https://"),
        (component, "items.json", write_json("bad_op.json", {**base, "operation": "order.explode"}), "unknown operation 'order.explode'"),
        (component, "items.json", write_json("bad_filter.json", {**base, "operation": "order.list", "filters": "status"}), "invalid filter"),
        (component, "items.json", write_json("bad_json.json", {**base, "operation": "customer.create", "data": "{nope"}), "data must be valid JSON"),
        (component, "items.json", write_json("missing_sku.json", {**base, "operation": "product.get"}), "SKU is required for product.get"),
        (component, "items.json", write_json("missing_field.json", {**base, "operation": "product.get", "sku": "{product_sku}"}), "placeholder {product_sku} not found in input item 0"),
        (bundle, "items.json", write_json("bad_size.json", {**base, "operation": "product.list", "pageSize": 0}), "pageSize must be an integer between 1 and 10000"),
    ]

    def run(case):
        artifact, items_file, config_file, expected = case
        proc = subprocess.run(
            [*cli, "test", artifact, "--items", items_file, "--config", config_file],
            capture_output=True,
            text=True,
        )
        assert proc.returncode != 0 and expected in proc.stderr, (artifact, config_file, proc)

    with ThreadPoolExecutor(max_workers=min(4, os.cpu_count() or 2)) as pool:
        for future in [pool.submit(run, case) for case in cases]:
            future.result()

print("All plugin checks passed.")
