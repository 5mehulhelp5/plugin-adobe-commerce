//! Wormation node for the Magento Open Source, Mage-OS and Adobe Commerce
//! REST API — a Rust port of the REST features of
//! [mage-remote-run](https://github.com/muench-dev/mage-remote-run).

pub mod client;
pub mod ops;
pub mod schema;
pub mod search;
pub mod template;

use serde_json::Value;
use wormation_plugin_sdk::guest::wormation::node::host::{self, HttpRequest, LogLevel};
use wormation_plugin_sdk::guest::{self, Context, Descriptor, NodeError, NodeResult, PortItems};

/// Sends requests through the Wormation host. The host enforces the approved
/// hosts and injects the selected HTTP credential (Bearer token or OAuth 2
/// client credentials) on the credential's origin.
struct HostTransport;

impl client::Transport for HostTransport {
    fn fetch(&mut self, request: client::Request) -> Result<client::Response, String> {
        let response = host::http_fetch(&HttpRequest {
            method: request.method,
            url: request.url,
            headers: request.headers,
            body: request.body,
        })?;
        Ok(client::Response {
            status: response.status,
            body: response.body,
        })
    }
}

struct AdobeCommerce;

impl guest::exports::wormation::node::node::Guest for AdobeCommerce {
    fn descriptors() -> Vec<Descriptor> {
        vec![Descriptor {
            kind: schema::KIND.into(),
            display_name: "Adobe Commerce".into(),
            category: "Integrations".into(),
            description: "Calls the Magento Open Source, Mage-OS and Adobe Commerce (PaaS and SaaS) REST API: stores, customers, orders, products, inventory, carts, shipments, tax, B2B companies, webhooks, events, imports and custom requests.".into(),
            icon: "plugin:commerce".into(),
            inputs: vec!["main".into()],
            outputs: vec!["main".into()],
            dynamic_outputs: false,
            config_schema: schema::config_schema().to_string(),
        }]
    }

    fn output_ports(_kind: String, _config: String) -> Vec<String> {
        vec!["main".into()]
    }

    fn execute(_kind: String, ctx: Context) -> Result<NodeResult, NodeError> {
        let config_value = guest::parse_config(&ctx)?;
        let config = config_value
            .as_object()
            .ok_or_else(|| NodeError::Config("config must be a JSON object".into()))?;

        let items: Vec<Value> = match ctx.inputs.iter().find(|input| input.port == "main") {
            Some(main) => serde_json::from_str(&main.items)
                .map_err(|error| NodeError::Execution(error.to_string()))?,
            None => Vec::new(),
        };

        let operation = config
            .get("operation")
            .and_then(Value::as_str)
            .unwrap_or("product.list");
        host::log(
            LogLevel::Info,
            &format!("Adobe Commerce {operation} for {} item(s)", items.len()),
        );

        let output =
            ops::execute(config, &items, &mut HostTransport).map_err(|error| match error {
                ops::Error::Config(message) => NodeError::Config(message),
                ops::Error::Execution(message) => NodeError::Execution(message),
            })?;

        Ok(NodeResult::Output(vec![PortItems {
            port: "main".into(),
            items: serde_json::to_string(&output)
                .map_err(|error| NodeError::Execution(error.to_string()))?,
        }]))
    }
}

guest::export!(AdobeCommerce with_types_in guest);
