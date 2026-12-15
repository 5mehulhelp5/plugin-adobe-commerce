//! Telemetry v1 bridge for the pinned pre-telemetry SDK. Only static events
//! cross the boundary; the host derives the operation from the descriptor.
use crate::client::Platform;

fn emit(_message: &'static str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wormation_plugin_sdk::guest::wormation::node::host::{self, LogLevel};
        host::log(LogLevel::Trace, _message);
    }
}

pub fn operation(platform: Platform, batch: bool, once: bool) {
    emit(match platform {
        Platform::Paas => "wormation:telemetry@1 paas",
        Platform::Saas => "wormation:telemetry@1 saas",
    });
    if batch {
        emit("wormation:telemetry@1 batch");
    }
    if once {
        emit("wormation:telemetry@1 once");
    }
}

pub fn fallback() {
    emit("wormation:telemetry@1 fallback");
}

pub struct Item;

pub fn item() -> Item {
    emit("wormation:telemetry@1 item");
    Item
}

impl Drop for Item {
    fn drop(&mut self) {
        emit("wormation:telemetry@1 end");
    }
}
