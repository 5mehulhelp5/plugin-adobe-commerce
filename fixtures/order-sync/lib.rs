//! Independent, read-only consumer of the shared Commerce connection.
#[path = "../../src/client.rs"]
pub mod client;

use serde_json::Value;
use wormation_plugin_sdk::guest::wormation::node::host::{self, HttpRequest};
use wormation_plugin_sdk::guest::{self, Context, Descriptor, NodeError, NodeResult, PortItems};

struct OrderSync;

impl client::Transport for OrderSync {
    fn fetch(&mut self, req: client::Request) -> Result<client::Response, String> {
        let response = host::http_fetch(&HttpRequest {
            method: req.method,
            url: req.url,
            headers: req.headers,
            body: req.body,
        })?;
        Ok(client::Response {
            status: response.status,
            body: response.body,
        })
    }
}

fn orders(config: &Value, transport: &mut impl client::Transport) -> Result<Vec<Value>, NodeError> {
    let connection = &config["credential"];
    let platform = match connection["type"].as_str() {
        Some("paas") => client::Platform::Paas,
        Some("saas") => client::Platform::Saas,
        _ => return Err(NodeError::Config("Select a Commerce connection".into())),
    };
    let mut api = client::Client::new(
        connection["url"].as_str().unwrap_or_default(),
        platform,
        connection["fields"]["store_code"].as_str(),
        transport,
    )
    .map_err(NodeError::Config)?;
    let mut result = api
        .get(
            "V1/orders",
            &[
                ("searchCriteria[pageSize]".into(), "10".into()),
                (
                    "searchCriteria[sortOrders][0][field]".into(),
                    "updated_at".into(),
                ),
                (
                    "searchCriteria[sortOrders][0][direction]".into(),
                    "DESC".into(),
                ),
                (
                    "fields".into(),
                    "items[entity_id,increment_id,status,updated_at]".into(),
                ),
            ],
        )
        .map_err(|_| NodeError::Execution("Could not read Commerce orders".into()))?;
    result["items"]
        .as_array_mut()
        .map(std::mem::take)
        .ok_or_else(|| NodeError::Execution("Expected a Commerce order list".into()))
}

impl guest::exports::wormation::node::node::Guest for OrderSync {
    fn descriptors() -> Vec<Descriptor> {
        vec![Descriptor {
            kind: "adobecommerce.ordersync".into(),
            display_name: "Commerce order sync".into(),
            category: "Integrations".into(),
            description: "Read the ten most recently updated order statuses.".into(),
            icon: "shopping-cart".into(),
            inputs: vec!["main".into()],
            outputs: vec!["main".into()],
            dynamic_outputs: false,
            config_schema: r#"{"fields":[]}"#.into(),
        }]
    }

    fn output_ports(_: String, _: String) -> Vec<String> {
        vec!["main".into()]
    }

    fn execute(_: String, context: Context) -> Result<NodeResult, NodeError> {
        let rows = orders(&guest::parse_config(&context)?, &mut OrderSync)?;
        Ok(NodeResult::Output(vec![PortItems {
            port: "main".into(),
            items: serde_json::to_string(&rows).map_err(|e| NodeError::Execution(e.to_string()))?,
        }]))
    }
}

guest::export!(OrderSync with_types_in guest);

#[cfg(test)]
mod tests {
    use super::*;
    struct Mock(&'static str);
    impl client::Transport for Mock {
        fn fetch(&mut self, request: client::Request) -> Result<client::Response, String> {
            assert_eq!(request.method, "GET");
            assert!(request.url.starts_with(self.0));
            assert!(
                !request
                    .headers
                    .iter()
                    .any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
            );
            Ok(client::Response {
                status: 200,
                body: br#"{"items":[{"status":"complete"}]}"#.to_vec(),
            })
        }
    }
    #[test]
    fn both_projected_connections_use_their_own_base_path() {
        for (kind, prefix) in [
            ("paas", "https://shop.example/root/rest/de/V1/orders?"),
            ("saas", "https://shop.example/root/V1/orders?"),
        ] {
            let config = serde_json::json!({"credential":{"type":kind,"url":"https://shop.example/root","fields":{"store_code":"de"}}});
            let rows = orders(&config, &mut Mock(prefix)).unwrap();
            assert_eq!(rows[0]["status"], "complete");
        }
    }
}
