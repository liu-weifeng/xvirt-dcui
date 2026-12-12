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
    pub default_username: Option<String>,
}

impl AppConfig {
    pub fn resolved_default_username(&self, mode: NodeMode) -> String {
        if let Some(u) = self
            .default_username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return u.to_string();
        }
        match mode {
            NodeMode::Management => "admin".to_string(),
            NodeMode::Compute => "root".to_string(),
        }
    }
    pub fn load(args: &CliArgs) -> Result<Self> {
        let file_cfg = if args.config.exists() {
            match fs::read_to_string(&args.config)
                .with_context(|| format!("failed to read {}", args.config.display()))
                .and_then(|raw| {
                    toml::from_str::<FileConfig>(&raw)
                        .with_context(|| format!("invalid TOML in {}", args.config.display()))
                }) {
                Ok(cfg) => cfg,
                Err(err) if args.kiosk => {
                    eprintln!(
                        "xvirt-dcui: warning: {err:#}; falling back to default configuration in --kiosk mode"
                    );
                    FileConfig::default()
                }
                Err(err) => return Err(err),
            }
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
            other if args.kiosk => {
                eprintln!(
                    "xvirt-dcui: warning: unsupported mode '{other}' (expected auto|compute|management); falling back to auto in --kiosk mode"
                );
                None
            }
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
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_config_path(tag: &str) -> PathBuf {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "xvirt-dcui-test-{tag}-{}-{seq}.toml",
            std::process::id()
        ))
    }

    fn base_args(config: PathBuf, kiosk: bool) -> CliArgs {
        CliArgs {
            config,
            api_url: None,
            mode: None,
            mock: false,
            kiosk,
            refresh_secs: None,
        }
    }

    #[test]
    fn kiosk_mode_falls_back_to_defaults_on_corrupt_toml() {
        let path = temp_config_path("corrupt-kiosk");
        fs::write(&path, "api_url = [broken toml\n").expect("write corrupt toml");
        let cfg = AppConfig::load(&base_args(path.clone(), true))
            .expect("kiosk mode must fall back instead of exiting");
        let _ = fs::remove_file(&path);

        assert_eq!(cfg.api_url, "http://127.0.0.1:8080");
        assert!(cfg.mode_override.is_none());
        assert_eq!(cfg.refresh_secs, 5);
        assert!(cfg.kiosk);
    }

    #[test]
    fn kiosk_mode_falls_back_to_auto_on_invalid_mode() {
        let path = temp_config_path("badmode-kiosk");
        fs::write(&path, "mode = \"bogus_mode\"\n").expect("write bad mode toml");
        let cfg = AppConfig::load(&base_args(path.clone(), true))
            .expect("kiosk mode must fall back to auto on invalid mode");
        let _ = fs::remove_file(&path);

        assert!(cfg.mode_override.is_none());
    }

    #[test]
    fn non_kiosk_mode_rejects_corrupt_toml() {
        let path = temp_config_path("corrupt-cli");
        fs::write(&path, "api_url = [broken toml\n").expect("write corrupt toml");
        let res = AppConfig::load(&base_args(path.clone(), false));
        let _ = fs::remove_file(&path);

        assert!(res.is_err(), "non-kiosk CLI mode should surface TOML parse errors");
    }
}
