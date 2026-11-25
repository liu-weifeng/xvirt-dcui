# xvirt-dcui

FerroStack / xvirt 平台的终端字符图形本地控制台（**Direct Console User Interface**），交互风格与功能布局对标 VMware ESXi / VCSA 本地控制台，运行于宿主机物理终端（`/dev/tty1`）或 SSH 运维会话中，统一通过底层 REST API 与 `ferrovirt` 通信。

## 特性概览

- **ESXi DCUI 经典风格**：高对比度琥珀黄 / 深灰黑配色、顶部系统横幅、核心状态主屏、底部 `<F2>` / `<F12>` 快捷键栏，以及左右分栏配置菜单。
- **双模式自动适配**（可通过 `/api/sys/info` 自动探测，也支持 CLI / 配置文件强制指定）：
  - **纯计算节点模式 (`compute`)**：展示主机硬件/管理口/纳管状态/本地服务/VM 概览；支持修改密码、配置管理网络、重载与测试管理网络、查看或强制解除管理中心纳管、查看本机服务/传感器/NTP/日志与支持信息。
  - **纯管理节点模式 (`management`)**：展示管理中心总览（数据中心/集群/主机在线数/VM/告警汇总/健康检查）；支持配置管理网络、浏览纳管主机与触发同步、查看健康检查与确认告警、查看活跃会话与授权、查看最近任务与服务状态。
- **解耦 REST 后端 + 内置 Mock 模式**：通过 `ApiBackend` trait 隔离真实 HTTP 客户端与仿真数据源，未部署集群时可用 `--mock` 立即在本地终端预览两种完整模式。

## 快速开始

### 1. 本地预览（Mock 模式，无需连接真实节点）

```bash
# 纯计算节点模式预览
cargo run -- --mock --mode compute

# 纯管理节点模式预览
cargo run -- --mock --mode management
```

> Mock 模式下按 `F2` 登录时，默认用户名 `root`，任意非空密码（或直接回车使用示例凭据）即可进入配置菜单。

### 2. 对接真实 `ferrovirt` REST API

```bash
# 自动探测节点角色（调用 GET /api/sys/info）
cargo run -- --api-url http://127.0.0.1:8080

# 显式指定模式与刷新间隔
cargo run -- --api-url http://192.168.30.50:8080 --mode management --refresh-secs 5
```

### 3. 快捷键说明

| 按键 | 功能 |
|---|---|
| `F2` | 登录认证并进入「系统自定义配置」菜单（主屏） |
| `F5` / `r` | 立即刷新当前页面数据 |
| `F12` | 打开关机 / 重启确认弹窗 |
| `↑` / `↓` (`j` / `k`) | 菜单或列表上下导航 |
| `Enter` | 进入选中菜单项 / 提交表单 / 执行动作 |
| `Tab` | 弹窗或表单内切换输入字段 |
| `Esc` | 返回上一级 / 关闭弹窗 |
| `q` / `Ctrl+C` | 退出控制台（在 `/dev/tty1` 生产模式可通过 `--kiosk` 禁用退出） |

## 配置文件与部署

参考 [packaging/dcui.toml.example](packaging/dcui.toml.example) 与 [packaging/xvirt-dcui.service](packaging/xvirt-dcui.service)，详细架构与 REST API 映射见 [docs/architecture.md](docs/architecture.md)。
