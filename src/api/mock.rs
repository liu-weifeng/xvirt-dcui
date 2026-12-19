use anyhow::{anyhow, Result};
use chrono::Local;

use crate::api::models::{
    AlertItem, DashboardSnapshot, EnrollmentInfo, HealthCheckItem, HostSummary, InternalPort,
    LicenseInfo, LogEntry, NetworkUpdateRequest, OverviewSummary, ServiceItem, SessionItem,
    SysInfo, TaskItem,
};
use crate::api::{ApiBackend, PowerAction};
use crate::mode::NodeMode;

/// Built-in mock backend for local UI preview and automated unit tests.
pub struct MockBackend {
    mode: NodeMode,
    authed: bool,
    enrolled: bool,
    ports: Vec<InternalPort>,
    alerts: Vec<AlertItem>,
}

impl MockBackend {
    pub fn new(mode: NodeMode) -> Self {
        Self {
            mode,
            authed: false,
            enrolled: true,
            ports: vec![
                InternalPort {
                    name: "mgmt0".into(),
                    ip: match mode {
                        NodeMode::Compute => "192.168.30.118".into(),
                        NodeMode::Management => "192.168.30.50".into(),
                    },
                    prefix: 24,
                    gateway: "192.168.30.1".into(),
                    dns: "223.5.5.5".into(),
                    vlan_id: None,
                    link_up: true,
                    dhcp: false,
                    mac: "52:54:00:30:11:8a".into(),
                },
                InternalPort {
                    name: "stor0".into(),
                    ip: "10.10.30.118".into(),
                    prefix: 24,
                    gateway: String::new(),
                    dns: String::new(),
                    vlan_id: Some(100),
                    link_up: true,
                    dhcp: false,
                    mac: "52:54:00:30:11:8b".into(),
                },
            ],
            alerts: vec![
                AlertItem {
                    uuid: "alrt-001".into(),
                    severity: "WARNING".into(),
                    title: "Host xvirt-node1 memory utilization above 80%".into(),
                    target: "xvirt-node1".into(),
                    acknowledged: false,
                    created_at: "2026-11-25 22:10:04".into(),
                },
                AlertItem {
                    uuid: "alrt-002".into(),
                    severity: "INFO".into(),
                    title: "Petrel pool 'fulmar' scrub completed".into(),
                    target: "fulmar".into(),
                    acknowledged: true,
                    created_at: "2026-11-25 21:40:12".into(),
                },
            ],
        }
    }
}

impl ApiBackend for MockBackend {
    fn endpoint_label(&self) -> String {
        format!("mock://{}", self.mode.badge().to_lowercase().replace(' ', "-"))
    }

    fn fetch_sys_info(&self) -> Result<SysInfo> {
        let enrollment = if self.mode == NodeMode::Compute && self.enrolled {
            Some(EnrollmentInfo {
                enrolled: true,
                mgmt_uuid: Some("center-01m88-uuid".into()),
                mgmt_ip: Some("192.168.30.50".into()),
                mgmt_name: Some("xvirt-center".into()),
                enrolled_at: Some("2026-11-25 08:30:00".into()),
                enrolled_by: Some("admin".into()),
            })
        } else {
            None
        };
        Ok(SysInfo {
            role: match self.mode {
                NodeMode::Compute => "compute".into(),
                NodeMode::Management => "management".into(),
            },
            version: "1.0.0".into(),
            hostname: match self.mode {
                NodeMode::Compute => "xvirt-node1".into(),
                NodeMode::Management => "xvirt-center".into(),
            },
            build: "b18-20261125".into(),
            enrollment,
        })
    }

    fn login(&mut self, username: &str, password: &str) -> Result<()> {
        if username.trim().is_empty() {
            return Err(anyhow!("Username cannot be empty"));
        }
        if password == "wrong" {
            return Err(anyhow!("Authentication failed: invalid password"));
        }
        self.authed = true;
        Ok(())
    }

    fn logout(&mut self) {
        self.authed = false;
    }

    fn is_authenticated(&self) -> bool {
        self.authed
    }

    fn fetch_snapshot(&self, mode: NodeMode) -> DashboardSnapshot {
        let sys_info = self.fetch_sys_info().unwrap_or_default();
        let hosts = vec![
            HostSummary {
                id: "host-node1".into(),
                name: "xvirt-node1".into(),
                ip: "192.168.30.118".into(),
                connection_state: "CONNECTED".into(),
                power_state: "POWERED_ON".into(),
                cpu_model: "Intel(R) Xeon(R) Gold 6338 CPU @ 2.00GHz".into(),
                cpu_cores: 64,
                memory_total_mib: 262_144,
                cluster_name: "prod-cluster".into(),
            },
            HostSummary {
                id: "host-node2".into(),
                name: "xvirt-node2".into(),
                ip: "192.168.30.168".into(),
                connection_state: "CONNECTED".into(),
                power_state: "POWERED_ON".into(),
                cpu_model: "Intel(R) Xeon(R) Gold 6338 CPU @ 2.00GHz".into(),
                cpu_cores: 64,
                memory_total_mib: 262_144,
                cluster_name: "prod-cluster".into(),
            },
        ];

        let services = match mode {
            NodeMode::Compute => vec![
                ServiceItem {
                    name: "ferrovirt.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "Node REST/ZMQ control plane".into(),
                },
                ServiceItem {
                    name: "xvirt-hyper-agent.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "Host storage/network/petrel agent".into(),
                },
                ServiceItem {
                    name: "xvirt-lictord.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "QEMU/QMP lifecycle daemon".into(),
                },
                ServiceItem {
                    name: "conciliumd.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "Cluster quorum & HA daemon".into(),
                },
            ],
            NodeMode::Management => vec![
                ServiceItem {
                    name: "ferrovirt.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "Center REST/WS API & TaskManager".into(),
                },
                ServiceItem {
                    name: "mariadb.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "Control plane database (mx)".into(),
                },
                ServiceItem {
                    name: "nginx.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "Web console & reverse proxy".into(),
                },
                ServiceItem {
                    name: "kestreld.service".into(),
                    status: "active (running)".into(),
                    active: true,
                    description: "Push-based metrics time-series store".into(),
                },
            ],
        };

        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let unacked_warn = self
            .alerts
            .iter()
            .filter(|a| !a.acknowledged && a.severity == "WARNING")
            .count() as u32;

        DashboardSnapshot {
            sys_info,
            local_host: hosts.first().cloned(),
            hosts,
            ports: self.ports.clone(),
            services,
            overview: OverviewSummary {
                datacenters: 1,
                clusters: 1,
                hosts_total: 2,
                hosts_connected: 2,
                vms_total: 12,
                vms_running: 9,
                datastores_total: 4,
                alerts_critical: 0,
                alerts_warning: unacked_warn,
            },
            alerts: self.alerts.clone(),
            health_checks: vec![
                HealthCheckItem {
                    name: "Database (MariaDB)".into(),
                    status: "OK".into(),
                    detail: "Connection pool healthy (latency 1.2ms)".into(),
                },
                HealthCheckItem {
                    name: "Node ZMQ Mesh".into(),
                    status: "OK".into(),
                    detail: "2/2 compute nodes connected".into(),
                },
                HealthCheckItem {
                    name: "Metrics Store (Kestrel)".into(),
                    status: "OK".into(),
                    detail: "Ingest active on :7410".into(),
                },
            ],
            tasks: vec![
                TaskItem {
                    uuid: "tsk-01m88-01".into(),
                    kind: "host.sync".into(),
                    status: "success".into(),
                    message: "Synced hardware, storage, and networks".into(),
                    created_at: now.clone(),
                },
                TaskItem {
                    uuid: "tsk-01m88-02".into(),
                    kind: "vm.updateVm".into(),
                    status: "success".into(),
                    message: "edited VM 'app-01': live applied 1/1 op(s)".into(),
                    created_at: now.clone(),
                },
            ],
            sessions: vec![SessionItem {
                username: match mode {
                    NodeMode::Management => "admin".into(),
                    NodeMode::Compute => "root".into(),
                },
                auth_type: match mode {
                    NodeMode::Management => "internal".into(),
                    NodeMode::Compute => "pam".into(),
                },
                created_at: now.clone(),
            }],
            license: LicenseInfo {
                edition: "FerroStack Enterprise 1.0".into(),
                status: "ACTIVE".into(),
                expires_at: "2028-12-31".into(),
                max_hosts: "Unlimited".into(),
            },
            logs: vec![
                LogEntry {
                    timestamp: now.clone(),
                    unit: "ferrovirt".into(),
                    level: "INFO".into(),
                    message: "REST API listening on 0.0.0.0:8080".into(),
                },
                LogEntry {
                    timestamp: now,
                    unit: "xvirt-dcui".into(),
                    level: "INFO".into(),
                    message: "Mock backend active - press F2 to explore customization menu".into(),
                },
            ],
            last_error: None,
        }
    }

    fn change_password(&self, old_password: &str, new_password: &str) -> Result<String> {
        if old_password.is_empty() || new_password.len() < 6 {
            return Err(anyhow!(
                "Old password is required and new password must be at least 6 characters."
            ));
        }
        Ok("Mock: Administrator password updated.".into())
    }

    fn update_management_network(&self, _host_id: &str, req: &NetworkUpdateRequest) -> Result<String> {
        Ok(format!(
            "Mock: Submitted management interface {} config ({}/{}, gw={})",
            req.nic, req.ip, req.prefix, req.gateway
        ))
    }

    fn sync_host(&self, host_id: &str) -> Result<String> {
        Ok(format!("Mock: Triggered sync for host {host_id}."))
    }

    fn test_management_network(&self, target: &str) -> Result<String> {
        Ok(format!("Mock: PING {target} - 3/3 packets received, rtt avg 0.42ms"))
    }

    fn fetch_enrollment(&self) -> Result<EnrollmentInfo> {
        Ok(self.fetch_sys_info()?.enrollment.unwrap_or_default())
    }

    fn force_unenroll(&self) -> Result<String> {
        Ok("Mock: Local force unenroll completed.".into())
    }

    fn ack_alert(&self, alert_uuid: &str) -> Result<String> {
        Ok(format!("Mock: Alert {alert_uuid} acknowledged."))
    }

    fn power_action(&self, action: PowerAction) -> Result<String> {
        if !self.authed {
            return Err(anyhow!("Authentication required before executing power operations."));
        }
        let label = match action {
            PowerAction::Shutdown => "shutdown",
            PowerAction::Reboot => "reboot",
        };
        Ok(format!("Mock: Simulated system {label}."))
    }
}
