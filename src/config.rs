use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use serde::Deserialize;

use crate::mode::NodeMode;

/// CLI arguments for xvirt-dcui.
#[derive(Debug, Clone, Parser)]
#[command(
    name = "xvirt-dcui",
    version,
    about = "ESXi-style Direct Console User Interface for FerroStack / xvirt"
)]
pub struct CliArgs {
    /// Path to TOML configuration file.
    #[arg(short, long, default_value = "/etc/xvirt/dcui.toml")]
    pub config: PathBuf,

    /// Base URL of ferrovirt REST API (overrides config file).
    #[arg(long, env = "XVIRT_API_URL")]
    pub api_url: Option<String>,

    /// Node mode override: auto | compute | management.
    #[arg(long, env = "XVIRT_DCUI_MODE")]
    pub mode: Option<String>,

    /// Run with built-in mock data (no live ferrovirt required).
    #[arg(long, default_value_t = false)]
    pub mock: bool,

    /// Kiosk mode for /dev/tty1 (disables 'q' / Ctrl+C exit).
    #[arg(long, default_value_t = false)]
    pub kiosk: bool,

    /// Auto-refresh interval in seconds.
    #[arg(long)]
    pub refresh_secs: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct FileConfig {
    api_url: Option<String>,
    mode: Option<String>,
    refresh_secs: Option<u64>,
    request_timeout_secs: Option<u64>,
    insecure_tls: Option<bool>,
    default_username: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub api_url: String,
    pub mode_override: Option<NodeMode>,
    pub mock: bool,
    pub kiosk: bool,
    pub refresh_secs: u64,
    pub request_timeout_secs: u64,
    pub insecure_tls: bool,
    pub default_username: String,
}

impl AppConfig {
    pub fn load(args: &CliArgs) -> Result<Self> {
        let file_cfg = if args.config.exists() {
            let raw = fs::read_to_string(&args.config)
                .with_context(|| format!("failed to read {}", args.config.display()))?;
            toml::from_str::<FileConfig>(&raw)
                .with_context(|| format!("invalid TOML in {}", args.config.display()))?
        } else {
            FileConfig::default()
        };

        let mode_raw = args
            .mode
            .clone()
            .or(file_cfg.mode)
            .unwrap_or_else(|| "auto".to_string());
        let mode_override = match mode_raw.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => None,
            "compute" | "standalone" => Some(NodeMode::Compute),
            "management" | "mgmt" | "center" => Some(NodeMode::Management),
            other => anyhow::bail!("unsupported mode '{other}' (expected auto|compute|management)"),
        };

        Ok(Self {
            api_url: args
                .api_url
                .clone()
                .or(file_cfg.api_url)
                .unwrap_or_else(|| "http://127.0.0.1:8080".to_string()),
            mode_override,
            mock: args.mock,
            kiosk: args.kiosk,
            refresh_secs: args.refresh_secs.or(file_cfg.refresh_secs).unwrap_or(5).max(1),
            request_timeout_secs: file_cfg.request_timeout_secs.unwrap_or(10).max(2),
            insecure_tls: file_cfg.insecure_tls.unwrap_or(true),
            default_username: file_cfg
                .default_username
                .unwrap_or_else(|| "root".to_string()),
        })
    }
}
