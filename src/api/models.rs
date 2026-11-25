use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SysInfo {
    pub role: String,
    pub version: String,
    pub hostname: String,
    pub build: String,
    pub enrollment: Option<EnrollmentInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnrollmentInfo {
    #[serde(default)]
    pub enrolled: bool,
    pub mgmt_uuid: Option<String>,
    pub mgmt_ip: Option<String>,
    pub mgmt_name: Option<String>,
    pub enrolled_at: Option<String>,
    pub enrolled_by: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HostSummary {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub connection_state: String,
    pub power_state: String,
    pub cpu_model: String,
    pub cpu_cores: u32,
    pub memory_total_mib: u64,
    pub cluster_name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InternalPort {
    pub name: String,
    pub ip: String,
    pub prefix: u8,
    pub gateway: String,
    pub dns: String,
    pub vlan_id: Option<u16>,
    pub link_up: bool,
    pub dhcp: bool,
    pub mac: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkUpdateRequest {
    pub nic: String,
    pub dhcp: bool,
    pub ip: String,
    pub prefix: u8,
    pub gateway: String,
    pub dns: String,
    pub vlan_id: Option<u16>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServiceItem {
    pub name: String,
    pub status: String,
    pub active: bool,
    pub description: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverviewSummary {
    pub datacenters: u32,
    pub clusters: u32,
    pub hosts_total: u32,
    pub hosts_connected: u32,
    pub vms_total: u32,
    pub vms_running: u32,
    pub datastores_total: u32,
    pub alerts_critical: u32,
    pub alerts_warning: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AlertItem {
    pub uuid: String,
    pub severity: String,
    pub title: String,
    pub target: String,
    pub acknowledged: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HealthCheckItem {
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaskItem {
    pub uuid: String,
    pub kind: String,
    pub status: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionItem {
    pub username: String,
    pub auth_type: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LicenseInfo {
    pub edition: String,
    pub status: String,
    pub expires_at: String,
    pub max_hosts: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub unit: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct DashboardSnapshot {
    pub sys_info: SysInfo,
    pub local_host: Option<HostSummary>,
    pub hosts: Vec<HostSummary>,
    pub ports: Vec<InternalPort>,
    pub services: Vec<ServiceItem>,
    pub overview: OverviewSummary,
    pub alerts: Vec<AlertItem>,
    pub health_checks: Vec<HealthCheckItem>,
    pub tasks: Vec<TaskItem>,
    pub sessions: Vec<SessionItem>,
    pub license: LicenseInfo,
    pub logs: Vec<LogEntry>,
    pub last_error: Option<String>,
}

/// Helper to unwrap `{ "value": ... }` envelopes returned by ferrovirt.
pub fn unwrap_value(v: Value) -> Value {
    if let Value::Object(mut map) = v {
        if map.len() == 1 {
            if let Some(inner) = map.remove("value") {
                return inner;
            }
        }
        return Value::Object(map);
    }
    v
}
