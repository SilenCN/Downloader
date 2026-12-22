# Downloader · 多线程下载管理器

一个采用**分层架构**设计的原生多线程下载工具，参考 IDM 的核心体验，使用 Rust 开发，界面基于 egui（纯原生渲染，非 Web 套壳）。内置浏览器扩展，支持 Chromium 系与 Firefox 接管浏览器下载。

## 特性

- 🚀 **多线程分块下载**：将文件切分为多个区间并发下载，充分利用带宽（连接数可配置）
- 🔄 **断点续传**：每个分段的下载进度持久化保存，暂停、失败或程序重启后从断点继续，不重复下载
- ⏸️ **暂停 / 继续 / 取消**：运行时实时控制，无需重新下载
- 🎨 **Material 3 Expressive 原生界面**：遵循 Google Material 3 Expressive 设计标准——语义化色彩角色与色调容器、胶囊按钮与状态层缓动、按压微缩放、大圆角卡片、自适应 Bento 统计区（含实时速度曲线）与分组弹窗，支持深色 / 浅色主题
- ⚡ **全局限速**：令牌桶限速器，设置修改实时生效（0 = 不限速）
- 🔁 **失败自动重试**：可配置重试次数与间隔，重试时沿用断点续传
- ⏰ **计划任务**：可指定日期时间，到点自动开始下载
- 🧭 **代理 / 自定义请求头**：支持 HTTP / SOCKS5 代理、User-Agent、Referer
- 🗂 **批量操作与回收站**：多选后批量暂停 / 继续 / 移入回收站；回收站支持恢复与永久删除
- 🔎 **搜索与分类筛选**：按全部 / 下载中 / 已完成 / 已暂停 / 失败 / 回收站筛选，支持关键词搜索
- 🧩 **多浏览器扩展接管**：提供 Chromium 系（Chrome / Edge / Brave / Opera / Vivaldi / Arc / 360 / QQ 等）与 Firefox 两套扩展；自动接管下载、支持右键下载链接与媒体，离线时保留浏览器原生下载
- 💾 **任务持久化**：任务列表与设置本地保存，重启后恢复
- 🌐 **多语言界面**：支持 17 种语言，自动跟随系统语言，可在设置中实时切换（详见「多语言支持」）
- 🚀 **开机自启动**：随系统登录自动启动，底部状态栏实时显示开关状态并支持一键切换（Linux XDG Autostart / macOS LaunchAgent / Windows 注册表）
- 📱 **Android 版本**：同一套 Rust 内核与 Material 3 Expressive 界面构建 APK，手机竖屏自动切换紧凑布局（顶栏、分类胶囊、单列任务卡片、悬浮新建按钮、全屏弹窗），支持 arm64-v8a / armeabi-v7a / x86_64
- 🌍 **全平台**：支持 Windows / macOS / Linux 的 x86_64 与 ARM64，以及 Android APK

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

**Android 移动端（窄屏紧凑布局）**

![Android 移动端](screenshots/07-移动端-深色.png)

## 多语言支持

界面全部文案（侧边栏、顶栏、统计卡片、任务卡片、状态栏、新建任务 / 设置弹窗、错误与状态提示、ETA 等）均已国际化，浏览器扩展的弹窗、通知、徽标与右键菜单同样跟随浏览器语言显示。共支持 17 种语言：

| 语言 | 代码 | 语言 | 代码 |
|------|------|------|------|
| 简体中文 | `zh-Hans` | 泰语 | `th` |
| 繁體中文 | `zh-Hant` | 印尼语 | `id` |
| English (US) | `en-US` | 马来语 | `ms` |
| English (UK) | `en-GB` | 菲律宾语 | `fil` |
| Русский | `ru` | 缅甸语 | `my` |
| 日本語 | `ja` | 高棉语 | `km` |
| 한국어 | `ko` | 老挝语 | `lo` |
| 조선말（朝鲜语） | `ko-KP` | Français | `fr` |
| Tiếng Việt | `vi` | | |

- **跟随系统**：设置中的语言默认为「跟随系统」，按 `LC_ALL → LC_MESSAGES → LANG → LANGUAGE` 的顺序解析系统区域设置；无法识别时回退到简体中文。也可在「设置 → 语言」中手动指定，选择会写入 `settings.json` 并立即生效（含窗口标题与字体切换）。
- **编译期完整性**：每种语言对应 `i18n/locales/<lang>.rs` 中的一个 `match Key`，Rust 编译器保证新增文案键时 17 种语言必须全部补齐；单元测试校验所有键在全部语言下非空、占位符替换正确、语言代码可往返解析。
- **多文字字体链**：界面按语言切换 CJK 字形的优先级（简中 / 繁中 / 日文 / 韩文各自使用正确的地区字形），并补充泰文、老挝文、缅甸文、高棉文字体；拉丁与西里尔字母使用 Noto Sans。提供常规与 **Bold** 两套字重，用于 Material 3 的标题 / 标签层级。字体均为子集化文件（`crates/downloader-app/assets/fonts/`），随二进制内置，无需系统安装字体。

### 更新文案与字体

- 修改文案：编辑 `crates/downloader-app/src/i18n/locales/*.rs`（界面）或 `browser-extension/src/i18n.js`（扩展），后者改完需重新执行 `python3 browser-extension/build.py --zip`。
- 新增文案键：在 `crates/downloader-app/src/i18n/key.rs` 添加枚举变体，编译器会列出所有待补全的语言文件。
- 文案新增了特殊字符 / 文字：执行 `python3 scripts/build-fonts.py` 重新生成并子集化全部界面字体，脚本会校验每种语言的每个字符都被字体链覆盖（需 `fonttools`：`pip install fonttools`）。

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
- **表现层** `crates/downloader-app/`：egui 原生界面库（桌面与 Android 共用），遵循 **Material 3 Expressive** 设计系统（`theme.rs` 定义语义色彩角色、形状刻度、字体层级与组件样式；`views/widgets.rs` 提供填充 / 色调 / 描边按钮、图标按钮、复选框、输入框、状态胶囊与进度条）。`app.rs` 为控制器（状态 / 生命周期 / 顶层布局），`app/` 下按职责拆分：`models.rs`（UI 状态模型）、`actions.rs`（用例转发）、`events.rs`（事件与统计）、`views/`（侧边栏 / 顶栏 / 主面板 / 移动端紧凑布局 / 任务卡片 / 弹窗 / 通用组件）。窗口宽度小于 720pt 时自动启用 `views/mobile.rs` 的紧凑布局
- **平台入口**：`downloader-desktop` 为桌面可执行入口（组装库并启动原生窗口）；`downloader-app` 在 Android 上编译为 `cdylib`，由 `android.rs` 中的 `android_main` 被 NativeActivity 加载，下载目录使用应用专属外部目录，无需存储权限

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
│   ├── downloader-app/           # egui 界面库（桌面与 Android 共用，Android 编译为 cdylib）
│   │   ├── src/
│   │   │   ├── lib.rs            # 库入口：运行上下文、应用工厂、桌面启动流程
│   │   │   ├── android.rs        # Android 入口 android_main、目录注入与日志
│   │   │   ├── app.rs            # 控制器：状态、生命周期、顶层布局（桌面 / 紧凑双布局）
│   │   │   ├── app/
│   │   │   │   ├── models.rs     # UI 状态模型（分类 / 弹窗草稿）
│   │   │   │   ├── actions.rs    # 用户操作 -> 用例调用
│   │   │   │   ├── events.rs     # 后台事件处理与统计
│   │   │   │   └── views/        # 视图渲染（侧边栏/顶栏/主面板/移动端/任务卡片/弹窗/组件）
│   │   │   ├── bridge.rs         # 事件桥接（EventSink -> channel）
│   │   │   ├── i18n/             # 国际化：Key / Language / locales/<lang>.rs（17 种语言）
│   │   │   ├── fonts.rs          # 多语言字体链安装（按语言调整 CJK 字形优先级）
│   │   │   ├── assets/fonts/     # 子集化字体（拉丁 / 中日韩 / 泰 / 老 / 缅 / 高棉）
│   │   │   └── theme.rs          # 主题、配色与格式化工具
│   │   ├── android-res/          # Android 启动图标（多密度 mipmap）
│   │   ├── android.keystore      # 发布用项目自签名密钥（口令公开，供 CI 复现构建）
│   │   └── icons/                # 桌面图标（PNG + SVG 源文件）
│   └── downloader-desktop/       # 桌面可执行入口（产出 downloader-app 二进制）
│       └── src/main.rs
├── scripts/
│   ├── build-fonts.py            # 字体子集化与字形覆盖校验
│   └── font-charsets/            # 字符集基线
├── browser-extension/            # 浏览器扩展源码与构建脚本
│   ├── src/                      # 共享的 background / popup / i18n 源码
│   ├── manifest.chromium.json    # Chromium 系 manifest（MV3）
│   ├── manifest.firefox.json     # Firefox manifest（MV3）
│   └── build.py                  # 生成两套扩展目录与 zip 包
├── chrome-extension/             # 构建产物：Chromium 系扩展（可直接加载）
├── firefox-extension/            # 构建产物：Firefox 扩展（可直接加载）
├── .github/workflows/release.yml # 6 平台桌面构建 + Android APK + 浏览器扩展
└── README.md
```

## 编译运行

需要 Rust 1.75+ 工具链。

```bash
# 开发构建（桌面可执行文件为 downloader-app）
cargo build -p downloader-desktop

# 运行
cargo run -p downloader-desktop

# 发布构建
cargo build --release -p downloader-desktop

# 运行单元测试
cargo test --workspace
```

### 构建 Android APK

需要 Android SDK（platform 34、build-tools 35）、NDK 27 与 JDK，以及 `cargo-apk`：

```bash
# 添加 Rust Android 目标
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

# 安装打包工具
cargo install cargo-apk --version 0.10.0 --locked

# 指定 SDK / NDK 后构建（同时产出 arm64-v8a、armeabi-v7a、x86_64 通用包）
export ANDROID_HOME=/path/to/android-sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.0.12077973
cargo apk build --release -p downloader-app

# 产物：target/release/apk/downloader.apk
```

- 包名 `com.silencn.downloader`，最低 Android 7.0（API 24），目标 API 34
- 下载目录默认是应用专属外部目录 `Android/data/com.silencn.downloader/files/Downloader`（无需存储权限，文件管理器可访问）；任务与设置保存在应用私有目录
- **当前限制**：尚未接入 Android 前台服务，切到后台或锁屏后系统可能暂停进程，长任务建议保持应用在前台；开机自启动在 Android 上隐藏，已完成任务的「打开文件夹」会改为在状态栏显示保存路径

### 平台特定依赖

- **Linux**：需安装 X11 / Wayland 开发库
  ```bash
  sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxkbcommon-dev libwayland-dev libx11-dev libgl1-mesa-dev libegl1-mesa-dev pkg-config
  ```
- **Windows / macOS**：无需额外依赖，直接 `cargo build`

## 跨平台构建矩阵

`.github/workflows/release.yml` 覆盖 6 个桌面目标与 Android APK、浏览器扩展，推送 `v*` tag 自动构建并发布到 [GitHub Releases](../../releases)：

| 平台 | 架构 | Target / 产物 | Runner |
|------|------|--------|--------|
| Windows | x86_64 | `x86_64-pc-windows-msvc` | windows-latest |
| Windows | ARM64 | `aarch64-pc-windows-msvc` | windows-latest (交叉编译) |
| macOS | x86_64 (Intel) | `x86_64-apple-darwin` | macos-15-intel |
| macOS | ARM64 (Apple Silicon) | `aarch64-apple-darwin` | macos-15 |
| Linux | x86_64 | `x86_64-unknown-linux-gnu` | ubuntu-22.04 |
| Linux | ARM64 | `aarch64-unknown-linux-gnu` | ubuntu-24.04-arm |
| Android | arm64-v8a / armeabi-v7a / x86_64 | `downloader-android.apk`（cargo-apk） | ubuntu-latest (SDK/NDK) |

每个目标产出：

- **归档包**（可直接解压运行，内含 `downloader-app` 可执行文件、`README.md` 与两套浏览器扩展目录）：Windows 为 `.zip`，macOS / Linux 为 `.tar.gz`
- **独立可执行文件**：`downloader-<target>`（Windows 为 `.exe`），方便脚本直接下载使用
- **浏览器扩展包**：`downloader-extension-chromium-v*.zip`、`downloader-extension-firefox-v*.zip`（随 Linux x86_64 任务上传）
- **Android 安装包**：`downloader-android.apk`（通用包，含 arm64-v8a / armeabi-v7a / x86_64，使用仓库内项目自签名密钥签名）

本地交叉编译示例：

```bash
# 添加目标
rustup target add aarch64-pc-windows-msvc

# Linux ARM64 交叉编译需安装 gcc-aarch64-linux-gnu 并配置 linker
# Windows ARM64 交叉编译使用 MSVC 工具链（amd64_arm64）
cargo build --release -p downloader-desktop --target <TARGET>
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
- **多语言**：弹窗、通知、徽标提示与右键菜单支持与桌面端一致的 17 种语言，自动跟随浏览器界面语言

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
