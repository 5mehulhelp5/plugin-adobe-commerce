# Adobe Commerce plugin for Wormation (Rust)

A [Wormation](https://docs.wormation.com/) WebAssembly node for the REST API of
**Magento Open Source**, **Mage-OS** and **Adobe Commerce** (on-premises, Cloud
PaaS and Adobe Commerce as a Cloud Service / SaaS).

It is a Rust port of the REST features of
[mage-remote-run](https://github.com/muench-dev/mage-remote-run): the same
endpoints, payloads, filter syntax and fallbacks, exposed as one workflow node
(`adobecommerce.api`, shown as **Adobe Commerce**) with an **Operation** select.

Starting with **v0.6.0**, this node requires Wormation **v0.23.0** or later
and the [Adobe Commerce credential provider v1.0.0](https://github.com/wormation/credential-provider-adobe-commerce/releases/tag/v1.0.0).
The provider owns the connections. Each plugin needs a separate grant to reuse them.

Adobe, Adobe Commerce and Magento are trademarks of Adobe. This plugin is not
affiliated with or endorsed by Adobe; it uses its own icon, not Adobe's logos.

## OpenTelemetry

On a Wormation worker with node telemetry support, the host creates a
`plugin.operation` span for `adobecommerce.api` and a client span per REST
send. Search for `wormation.plugin.operation=order.get`. A lookup by increment
ID can include a failed first request, a search and a successful fetch.
Check the **operation** outcome before treating an HTTP error as a failed node.

Set `OTEL_EXPORTER_OTLP_ENDPOINT` on the server and workers. To continue a trace
in an instrumented Magento backend, add its exact origin (for example
`https://shop.example.com`) to `WORMATION_TRACE_ORIGINS` on the worker.
The host sends `traceparent` after destination and credential checks. No
collector permissions or tokens are required in this package.

The guest reports platform, batch/run-once mode, item boundaries and fallbacks
using fixed trace events. Set `WORMATION_PLUGIN_ITEM_SPANS=true` for per-item
spans. Neither custom request paths nor input values are used as operation names.
Older hosts treat the events as trace logs. Worker Prometheus metrics include
`wormation_plugin_operation_duration_seconds` and `wormation_plugin_work_total`.

## Operations

| Area | Operations |
|---|---|
| REST | Custom request (any method/path, query parameters, JSON body, optional filters/sort) |
| Connection | Test (`GET V1/store/storeViews`) |
| Modules | List |
| Websites, store groups, store views | List (local filters/sort/paging), get, search by code or name, update, delete |
| Store configs | List |
| Customers | List, search by email, get, create, update, delete, resend confirmation email |
| Customer groups | List |
| Orders | List (status, email, store, date range filters), latest, search by increment ID, get by ID **or** increment ID, add comment / change status, cancel, hold, unhold |
| Products | List, get by SKU, list media; product types, attributes (list/get), attribute types, link types |
| Attribute sets | List, get |
| Inventory (MSI) | Stocks (list, get, resolve by sales channel), sources, source selection algorithms |
| Carts | List, get, totals |
| Shipments | List, get by ID or increment ID, create for an order, label, add tracking, send email, add comment |
| Tax classes | List, get |
| B2B | Companies (list, get, create, update, delete), company roles (list, get), company credit (get, history, increase, decrease), purchase order carts (totals, shipping methods, payment information) |
| Webhooks (SaaS / Adobe Commerce Webhooks) | List, supported list, get by name, subscribe, unsubscribe |
| Adobe I/O Events | Check configuration, supported events, event providers (list, get, create, delete) |
| Import | JSON (input items or a JSON field, in one request), CSV |

The interactive features of mage-remote-run (connection profiles, prompts,
tables, REPL, MCP server, CLI plugins) have no counterpart in a workflow node:
connection settings are node settings, authentication is a Wormation
credential, and results are output items.

## Settings

- **Adobe Commerce connection** – the credential picker. The shop URL,
  platform and store code come from the selected connection (see
  *Authentication*), like `connection select` in mage-remote-run.
- **Operation** and its settings; only the settings of the selected operation
  are shown and read.
- **Run once** – run a single time instead of once per input item.

### Per-item placeholders

Wormation evaluates whole-node expressions (`{{ $json.sku }}`) once per node
run, using the first input item. To process every input item, text and JSON
settings also accept single-brace placeholders that are resolved against the
current item:

| Placeholder | Value |
|---|---|
| `{sku}`, `{customer.email}`, `{items.0.sku}` | a field path of the item |
| `{$json}` | the whole item |
| `{$index}` | the item index |

When a JSON string is exactly one placeholder, the referenced value keeps its
type: `{"qty": "{qty}"}` sends a number when `qty` is a number. A missing field
fails the node with `placeholder {name} not found in input item N`.

### Filters, sorting and paging

Filters use the mage-remote-run syntax, one filter group per line (groups are
AND-ed); `||` separates alternatives inside a group (OR):

```
status=pending || status=processing
grand_total>=100
sku~MH*            # like 'MH%'
entity_id:in=1,2,3
email!             # not null
```

Shorthands: `=`, `!=`, `>`, `>=`, `<`, `<=`, `~` (like, `*` → `%`), `!~`,
`@@` (finset), `?` (null), `!` (not null); or any Magento condition as
`field:condition=value` (`!in` means `nin`).

**Sort** takes `field[:ASC|DESC]` entries separated by commas. **Return all
pages** follows `total_count` up to **Maximum items**; otherwise **Page** and
**Page size** select one page. **Response fields** sets Magento's `fields`
parameter (e.g. `items[sku,name],total_count`). **Output** emits one item per
result (default) or the whole response as one item.

## Authentication and connections

No host name is built into the package, and nothing has to be approved per
shop. The node's credential picker offers two connection types, like
mage-remote-run connection profiles:

**Adobe Commerce connection (access token)** – Magento Open Source, Mage-OS,
Adobe Commerce on-premises and Cloud PaaS (`<url>/rest[/<store>]/V1/…`):

| Field | Meaning |
|---|---|
| **Shop URL** | The shop's base URL, e.g. `https://shop.example.com` or `https://example.com/shop` (no port). |
| **Access token** | An integration access token (requires *Stores → Configuration → Services → OAuth → Consumer Settings → Allow OAuth Access Tokens to be used as standalone Bearer tokens*) or an admin token, sent as Bearer. |
| **Store code** | Optional store scope such as `default` or `all`. |

**Test connection** runs `GET /rest/V1/store/storeViews`.

**Adobe Commerce as a Cloud Service (OAuth)** – SaaS (`<url>/<tenant>/V1/…`):

| Field | Meaning |
|---|---|
| **REST endpoint** | Copied from the instance details in Commerce Cloud Manager, e.g. `https://na1-sandbox.api.commerce.adobe.com/AbCdEf0123456789XyZ` (it ends with the Instance ID). |
| **Client ID**, **Client secret** | OAuth Server-to-Server credentials from the Adobe Developer Console. |

Wormation requests an access token from
`https://ims-na1.adobelogin.com/ims/token/v3` with the client credentials (in the
request body) and the scope
`openid,AdobeID,email,profile,additional_info.roles,additional_info.projectedProductContext,commerce.accs`,
refreshes it before it expires and sends it as Bearer. The administrator
approves `ims-na1.adobelogin.com` together with this type. There is no
connection test for SaaS (the test path cannot contain the Instance ID).

Create one connection per shop. The plugin receives only the connection type,
Service URL and public fields; Wormation keeps tokens and secrets and sends
them only to the connection's Service URL (or the token URL). To move a
connection to another shop, change its URL and enter the secret again.

### Not supported

OAuth 1.0a request signing (mage-remote-run's `oauth1` method) needs the
consumer and token secrets inside the plugin; Wormation keeps secrets on the
host.

For a **directory plugin** (`WORMATION_PLUGIN_DIR`, all tenants), copy
`plugin.wasm` to the plugin directory of the server and every worker and allow
hosts with `WORMATION_PLUGIN_HTTP_ALLOW=adobecommerce.api=shop.example.com`.
Directory plugins can't use saved credentials.

The host does not follow redirects, blocks private networks for tenant
packages, and limits each request and response body to 2 MiB and each
execution to 30 seconds. Lower **Maximum items** or **Page size** for large
lists.

## Install

1. Install **adobe-commerce-credentials v1.0.0** from the marketplace or
   upload its bundle under **Admin settings → Plugins → Upload package**.
   In **Manage credential types**, approve the types you need and, for SaaS,
   `ims-na1.adobelogin.com`.
2. Under **Credentials**, create a connection labelled **Provider: adobe-commerce-credentials**.
3. Install **adobe-commerce**. In **Manage capabilities**, approve the required
   types and destinations, grant access to the connection under **Reuse existing
   credentials**, and enable the plugin.
4. Add **Adobe Commerce** to a draft, select the connection and run **Connection: Test**.

**Upgrading from v0.5.0 or earlier:** standalone connections do not migrate
automatically. Recreate them under the provider, replace the old nodes in a
draft and test before publishing. Keep the old plugin enabled while published
flows or active runs depend on it.

## Examples

Get every product named in the input items:

```json
{"operation": "product.get", "sku": "{sku}"}
```

Pending orders of the last day, all pages:

```json
{"operation": "order.list", "status": "pending", "dateFrom": "2026-12-14 00:00:00", "returnAll": true}
```

Add tracking to the shipments in the input items:

```json
{"operation": "shipment.addTrack", "id": "{shipment_id}", "carrierCode": "dhl", "trackNumber": "{tracking}"}
```

Import the input items as products (one request):

```json
{"operation": "import.json", "importSource": "items", "entityType": "catalog_product", "behavior": "append"}
```

Custom endpoint:

```json
{"operation": "rest.request", "method": "PUT", "path": "V1/products/{sku}", "data": "{\"product\": {\"price\": \"{price}\"}}"}
```

## Shared credentials and order-sync fixture

To test two plugins sharing one connection, build the provider, the release
node and an independent order-sync fixture from this checkout.

```sh
cargo test --locked --workspace
WORMATION_SERVER=/absolute/path/to/wormation-server sh fixtures/build-shared.sh
```

For signed installations append `--signing-key /path/to/seed` once to sign
all three bundles. Install the files in `target/shared/` in this order:

1. `adobe-commerce-credentials.wormation-plugin` is data only. It defines
   `paas` (access token) and `saas` (Adobe IMS OAuth). Set
   `PROVIDER_MANIFEST=../credential-provider-adobe-commerce/manifest.toml`
   to build against the standalone repository instead of the bundled 1.0.0
   fixture. Under **Manage credential types**, approve the types and IMS
   host, then create a provider-owned account under **Credentials**.
2. `adobe-commerce.wormation-plugin` provides the regular Commerce node.
   Approve the required types and the IMS host for OAuth, select the account
   under **Reuse existing credentials** and enable it.
3. `order-sync.wormation-plugin` is an independent read-only fixture. In
   **Manage capabilities**, approve its types and destinations separately.
   Under **Reuse existing credentials** select the saved connection and
   confirm the unsigned package if applicable. Run **Commerce order sync**
   to read the ten most recently updated order statuses.

Revoking the fixture's link leaves Commerce access intact. The two manifests
pin the provider contract digest printed by the packer. When changing the
contract, version the provider and both consumers, and update both pins.
Standalone credentials are not automatically migrated to this contract.

To exercise both connection types without a shop, run from the Wormation
checkout after building the unsigned fixtures:

```sh
E2E_PROVIDER_BUNDLES="$PWD/../plugin-adobe-commerce/target/shared" just test-e2e credential-providers
```

## Build and test

Prerequisites: Rust 1.99 with `rustup target add wasm32-unknown-unknown`,
`cargo install wasm-tools --version 1.264.0 --locked`, Python 3.11+, and
`wormation-server` on `PATH` (or `WORMATION_SERVER=/abs/path/to/wormation-server`).
The Commerce node and order-sync fixture use [Wormation Plugin SDK 0.1.1](https://crates.io/crates/wormation-plugin-sdk/0.1.1)
with the `guest` feature and WIT `wormation:node@0.2.0`.
Use `wormation-server` v0.23.0 or later for provider-aware packaging and checks.

With [just](https://just.systems/) installed, run `just package` to build
`plugin.wasm` and create `adobe-commerce.wormation-plugin` in the repository
root. Rebuilding replaces the bundle only after packing succeeds. The recipes
use `WORMATION_SERVER`, then `wormation-server` on `PATH`, then
`../wormation/target/debug/wormation-server`. Run `just` to list recipes.

Without `just`, run `sh build.sh` followed by
`wormation-server plugin pack --manifest manifest.toml --provider-manifest provider/manifest.toml --component plugin.wasm --output adobe-commerce.wormation-plugin`
using a fresh output filename.

```sh
cargo test        # operations against an in-memory Magento mock (native)
sh build.sh       # plugin.wasm
python3 check.py  # host checks: forms, config errors, placeholders, denied HTTP
```

`wormation-server plugin test` has no HTTP grants, so `check.py` stops at the
(denied) HTTP call; the requests and outputs of every operation are verified by
`tests/operations.rs`.

## Source layout

| File | Purpose |
|---|---|
| `src/lib.rs` | Wormation guest exports and the host HTTP transport |
| `src/schema.rs` | Editor form, derived from the operation catalog |
| `src/ops.rs` | Operation catalog and implementations |
| `src/client.rs` | REST client, URL building, Magento error messages |
| `src/search.rs` | `searchCriteria` filters, sorting, paging, local filtering |
| `src/template.rs` | Per-item placeholders |
| `tests/operations.rs` | Request/response tests for every operation |
