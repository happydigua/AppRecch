//! AppRecch core.
//!
//! Every shell (desktop, CLI, CI, MCP) is a thin layer over this crate.
//! Nothing in here ever returns a credential or signing key to its caller.

pub mod adapters;
pub mod apple_signing;
pub mod apps;
pub mod private;
pub mod protection;
pub mod network;
pub mod backup;
pub mod cache;
pub mod clients;
pub mod release;
pub mod cloud;
pub mod config;
pub mod creds;
pub mod drafts;
pub mod http;
pub mod import;
pub mod listing_update;
pub mod metadata;
pub mod mcp_install;
pub mod package;
pub mod policies;
pub mod precheck;
pub mod push;
pub mod signing;
pub mod status;
pub mod store;
pub mod tls;
pub mod usage;

pub use status::Status;

use serde::Serialize;

/// Version of the core, shared by every shell.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Basic facts about the local installation.
#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: &'static str,
    /// Where release history and status history are kept (never uploaded).
    pub data_dir: String,
    pub rules_version: &'static str,
}

pub fn app_info() -> AppInfo {
    let data_dir = clients::root().display().to_string();
    AppInfo {
        version: VERSION,
        data_dir,
        rules_version: precheck::RULES_VERSION,
    }
}
