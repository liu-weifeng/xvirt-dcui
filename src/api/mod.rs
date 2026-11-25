pub mod client;
pub mod mock;
pub mod models;

use anyhow::Result;

use crate::api::models::{
    DashboardSnapshot, EnrollmentInfo, NetworkUpdateRequest, SysInfo,
};
use crate::mode::NodeMode;

/// Unified backend trait abstracting live ferrovirt REST API and local Mock mode.
pub trait ApiBackend {
    /// Human-readable backend endpoint description (e.g. `http://127.0.0.1:8080` or `mock://compute`).
    #[allow(dead_code)]
    fn endpoint_label(&self) -> String;

    /// Public endpoint `GET /api/sys/info` used before authentication to detect role & version.
    fn fetch_sys_info(&self) -> Result<SysInfo>;

    /// Authenticate administrator (`POST /api/auth/login`) and store session token.
    fn login(&mut self, username: &str, password: &str) -> Result<()>;

    /// Clear current session token.
    fn logout(&mut self);

    /// Whether the backend currently holds a valid authenticated session.
    fn is_authenticated(&self) -> bool;

    /// Refresh full dashboard snapshot tailored for `mode`.
    fn fetch_snapshot(&self, mode: NodeMode) -> DashboardSnapshot;

    /// Change administrator password (`POST /api/auth/password`).
    fn change_password(&self, old_password: &str, new_password: &str) -> Result<String>;

    /// Update management interface IP / Gateway / DNS / VLAN.
    fn update_management_network(&self, host_id: &str, req: &NetworkUpdateRequest) -> Result<String>;

    /// Trigger host resync / management network reload (`POST /api/vcenter/host/{host}/sync`).
    fn sync_host(&self, host_id: &str) -> Result<String>;

    /// Run network reachability test (ping gateway / DNS / center).
    fn test_management_network(&self, target: &str) -> Result<String>;

    /// Query compute node enrollment status (`GET /api/vcenter/enrollment`).
    #[allow(dead_code)]
    fn fetch_enrollment(&self) -> Result<EnrollmentInfo>;

    /// Force local unenroll (`POST /api/vcenter/enrollment/unenroll?force=true`).
    fn force_unenroll(&self) -> Result<String>;

    /// Acknowledge an alert in Management mode (`POST /api/vcenter/alerts/{uuid}/ack`).
    fn ack_alert(&self, alert_uuid: &str) -> Result<String>;

    /// Request host shutdown or reboot (reserved REST endpoint).
    fn power_action(&self, action: PowerAction) -> Result<String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Shutdown,
    Reboot,
}
