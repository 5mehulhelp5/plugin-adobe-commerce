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
import tomllib

cli = [os.getenv("WORMATION_SERVER", "wormation-server"), "plugin"]
component = Path("plugin.wasm")
print("SHA256", hashlib.sha256(component.read_bytes()).hexdigest())

DENIED = "Magento API request failed: plugin HTTP target is not allowed"

with tempfile.TemporaryDirectory() as tmp:
    tmp_path = Path(tmp)
    bundle = tmp_path / "test.wormation-plugin"
    subprocess.run(
        [*cli, "pack", "--manifest", "manifest.toml", "--provider-manifest", "provider/manifest.toml",
         "--component", component, "--output", bundle],
        check=True,
    )
    manifest = json.loads(bundle.read_text())["manifest"]
    source = tomllib.loads(Path("manifest.toml").read_text())
    assert manifest["requires_provider"] == source["requires_provider"]
    assert manifest["requires_provider"].startswith("adobe-commerce-credentials@1.0.0#")
    assert manifest["credential_bindings"] == source["credential_bindings"]
    assert {t["id"] for t in manifest["credential_types"]} == {"paas", "saas"}
    assert manifest["icon"] == "plugin:commerce" and "<svg" in manifest["icons"]["commerce"], manifest
    assert manifest["credential_types"][0]["expose"] is True, manifest

    def write_json(name, value):
        path = tmp_path / name
        path.write_text(json.dumps(value))
        return path

    # The raw component sees `credential` as given: it stands in for the
    # connection data Wormation passes for a selected credential.
    shop = {"origin": "https://shop.example.com", "fields": {"platform": "paas"}}
    base = {"credential": shop}
    cases = [
        # (artifact, items, config, expected stderr fragment)
        (component, "items.json", "config.json", DENIED),
        (component, "items.json", write_json("saas.json", {"credential": {"origin": "https://na1.api.commerce.adobe.com", "fields": {"platform": "saas", "tenant_id": "T1"}}, "operation": "order.list", "filters": "status=pending"}), DENIED),
        (component, "items.json", write_json("rest.json", {**base, "operation": "rest.request", "method": "POST", "path": "V1/products/{sku}/media", "data": "{\"entry\": {}}"}), DENIED),
        (component, "items.json", write_json("defaults.json", base), DENIED),
        # Offline `plugin test` runs the bundle like the raw component (no saved
        # credentials or bindings), so the config's connection is used as given.
        (bundle, "items.json", "config.json", DENIED),
        (component, "items.json", write_json("no_connection.json", {"operation": "product.list"}), "select an Adobe Commerce connection"),
        (component, "items.json", write_json("bad_url.json", {"credential": {"origin": "shop.example.com", "fields": {}}}), "Service URL must start with https://"),
        (component, "items.json", write_json("saas_tenant.json", {"credential": {"origin": "https://x.example", "fields": {"platform": "saas"}}}), "use the full REST endpoint"),
        (component, "items.json", write_json("bad_op.json", {**base, "operation": "order.explode"}), "unknown operation 'order.explode'"),
        (component, "items.json", write_json("bad_filter.json", {**base, "operation": "order.list", "filters": "status"}), "invalid filter"),
        (component, "items.json", write_json("bad_json.json", {**base, "operation": "customer.create", "data": "{nope"}), "data must be valid JSON"),
        (component, "items.json", write_json("missing_sku.json", {**base, "operation": "product.get"}), "SKU is required for product.get"),
        (component, "items.json", write_json("missing_field.json", {**base, "operation": "product.get", "sku": "{product_sku}"}), "placeholder {product_sku} not found in input item 0"),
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

    if os.getenv("GITHUB_REF_TYPE") == "tag":
        version = manifest["version"]
        if os.environ["GITHUB_REF_NAME"] != f"v{version}" or version != tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]:
            raise SystemExit("Tag, manifest and crate versions must match")
        Path(f"adobe-commerce-{version}.wormation-plugin").write_bytes(bundle.read_bytes())

print("All plugin checks passed.")
