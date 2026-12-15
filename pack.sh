#!/bin/sh
# Optional packaging variants. The default package (manifest.toml) needs no
# changes: each credential carries the URL of its shop.
#
#   ADOBE_COMMERCE_AUTH=http sh pack.sh
#       Generic Wormation HTTP credentials instead of the plugin's access token
#       type, e.g. OAuth 2 client credentials for Adobe Commerce as a Cloud
#       Service (SaaS). The administrator approves the shop hosts under
#       Manage capabilities (tenant_hosts).
#   ADOBE_COMMERCE_HOSTS="shop.example.com,…" sh pack.sh
#       Additionally pre-request fixed host names (optional).
#
# OUTPUT sets the output file; SIGNING_KEY=/path/to/ed25519-seed signs it.
set -eu
cli="${WORMATION_SERVER:-wormation-server}"
[ -f plugin.wasm ] || sh build.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
python3 -I - "$tmp/manifest.toml" <<'PY'
import json, os, re, sys, tomllib

def fail(message):
    sys.exit(f"pack.sh: {message}")

source = tomllib.load(open("manifest.toml", "rb"))
hosts = [h.strip().lower() for h in os.environ.get("ADOBE_COMMERCE_HOSTS", "").split(",") if h.strip()]
label = r"[a-z0-9](?:[a-z0-9-]*[a-z0-9])?"
for host in hosts:
    if not re.fullmatch(rf"{label}(?:\.{label})*", host):
        fail(f"invalid host name {host!r} (use a bare host name without scheme, path or port)")
auth = os.environ.get("ADOBE_COMMERCE_AUTH", "token")
if auth not in ("token", "http"):
    fail("ADOBE_COMMERCE_AUTH must be 'token' or 'http'")

lines = [
    f"id = {json.dumps(source['id'])}",
    f"version = {json.dumps(source['version'])}",
    f"kinds = {json.dumps(source['kinds'])}",
    f"hosts = {json.dumps(hosts)}",
]
if "icon" in source:
    lines.append(f"icon = {json.dumps(source['icon'])}")
if auth == "http":
    lines += ["tenant_hosts = true", "http_credential = true"]
else:
    lines.append("hosts_from_credentials = true")
    def value(v):
        if isinstance(v, bool):
            return str(v).lower()
        if isinstance(v, dict):
            return "{ " + ", ".join(f"{k} = {value(x)}" for k, x in v.items()) + " }"
        if isinstance(v, list):
            return "[" + ", ".join(value(x) for x in v) + "]"
        return json.dumps(v)
    for table in ("credential_types", "credential_bindings"):
        for entry in source[table]:
            lines += ["", f"[[{table}]]"] + [f"{k} = {value(v)}" for k, v in entry.items()]
# Icon paths are relative to manifest.toml; the generated manifest lives elsewhere.
if source.get("icons"):
    lines += ["", "[icons]"] + [
        f"{name} = {json.dumps(os.path.abspath(path))}" for name, path in source["icons"].items()
    ]
open(sys.argv[1], "w").write("\n".join(lines) + "\n")
PY

version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' manifest.toml)"
output="${OUTPUT:-adobe-commerce-${version}.wormation-plugin}"
set -- --manifest "$tmp/manifest.toml" --component plugin.wasm --output "$output"
if [ -n "${SIGNING_KEY:-}" ]; then
  set -- "$@" --signing-key "$SIGNING_KEY"
fi
"$cli" plugin pack "$@"
echo "Wrote $output (auth: ${ADOBE_COMMERCE_AUTH:-token})"
