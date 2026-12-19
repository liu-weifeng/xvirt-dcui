use std::fs;
use std::process::Command;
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

    fn is_local_endpoint(&self) -> bool {
        let host = extract_url_host(&self.base_url);
        matches!(
            host.as_deref(),
            Some("127.0.0.1" | "localhost" | "::1" | "0.0.0.0")
        )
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

    pub(crate) fn parse_ports(v: &Value) -> Vec<InternalPort> {
        v.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|p| {
                let first_ip = p
                    .get("ip_addresses")
                    .and_then(|x| x.as_array())
                    .and_then(|arr| {
                        arr.iter()
                            .find(|e| !str_field(e, &["ip_address", "ip", "ipv4"]).is_empty())
                            .or_else(|| arr.first())
                    });

                let ip = first_ip
                    .map(|e| str_field(e, &["ip_address", "ip", "ipv4", "address"]))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| str_field(&p, &["ip", "ip_address", "ipv4", "address"]));

                let prefix = first_ip
                    .and_then(|e| {
                        e.get("ipv4_prefix")
                            .or_else(|| e.get("prefix"))
                            .or_else(|| e.get("prefix_len"))
                            .and_then(|x| x.as_u64())
                    })
                    .or_else(|| {
                        p.get("ipv4_prefix")
                            .or_else(|| p.get("prefix"))
                            .or_else(|| p.get("prefix_len"))
                            .and_then(|x| x.as_u64())
                    })
                    .unwrap_or(24) as u8;

                let gateway = first_ip
                    .map(|e| str_field(e, &["gateway"]))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| str_field(&p, &["gateway"]));

                let dns = first_ip
                    .map(|e| str_field(e, &["dns"]))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| str_field(&p, &["dns"]));

                let method = first_ip
                    .map(|e| str_field(e, &["method", "ipv4_mode", "ip_mode", "bootproto"]))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        str_field(&p, &["method", "ipv4_mode", "ip_mode", "bootproto"])
                    });

                let dhcp = p
                    .get("dhcp")
                    .or_else(|| first_ip.and_then(|e| e.get("dhcp")))
                    .and_then(|x| x.as_bool())
                    .unwrap_or_else(|| {
                        let m = method.trim().to_ascii_lowercase();
                        m == "dhcp" || m == "auto"
                    });

                let oper = str_field(&p, &["link_state", "state", "operstate"]).to_ascii_uppercase();
                let link_up = p
                    .get("link_up")
                    .and_then(|x| x.as_bool())
                    .unwrap_or_else(|| oper == "UP" || oper == "UNKNOWN");

                InternalPort {
                    name: str_field(&p, &["name", "interface", "device"]),
                    ip,
                    prefix,
                    gateway,
                    dns,
                    vlan_id: p
                        .get("vlan_id")
                        .and_then(|x| x.as_u64())
                        .map(|x| x as u16),
                    link_up,
                    dhcp,
                    mac: str_field(&p, &["mac", "mac_address"]),
                }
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
                "username": username,
                "password": password,
            }))
            .send()
            .context("POST /api/auth/login failed")?;
        let status = resp.status();
        let body = resp.text().unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("Authentication failed (HTTP {status}): {}", body.trim()));
        }
        let tok = body.trim().trim_matches('"').to_string();
        if tok.is_empty() {
            return Err(anyhow!("Login returned an empty token"));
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
        let local_ports = if self.is_local_endpoint() {
            probe_local_management_ports()
        } else {
            Vec::new()
        };
        if !local_ports.is_empty() {
            snap.ports = local_ports.clone();
        }

        match self.fetch_sys_info() {
            Ok(info) => snap.sys_info = info,
            Err(e) => {
                snap.last_error = Some(format!("Cannot connect to {}: {e}", self.base_url));
                return snap;
            }
        }

        if !self.is_authenticated() {
            return snap;
        }

        if let Ok(hosts_val) = self.get_json("/api/vcenter/host", true) {
            snap.hosts = Self::parse_hosts(&hosts_val);
            snap.local_host = select_local_host(&snap.hosts, &snap.sys_info.hostname);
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
                    message: format!("[{}] {} - {}", t.status, t.kind, t.message),
                })
                .collect();
        }

        match mode {
            NodeMode::Compute => {
                if let Some(local) = snap.local_host.clone() {
                    if let Ok(ports_val) =
                        self.get_json(&format!("/api/vcenter/host/{}/internal-ports", local.id), true)
                    {
                        let api_ports = Self::parse_ports(&ports_val);
                        if !api_ports.is_empty() {
                            snap.ports = merge_ports(api_ports, &local_ports);
                        }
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
                            username: str_field(&s, &["username", "user", "principal"]),
                            auth_type: str_field(&s, &["auth_type", "type", "client"]),
                            created_at: str_field(&s, &["login_time", "created_at", "last_active"]),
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
        Ok("Administrator password updated.".to_string())
    }

    fn update_management_network(&self, host_id: &str, req: &NetworkUpdateRequest) -> Result<String> {
        let path = format!("/api/vcenter/host/{host_id}/internal-ports/{}/ip", req.nic);
        let body = json!({
            "method": if req.dhcp { "dhcp" } else { "static" },
            "dhcp": req.dhcp,
            "ip": req.ip,
            "prefix": req.prefix,
            "gateway": if req.gateway.is_empty() { Value::Null } else { json!(req.gateway) },
            "dns": if req.dns.is_empty() { Value::Null } else { json!(req.dns) },
            "vlan_id": req.vlan_id,
        });
        self.patch_json(&path, body)?;
        Ok(format!(
            "Management interface {} configuration submitted.",
            req.nic
        ))
    }

    fn sync_host(&self, host_id: &str) -> Result<String> {
        self.post_json(&format!("/api/vcenter/host/{host_id}/sync"), None, true)?;
        Ok(format!("Triggered sync task for host {host_id}."))
    }

    fn test_management_network(&self, target: &str) -> Result<String> {
        let res = self.post_json(
            "/api/sys/network/test",
            Some(json!({ "target": target })),
            true,
        );
        match res {
            Ok(v) => Ok(format!("Connectivity test completed: {v}")),
            Err(e) => Err(anyhow!(
                "Backend /api/sys/network/test endpoint unavailable or failed: {e}"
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
        Ok("Local force unenroll completed.".to_string())
    }

    fn ack_alert(&self, alert_uuid: &str) -> Result<String> {
        self.post_json(&format!("/api/vcenter/alerts/{alert_uuid}/ack"), None, true)?;
        Ok(format!("Alert {alert_uuid} acknowledged."))
    }

    fn power_action(&self, action: PowerAction) -> Result<String> {
        if !self.is_authenticated() {
            return Err(anyhow!("Authentication required before executing power operations."));
        }
        let (act, verb) = match action {
            PowerAction::Shutdown => ("shutdown", "poweroff"),
            PowerAction::Reboot => ("reboot", "reboot"),
        };
        match self.post_json("/api/sys/power", Some(json!({ "action": act })), true) {
            Ok(_) => Ok(format!("System {act} command dispatched.")),
            Err(e) => {
                // Local fallback only when already authenticated against localhost and an older
                // ferrovirt instance returns 404 for /api/sys/power.
                if self.is_local_endpoint() && e.to_string().contains("HTTP 404") {
                    let out = Command::new("systemctl")
                        .args([verb, "--no-block"])
                        .output()
                        .with_context(|| format!("failed to invoke systemctl {verb}"))?;
                    if out.status.success() {
                        return Ok(format!("System {act} initiated locally via systemctl."));
                    }
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    return Err(anyhow!(
                        "Local systemctl {verb} failed ({}): {}",
                        out.status,
                        stderr.trim()
                    ));
                }
                Err(anyhow!("System {act} failed: {e}"))
            }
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

pub(crate) fn is_usable_mgmt_ip(ip: &str) -> bool {
    let trimmed = ip.trim();
    if trimmed.is_empty() {
        return false;
    }
    !matches!(trimmed, "0.0.0.0" | "::" | "::1" | "localhost") && !trimmed.starts_with("127.")
}

pub(crate) fn extract_url_host(url: &str) -> Option<String> {
    let without_scheme = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"))
        .unwrap_or(url.trim());
    let authority = without_scheme.split('/').next()?;
    if authority.starts_with('[') {
        authority
            .strip_prefix('[')
            .and_then(|s| s.split(']').next())
            .filter(|s| !s.is_empty())
            .map(String::from)
    } else {
        authority
            .split(':')
            .next()
            .filter(|s| !s.is_empty())
            .map(String::from)
    }
}

fn select_local_host(hosts: &[HostSummary], hostname: &str) -> Option<HostSummary> {
    let is_real_host = |h: &&HostSummary| {
        h.name != "__self__" && !h.connection_state.eq_ignore_ascii_case("self")
    };
    if !hostname.is_empty() {
        if let Some(h) = hosts
            .iter()
            .find(|h| is_real_host(h) && h.name.eq_ignore_ascii_case(hostname))
        {
            return Some(h.clone());
        }
    }
    hosts
        .iter()
        .find(is_real_host)
        .or_else(|| hosts.first())
        .cloned()
}

fn merge_ports(api_ports: Vec<InternalPort>, local_ports: &[InternalPort]) -> Vec<InternalPort> {
    if local_ports.is_empty() {
        return api_ports;
    }
    let mut merged: Vec<InternalPort> = api_ports
        .into_iter()
        .map(|mut p| {
            if let Some(lp) = local_ports.iter().find(|x| x.name == p.name) {
                if !is_usable_mgmt_ip(&p.ip) && is_usable_mgmt_ip(&lp.ip) {
                    p.ip = lp.ip.clone();
                    p.prefix = lp.prefix;
                }
                if p.gateway.is_empty() {
                    p.gateway = lp.gateway.clone();
                }
                if p.dns.is_empty() {
                    p.dns = lp.dns.clone();
                }
                if p.mac.is_empty() {
                    p.mac = lp.mac.clone();
                }
                if lp.dhcp {
                    p.dhcp = true;
                }
            }
            p
        })
        .collect();

    // Prioritize the port with the default route / usable management IP first.
    if let Some(primary_name) = local_ports.first().map(|p| p.name.as_str()) {
        if let Some(pos) = merged.iter().position(|p| p.name == primary_name) {
            if pos > 0 {
                let primary = merged.remove(pos);
                merged.insert(0, primary);
            }
        }
    }
    merged
}

fn probe_local_management_ports() -> Vec<InternalPort> {
    let route_json = Command::new("ip")
        .args(["-j", "-4", "route", "show", "default"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();

    let addr_json = Command::new("ip")
        .args(["-j", "addr", "show"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();

    let resolv_conf = fs::read_to_string("/etc/resolv.conf").unwrap_or_default();
    let mut ports = parse_local_ip_json(&addr_json, &route_json, &resolv_conf);
    for port in &mut ports {
        if !port.dhcp && systemd_network_uses_dhcp(&port.name) {
            port.dhcp = true;
        }
    }
    ports
}

pub(crate) fn parse_local_ip_json(
    addr_json: &str,
    route_json: &str,
    resolv_conf: &str,
) -> Vec<InternalPort> {
    let mut default_dev = String::new();
    let mut default_gw = String::new();
    let mut default_proto_dhcp = false;

    if let Ok(Value::Array(routes)) = serde_json::from_str::<Value>(route_json) {
        if let Some(rt) = routes.first() {
            default_dev = str_field(rt, &["dev"]);
            default_gw = str_field(rt, &["gateway"]);
            let proto = str_field(rt, &["protocol"]).to_ascii_lowercase();
            default_proto_dhcp = proto == "dhcp";
        }
    }

    let dns = parse_primary_dns(resolv_conf);

    let Ok(Value::Array(ifaces)) = serde_json::from_str::<Value>(addr_json) else {
        return Vec::new();
    };

    let mut ports = Vec::new();
    for iface in ifaces {
        let name = str_field(&iface, &["ifname"]);
        if name.is_empty() || name == "lo" {
            continue;
        }
        let flags: Vec<String> = iface
            .get("flags")
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|f| f.as_str().map(|s| s.to_ascii_uppercase()))
                    .collect()
            })
            .unwrap_or_default();
        if flags.iter().any(|f| f == "LOOPBACK") {
            continue;
        }

        let Some(addrs) = iface.get("addr_info").and_then(|x| x.as_array()) else {
            continue;
        };
        let Some(v4) = addrs.iter().find(|a| {
            str_field(a, &["family"]) == "inet" && is_usable_mgmt_ip(&str_field(a, &["local"]))
        }) else {
            continue;
        };

        let ip = str_field(v4, &["local"]);
        let prefix = v4.get("prefixlen").and_then(|x| x.as_u64()).unwrap_or(24) as u8;
        let is_default_iface = !default_dev.is_empty() && name == default_dev;
        let dynamic_addr = v4.get("dynamic").and_then(|x| x.as_bool()).unwrap_or(false);
        let dhcp = dynamic_addr || (is_default_iface && default_proto_dhcp);

        let operstate = str_field(&iface, &["operstate"]).to_ascii_uppercase();
        let has_up = flags.iter().any(|f| f == "UP");
        let has_lower_up = flags.iter().any(|f| f == "LOWER_UP");
        let link_up = operstate == "UP" || (has_up && has_lower_up);

        let vlan_id = name
            .rsplit_once('.')
            .and_then(|(_, suffix)| suffix.parse::<u16>().ok())
            .filter(|v| *v > 0 && *v <= 4094);

        ports.push(InternalPort {
            name: name.clone(),
            ip,
            prefix,
            gateway: if is_default_iface {
                default_gw.clone()
            } else {
                String::new()
            },
            dns: if is_default_iface {
                dns.clone()
            } else {
                String::new()
            },
            vlan_id,
            link_up,
            dhcp,
            mac: str_field(&iface, &["address"]),
        });
    }

    if !default_dev.is_empty() {
        if let Some(pos) = ports.iter().position(|p| p.name == default_dev) {
            if pos > 0 {
                let primary = ports.remove(pos);
                ports.insert(0, primary);
            }
        }
    }
    ports
}

fn parse_primary_dns(resolv_conf: &str) -> String {
    let mut fallback = String::new();
    for line in resolv_conf.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        if parts.next() == Some("nameserver") {
            if let Some(ns) = parts.next() {
                if is_usable_mgmt_ip(ns) {
                    return ns.to_string();
                }
                if fallback.is_empty() {
                    fallback = ns.to_string();
                }
            }
        }
    }
    fallback
}

fn systemd_network_uses_dhcp(ifname: &str) -> bool {
    for dir in ["/run/systemd/network", "/etc/systemd/network"] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("network") {
                continue;
            }
            let Ok(content) = fs::read_to_string(&path) else {
                continue;
            };
            let mut matched_iface = false;
            let mut dhcp_enabled = false;
            for raw_line in content.lines() {
                let line = raw_line.trim();
                if let Some((k, v)) = line.split_once('=') {
                    let key = k.trim();
                    let val = v.trim();
                    if key == "Name" && val == ifname {
                        matched_iface = true;
                    } else if key == "DHCP" {
                        let lv = val.to_ascii_lowercase();
                        if matches!(lv.as_str(), "yes" | "ipv4" | "true") {
                            dhcp_enabled = true;
                        }
                    }
                }
            }
            if matched_iface && dhcp_enabled {
                return true;
            }
        }
    }
    false
}
