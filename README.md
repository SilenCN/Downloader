# Downloader · 多线程下载管理器

一个采用**分层架构**设计的原生多线程下载工具，参考 IDM 的核心体验，使用 Rust 开发，界面基于 egui（纯原生渲染，非 Web 套壳）。内置浏览器扩展，支持 Chromium 系与 Firefox 接管浏览器下载。

## 特性

- 🚀 **多线程分块下载**：将文件切分为多个区间并发下载，充分利用带宽（连接数可配置）
- 🔄 **断点续传**：每个分段的下载进度持久化保存，暂停、失败或程序重启后从断点继续，不重复下载
- ⏸️ **暂停 / 继续 / 取消**：运行时实时控制，无需重新下载
- 🎨 **原生美观界面**：深色 / 浅色主题，自定义导航栏 + Hero 标题区 + Bento 统计区（含实时速度曲线）+ 卡片式任务列表 + 分组弹窗
- ⚡ **全局限速**：令牌桶限速器，设置修改实时生效（0 = 不限速）
- 🔁 **失败自动重试**：可配置重试次数与间隔，重试时沿用断点续传
- ⏰ **计划任务**：可指定日期时间，到点自动开始下载
- 🧭 **代理 / 自定义请求头**：支持 HTTP / SOCKS5 代理、User-Agent、Referer
- 🗂 **批量操作与回收站**：多选后批量暂停 / 继续 / 移入回收站；回收站支持恢复与永久删除
- 🔎 **搜索与分类筛选**：按全部 / 下载中 / 已完成 / 已暂停 / 失败 / 回收站筛选，支持关键词搜索
- 🧩 **多浏览器扩展接管**：提供 Chromium 系（Chrome / Edge / Brave / Opera / Vivaldi / Arc / 360 / QQ 等）与 Firefox 两套扩展；自动接管下载、支持右键下载链接与媒体，离线时保留浏览器原生下载
- 💾 **任务持久化**：任务列表与设置本地保存，重启后恢复
- 🚀 **开机自启动**：随系统登录自动启动，底部状态栏实时显示开关状态并支持一键切换（Linux XDG Autostart / macOS LaunchAgent / Windows 注册表）
- 🌍 **全平台**：支持 Windows / macOS / Linux 的 x86_64 与 ARM64

## 界面预览

| 深色主题 | 浅色主题 |
|---------|---------|
| ![深色](screenshots/01-主界面-深色.png) | ![浅色](screenshots/02-主界面-浅色.png) |

| 新建任务（定时下载） | 设置面板 |
|---------|---------|
| ![新建任务](screenshots/03-新建任务-定时下载.png) | ![设置](screenshots/04-设置面板.png) |

| 失败任务与断点续传 | 回收站 |
|---------|---------|
| ![失败任务](screenshots/05-失败任务-断点续传.png) | ![回收站](screenshots/06-回收站.png) |

## 与 IDM 功能对照

| 功能 | IDM | 本工具 |
|------|-----|--------|
| 多线程分段下载 | ✅ | ✅ 连接数可在新建任务或设置中调整（1~32） |
| 断点续传 | ✅ | ✅ 分段级进度持久化，重启自动恢复 |
| 暂停 / 继续 / 取消 | ✅ | ✅ |
| 失败自动重试 | ✅ | ✅ 可配置次数与间隔 |
| 速度限制 | ✅ | ✅ 全局令牌桶限速，实时生效 |
| 下载队列与并发任务数 | ✅ | ✅ 可配置同时下载任务数 |
| 计划任务（定时下载） | ✅ | ✅ 新建任务时可指定日期与时间 |
| 代理服务器 | ✅ | ✅ HTTP / SOCKS5 代理 |
| User-Agent / Referer | ✅ | ✅ 可自定义 |
| 分类与状态筛选 | ✅ | ✅ 侧边栏六类 + 关键词搜索 |
| 批量操作 | ✅ | ✅ 多选后批量暂停 / 继续 / 移入回收站 |
| 回收站（恢复 / 永久删除） | ❌（IDM 为确认删除） | ✅ 移入回收站、恢复、永久删除、清空 |
| 完成提示音 | ✅ | ✅ |
| 开机自启动 | ✅ | ✅ 设置面板开关 + 状态栏显示与一键切换 |
| 统计与速度曲线 | ✅ | ✅ 任务统计卡片 + 实时速度曲线 |
| 浏览器接管 | ✅ 浏览器扩展 | ✅ Chromium 系 + Firefox 扩展，自动接管与右键下载 |
| 文件夹抓取 / 站点抓取 | ✅ | ❌ 暂未实现 |
| 视频嗅探 | ✅ | ❌ 暂未实现 |
| 分段计划（按时间自动下载） | ✅ | ❌ 仅支持任务级定时 |

## 架构设计

采用 Clean Architecture 分层，核心引擎与界面完全解耦：

```
┌─────────────────────────────────────────────────┐
│  presentation  (downloader-app / egui)          │  ← 原生 UI，只做渲染与交互
├─────────────────────────────────────────────────┤
│  application    (DownloadService + Ports)       │  ← 用例编排，依赖倒置
├─────────────────────────────────────────────────┤
│  domain         (Task / Segment / State)        │  ← 纯业务逻辑，无外部依赖
├─────────────────────────────────────────────────┤
│  infrastructure (reqwest / fs / json / axum)    │  ← 外部世界的具体实现
└─────────────────────────────────────────────────┘
```

- **领域层** `domain/`：任务实体、状态机、分段值对象、`SegmentProgress` 断点进度，零框架依赖
- **应用层** `application/`：用例编排（下载 / 批量 / 回收站 / 计划任务）、设置中心 `settings.rs`，通过 `ports`（trait）依赖基础设施，可独立测试。其中 `download_service/` 按职责拆分为：`mod.rs`（服务状态与用例入口）、`transfer.rs`（后台分段传输、断点续传、重试、速度上报）、`util.rs`（分段计算、文件名推导、提示音等无状态工具）
- **基础设施层** `infrastructure/`：HTTP 客户端（代理 / UA / Referer）、令牌桶限速器 `rate_limiter.rs`、开机自启动 `autostart.rs`、文件写入、JSON 持久化、axum 本地服务
- **表现层** `crates/downloader-app/`：egui 原生界面（侧边栏分类、统计卡片、速度曲线、任务卡片、设置面板），通过 `EventSink` 接收事件，通过 `AppFacade` 调用用例。`app.rs` 为控制器（状态 / 生命周期 / 顶层布局），`app/` 下按职责拆分：`models.rs`（UI 状态模型）、`actions.rs`（用例转发）、`events.rs`（事件与统计）、`views/`（侧边栏 / 工具栏 / 主面板 / 任务卡片 / 弹窗 / 通用组件）

核心库 `downloader-core` 不依赖任何 GUI 框架，可独立编译与单元测试。

### 代码组织规范

- 单个源文件不超过 **800 行**，单个函数不超过 **250 行**，超出时按单一职责拆分为子模块
- 模块边界即依赖方向：`domain ← application ← infrastructure`，表现层只依赖应用层门面 `AppFacade` 与领域快照类型
- 视图函数保持无状态、只读快照；状态变更统一经 `actions.rs` 转发到用例

### 断点续传原理

每个分段维护一个连续进度游标 `SegmentProgress { start, end, downloaded }`，随任务元数据一起持久化到 `tasks.json`：

1. 下载时每块数据写入磁盘后，更新对应分段的 `downloaded`
2. 速度采样器每 500ms 将分段进度落盘
3. 暂停 / 失败 / 取消时保留 `.downloading` 临时文件与进度
4. 继续下载时，从 `start + downloaded` 处发起 Range 请求并写入，已完成的分段直接跳过
5. 程序重启后 `resume_interrupted()` 自动调度 `Downloading` / `Queued` 状态任务从断点恢复

`tests/resume_test.rs` 通过构造带部分进度的任务，验证了恢复时 Range 起始偏移正确、文件最终完整。

## 目录结构

```
Downloader/
├── crates/
│   ├── downloader-core/          # 核心库（领域 + 应用 + 基础设施）
│   │   └── src/
│   │       ├── domain/           # 实体、值对象、状态机
│   │       ├── application/      # 用例、端口 trait、事件、设置
│   │       │   └── download_service/
│   │       │       ├── mod.rs        # 服务状态与用例入口
│   │       │       ├── transfer.rs   # 分段传输 / 重试 / 速度上报
│   │       │       └── util.rs       # 分段计算、文件名推导、提示音
│   │       └── infrastructure/   # reqwest/fs/json/axum/control/autostart
│   └── downloader-app/           # egui 原生桌面应用
│       └── src/
│           ├── main.rs           # 入口：组装依赖、启动服务与窗口
│           ├── app.rs            # 控制器：状态、生命周期、顶层布局
│           ├── app/
│           │   ├── models.rs     # UI 状态模型（分类 / 弹窗草稿）
│           │   ├── actions.rs    # 用户操作 -> 用例调用
│           │   ├── events.rs     # 后台事件处理与统计
│           │   └── views/        # 视图渲染（侧边栏/工具栏/主面板/任务卡片/弹窗/组件）
│           ├── bridge.rs         # 事件桥接（EventSink -> channel）
│           └── theme.rs          # 主题、配色与格式化工具
├── browser-extension/            # 浏览器扩展源码与构建脚本
│   ├── src/                      # 共享的 background / popup 源码
│   ├── manifest.chromium.json    # Chromium 系 manifest（MV3）
│   ├── manifest.firefox.json     # Firefox manifest（MV3）
│   └── build.py                  # 生成两套扩展目录与 zip 包
├── chrome-extension/             # 构建产物：Chromium 系扩展（可直接加载）
├── firefox-extension/            # 构建产物：Firefox 扩展（可直接加载）
├── .github/workflows/release.yml # 6 平台自动构建
└── README.md
```

## 编译运行

需要 Rust 1.75+ 工具链。

```bash
# 开发构建
cargo build -p downloader-app

# 运行
cargo run -p downloader-app

# 发布构建
cargo build --release -p downloader-app

# 运行核心库单元测试
cargo test -p downloader-core
```

### 平台特定依赖

- **Linux**：需安装 X11 / Wayland 开发库
  ```bash
  sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxkbcommon-dev libwayland-dev libx11-dev libgl1-mesa-dev libegl1-mesa-dev pkg-config
  ```
- **Windows / macOS**：无需额外依赖，直接 `cargo build`

## 跨平台构建矩阵

`.github/workflows/release.yml` 覆盖 6 个目标，推送 `v*` tag 自动构建并发布：

| 平台 | 架构 | Target | Runner |
|------|------|--------|--------|
| Windows | x86_64 | `x86_64-pc-windows-msvc` | windows-latest |
| Windows | ARM64 | `aarch64-pc-windows-msvc` | windows-latest (交叉编译) |
| macOS | x86_64 (Intel) | `x86_64-apple-darwin` | macos-13 |
| macOS | ARM64 (Apple Silicon) | `aarch64-apple-darwin` | macos-14 |
| Linux | x86_64 | `x86_64-unknown-linux-gnu` | ubuntu-latest |
| Linux | ARM64 | `aarch64-unknown-linux-gnu` | ubuntu-24.04-arm |

本地交叉编译示例：

```bash
# 添加目标
rustup target add aarch64-pc-windows-msvc

# Linux ARM64 交叉编译需安装 gcc-aarch64-linux-gnu 并配置 linker
# Windows ARM64 交叉编译使用 MSVC 工具链（amd64_arm64）
cargo build --release -p downloader-app --target <TARGET>
```

## 浏览器扩展安装

同一份扩展源码可构建为两套产物，覆盖主流浏览器：

| 浏览器 | 加载目录 | 安装方式 |
|--------|----------|----------|
| Chrome / Edge / Brave / Opera / Vivaldi / Arc / 360 / QQ 等 Chromium 系 | `chrome-extension/` | 扩展管理页开启开发者模式 →「加载已解压的扩展程序」 |
| Firefox 115+ | `firefox-extension/` | `about:debugging#/runtime/this-firefox` →「临时载入附加组件」选择 `manifest.json` |

### Chromium 系浏览器（Chrome / Edge / Brave / Opera / Vivaldi ...）

1. 打开扩展管理页（Chrome：`chrome://extensions`，Edge：`edge://extensions`，Brave：`brave://extensions`，Opera：`opera://extensions`，Vivaldi：`vivaldi://extensions`）
2. 开启「开发者模式」
3. 点击「加载已解压的扩展程序」，选择项目中的 `chrome-extension/` 目录
4. 确保桌面端 Downloader 正在运行（本地服务监听 `127.0.0.1:16888`）
5. 点击浏览器中的下载链接，或右键链接 / 图片 / 视频 →「使用 Downloader 下载」

### Firefox

1. 打开 `about:debugging#/runtime/this-firefox`
2. 点击「临时载入附加组件」，选择 `firefox-extension/manifest.json`
3. 临时载入的扩展在 Firefox 重启后失效；如需长期使用，可通过 AMO 签名，或在 Firefox Developer Edition / Nightly 中关闭签名校验（`about:config` → `xpinstall.signatures.required = false`）后安装

### 扩展功能与工作原理

- **自动接管下载**：监听 `downloads.onCreated`，先把任务提交到本地服务，成功后再取消浏览器原生下载；离线或提交失败时保留浏览器原生下载，不丢文件
- **右键菜单**：链接、图片、视频、音频均可直接发送到 Downloader
- **状态徽标与弹窗**：工具栏图标实时显示本地服务是否在线，弹窗可切换接管开关并查看进行中的任务数
- **双内核适配**：同一份后台脚本兼容 Chromium（service worker）与 Firefox（事件页）的 API 差异

### 重新构建扩展

修改 `browser-extension/src/` 或 manifest 后执行：

```bash
python3 browser-extension/build.py          # 生成 chrome-extension/ 与 firefox-extension/
python3 browser-extension/build.py --zip    # 额外生成 dist/downloader-extension-*.zip
```

`chrome-extension/` 与 `firefox-extension/` 是构建产物（已提交，可直接加载）。

## 开机启动

在「设置 → 下载 → 开机时自动启动」中勾选，或直接点击底部状态栏右侧的「开机启动」指示即可切换：

| 状态栏显示 | 含义 |
|-----------|------|
| `● 开机启动`（绿色） | 已开启，点击关闭 |
| `○ 开机启动`（灰色） | 已关闭，点击开启 |

不同平台写入的自启项：

| 平台 | 位置 |
|------|------|
| Linux / BSD | `~/.config/autostart/downloader.desktop`（遵循 `XDG_CONFIG_HOME`，XDG Autostart 规范） |
| macOS | `~/Library/LaunchAgents/com.downloader.app.plist`（LaunchAgent，`RunAtLoad`） |
| Windows | 注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下的 `Downloader` 值 |

自启项指向当前可执行文件；程序每次启动时会在已开启状态下自动刷新路径（例如安装目录变化后无需手动修改），关闭开关会同步删除对应自启项。

## API

本地服务（仅监听 `127.0.0.1:16888`）：

| 方法 | 路径 | 说明 |
|------|------|------|
| GET | `/api/health` | 健康检查 |
| GET | `/api/tasks` | 任务列表 |
| POST | `/api/tasks` | 新建任务 `{"url": "...", "file_name": "可选"}` |

CORS 仅放行浏览器扩展来源（`chrome-extension://`、`moz-extension://` 等 `*-extension://`）与本机 `localhost` / `127.0.0.1` 调试来源，普通网页无法调用本地接口。

默认下载目录：系统「下载」文件夹下的 `Downloader/` 子目录。

## License

MIT
