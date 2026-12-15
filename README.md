# Adobe Commerce plugin for Wormation (Rust)

A [Wormation](https://docs.wormation.com/) WebAssembly node for the REST API of
**Magento Open Source**, **Mage-OS** and **Adobe Commerce** (on-premises, Cloud
PaaS and Adobe Commerce as a Cloud Service / SaaS).

It is a Rust port of the REST features of
[mage-remote-run](https://github.com/muench-dev/mage-remote-run): the same
endpoints, payloads, filter syntax and fallbacks, exposed as one workflow node
(`adobecommerce.api`, shown as **Adobe Commerce**) with an **Operation** select.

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

- **Instance URL** – the shop base URL, e.g. `https://shop.example.com`
  (PaaS; a trailing `/rest` is accepted), or the SaaS REST base including the
  tenant, e.g. `https://na1.api.commerce.adobe.com/<tenant-id>`.
- **Platform** – `paas` (`<url>/rest[/<store>]/V1/…`) or `saas` (`<url>/V1/…`).
- **Store code** (PaaS) – optional scope such as `default` or `all`.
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

## Authentication and host names

Requires Wormation **v0.17.1** or later (WIT `wormation:node@0.2.0`, plugin
credentials). Tenant packages may only call the **exact host names listed in
the manifest** (no wildcards), so build the package for your instances with
`pack.sh`. The host injects the selected credential into `http-fetch` on the
credential's exact origin; the component never sees the secret.

### One shop: the "Adobe Commerce access token" credential (default)

```sh
ADOBE_COMMERCE_HOSTS="shop.example.com" sh pack.sh
```

The package declares its own credential type, **Adobe Commerce access token**,
bound to `https://shop.example.com` and required by the node:

- one secret field, sent as `Authorization: Bearer <token>`: an integration
  access token (requires *Stores → Configuration → Services → OAuth → Consumer
  Settings → Allow OAuth Access Tokens to be used as standalone Bearer tokens*)
  or an admin token;
- **Test connection** in the credential editor runs
  `GET /rest/V1/store/storeViews` (the same check as `connection test` in
  mage-remote-run). Override it with `ADOBE_COMMERCE_TEST_PATH=/rest/V1/modules`,
  or set it empty to omit the test.

A plugin credential type has one fixed HTTPS origin, and Wormation binds at
most one credential type to a node kind. One package therefore serves one
shop. Pack a separate package (different `id` in `manifest.toml`) per shop, or
use the generic mode below.

### Several shops or SaaS: generic HTTP credentials

```sh
ADOBE_COMMERCE_AUTH=http \
ADOBE_COMMERCE_HOSTS="shop.example.com,staging.example.com,na1.api.commerce.adobe.com" sh pack.sh
```

This sets `http_credential = true` instead of declaring a credential type, and
the node shows Wormation's generic HTTP credential picker:

- **PaaS / on-premises**: an **HTTP Bearer** credential for the shop origin
  with the token described above.
- **SaaS**: an **OAuth 2 Client Credentials** credential with your Adobe
  Developer Console server-to-server client, token URL
  `https://ims-na1.adobelogin.com/ims/token/v3`, scope
  `openid,AdobeID,email,profile,additional_info.roles,additional_info.projectedProductContext,commerce.accs`
  and the origin of your SaaS REST URL. Plugin credential types only support
  static Bearer, header and Basic authentication, so they can't fetch IMS
  tokens; use this mode for SaaS.

### Not supported

OAuth 1.0a request signing (mage-remote-run's `oauth1` method) needs the
consumer and token secrets inside the plugin; neither credential mode passes
secrets to the component.

`pack.sh` builds `plugin.wasm` if needed and writes
`adobe-commerce-<version>.wormation-plugin` (`OUTPUT=…` to change it,
`SIGNING_KEY=/path/to/ed25519-seed` to sign). The `manifest.toml` in this
repository uses the placeholder host `shop.example.com`; a release built from
it, e.g. by the tag workflow, can only reach that host.

For a **directory plugin** (`WORMATION_PLUGIN_DIR`, all tenants), copy
`plugin.wasm` to the plugin directory of the server and every worker and allow
hosts with `WORMATION_PLUGIN_HTTP_ALLOW=adobecommerce.api=shop.example.com`.
Directory plugins can't use saved credentials.

Requests go only to the configured instance URL, which must match the
credential's origin. The host does not follow redirects, blocks private
networks for tenant packages, and limits each request and response body to
2 MiB and each execution to 30 seconds. Lower **Maximum items** or **Page
size** for large lists.

## Install

1. Pack the plugin for your hosts (see above).
2. In Wormation open **Admin settings → Plugins → Upload package** and upload
   the `.wormation-plugin` file.
3. In the activation dialog (or **Manage capabilities**) approve the hosts,
   then the **Adobe Commerce access token** type (or **HTTP credential** in
   generic mode), and select **Enable**.
4. Add **Adobe Commerce** to a flow, create the credential with **+** beside
   the picker (use **Test connection**), set the instance URL and choose an
   operation. Start with **Connection: Test**.

Upgrading from 0.1.x: credentials belong to a package version. Create a
credential for the new version and select it in a draft; keep the old version
enabled while published flows still use it.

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

## Build and test

Prerequisites: Rust 1.99 with `rustup target add wasm32-unknown-unknown`,
`cargo install wasm-tools --version 1.264.0 --locked`, Python 3.11+, and
`wormation-server` on `PATH` (or `WORMATION_SERVER=/abs/path/to/wormation-server`).
Built against Wormation v0.17.1 (SDK `9ed1b9e`), WIT `wormation:node@0.2.0`.
The `wormation-server` used for `check.py` and `pack.sh` must be v0.17.1 or later.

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
