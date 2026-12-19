use crate::mode::NodeMode;

/// Unique identifier for every `<F2>` customization menu entry across both modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    // Shared
    ConfigurePassword,
    ConfigureManagementNetwork,
    TestManagementNetwork,
    ViewSystemLogs,
    ViewSupportInfo,
    RebootSystem,
    ShutdownSystem,
    // Compute-only
    RestartManagementNetwork,
    ConfigureEnrollment,
    TroubleshootingServices,
    // Management-only
    ClusterHostsOverview,
    AlertsAndHealth,
    SessionsAndLicense,
    RecentTasks,
    ManagementServices,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub action: MenuAction,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub description: &'static str,
}

pub fn menu_for_mode(mode: NodeMode) -> Vec<MenuItem> {
    match mode {
        NodeMode::Compute => vec![
            MenuItem {
                action: MenuAction::ConfigurePassword,
                title: "Configure Password",
                subtitle: "Change local administrator password",
                description: "Update the PAM password of the currently signed-in administrator account via POST /api/auth/password.",
            },
            MenuItem {
                action: MenuAction::ConfigureManagementNetwork,
                title: "Configure Management Network",
                subtitle: "IPv4 address, prefix, gateway, DNS, and VLAN",
                description: "Inspect the local management interface and configure static IPv4 or DHCP, default gateway, DNS server, and optional VLAN ID.",
            },
            MenuItem {
                action: MenuAction::RestartManagementNetwork,
                title: "Restart Management Network",
                subtitle: "Reload management network and resync host",
                description: "Trigger POST /api/vcenter/host/{host}/sync to rescan and synchronize host networking and inventory state.",
            },
            MenuItem {
                action: MenuAction::TestManagementNetwork,
                title: "Test Management Network",
                subtitle: "Verify gateway, DNS, and center reachability",
                description: "Run a management network connectivity test (ping) against a specified IP address or hostname.",
            },
            MenuItem {
                action: MenuAction::ConfigureEnrollment,
                title: "Management Center Enrollment",
                subtitle: "Inspect enrollment status or force local unenroll",
                description: "View the management center managing this compute node, or force a local unenroll if the center is unreachable.",
            },
            MenuItem {
                action: MenuAction::TroubleshootingServices,
                title: "Troubleshooting & Services",
                subtitle: "Inspect core local daemon status",
                description: "Check the runtime status of ferrovirt, xvirt-hyper-agent, xvirt-lictord, conciliumd, and other host daemons.",
            },
            MenuItem {
                action: MenuAction::ViewSystemLogs,
                title: "View System Logs",
                subtitle: "Browse recent node logs and task events",
                description: "Inspect recent node task execution logs and system event summaries.",
            },
            MenuItem {
                action: MenuAction::ViewSupportInfo,
                title: "View Support Information",
                subtitle: "Version, build number, and API endpoint",
                description: "Display node role, FerroStack version, build identifier, hostname, and REST API endpoint details.",
            },
            MenuItem {
                action: MenuAction::RebootSystem,
                title: "Restart System",
                subtitle: "Gracefully restart this host",
                description: "Gracefully restart this compute node via POST /api/sys/power (reboot). Requires confirmation before executing.",
            },
            MenuItem {
                action: MenuAction::ShutdownSystem,
                title: "Shut Down System",
                subtitle: "Gracefully power off this host",
                description: "Gracefully shut down this compute node via POST /api/sys/power (shutdown). Requires confirmation before executing.",
            },
        ],
        NodeMode::Management => vec![
            MenuItem {
                action: MenuAction::ConfigurePassword,
                title: "Configure Password",
                subtitle: "Change management center admin password",
                description: "Update the password of the currently signed-in center administrator account (admin) via POST /api/auth/password.",
            },
            MenuItem {
                action: MenuAction::ConfigureManagementNetwork,
                title: "Configure Management Network",
                subtitle: "Management node IPv4, gateway, and DNS",
                description: "Inspect and update network settings for this management center node.",
            },
            MenuItem {
                action: MenuAction::ClusterHostsOverview,
                title: "Cluster & Hosts Overview",
                subtitle: "List managed compute hosts and trigger sync",
                description: "Browse all enrolled compute hosts, connection states, and cluster assignments. Press Enter to resync the selected host.",
            },
            MenuItem {
                action: MenuAction::AlertsAndHealth,
                title: "Alerts & Health Checks",
                subtitle: "Platform health checks and alert acknowledgement",
                description: "Review database, ZMQ mesh, and Kestrel health checks alongside active alerts. Press Enter to acknowledge an alert.",
            },
            MenuItem {
                action: MenuAction::SessionsAndLicense,
                title: "Active Sessions & License",
                subtitle: "Current login sessions and license status",
                description: "View active administrator sessions together with platform license edition, status, capacity, and expiration.",
            },
            MenuItem {
                action: MenuAction::RecentTasks,
                title: "Recent Tasks",
                subtitle: "Browse global asynchronous task queue",
                description: "Inspect recent asynchronous tasks (create, edit, migrate, sync) and their latest status messages.",
            },
            MenuItem {
                action: MenuAction::ManagementServices,
                title: "Management Services",
                subtitle: "Core management control-plane services",
                description: "Check health status of ferrovirt, mariadb, nginx, kestreld, and other management node services.",
            },
            MenuItem {
                action: MenuAction::ViewSystemLogs,
                title: "View System Logs",
                subtitle: "Management center logs and task stream",
                description: "Browse management center service logs and recent task execution records.",
            },
            MenuItem {
                action: MenuAction::ViewSupportInfo,
                title: "View Support Information",
                subtitle: "Management center version and support details",
                description: "Display management center version, build identifier, REST API endpoint, and node mode details.",
            },
            MenuItem {
                action: MenuAction::RebootSystem,
                title: "Restart System",
                subtitle: "Gracefully restart management center node",
                description: "Gracefully restart this management center node via POST /api/sys/power (reboot). Requires confirmation before executing.",
            },
            MenuItem {
                action: MenuAction::ShutdownSystem,
                title: "Shut Down System",
                subtitle: "Gracefully power off management center node",
                description: "Gracefully shut down this management center node via POST /api/sys/power (shutdown). Requires confirmation before executing.",
            },
        ],
    }
}
