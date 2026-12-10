# xvirt-dcui 架构设计

## 1. 定位与设计原则

`xvirt-dcui` 是 FerroStack / xvirt 节点的本地字符图形控制台（TUI），对标 VMware ESXi DCUI / VCSA DCUI：

1. **零外部运行时依赖**：Rust 原生单二进制（`ratatui` + `crossterm` + `reqwest`），适合直接托管在 `/dev/tty1`。
2. **双模式同仓同二进制**：启动时调用 `GET /api/sys/info` 读取 `role`（`compute` / `standalone` → 计算节点视图；`management` → 管理节点视图），也可经 `--mode` 或 `/etc/xvirt/dcui.toml` 覆盖。
3. **API 优先**：所有读写操作统一走 `ApiBackend` trait 对接底层 `ferrovirt` REST API，不直接碰 MariaDB 或零散脚本；仅在底层尚未提供 REST 端点时通过预留接口标明并可按需平滑接入。

## 2. 目录结构

```text
src/
├── main.rs            # CLI 参数、终端生命周期、主循环与定时刷新
├── config.rs          # /etc/xvirt/dcui.toml + 环境变量 + CLI 合并
├── mode.rs            # NodeMode (Compute / Management)
├── api/
│   ├── mod.rs         # ApiBackend trait（抽象计算/管理节点所需全部读写能力）
│   ├── client.rs      # FerrovirtClient（真实 REST API 客户端，处理 JWT 与 {value} 解包）
│   ├── models.rs      # 强类型数据结构
│   └── mock.rs        # MockBackend（离线开发与 UI 演示用完整仿真数据）
├── app/
│   ├── mod.rs         # 应用状态机（主屏 / 认证弹窗 / 配置菜单 / 子页面 / 电源弹窗）
│   ├── menu.rs        # Compute / Management 两套菜单树与右侧帮助文本
│   └── actions.rs     # 键盘事件分发、表单状态与 API 调用
└── ui/
    ├── mod.rs         # 顶层画布布局（ESXi 风格黄黑顶栏 + 主体 + 底栏）
    ├── theme.rs       # 经典 ESXi DCUI 配色常量
    ├── status_screen.rs # 主状态屏（Compute / Management 双模板）
    ├── menu_screen.rs # <F2> 左右分栏菜单与各配置子页
    └── modals.rs      # 登录认证 / 关机重启 / 二次确认 / 结果提示弹窗
```

## 3. REST API 对接矩阵

### 3.1 公共端点

| 功能 | 方法与路径 | 说明 |
|---|---|---|
| 系统角色与版本 | `GET /api/sys/info` | 公开接口，返回 `role`、`version`、`hostname`、`build`、`enrollment` |
| 管理员认证 | `POST /api/auth/login` | `{"type":"pam","username","password"}` → 裸 JWT 字符串 |
| 修改密码 | `POST /api/auth/password` | Bearer JWT；`{"old_password","new_password","host"?}` |
| 最近任务 | `GET /api/cis/tasks` | 异步任务列表 |

### 3.2 纯计算节点模式 (`compute`)

| 菜单 / 视图 | 对接 REST API | 状态 |
|---|---|---|
| 主屏节点概览 | `GET /api/sys/info`、`GET /api/vcenter/host`、`GET /api/vcenter/vm` | 已对接 |
| 纳管状态与强制解绑 | `GET /api/vcenter/enrollment`、`POST /api/vcenter/enrollment/unenroll?force=true` | 已对接 |
| 管理口与网卡查询 | `GET /api/vcenter/host/{host}/internal-ports`、`GET /api/vcenter/host/{host}/network-interfaces` | 已对接 |
| 配置管理口 IP | `PATCH /api/vcenter/host/{host}/internal-ports/{nic}/ip` | 已对接 |
| 重载/同步主机状态 | `POST /api/vcenter/host/{host}/sync` | 已对接 |
| 服务 / 传感器 / NTP | `GET /api/vcenter/host/{host}/services`、`/sensors`、`/ntp-config` | 已对接 |
| 网络连通性测试 / 关机重启 / 本地日志 | 预留 `POST /api/vcenter/host/{host}/network-test`、`power`、`logs` | 框架已预留 trait 方法，待后端补齐端点 |

### 3.3 纯管理节点模式 (`management`)

| 菜单 / 视图 | 对接 REST API | 状态 |
|---|---|---|
| 主屏集群总览 | `GET /api/vcenter/overview`、`GET /api/vcenter/alerts/summary`、`GET /api/vcenter/health/checks` | 已对接 |
| 纳管主机列表与同步 | `GET /api/vcenter/host`、`GET /api/vcenter/cluster`、`POST /api/vcenter/host/{host}/sync` | 已对接 |
| 活跃告警与确认 | `GET /api/vcenter/alerts`、`POST /api/vcenter/alerts/{uuid}/ack` | 已对接 |
| 会话与授权 | `GET /api/vcenter/sessions`、`GET /api/vcenter/license` | 已对接 |
| 系统设置 | `GET /api/vcenter/settings` | 已对接 |
| 管理节点自身网络/电源/日志 | 预留 `PATCH /api/sys/network`、`POST /api/sys/power`、`GET /api/sys/logs` | 框架已预留 trait 方法，待后端补齐端点 |

## 4. 部署运行环境与容错边界

- **systemd 服务单元**（`packaging/xvirt-dcui.service`）：
  - 以 `root` 身份在物理主控终端 `/dev/tty1` 上运行（`ExecStart=/usr/local/bin/xvirt-dcui --config /etc/xvirt/dcui.toml --kiosk`），归属 `Slice=virt.slice`；
  - 通过 `Conflicts=getty@tty1.service` 与标准 `getty@tty1` 互斥（无需将 `getty@tty1.service` 软链屏蔽至 `/dev/null`）；
  - 配置 `Restart=always`、`StartLimitIntervalSec=60`、`StartLimitBurst=5` 与 `OnFailure=getty@tty1.service`：当进程连续异常退出触发启动限流时，自动降级拉起 `getty@tty1.service`，确保本机物理控制台始终保留紧急登录入口。
- **配置文件与容错**（`/etc/xvirt/dcui.toml`，模板见 `packaging/dcui.toml.example`）：
  - 支持配置 `api_url`、`mode`（`auto` / `compute` / `management`）、`refresh_secs`、`request_timeout_secs`、`insecure_tls` 与 `default_username`，可被环境变量（`XVIRT_API_URL`、`XVIRT_DCUI_MODE`）及 CLI 参数覆盖；
  - 在 `--kiosk` 生产模式下，若 `/etc/xvirt/dcui.toml` 读取失败、TOML 语法损坏或 `mode` 值非法，进程向 `stderr`（systemd journal）输出告警并自动回退至安全默认配置（`http://127.0.0.1:8080`、`mode = "auto"`），避免因配置损坏陷入无限重启循环。
