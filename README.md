# DroidLink

纯 Rust（`GPUI` / `gpui-kit`）编写的 Windows Android 无线调试、APK 安装与 `scrcpy` 投屏工具。

## 功能特性

- **设备管理与详情检查器**：查看已连接设备列表及设备基本信息、调试开关状态。
- **无线调试**：支持扫码配对与 mDNS 局域网自动发现。
- **APK 安装**：选择本地 APK 文件并安装到目标设备。
- **设备文件浏览**：浏览与管理设备目录中的文件。
- **ADB Shell**：内置命令执行与日志输出界面。
- **`scrcpy` 投屏**：支持配置分辨率、码率、帧率、息屏投屏等参数，提供侧边悬浮工具栏与 Windows 扩展热键。
- **内置工具管理**：支持自动下载与更新 Android Platform-Tools（`adb`）和 `scrcpy`。

## 下载与使用

1. 前往本仓库的 **Releases** 页面下载最新的 `droidlink-*-windows-x86_64.zip`。
2. 解压后直接运行 `droidlink.exe`。
3. 首次启动时会进入 **「正在初始化」** 页面，自动检测并下载缺失的 **中文字体（Noto Sans SC）**、**`adb`** 和 **`scrcpy`** 到本地缓存（如系统 `PATH` 中已安装 `adb`/`scrcpy` 也会自动复用）。若网络异常导致部分组件下载失败，可点击「重试失败项」或「跳过并进入应用」（跳过后中文字体自动回退系统微软雅黑）。

> 提示：Releases 压缩包内附带 `SHA256SUMS.txt`，可用于校验文件完整性。

## 本地开发与构建

### 环境要求

- Windows 10 / 11（x86_64）
- Rust ≥ 1.85（本项目使用 `edition = "2024"`）
- Visual Studio Build Tools（MSVC C++ 工具链与 Windows SDK）

### 常用命令

```powershell
# 运行调试/发布版本
cargo run --release

# 发布构建（与 CI 一致）
cargo build --release --locked

# 代码检查与测试
cargo clippy --all-targets --locked
cargo test --locked
```

## 自动打包与发布

- **CI 检查**：推送到 `main` / `master` 或发起 Pull Request 时，`.github/workflows/ci.yml` 会在 `windows-latest` 上执行 `cargo clippy --all-targets --locked` 与 `cargo test --locked`。
- **发布打包**：推送 `v*` 版本标签（例如 `v0.1.0`）时，`.github/workflows/release.yml` 会自动编译 release 版本，打包 `droidlink-<tag>-windows-x86_64.zip` 与 `SHA256SUMS.txt`，上传到 Actions Artifacts 并自动创建 GitHub Release。也支持在 Actions 页面通过 `workflow_dispatch` 手动触发试构建。

```powershell
git tag v0.1.0
git push origin v0.1.0
```

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
