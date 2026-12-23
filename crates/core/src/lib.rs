//! AppRecch core.
//!
//! Every shell (desktop, CLI, CI, MCP) is a thin layer over this crate.
//! Nothing in here ever returns a credential or signing key to its caller.

pub mod adapters;
pub mod apple_signing;
pub mod apps;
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
pub mod metadata;
pub mod mcp_install;
pub mod miniprogram;
pub mod package;
pub mod precheck;
pub mod push;
pub mod signing;
pub mod status;
pub mod store;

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
    let data_dir = dirs::data_dir()
        .map(|d| d.join("AppRecch").display().to_string())
        .unwrap_or_else(|| "~/.apprecch".to_string());
    AppInfo {
        version: VERSION,
        data_dir,
        rules_version: precheck::RULES_VERSION,
    }
}
