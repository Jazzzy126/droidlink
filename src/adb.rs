use crate::downloader::{
    DownloadProgress, DownloadStage, ToolSource, build_http_client, download_to_file,
    extract_zip_strip_prefix, send_progress, validate_download_url,
};
use directories::ProjectDirs;
use std::path::{Path, PathBuf};
use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug, Clone)]
pub struct AdbStatus {
    pub available: bool,
    pub source: ToolSource,
    pub path: Option<String>,
    pub version: Option<String>,
    pub managed_dir: String,
    pub default_download_url: String,
}

#[derive(Debug, Clone)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
    pub device: Option<String>,
    pub is_wireless: bool,
}

#[derive(Debug, Clone)]
pub struct CommandResult {
    pub success: bool,
    pub message: String,
}

pub fn app_data_dir() -> Result<PathBuf, String> {
    if let Some(dirs) = ProjectDirs::from("com", "zheyi", "droidlink") {
        let new_dir = dirs.data_local_dir().to_path_buf();
        static MIGRATE_ONCE: std::sync::Once = std::sync::Once::new();
        MIGRATE_ONCE.call_once(|| {
            if !new_dir.exists()
                && let Some(old_dirs) = ProjectDirs::from("com", "zheyi", "adb-quick-link-rs")
            {
                let old_dir = old_dirs.data_local_dir();
                if old_dir.exists() {
                    if let Some(parent) = new_dir.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::rename(old_dir, &new_dir);
                }
            }
        });
        Ok(new_dir)
    } else {
        std::env::current_dir()
            .map(|p| p.join(".droidlink-data"))
            .map_err(|e| format!("无法获取应用数据目录: {e}"))
    }
}

pub fn default_platform_tools_url() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "https://dl.google.com/android/repository/platform-tools-latest-windows.zip"
    }
    #[cfg(target_os = "macos")]
    {
        "https://dl.google.com/android/repository/platform-tools-latest-darwin.zip"
    }
    #[cfg(target_os = "linux")]
    {
        "https://dl.google.com/android/repository/platform-tools-latest-linux.zip"
    }
}

pub fn adb_binary_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "adb.exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "adb"
    }
}

pub fn managed_platform_tools_dir() -> Result<PathBuf, String> {
    Ok(app_data_dir()?.join("platform-tools"))
}

pub fn resolve_adb_executable() -> (ToolSource, String) {
    if let Ok(dir) = managed_platform_tools_dir() {
        let managed = dir.join(adb_binary_name());
        if managed.exists() {
            return (ToolSource::Managed, managed.to_string_lossy().to_string());
        }
    }
    (ToolSource::System, adb_binary_name().to_string())
}

pub fn new_hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        // CREATE_NO_WINDOW
        cmd.creation_flags(0x08000000);
    }
    cmd
}

async fn probe_adb_version(adb_path: &str) -> Option<String> {
    let output = new_hidden_command(adb_path)
        .arg("version")
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_adb_version(&text)
}

fn parse_adb_version(text: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Version ") {
            let ver = rest.split('-').next().unwrap_or(rest).trim();
            if !ver.is_empty() {
                return Some(ver.to_string());
            }
        }
    }
    if let Some(first) = text.lines().next() {
        let trimmed = first.trim();
        if trimmed.starts_with("Android Debug Bridge version ")
            && let Some(ver) = trimmed.split_whitespace().last()
        {
            return Some(ver.to_string());
        }
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub async fn get_adb_status() -> Result<AdbStatus, String> {
    let managed_dir = managed_platform_tools_dir()?;
    let managed_bin = managed_dir.join(adb_binary_name());

    if managed_bin.exists() {
        let path_str = managed_bin.to_string_lossy().to_string();
        if let Some(version) = probe_adb_version(&path_str).await {
            return Ok(AdbStatus {
                available: true,
                source: ToolSource::Managed,
                path: Some(path_str),
                version: Some(version),
                managed_dir: managed_dir.to_string_lossy().to_string(),
                default_download_url: default_platform_tools_url().to_string(),
            });
        }
    }

    let sys_bin = adb_binary_name();
    if let Some(version) = probe_adb_version(sys_bin).await {
        return Ok(AdbStatus {
            available: true,
            source: ToolSource::System,
            path: Some(sys_bin.to_string()),
            version: Some(version),
            managed_dir: managed_dir.to_string_lossy().to_string(),
            default_download_url: default_platform_tools_url().to_string(),
        });
    }

    Ok(AdbStatus {
        available: false,
        source: ToolSource::None,
        path: None,
        version: None,
        managed_dir: managed_dir.to_string_lossy().to_string(),
        default_download_url: default_platform_tools_url().to_string(),
    })
}

pub async fn update_platform_tools(
    source_url: Option<String>,
    progress_tx: UnboundedSender<DownloadProgress>,
) -> Result<AdbStatus, String> {
    let raw_url = source_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_platform_tools_url().to_string());

    let url = validate_download_url(&raw_url, true).inspect_err(|err| {
        send_progress(&progress_tx, DownloadStage::Error, 0, None, err);
    })?;

    let managed_dir = managed_platform_tools_dir()?;
    let parent_dir = managed_dir
        .parent()
        .ok_or_else(|| "无效的数据目录".to_string())?
        .to_path_buf();
    tokio::fs::create_dir_all(&parent_dir)
        .await
        .map_err(|e| format!("创建目录失败: {e}"))?;

    send_progress(
        &progress_tx,
        DownloadStage::Downloading,
        0,
        None,
        "正在连接下载源",
    );

    let client = build_http_client()?;
    let zip_path = parent_dir.join("platform-tools-download.zip");
    let (downloaded, total) =
        download_to_file(&client, &url, &zip_path, "platform-tools", &progress_tx).await?;

    send_progress(
        &progress_tx,
        DownloadStage::Extracting,
        downloaded,
        total,
        "正在停止旧版 ADB 并解压",
    );

    let managed_bin = managed_dir.join(adb_binary_name());
    if managed_bin.exists() {
        let _ = new_hidden_command(&managed_bin.to_string_lossy())
            .arg("kill-server")
            .output()
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }

    let target_dir = managed_dir.clone();
    let zip_path_clone = zip_path.clone();
    let extract_res = tokio::task::spawn_blocking(move || {
        extract_zip_strip_prefix(&zip_path_clone, &target_dir, Some("platform-tools"))
    })
    .await
    .map_err(|e| format!("解压任务异常: {e}"))
    .and_then(|r| r);

    let _ = tokio::fs::remove_file(&zip_path).await;
    extract_res?;

    send_progress(
        &progress_tx,
        DownloadStage::Done,
        downloaded,
        total,
        "ADB 更新完成",
    );
    get_adb_status().await
}

async fn run_adb(args: &[&str]) -> Result<(bool, String), String> {
    let (_, adb_path) = resolve_adb_executable();
    let output = new_hidden_command(&adb_path)
        .args(args)
        .output()
        .await
        .map_err(|e| format!("执行 adb 失败（请先在侧边栏「ADB 管理」中下载/更新 ADB）: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined = match (stdout.is_empty(), stderr.is_empty()) {
        (false, false) => format!("{stdout}\n{stderr}"),
        (false, true) => stdout,
        (true, false) => stderr,
        (true, true) => String::new(),
    };

    Ok((output.status.success(), combined))
}

pub async fn restart_adb_server() -> Result<CommandResult, String> {
    let (_, adb_path) = resolve_adb_executable();
    let _ = new_hidden_command(&adb_path)
        .arg("kill-server")
        .output()
        .await;
    let output = new_hidden_command(&adb_path)
        .arg("start-server")
        .output()
        .await
        .map_err(|e| format!("重启 ADB 服务失败: {e}"))?;
    if output.status.success() {
        Ok(CommandResult {
            success: true,
            message: "ADB 服务已重启".into(),
        })
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

pub fn parse_adb_devices(output: &str) -> Vec<AdbDevice> {
    let mut devices = Vec::new();
    for line in output.lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        let state_idx = tokens.iter().position(|&t| {
            matches!(
                t,
                "device"
                    | "offline"
                    | "unauthorized"
                    | "authorizing"
                    | "recovery"
                    | "sideload"
                    | "bootloader"
                    | "host"
            )
        });
        let (serial, state, meta_tokens) = match state_idx {
            Some(idx) if idx >= 1 => (
                tokens[..idx].join(" "),
                tokens[idx].to_string(),
                &tokens[idx + 1..],
            ),
            _ => (tokens[0].to_string(), tokens[1].to_string(), &tokens[2..]),
        };

        let mut model = None;
        let mut device = None;

        for &token in meta_tokens {
            if let Some(v) = token.strip_prefix("model:") {
                model = Some(v.replace('_', " "));
            } else if let Some(v) = token.strip_prefix("device:") {
                device = Some(v.to_string());
            }
        }

        let is_wireless = serial.contains(':') || serial.contains("_adb-tls-connect");
        devices.push(AdbDevice {
            serial,
            state,
            model,
            device,
            is_wireless,
        });
    }
    devices
}

pub async fn list_devices() -> Result<Vec<AdbDevice>, String> {
    let (ok, output) = run_adb(&["devices", "-l"]).await?;
    if !ok {
        return Err(if output.is_empty() {
            "获取设备列表失败".to_string()
        } else {
            output
        });
    }
    Ok(parse_adb_devices(&output))
}

pub async fn pair_device(address: String, code: String) -> Result<CommandResult, String> {
    let addr = address.trim();
    let pin = code.trim();
    if addr.is_empty() || pin.is_empty() {
        return Err("请输入配对地址（IP:端口）和配对码".to_string());
    }
    let (ok, output) = run_adb(&["pair", addr, pin]).await?;
    let success = ok && output.to_lowercase().contains("successfully paired");
    let message = if success {
        format!("配对成功：{addr}")
    } else if output.is_empty() {
        "配对失败，请检查 IP、端口和配对码是否过期".to_string()
    } else {
        format!("配对失败：{output}")
    };
    Ok(CommandResult { success, message })
}

pub async fn connect_device(address: String) -> Result<CommandResult, String> {
    let addr = address.trim();
    if addr.is_empty() {
        return Err("请输入连接地址（IP:端口）".to_string());
    }
    let (ok, output) = run_adb(&["connect", addr]).await?;
    let lower = output.to_lowercase();
    let success = ok && (lower.contains("connected to") || lower.contains("already connected"));
    let message = if success {
        format!("已连接：{addr}")
    } else if output.is_empty() {
        "连接失败，请确认设备与电脑在同一局域网且已开启无线调试".to_string()
    } else {
        format!("连接失败：{output}")
    };
    Ok(CommandResult { success, message })
}

pub async fn disconnect_device(address: Option<String>) -> Result<CommandResult, String> {
    let (ok, output) = match address.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(addr) => run_adb(&["disconnect", addr]).await?,
        None => run_adb(&["disconnect"]).await?,
    };
    Ok(CommandResult {
        success: ok,
        message: if output.is_empty() {
            "已断开连接".to_string()
        } else {
            output
        },
    })
}

pub async fn enable_tcpip(serial: String, port: u16) -> Result<CommandResult, String> {
    let p = port.to_string();
    let (ok, output) = run_adb(&["-s", serial.trim(), "tcpip", &p]).await?;
    Ok(CommandResult {
        success: ok,
        message: if ok {
            format!("已为设备开启 TCP/IP 调试端口 {p}，现在可拔掉 USB 线并输入手机 IP:{p} 连接")
        } else {
            format!("开启失败：{output}")
        },
    })
}

fn translate_install_error(raw: &str) -> String {
    if raw.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE") {
        "签名不一致：手机上已存在不同签名的同名应用，请先卸载旧版本再安装".to_string()
    } else if raw.contains("INSTALL_FAILED_VERSION_DOWNGRADE") {
        "版本降级被拒绝：可勾选「允许降级安装」后重试".to_string()
    } else if raw.contains("INSTALL_FAILED_NO_MATCHING_ABIS") {
        "CPU 架构不匹配：该 APK 不支持当前设备的处理器架构".to_string()
    } else if raw.contains("INSTALL_FAILED_INSUFFICIENT_STORAGE") {
        "设备存储空间不足，请清理空间后重试".to_string()
    } else if raw.contains("INSTALL_FAILED_USER_RESTRICTED") {
        "安装被手机系统拦截：请在手机「开发者选项」中开启「USB 安装 / 允许通过 ADB 安装应用」"
            .to_string()
    } else if raw.contains("INSTALL_PARSE_FAILED") {
        "APK 文件解析失败，请检查安装包是否完整".to_string()
    } else if raw.is_empty() {
        "安装失败，未返回详细信息".to_string()
    } else {
        format!("安装失败：{raw}")
    }
}

pub async fn install_apk(
    serial: String,
    apk_path: String,
    replace: bool,
    allow_downgrade: bool,
) -> Result<CommandResult, String> {
    let target = serial.trim();
    let path = apk_path.trim();
    if target.is_empty() {
        return Err("请先选择要安装到的目标设备".to_string());
    }
    if !Path::new(path).exists() {
        return Err(format!("找不到安装包文件：{path}"));
    }

    let mut args = vec!["-s", target, "install"];
    if replace {
        args.push("-r");
    }
    if allow_downgrade {
        args.push("-d");
    }
    args.push(path);

    let (ok, output) = run_adb(&args).await?;
    let success = ok && output.contains("Success");
    let message = if success {
        "安装成功！".to_string()
    } else {
        translate_install_error(&output)
    };

    Ok(CommandResult { success, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_adb_version_prefers_version_line() {
        let out = "Android Debug Bridge version 1.0.41\nVersion 35.0.2-12147458\nInstalled as adb";
        assert_eq!(parse_adb_version(out), Some("35.0.2".to_string()));
    }

    #[test]
    fn parse_adb_devices_handles_usb_and_wireless() {
        let out = "\
List of devices attached
R5CT1234567\tdevice product:dm3q model:SM_S918B device:dm3q transport_id:1
192.168.1.100:5555\tunauthorized model:Pixel_8 device:shiba
adb-xyz._adb-tls-connect._tcp\toffline device:husky
";
        let list = parse_adb_devices(out);
        assert_eq!(list.len(), 3);
        assert!(!list[0].is_wireless);
        assert_eq!(list[0].model.as_deref(), Some("SM S918B"));
        assert!(list[1].is_wireless);
        assert_eq!(list[1].state, "unauthorized");
        assert!(list[2].is_wireless);
    }

    #[test]
    fn translate_install_error_maps_known_codes() {
        assert!(translate_install_error("INSTALL_FAILED_UPDATE_INCOMPATIBLE").contains("签名不一致"));
        assert!(translate_install_error("INSTALL_FAILED_VERSION_DOWNGRADE").contains("降级"));
        assert!(translate_install_error("").contains("未返回详细信息"));
    }
}
