//! Native mock tests run without the WASM host imports.
use crate::client::Platform;
use wormation_plugin_sdk::guest::telemetry;
use wormation_plugin_sdk::guest::wormation::node::host::{self, LogLevel};

pub fn operation(platform: Platform, batch: bool, once: bool) {
    if !cfg!(target_arch = "wasm32") {
        return;
    }
    let event = match platform {
        Platform::Paas => "wormation:telemetry@1 paas",
        Platform::Saas => "wormation:telemetry@1 saas",
    };
    host::log(LogLevel::Trace, event);
    if batch {
        telemetry::batch();
    }
    if once {
        telemetry::once();
    }
}

pub fn fallback() {
    if cfg!(target_arch = "wasm32") {
        telemetry::fallback();
    }
}

pub fn item() -> Option<telemetry::Item> {
    cfg!(target_arch = "wasm32").then(telemetry::item)
}
