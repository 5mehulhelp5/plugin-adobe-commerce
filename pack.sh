#!/bin/sh
# Pack a tenant package for your own Magento / Adobe Commerce host names.
#
#   ADOBE_COMMERCE_HOSTS="shop.example.com" sh pack.sh
#
# Tenant packages may only call the exact hosts listed in the manifest, so the
# package is built from manifest.toml with the hosts (and credential origin)
# replaced.
#
# ADOBE_COMMERCE_AUTH selects the authentication:
#   token (default)  the plugin's "Adobe Commerce access token" credential type,
#                    bound to the single host (exactly one host). Offers a
#                    connection test (GET ADOBE_COMMERCE_TEST_PATH, default
#                    /rest/V1/store/storeViews; set it empty to omit the test).
#   http             generic Wormation HTTP credentials (Bearer, OAuth 2 client
#                    credentials for Adobe IMS, ...) for one or more hosts.
#                    Use this for SaaS and for several shops in one package.
#
# OUTPUT sets the output file; SIGNING_KEY=/path/to/ed25519-seed signs it.
set -eu
: "${ADOBE_COMMERCE_HOSTS:?set ADOBE_COMMERCE_HOSTS to a comma-separated list of host names}"
cli="${WORMATION_SERVER:-wormation-server}"
[ -f plugin.wasm ] || sh build.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
python3 -I - "$tmp/manifest.toml" <<'PY'
import json, os, re, sys, tomllib

def fail(message):
    sys.exit(f"pack.sh: {message}")

source = tomllib.load(open("manifest.toml", "rb"))
hosts = [h.strip().lower() for h in os.environ["ADOBE_COMMERCE_HOSTS"].split(",") if h.strip()]
label = r"[a-z0-9](?:[a-z0-9-]*[a-z0-9])?"
for host in hosts:
    if not re.fullmatch(rf"{label}(?:\.{label})*", host):
        fail(f"invalid host name {host!r} (use a bare host name without scheme, path or port)")
if not hosts:
    fail("ADOBE_COMMERCE_HOSTS is empty")
auth = os.environ.get("ADOBE_COMMERCE_AUTH", "token")

lines = [
    f"id = {json.dumps(source['id'])}",
    f"version = {json.dumps(source['version'])}",
    f"kinds = {json.dumps(source['kinds'])}",
    f"hosts = {json.dumps(hosts)}",
]
if auth == "http":
    lines.append("http_credential = true")
elif auth == "token":
    if len(hosts) != 1:
        fail("ADOBE_COMMERCE_AUTH=token binds the credential to one origin: pass exactly one host, "
             "or use ADOBE_COMMERCE_AUTH=http for several hosts")
    (credential,) = source["credential_types"]
    test_path = os.environ.get("ADOBE_COMMERCE_TEST_PATH", credential.get("test_path", ""))
    lines += [
        "",
        "[[credential_types]]",
        f"id = {json.dumps(credential['id'])}",
        f"label = {json.dumps(credential['label'])}",
        f"origin = {json.dumps('https://' + hosts[0])}",
        "fields = [" + ", ".join(
            f"{{ name = {json.dumps(f['name'])}, label = {json.dumps(f['label'])}, secret = {str(f['secret']).lower()} }}"
            for f in credential["fields"]) + "]",
        "auth = { " + ", ".join(f"{k} = {json.dumps(v)}" for k, v in credential["auth"].items()) + " }",
    ]
    if test_path:
        lines.append(f"test_path = {json.dumps(test_path)}")
    for binding in source["credential_bindings"]:
        lines += [
            "",
            "[[credential_bindings]]",
            f"type = {json.dumps(binding['type'])}",
            f"kinds = {json.dumps(binding['kinds'])}",
            f"required = {str(binding.get('required', True)).lower()}",
        ]
else:
    fail("ADOBE_COMMERCE_AUTH must be 'token' or 'http'")
open(sys.argv[1], "w").write("\n".join(lines) + "\n")
PY

version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' manifest.toml)"
output="${OUTPUT:-adobe-commerce-${version}.wormation-plugin}"
set -- --manifest "$tmp/manifest.toml" --component plugin.wasm --output "$output"
if [ -n "${SIGNING_KEY:-}" ]; then
  set -- "$@" --signing-key "$SIGNING_KEY"
fi
"$cli" plugin pack "$@"
echo "Wrote $output (auth: ${ADOBE_COMMERCE_AUTH:-token}, hosts: $ADOBE_COMMERCE_HOSTS)"
