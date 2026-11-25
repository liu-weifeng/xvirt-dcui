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
                subtitle: "修改本地管理员密码",
                description: "通过 POST /api/auth/password 修改当前登录管理员账户的 PAM 密码。",
            },
            MenuItem {
                action: MenuAction::ConfigureManagementNetwork,
                title: "Configure Management Network",
                subtitle: "配置管理口 IP / 掩码 / 网关 / VLAN",
                description: "查看本机管理网络接口，配置静态 IPv4 或 DHCP、默认网关、DNS 与 VLAN ID。",
            },
            MenuItem {
                action: MenuAction::RestartManagementNetwork,
                title: "Restart Management Network",
                subtitle: "重载管理网络并触发主机同步",
                description: "触发 POST /api/vcenter/host/{host}/sync 重新扫描并同步宿主机网络与状态。",
            },
            MenuItem {
                action: MenuAction::TestManagementNetwork,
                title: "Test Management Network",
                subtitle: "测试网关 / DNS / Center 连通性",
                description: "向指定目标 IP 或主机名发起管理网连通性测试（Ping）。",
            },
            MenuItem {
                action: MenuAction::ConfigureEnrollment,
                title: "Management Center Enrollment",
                subtitle: "查看纳管状态 / 本地强制解除纳管",
                description: "查看当前计算节点归属的管理中心信息；当管理中心失联时可执行本地强制解除纳管。",
            },
            MenuItem {
                action: MenuAction::TroubleshootingServices,
                title: "Troubleshooting & Services",
                subtitle: "本机核心服务状态与排障信息",
                description: "检查 ferrovirt、xvirt-hyper-agent、xvirt-lictord、conciliumd 等核心守护进程运行状态。",
            },
            MenuItem {
                action: MenuAction::ViewSystemLogs,
                title: "View System Logs",
                subtitle: "查看系统日志与最近任务",
                description: "浏览节点最近的任务执行日志与系统事件摘要。",
            },
            MenuItem {
                action: MenuAction::ViewSupportInfo,
                title: "View Support Information",
                subtitle: "查看节点版本、构建号与 API 端点",
                description: "展示节点角色、FerroStack 版本、构建号、主机名与底层 REST API 端点信息。",
            },
        ],
        NodeMode::Management => vec![
            MenuItem {
                action: MenuAction::ConfigureManagementNetwork,
                title: "Configure Management Network",
                subtitle: "管理节点管理口 IP / 网关 / DNS",
                description: "查看并配置管理中心节点自身的管理网络接口参数。",
            },
            MenuItem {
                action: MenuAction::ClusterHostsOverview,
                title: "Cluster & Hosts Overview",
                subtitle: "查看已纳管计算节点并触发同步",
                description: "列出所有已纳管计算节点及其在线状态、集群归属；按 Enter 可立即触发选中主机同步。",
            },
            MenuItem {
                action: MenuAction::AlertsAndHealth,
                title: "Alerts & Health Checks",
                subtitle: "平台健康检查与活跃告警确认",
                description: "查看数据库、ZMQ 通道、Kestrel 监控等健康检查结果及活跃告警，支持一键确认告警。",
            },
            MenuItem {
                action: MenuAction::SessionsAndLicense,
                title: "Active Sessions & License",
                subtitle: "当前登录会话与授权状态",
                description: "查看管理中心当前活跃会话记录以及平台授权版本、状态与有效期。",
            },
            MenuItem {
                action: MenuAction::RecentTasks,
                title: "Recent Tasks",
                subtitle: "查看全局异步任务队列",
                description: "浏览管理中心最近执行的异步任务（创建/编辑/迁移/同步）状态与消息。",
            },
            MenuItem {
                action: MenuAction::ManagementServices,
                title: "Management Services",
                subtitle: "管理节点核心服务状态",
                description: "查看 ferrovirt、mariadb、nginx、kestreld 等管理面核心服务健康状态。",
            },
            MenuItem {
                action: MenuAction::ViewSystemLogs,
                title: "View System Logs",
                subtitle: "查看管理中心日志与任务流水",
                description: "浏览管理中心服务运行日志与最近任务记录。",
            },
            MenuItem {
                action: MenuAction::ViewSupportInfo,
                title: "View Support Information",
                subtitle: "查看管理中心版本与支持信息",
                description: "展示管理中心版本、构建号、REST API 地址与集群规模摘要。",
            },
        ],
    }
}
