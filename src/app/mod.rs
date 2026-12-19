pub mod actions;
pub mod menu;

use std::time::Instant;

use crate::api::models::{DashboardSnapshot, NetworkUpdateRequest};
use crate::api::ApiBackend;
use crate::app::menu::{menu_for_mode, MenuAction, MenuItem};
use crate::config::AppConfig;
use crate::mode::NodeMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// Main ESXi-style status overview screen.
    MainStatus,
    /// `<F2>` split-pane System Customization menu.
    CustomizationMenu,
    /// Active detail / configuration subpage entered from the menu.
    SubPage(MenuAction),
}

#[derive(Debug, Clone)]
pub enum Modal {
    Auth(AuthForm),
    Power,
    Confirm {
        title: String,
        body: String,
        action: ConfirmAction,
    },
    Notice {
        title: String,
        body: String,
        is_error: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    RestartManagementNetwork,
    ForceUnenroll,
    ShutdownSystem,
    RebootSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthTarget {
    CustomizationMenu,
    PowerModal,
}

#[derive(Debug, Clone)]
pub struct AuthForm {
    pub username: String,
    pub password: String,
    pub active_field: usize, // 0 = username, 1 = password
    pub error: Option<String>,
    pub target: AuthTarget,
}

#[derive(Debug, Clone, Default)]
pub struct PasswordForm {
    pub old_password: String,
    pub new_password: String,
    pub confirm_password: String,
    pub active_field: usize, // 0..=2
}

#[derive(Debug, Clone)]
pub struct NetworkForm {
    pub nic: String,
    pub ip: String,
    pub prefix: String,
    pub gateway: String,
    pub dns: String,
    pub vlan_id: String,
    pub dhcp: bool,
    pub active_field: usize, // 0..=5
}

impl NetworkForm {
    pub fn from_snapshot(snap: &DashboardSnapshot) -> Self {
        if let Some(p) = snap.ports.first() {
            Self {
                nic: p.name.clone(),
                ip: p.ip.clone(),
                prefix: p.prefix.to_string(),
                gateway: p.gateway.clone(),
                dns: p.dns.clone(),
                vlan_id: p.vlan_id.map(|v| v.to_string()).unwrap_or_default(),
                dhcp: p.dhcp,
                active_field: 0,
            }
        } else {
            Self {
                nic: "mgmt0".into(),
                ip: String::new(),
                prefix: "24".into(),
                gateway: String::new(),
                dns: String::new(),
                vlan_id: String::new(),
                dhcp: false,
                active_field: 0,
            }
        }
    }

    pub fn to_request(&self) -> Result<NetworkUpdateRequest, String> {
        let prefix: u8 = if self.dhcp && self.prefix.trim().is_empty() {
            24
        } else {
            let p: u8 = self
                .prefix
                .trim()
                .parse()
                .map_err(|_| "Prefix length must be an integer between 1 and 32".to_string())?;
            if p == 0 || p > 32 {
                return Err("Prefix length must be between 1 and 32".to_string());
            }
            p
        };
        let vlan_id = if self.vlan_id.trim().is_empty() {
            None
        } else {
            let v: u16 = self
                .vlan_id
                .trim()
                .parse()
                .map_err(|_| "VLAN ID must be an integer between 1 and 4094".to_string())?;
            if v == 0 || v > 4094 {
                return Err("VLAN ID must be between 1 and 4094".to_string());
            }
            Some(v)
        };
        Ok(NetworkUpdateRequest {
            nic: self.nic.trim().to_string(),
            dhcp: self.dhcp,
            ip: self.ip.trim().to_string(),
            prefix,
            gateway: self.gateway.trim().to_string(),
            dns: self.dns.trim().to_string(),
            vlan_id,
        })
    }
}

#[derive(Debug, Clone)]
pub struct NetworkTestForm {
    pub target: String,
    pub last_result: Option<String>,
}

pub struct App {
    pub config: AppConfig,
    pub mode: NodeMode,
    pub screen: Screen,
    pub modal: Option<Modal>,
    pub menu_items: Vec<MenuItem>,
    pub menu_index: usize,
    pub list_index: usize,
    pub snapshot: DashboardSnapshot,
    pub password_form: PasswordForm,
    pub network_form: NetworkForm,
    pub net_test_form: NetworkTestForm,
    pub last_refresh: Instant,
    pub should_quit: bool,
}

impl App {
    pub fn new(config: AppConfig, mode: NodeMode, backend: &dyn ApiBackend) -> Self {
        let snapshot = backend.fetch_snapshot(mode);
        let network_form = NetworkForm::from_snapshot(&snapshot);
        let default_target = snapshot
            .ports
            .first()
            .map(|p| p.gateway.clone())
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| "192.168.30.1".into());
        Self {
            config,
            mode,
            screen: Screen::MainStatus,
            modal: None,
            menu_items: menu_for_mode(mode),
            menu_index: 0,
            list_index: 0,
            snapshot,
            password_form: PasswordForm::default(),
            network_form,
            net_test_form: NetworkTestForm {
                target: default_target,
                last_result: None,
            },
            last_refresh: Instant::now(),
            should_quit: false,
        }
    }

    pub fn refresh(&mut self, backend: &dyn ApiBackend) {
        self.snapshot = backend.fetch_snapshot(self.mode);
        self.last_refresh = Instant::now();
    }

    pub fn selected_menu(&self) -> Option<&MenuItem> {
        self.menu_items.get(self.menu_index)
    }

    pub fn show_notice(&mut self, title: impl Into<String>, body: impl Into<String>, is_error: bool) {
        self.modal = Some(Modal::Notice {
            title: title.into(),
            body: body.into(),
            is_error,
        });
    }
}
