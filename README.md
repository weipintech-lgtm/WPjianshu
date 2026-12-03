# ShareMouse-RS Pro (WPjianshu)

[![Release](https://img.shields.io/github/v/release/weipintech-lgtm/WPjianshu?style=flat-square&color=007AFF)](https://github.com/weipintech-lgtm/WPjianshu/releases)
[![Build Status](https://img.shields.io/github/actions/workflow/status/weipintech-lgtm/WPjianshu/release.yml?style=flat-square&label=CI%20Build)](https://github.com/weipintech-lgtm/WPjianshu/actions)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Windows-lightgrey?style=flat-square)](#安装包下载)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange?style=flat-square)](https://www.rust-lang.org/)
[![Encryption](https://img.shields.io/badge/encryption-AES--256--GCM-22a856?style=flat-square)](#安全与架构设计)

一款使用 **Rust** 编写的跨平台（**macOS + Windows**）软件 KVM 工具，参考 **ShareMouse 付费版（Pro）** 核心能力与现代 macOS 桌面界面设计。仅需一套键鼠，即可在局域网内的多台 macOS 与 Windows 电脑之间无缝跨屏切换、同步剪贴板、加密传输文件并联动锁屏与屏幕变暗。

---

## 核心特性

### 1. 现代原生桌面 GUI（支持浅色 / 深色外观）
- **ShareMouse 风格分类侧边栏**：清晰划分「显示器布局 / 网络与安全 / 边缘切换 / 键鼠与剪贴板 / 文件传输 / 系统联动 / 运行日志」七大面板，所有开关与滑块均支持**即时热生效**。
- **拟物多屏拓扑画布（Monitor Manager）**：
  - 点阵画布与自动居中排布，支持自由拖拽每台电脑的物理位置并自动磁吸对齐。
  - 拟物显示器卡片（含窄边框、底座支架、编号徽章、OS 标识与实时状态指示点）。
  - **跨屏通道可视化**：相邻屏幕贴合边缘自动亮起蓝色跨屏连接条，双击任意屏幕节点即可一键接管控制权。
- **浅色 / 深色一键切换**：默认采用清爽的 macOS 原生浅色风，侧边栏底部支持随时切换深色主题。

### 2. 局域网零配置发现与端到端加密
- **UDP 自动发现**：基于局域网 UDP 广播（`59881`）自动发现同网段设备、同步多屏分辨率与密码指纹（**绝不广播明文密码**），自动建立 `TCP_NODELAY` 低延迟长连接（`59880`）。
- **AES-256-GCM 端到端加密**：使用 `PBKDF2-HMAC-SHA256`（100,000 次迭代）从共享配对密码派生 256-bit 会话密钥，每帧独立随机 96-bit Nonce + GCM 完整性校验，连接握手阶段通过 HMAC-SHA256 双向认证。

### 3. Pro 级边缘切换与防误触
- **边界阻力停留**：光标顶住屏幕边缘超过设定时长（默认 `120 ms`，可调 `0~500 ms`）后才触发跨屏，杜绝误触。
- **屏幕四角死区**：自动屏蔽屏幕四个角落的边缘切换（默认 `40 px`），点击窗口关闭按钮或触发系统热角不受干扰。
- **修饰键门控 & 紧急锁定**：支持仅在按住 `Ctrl / Alt / Cmd` 时切换，随时可通过全局快捷键 **`Ctrl + Alt + L`** 锁定焦点在本机或立即归还控制权。

### 4. 跨平台键鼠映射（macOS ↔ Windows）
- **原生低延迟输入引擎**：macOS 采用 `CGEventTap` + `CGEventPost`，Windows 采用 `WH_MOUSE_LL` / `WH_KEYBOARD_LL` + `SendInput`，控制远程设备时自动拦截本地事件并隐藏本机光标。
- **快捷键与滚轮自适应**：跨系统操作时自动互换 `Command ↔ Control`，自动适配 macOS 自然滚动与 Windows 经典滚动方向，支持远程鼠标灵敏度倍率调节。

### 5. 剪贴板同步、加密文件传输与系统联动
- **跨设备剪贴板**：自动同步纯文本与图片（无损 PNG 压缩，内置内容哈希防循环回传）。
- **加密文件传输**：256 KiB 分块流式加密传输，内置文件名路径穿越防护、**SHA-256 完整性校验**与实时进度条。
- **系统联动 & Monitor Dimming**：支持一键「全体锁屏 / 全体休眠」同步；控制远程电脑时可通过系统 Gamma 曲线柔和调暗本机屏幕，归还焦点或退出时自动恢复原始亮度。

---

## 安装包下载

前往 [GitHub Releases](https://github.com/weipintech-lgtm/WPjianshu/releases/latest) 直接下载对应平台的正式安装包（附带 `SHA256SUMS.txt` 校验文件）：

| 平台 | 安装包类型 | 说明 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon / M 系列)** | `ShareMouse-RS-<ver>-macos-arm64.dmg` | 双击挂载后拖入 `Applications` 即可使用 |
| **macOS (Intel)** | `ShareMouse-RS-<ver>-macos-x86_64.dmg` | 适用于 Intel 芯片 Mac |
| **Windows 64 位（推荐）** | `ShareMouse-RS-<ver>-windows-x86_64-setup.exe` | Inno Setup 安装向导，自动配置快捷方式与防火墙端口 |
| **Windows 64 位（便携版）** | `ShareMouse-RS-<ver>-windows-x86_64-portable.zip` | 解压即用，免安装 |

---

## 快速上手与权限说明

1. **安装并启动**：在局域网内的两台或多台电脑（macOS / Windows）上分别启动 `ShareMouse-RS Pro`。
2. **设置一致的配对密码**：在左侧「网络与安全」页将各台电脑的**共享配对密码**设为相同值并保存，设备将在数秒内自动发现并建立加密连接。
3. **摆放显示器位置**：在「显示器布局」画布中拖动屏幕卡片，使其与你桌面上真实的左右/上下摆放一致（贴合处会出现蓝色跨屏光条）。
4. **开始使用**：将鼠标移向相邻屏幕边缘即可跨机控制；按 **`Ctrl + Alt + L`** 可随时锁定或解锁本机屏幕。

### 系统权限与防火墙
- **macOS**：首次运行需在「系统设置 → 隐私与安全性 → 辅助功能」中允许 `ShareMouse-RS`（或终端）控制电脑，以启用全局键鼠捕获与事件注入。
- **Windows**：使用安装向导时会自动添加防火墙放行规则；如需控制以管理员权限运行的窗口，请以管理员身份运行本程序。
- **局域网端口**：请确保局域网防火墙放行 **`TCP 59880`**（加密数据通道）与 **`UDP 59881`**（局域网发现广播）。

---

## 从源码构建与打包

### 环境要求
- Rust `stable` 工具链（推荐通过 [rustup](https://rustup.rs/) 安装）

### 运行与测试

```bash
# 克隆仓库
git clone https://github.com/weipintech-lgtm/WPjianshu.git
cd WPjianshu

# 运行单元测试（覆盖加密、拓扑防误触、跨平台键位映射与文件完整性校验）
cargo test

# 启动桌面 GUI（Release 优化版）
cargo run --release

# 以无界面后台守护模式运行
cargo run --release -- --headless
```

### 本地生成安装包

```bash
# macOS：构建 Release 并生成 .app 与 .dmg 安装包
cargo build --release
./packaging/macos/build_dmg.sh target/release/sharemouse-rs arm64 0.1.2 dist
```

Windows 安装向导脚本位于 [packaging/windows/installer.iss](packaging/windows/installer.iss)（通过 Inno Setup 6 编译），推送 `v*` 标签即可由 GitHub Actions 自动构建全平台安装包并发布至 Releases。

---

## 安全与架构设计

```text
sharemouse-rs/
├── src/
│   ├── main.rs               # GUI / --headless 入口与异步运行时启动
│   ├── engine.rs             # 中央状态机调度（设备连接、焦点切换、剪贴板/文件协调）
│   ├── config.rs             # 持久化 JSON 配置与默认策略
│   ├── protocol.rs           # 二进制帧协议（bincode）与多屏坐标模型
│   ├── crypto.rs             # PBKDF2-HMAC-SHA256 密钥派生 + AES-256-GCM 帧加密 + HMAC 握手
│   ├── discovery.rs          # UDP 局域网广播发现与离线清理
│   ├── network.rs            # tokio 异步 TCP_NODELAY 加密连接池与双向去重
│   ├── topology.rs           # 2D 磁吸布局、跨分辨率归一化映射、边界阻力与四角死区
│   ├── clipboard.rs          # 文本/PNG 图片剪贴板监听与哈希防回环
│   ├── file_transfer.rs      # 256 KiB 分块流式加密传输、路径清洗与 SHA-256 校验
│   ├── system_sync.rs        # 跨平台锁屏/休眠同步与 Gamma 屏幕变暗
│   ├── input/
│   │   ├── capture.rs        # macOS CGEventTap / Windows WH_*_LL 全局输入拦截
│   │   ├── inject.rs         # macOS CGEventPost / Windows SendInput 原生事件注入
│   │   └── keymap.rs         # UnifiedKey 抽象、Cmd↔Ctrl 互换与滚轮方向适配
│   └── ui/
│       ├── mod.rs            # ShareMouse 风格侧边栏与卡片式设置面板
│       ├── theme.rs          # 浅色/深色主题色板、滑动开关与自定义组件
│       └── topology_canvas.rs# 点阵拓扑画布、拟物显示器卡片与发光跨屏通道
├── packaging/
│   ├── macos/build_dmg.sh    # macOS .app 签名与 .dmg 打包脚本
│   └── windows/installer.iss # Windows Inno Setup 安装向导脚本
└── .github/workflows/
    └── release.yml           # macOS (arm64/x86_64) + Windows 自动构建与 Release 发布
```

---

## 后续规划
- [ ] 系统托盘 / 菜单栏常驻图标与快速布局切换
- [ ] 开机自启开关
- [ ] 屏幕边缘拖拽文件直接跨机发送
- [ ] 多套桌面布局方案（Layout Profiles）自动切换
