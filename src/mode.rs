use serde::{Deserialize, Serialize};

/// Operating mode of xvirt-dcui.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeMode {
    /// Pure compute / hypervisor node (ESXi DCUI equivalent).
    Compute,
    /// Pure management / center node (VCSA DCUI equivalent).
    Management,
}

impl NodeMode {
    pub fn from_role_str(role: &str) -> Self {
        match role.trim().to_ascii_lowercase().as_str() {
            "management" | "mgmt" | "center" => Self::Management,
            _ => Self::Compute,
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Compute => "COMPUTE NODE",
            Self::Management => "MANAGEMENT NODE",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Compute => "Compute Node",
            Self::Management => "Management Node",
        }
    }
}
