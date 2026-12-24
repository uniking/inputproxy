# InputProxy 开发 TODO 与任务计划

> 当前状态：**MVP 核心代码已完成并通过编译检查（Windows 桌面端 + 跨端前后端）**  
> 技术栈：**Tauri v2 (Rust + React + TypeScript)**  
> 设计原则：模块简洁、策略与机制分离、接口与引擎分离、尽量自动化。

---

## Phase 0：工程初始化与协议设计

- [x] 初始化 Tauri v2 工程结构（前端 Vite + React + TypeScript，后端 Rust）
- [x] 规划 Rust 模块边界：
  - `discovery.rs`：UDP 广播发现与心跳维护
  - `protocol.rs`：设备状态包、文本投递请求/响应数据结构
  - `router.rs`：多机自动路由策略（纯逻辑模块，与网络解耦）
  - `engine/`：平台抽象 Trait（`PlatformEngine`）与 Windows / Fallback 实现
  - `server.rs` / `client.rs`：接收端本地 HTTP 服务与发送端投递客户端
- [x] 定义局域网通信协议（UDP 45678 广播发现 + HTTP 45679 `/api/v1/input`、`/api/v1/status`、`/api/v1/health`）

---

## Phase 1：Windows 接收端核心引擎（输入法模式）

- [x] 实现 Windows 焦点探测（`src-tauri/src/engine/windows.rs`）：
  - [x] 接入 Windows UI Automation (UIA) 获取当前焦点元素
  - [x] 判定可编辑状态（`ValuePattern` 非只读 / `Edit` / `Document+TextPattern` + Win32 Caret 兜底，自动忽略本程序自身窗口）
  - [x] 采集当前前台进程名 / 窗口标题（`QueryFullProcessImageNameW` + `GetWindowTextW`）
  - [x] 采集最近键鼠活跃时间（`GetLastInputInfo` + `GetTickCount64`）
- [x] 实现 Windows 混合文本注入器：
  - [x] 短文本路径（≤ 40 字符且无换行）：`SendInput` (`KEYEVENTF_UNICODE`) 直接注入
  - [x] 长文本 / 多行路径：备份剪贴板 → 写入 UTF-16 文本 → 发送 `Ctrl+V` → 220ms 后安全还原原剪贴板
  - [x] 检测 UIPI 权限拦截并返回明确错误提示
- [x] 实现接收端本地 Axum HTTP 服务与系统托盘常驻
- [ ] 注册全局快捷键（可选增强：无需切回窗口即可一键切换“强制输入状态”）

---

## Phase 2：局域网自动发现与多机智能路由

- [x] 实现 UDP 局域网广播与监听（`SO_REUSEADDR` + `SO_BROADCAST`，状态变更时即时触发广播）
- [x] 实现设备状态表维护与超时摘除（6s 超时，手动添加 IP 设备常驻）
- [x] 实现 `Router` 自动路由策略（手动锁定 > 强制激活 > 可输入状态中最近活跃 > 最近活跃在线设备）
- [x] 实现发送端 HTTP 投递与手动 IP 探测添加兜底

---

## Phase 3：双模式 UI 与 Android 移动端适配

- [x] 实现首次启动模式选择（`ModeSelector`）与顶部随时切换，记住上次选择
- [x] 实现「输入模式（SenderView）」移动端友好界面（自动路由目标条、设备列表锁定、手动添加 IP、大语音输入区、自动回车开关、发送历史与一键重发）
- [x] 实现「输入法模式（ReceiverView）」桌面端界面（实时焦点状态预览、强制输入状态开关、设备名与上屏策略配置、接收日志与一键复制）
- [ ] 初始化 Tauri v2 Android 工程（`npx tauri android init`）并构建签名 APK
- [ ] 局域网多台 Windows 电脑 + Android 手机实机联调

---

## Phase 4：增强功能与后续演进（按需）

- [ ] **可选配对安全**：首次连接支持 6 位 PIN 码配对或共享密钥（防公共局域网误连）
- [ ] **更多自动化体验**：
  - [ ] Windows 开机自启配置项
  - [ ] 可选“语音输入停顿自动发送”模式（免点发送按钮）
  - [ ] 发送端常用快捷指令/常用语按钮
- [ ] **跨平台接收端扩展**：
  - [ ] macOS 接收端引擎（Accessibility API 焦点检测 + CGEvent / Pasteboard 注入）
  - [ ] Linux 接收端引擎（X11 / Wayland 适配）
  - [ ] iOS 发送端打包适配

---

## 关键风险与应对

| 风险点 | 应对措施 |
| :--- | :--- |
| Windows 防火墙拦截 UDP 广播或本地端口 | 首次启动引导放行端口，并在设置页提供“手动添加 IP”兜底 |
| 某些 Electron / 网页应用 UIA 焦点识别不准 | 结合 `GetLastInputInfo` 活跃时间做融合判断，并提供电脑端快捷键强制激活 |
| 目标窗口为管理员权限导致注入失败 | 检测权限不匹配并提示用户“以管理员身份运行 InputProxy” |
| 剪贴板粘贴后原剪贴板内容丢失 | 粘贴前备份原文本剪贴板，延迟 150~300ms 后自动还原 |
