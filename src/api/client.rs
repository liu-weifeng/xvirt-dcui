use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use reqwest::blocking::Client;
use serde_json::{json, Value};

use crate::api::models::{
    unwrap_value, AlertItem, DashboardSnapshot, EnrollmentInfo, HealthCheckItem, HostSummary,
    InternalPort, LicenseInfo, LogEntry, NetworkUpdateRequest, OverviewSummary, ServiceItem,
    SessionItem, SysInfo, TaskItem,
};
use crate::api::{ApiBackend, PowerAction};
use crate::mode::NodeMode;

/// Blocking REST API client targeting `ferrovirt`.
pub struct FerrovirtClient {
    base_url: String,
    http: Client,
    token: Option<String>,
}

impl FerrovirtClient {
    pub fn new(base_url: &str, timeout_secs: u64, insecure_tls: bool) -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .danger_accept_invalid_certs(insecure_tls)
            .build()
            .context("failed to build HTTP client")?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            http,
            token: None,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn get_json(&self, path: &str, auth: bool) -> Result<Value> {
        let mut req = self.http.get(self.url(path));
        if auth {
            let tok = self
                .token
                .as_deref()
                .ok_or_else(|| anyhow!("not authenticated"))?;
            req = req.bearer_auth(tok);
        }
        let resp = req
            .send()
            .with_context(|| format!("GET {path} request failed"))?;
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("GET {path} -> HTTP {status}: {text}"));
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok(unwrap_value(v))
    }

    fn post_json(&self, path: &str, body: Option<Value>, auth: bool) -> Result<Value> {
        let mut req = self.http.post(self.url(path));
        if auth {
            let tok = self
                .token
                .as_deref()
                .ok_or_else(|| anyhow!("not authenticated"))?;
            req = req.bearer_auth(tok);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req
            .send()
            .with_context(|| format!("POST {path} request failed"))?;
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("POST {path} -> HTTP {status}: {text}"));
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok(unwrap_value(v))
    }

    fn patch_json(&self, path: &str, body: Value) -> Result<Value> {
        let tok = self
            .token
            .as_deref()
            .ok_or_else(|| anyhow!("not authenticated"))?;
        let resp = self
            .http
            .patch(self.url(path))
            .bearer_auth(tok)
            .json(&body)
            .send()
            .with_context(|| format!("PATCH {path} request failed"))?;
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("PATCH {path} -> HTTP {status}: {text}"));
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        Ok(unwrap_value(v))
    }

    fn parse_hosts(v: &Value) -> Vec<HostSummary> {
        v.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|h| HostSummary {
                id: str_field(&h, &["host", "uuid", "id"]),
                name: str_field(&h, &["name"]),
                ip: str_field(&h, &["ip", "address"]),
                connection_state: str_field(&h, &["connection_state", "status"]),
                power_state: str_field(&h, &["power_state"]),
                cpu_model: str_field(&h, &["cpu_model", "cpuModel"]),
                cpu_cores: h
                    .get("cpu_cores")
                    .or_else(|| h.get("cpu_count"))
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0) as u32,
                memory_total_mib: h
                    .get("memory_total_mib")
                    .or_else(|| h.get("memory_size_MiB"))
                    .and_then(|x| x.as_u64())
                    .or_else(|| {
                        h.get("memory_total_bytes")
                            .and_then(|x| x.as_u64())
                            .map(|b| b / (1024 * 1024))
                    })
                    .unwrap_or(0),
                cluster_name: str_field(&h, &["cluster_name", "cluster"]),
            })
            .collect()
    }

    fn parse_ports(v: &Value) -> Vec<InternalPort> {
        v.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|p| InternalPort {
                name: str_field(&p, &["name", "interface", "device"]),
                ip: str_field(&p, &["ip", "ipv4", "address"]),
                prefix: p
                    .get("prefix")
                    .or_else(|| p.get("prefix_len"))
                    .and_then(|x| x.as_u64())
                    .unwrap_or(24) as u8,
                gateway: str_field(&p, &["gateway"]),
                dns: str_field(&p, &["dns"]),
                vlan_id: p
                    .get("vlan_id")
                    .and_then(|x| x.as_u64())
                    .map(|x| x as u16),
                link_up: p
                    .get("link_up")
                    .and_then(|x| x.as_bool())
                    .unwrap_or_else(|| str_field(&p, &["state", "operstate"]) == "UP"),
                dhcp: p.get("dhcp").and_then(|x| x.as_bool()).unwrap_or(false),
                mac: str_field(&p, &["mac", "mac_address"]),
            })
            .collect()
    }

    fn parse_services(v: &Value) -> Vec<ServiceItem> {
        v.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|s| {
                let st = str_field(&s, &["status", "active_state", "state"]);
                let active = s
                    .get("active")
                    .and_then(|x| x.as_bool())
                    .unwrap_or_else(|| st.eq_ignore_ascii_case("active") || st.eq_ignore_ascii_case("running"));
                ServiceItem {
                    name: str_field(&s, &["name", "unit", "service"]),
                    status: if st.is_empty() {
                        if active { "active".into() } else { "inactive".into() }
                    } else {
                        st
                    },
                    active,
                    description: str_field(&s, &["description", "sub_state"]),
                }
            })
            .collect()
    }

    fn parse_tasks(v: &Value) -> Vec<TaskItem> {
        v.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .take(30)
            .map(|t| TaskItem {
                uuid: str_field(&t, &["task", "uuid"]),
                kind: str_field(&t, &["kind", "action", "operation"]),
                status: str_field(&t, &["status"]),
                message: str_field(&t, &["message", "error"]),
                created_at: str_field(&t, &["created_at", "start_time"]),
            })
            .collect()
    }

    fn parse_alerts(v: &Value) -> Vec<AlertItem> {
        v.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .take(30)
            .map(|a| AlertItem {
                uuid: str_field(&a, &["uuid", "id"]),
                severity: str_field(&a, &["severity", "level"]),
                title: str_field(&a, &["title", "message", "summary"]),
                target: str_field(&a, &["target_name", "object_name", "resource"]),
                acknowledged: a
                    .get("acknowledged")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false),
                created_at: str_field(&a, &["created_at", "triggered_at"]),
            })
            .collect()
    }

    fn parse_health_checks(v: &Value) -> Vec<HealthCheckItem> {
        v.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|c| HealthCheckItem {
                name: str_field(&c, &["name", "check", "component"]),
                status: str_field(&c, &["status", "state"]),
                detail: str_field(&c, &["message", "detail"]),
            })
            .collect()
    }
}

impl ApiBackend for FerrovirtClient {
    fn endpoint_label(&self) -> String {
        self.base_url.clone()
    }

    fn fetch_sys_info(&self) -> Result<SysInfo> {
        let v = self.get_json("/api/sys/info", false)?;
        let enrollment = v.get("enrollment").and_then(|e| {
            if e.is_null() {
                None
            } else {
                Some(EnrollmentInfo {
                    enrolled: true,
                    mgmt_uuid: opt_str(e, "mgmt_uuid"),
                    mgmt_ip: opt_str(e, "mgmt_ip"),
                    mgmt_name: opt_str(e, "mgmt_name"),
                    enrolled_at: opt_str(e, "enrolled_at"),
                    enrolled_by: opt_str(e, "enrolled_by"),
                })
            }
        });
        Ok(SysInfo {
            role: str_field(&v, &["role"]),
            version: str_field(&v, &["version"]),
            hostname: str_field(&v, &["hostname"]),
            build: str_field(&v, &["build"]),
            enrollment,
        })
    }

    fn login(&mut self, username: &str, password: &str) -> Result<()> {
        let resp = self
            .http
            .post(self.url("/api/auth/login"))
            .json(&json!({
                "type": "pam",
                "username": username,
                "password": password,
            }))
            .send()
            .context("POST /api/auth/login failed")?;
        let status = resp.status();
        let body = resp.text().unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("认证失败 (HTTP {status}): {}", body.trim()));
        }
        let tok = body.trim().trim_matches('"').to_string();
        if tok.is_empty() {
            return Err(anyhow!("登录返回空 Token"));
        }
        self.token = Some(tok);
        Ok(())
    }

    fn logout(&mut self) {
        self.token = None;
    }

    fn is_authenticated(&self) -> bool {
        self.token.is_some()
    }

    fn fetch_snapshot(&self, mode: NodeMode) -> DashboardSnapshot {
        let mut snap = DashboardSnapshot::default();
        match self.fetch_sys_info() {
            Ok(info) => snap.sys_info = info,
            Err(e) => {
                snap.last_error = Some(format!("无法连接 {}: {e}", self.base_url));
                return snap;
            }
        }

        if !self.is_authenticated() {
            return snap;
        }

        if let Ok(hosts_val) = self.get_json("/api/vcenter/host", true) {
            snap.hosts = Self::parse_hosts(&hosts_val);
            snap.local_host = snap.hosts.first().cloned();
        }

        if let Ok(tasks_val) = self.get_json("/api/cis/tasks", true) {
            snap.tasks = Self::parse_tasks(&tasks_val);
            snap.logs = snap
                .tasks
                .iter()
                .take(15)
                .map(|t| LogEntry {
                    timestamp: t.created_at.clone(),
                    unit: "ferrovirt-task".into(),
                    level: if t.status == "failed" { "ERROR" } else { "INFO" }.into(),
                    message: format!("[{}] {} — {}", t.status, t.kind, t.message),
                })
                .collect();
        }

        match mode {
            NodeMode::Compute => {
                if let Some(local) = snap.local_host.clone() {
                    if let Ok(ports_val) =
                        self.get_json(&format!("/api/vcenter/host/{}/internal-ports", local.id), true)
                    {
                        snap.ports = Self::parse_ports(&ports_val);
                    }
                    if let Ok(svc_val) =
                        self.get_json(&format!("/api/vcenter/host/{}/services", local.id), true)
                    {
                        snap.services = Self::parse_services(&svc_val);
                    }
                }
                if let Ok(vms_val) = self.get_json("/api/vcenter/vm", true) {
                    let vms = vms_val.as_array().cloned().unwrap_or_default();
                    snap.overview.vms_total = vms.len() as u32;
                    snap.overview.vms_running = vms
                        .iter()
                        .filter(|v| str_field(v, &["power_state"]) == "POWERED_ON")
                        .count() as u32;
                }
            }
            NodeMode::Management => {
                if let Ok(ov) = self.get_json("/api/vcenter/overview", true) {
                    snap.overview = OverviewSummary {
                        datacenters: u32_field(&ov, &["datacenters", "datacenter_count"]),
                        clusters: u32_field(&ov, &["clusters", "cluster_count"]),
                        hosts_total: u32_field(&ov, &["hosts_total", "hosts"]),
                        hosts_connected: u32_field(&ov, &["hosts_connected", "hosts_online"]),
                        vms_total: u32_field(&ov, &["vms_total", "vms"]),
                        vms_running: u32_field(&ov, &["vms_running", "vms_powered_on"]),
                        datastores_total: u32_field(&ov, &["datastores_total", "datastores"]),
                        alerts_critical: u32_field(&ov, &["alerts_critical"]),
                        alerts_warning: u32_field(&ov, &["alerts_warning"]),
                    };
                }
                if snap.overview.hosts_total == 0 && !snap.hosts.is_empty() {
                    snap.overview.hosts_total = snap.hosts.len() as u32;
                    snap.overview.hosts_connected = snap
                        .hosts
                        .iter()
                        .filter(|h| h.connection_state == "CONNECTED")
                        .count() as u32;
                }
                if let Ok(hc) = self.get_json("/api/vcenter/health/checks", true) {
                    snap.health_checks = Self::parse_health_checks(&hc);
                }
                if let Ok(al) = self.get_json("/api/vcenter/alerts", true) {
                    snap.alerts = Self::parse_alerts(&al);
                }
                if let Ok(sess) = self.get_json("/api/vcenter/sessions", true) {
                    snap.sessions = sess
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|s| SessionItem {
                            username: str_field(&s, &["username", "user"]),
                            auth_type: str_field(&s, &["auth_type", "type"]),
                            created_at: str_field(&s, &["login_time", "created_at"]),
                        })
                        .collect();
                }
                if let Ok(lic) = self.get_json("/api/vcenter/license", true) {
                    snap.license = LicenseInfo {
                        edition: str_field(&lic, &["edition", "product"]),
                        status: str_field(&lic, &["status"]),
                        expires_at: str_field(&lic, &["expires_at", "expiry"]),
                        max_hosts: str_field(&lic, &["max_hosts", "capacity"]),
                    };
                }
            }
        }

        snap
    }

    fn change_password(&self, old_password: &str, new_password: &str) -> Result<String> {
        self.post_json(
            "/api/auth/password",
            Some(json!({
                "old_password": old_password,
                "new_password": new_password,
            })),
            true,
        )?;
        Ok("管理员密码已修改".to_string())
    }

    fn update_management_network(&self, host_id: &str, req: &NetworkUpdateRequest) -> Result<String> {
        let path = format!("/api/vcenter/host/{host_id}/internal-ports/{}/ip", req.nic);
        let body = json!({
            "dhcp": req.dhcp,
            "ip": req.ip,
            "prefix": req.prefix,
            "gateway": if req.gateway.is_empty() { Value::Null } else { json!(req.gateway) },
            "dns": if req.dns.is_empty() { Value::Null } else { json!(req.dns) },
            "vlan_id": req.vlan_id,
        });
        self.patch_json(&path, body)?;
        Ok(format!("管理口 {} 网络配置已提交", req.nic))
    }

    fn sync_host(&self, host_id: &str) -> Result<String> {
        self.post_json(&format!("/api/vcenter/host/{host_id}/sync"), None, true)?;
        Ok(format!("已触发主机 {host_id} 同步任务"))
    }

    fn test_management_network(&self, target: &str) -> Result<String> {
        let res = self.post_json(
            "/api/sys/network/test",
            Some(json!({ "target": target })),
            true,
        );
        match res {
            Ok(v) => Ok(format!("连通性测试完成: {v}")),
            Err(e) => Err(anyhow!(
                "底层尚未提供 /api/sys/network/test 端点或调用失败: {e}"
            )),
        }
    }

    fn fetch_enrollment(&self) -> Result<EnrollmentInfo> {
        let v = self.get_json("/api/vcenter/enrollment", true)?;
        Ok(EnrollmentInfo {
            enrolled: v.get("enrolled").and_then(|x| x.as_bool()).unwrap_or(false),
            mgmt_uuid: opt_str(&v, "mgmt_uuid"),
            mgmt_ip: opt_str(&v, "mgmt_ip"),
            mgmt_name: opt_str(&v, "mgmt_name"),
            enrolled_at: opt_str(&v, "enrolled_at"),
            enrolled_by: opt_str(&v, "enrolled_by"),
        })
    }

    fn force_unenroll(&self) -> Result<String> {
        self.post_json("/api/vcenter/enrollment/unenroll?force=true", None, true)?;
        Ok("已执行本地强制解除纳管".to_string())
    }

    fn ack_alert(&self, alert_uuid: &str) -> Result<String> {
        self.post_json(&format!("/api/vcenter/alerts/{alert_uuid}/ack"), None, true)?;
        Ok(format!("告警 {alert_uuid} 已确认"))
    }

    fn power_action(&self, action: PowerAction) -> Result<String> {
        let act = match action {
            PowerAction::Shutdown => "shutdown",
            PowerAction::Reboot => "reboot",
        };
        let res = self.post_json("/api/sys/power", Some(json!({ "action": act })), true);
        match res {
            Ok(_) => Ok(format!("已下发系统 {act} 指令")),
            Err(e) => Err(anyhow!(
                "底层尚未提供 /api/sys/power 端点或调用失败: {e}"
            )),
        }
    }
}

fn str_field(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(s) = v.get(*k).and_then(|x| x.as_str()) {
            if !s.is_empty() {
                return s.to_string();
            }
        }
        if let Some(n) = v.get(*k).and_then(|x| x.as_i64()) {
            return n.to_string();
        }
    }
    String::new()
}

fn opt_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn u32_field(v: &Value, keys: &[&str]) -> u32 {
    for k in keys {
        if let Some(n) = v.get(*k).and_then(|x| x.as_u64()) {
            return n as u32;
        }
    }
    0
}
