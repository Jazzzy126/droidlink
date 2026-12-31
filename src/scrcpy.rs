use crate::adb::{app_data_dir, new_hidden_command, resolve_adb_executable};
use crate::downloader::{
    DownloadProgress, DownloadStage, ToolSource, build_http_client, download_to_file,
    extract_zip_strip_prefix, send_progress, validate_download_url,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug, Clone)]
pub struct ScrcpyStatus {
    pub available: bool,
    pub source: ToolSource,
    pub path: Option<String>,
    pub version: Option<String>,
    pub managed_dir: String,
}

#[derive(Debug, Clone)]
pub struct ScrcpyConfig {
    pub max_size: u32,          // 0 = 原始分辨率
    pub video_bit_rate: String, // 例如 "8M"
    pub max_fps: u32,           // 0 = 不限制
    pub stay_awake: bool,
    pub turn_screen_off: bool,
    pub always_on_top: bool,
    pub no_audio: bool,
    pub fullscreen: bool,
    pub borderless: bool,
    pub show_touches: bool,
    pub record_path: String,
    pub shortcut_mod: String,
}

impl Default for ScrcpyConfig {
    fn default() -> Self {
        Self {
            max_size: 1280,
            video_bit_rate: "8M".to_string(),
            max_fps: 60,
            stay_awake: true,
            turn_screen_off: false,
            always_on_top: false,
            no_audio: false,
            fullscreen: false,
            borderless: false,
            show_touches: false,
            record_path: String::new(),
            shortcut_mod: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActiveMirrorSession {
    pub serial: String,
    pub pid: u32,
}

#[derive(Default)]
pub struct ScrcpyManager {
    processes: HashMap<String, tokio::process::Child>,
}

pub type SharedScrcpy = Arc<Mutex<ScrcpyManager>>;

pub fn scrcpy_binary_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "scrcpy.exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "scrcpy"
    }
}

pub fn managed_scrcpy_dir() -> Result<PathBuf, String> {
    Ok(app_data_dir()?.join("scrcpy"))
}

pub fn resolve_scrcpy_executable() -> (ToolSource, String) {
    if let Ok(dir) = managed_scrcpy_dir() {
        let managed = dir.join(scrcpy_binary_name());
        if managed.exists() {
            return (ToolSource::Managed, managed.to_string_lossy().to_string());
        }
    }
    (ToolSource::System, scrcpy_binary_name().to_string())
}

fn parse_scrcpy_version(text: &str) -> Option<String> {
    let first = text.lines().next()?.trim();
    if let Some(rest) = first.strip_prefix("scrcpy ") {
        let ver = rest.split_whitespace().next().unwrap_or(rest);
        Some(ver.to_string())
    } else if !first.is_empty() {
        Some(first.to_string())
    } else {
        None
    }
}

async fn probe_scrcpy_version(path: &str) -> Option<String> {
    let output = new_hidden_command(path)
        .arg("--version")
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_scrcpy_version(&text)
}

pub async fn get_scrcpy_status() -> Result<ScrcpyStatus, String> {
    let managed_dir = managed_scrcpy_dir()?;
    let managed_bin = managed_dir.join(scrcpy_binary_name());

    if managed_bin.exists() {
        let path_str = managed_bin.to_string_lossy().to_string();
        if let Some(version) = probe_scrcpy_version(&path_str).await {
            return Ok(ScrcpyStatus {
                available: true,
                source: ToolSource::Managed,
                path: Some(path_str),
                version: Some(version),
                managed_dir: managed_dir.to_string_lossy().to_string(),
            });
        }
    }

    let sys_bin = scrcpy_binary_name();
    if let Some(version) = probe_scrcpy_version(sys_bin).await {
        return Ok(ScrcpyStatus {
            available: true,
            source: ToolSource::System,
            path: Some(sys_bin.to_string()),
            version: Some(version),
            managed_dir: managed_dir.to_string_lossy().to_string(),
        });
    }

    Ok(ScrcpyStatus {
        available: false,
        source: ToolSource::None,
        path: None,
        version: None,
        managed_dir: managed_dir.to_string_lossy().to_string(),
    })
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

fn asset_matches_platform(name: &str) -> bool {
    let lower = name.to_lowercase();
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        lower.contains("win64") && lower.ends_with(".zip")
    }
    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    {
        lower.contains("win32") && lower.ends_with(".zip")
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        (lower.contains("win64") || lower.contains("arm64")) && lower.ends_with(".zip")
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        lower.contains("macos-aarch64") && (lower.ends_with(".zip") || lower.ends_with(".tar.gz"))
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        lower.contains("macos-x86_64") && (lower.ends_with(".zip") || lower.ends_with(".tar.gz"))
    }
    #[cfg(target_os = "linux")]
    {
        lower.contains("linux-x86_64") && (lower.ends_with(".zip") || lower.ends_with(".tar.gz"))
    }
}

pub async fn fetch_latest_scrcpy_asset() -> Result<(String, String), String> {
    let client = build_http_client()?;

    let release: GithubRelease = client
        .get("https://api.github.com/repos/Genymobile/scrcpy/releases/latest")
        .send()
        .await
        .map_err(|e| format!("查询 GitHub 最新 scrcpy 版本失败: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub API 返回错误: {e}"))?
        .json()
        .await
        .map_err(|e| format!("解析 GitHub Release JSON 失败: {e}"))?;

    let asset = release
        .assets
        .into_iter()
        .find(|a| asset_matches_platform(&a.name))
        .ok_or_else(|| format!("未在 {} 中找到适配当前系统的安装包", release.tag_name))?;

    Ok((release.tag_name, asset.browser_download_url))
}

pub async fn update_scrcpy(
    source_url: Option<String>,
    manager: SharedScrcpy,
    progress_tx: UnboundedSender<DownloadProgress>,
) -> Result<ScrcpyStatus, String> {
    let raw_url = match source_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        Some(custom) => custom,
        None => {
            send_progress(
                &progress_tx,
                DownloadStage::Downloading,
                0,
                None,
                "正在获取 scrcpy 最新版本",
            );
            let (tag, dl_url) = fetch_latest_scrcpy_asset().await?;
            send_progress(
                &progress_tx,
                DownloadStage::Downloading,
                0,
                None,
                format!("发现版本 {tag}，准备下载"),
            );
            dl_url
        }
    };

    let url = validate_download_url(&raw_url, true).inspect_err(|err| {
        send_progress(&progress_tx, DownloadStage::Error, 0, None, err);
    })?;

    let managed_dir = managed_scrcpy_dir()?;
    let parent_dir = managed_dir
        .parent()
        .ok_or_else(|| "无效的数据目录".to_string())?
        .to_path_buf();
    tokio::fs::create_dir_all(&parent_dir)
        .await
        .map_err(|e| format!("创建目录失败: {e}"))?;

    let client = build_http_client()?;
    let zip_path = parent_dir.join("scrcpy-download.zip");
    let (downloaded, total) =
        download_to_file(&client, &url, &zip_path, "scrcpy", &progress_tx).await?;

    send_progress(
        &progress_tx,
        DownloadStage::Extracting,
        downloaded,
        total,
        "正在停止运行中的投屏会话并解压 scrcpy",
    );

    kill_all_sessions(&manager);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    let target_dir = managed_dir.clone();
    let zip_path_clone = zip_path.clone();
    let extract_res = tokio::task::spawn_blocking(move || {
        extract_zip_strip_prefix(&zip_path_clone, &target_dir, None)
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
        "scrcpy 安装/更新完成",
    );
    get_scrcpy_status().await
}

pub fn start_mirror(
    manager: &SharedScrcpy,
    serial: &str,
    device_label: Option<&str>,
    config: &ScrcpyConfig,
) -> Result<ActiveMirrorSession, String> {
    let (_, scrcpy_path) = resolve_scrcpy_executable();
    let (_, adb_path) = resolve_adb_executable();

    let mut cmd = new_hidden_command(&scrcpy_path);
    cmd.arg("-s").arg(serial);
    // 确保 scrcpy 与本工具使用同一个 adb 可执行文件，避免端口/版本冲突
    if adb_path != "adb" && adb_path != "adb.exe" {
        cmd.env("ADB", &adb_path);
    }

    if config.max_size > 0 {
        cmd.arg("--max-size").arg(config.max_size.to_string());
    }
    let br = config.video_bit_rate.trim();
    if !br.is_empty() {
        cmd.arg("--video-bit-rate").arg(br);
    }
    if config.max_fps > 0 {
        cmd.arg("--max-fps").arg(config.max_fps.to_string());
    }
    if config.stay_awake {
        cmd.arg("--stay-awake");
    }
    if config.turn_screen_off {
        cmd.arg("--turn-screen-off");
    }
    if config.always_on_top {
        cmd.arg("--always-on-top");
    }
    if config.no_audio {
        cmd.arg("--no-audio");
    }
    if config.fullscreen {
        cmd.arg("--fullscreen");
    }
    if config.borderless {
        cmd.arg("--window-borderless");
    }
    if config.show_touches {
        cmd.arg("--show-touches");
    }
    let rec = config.record_path.trim();
    if !rec.is_empty() {
        cmd.arg("--record").arg(rec);
    }
    let shortcut_mod = config.shortcut_mod.trim();
    if !shortcut_mod.is_empty() {
        cmd.arg(format!("--shortcut-mod={shortcut_mod}"));
    }
    let title = match device_label {
        Some(lbl) if !lbl.is_empty() => format!("scrcpy - {lbl} ({serial})"),
        _ => format!("scrcpy - {serial}"),
    };
    cmd.arg("--window-title").arg(title);

    let child = cmd
        .spawn()
        .map_err(|e| format!("启动 scrcpy 失败（请先在侧边栏「scrcpy 管理」中安装）: {e}"))?;
    let pid = child.id().unwrap_or(0);

    let mut guard = manager.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut old) = guard.processes.insert(serial.to_string(), child) {
        let _ = old.start_kill();
    }

    Ok(ActiveMirrorSession {
        serial: serial.to_string(),
        pid,
    })
}

pub fn stop_mirror(manager: &SharedScrcpy, serial: &str) -> bool {
    let mut guard = manager.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut child) = guard.processes.remove(serial) {
        let _ = child.start_kill();
        true
    } else {
        false
    }
}

pub fn poll_sessions(manager: &SharedScrcpy) -> (Vec<ActiveMirrorSession>, Vec<String>) {
    let mut guard = manager.lock().unwrap_or_else(|e| e.into_inner());
    let mut finished = Vec::new();
    let mut active = Vec::new();

    for (serial, child) in guard.processes.iter_mut() {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => finished.push(serial.clone()),
            Ok(None) => active.push(ActiveMirrorSession {
                serial: serial.clone(),
                pid: child.id().unwrap_or(0),
            }),
        }
    }
    for s in &finished {
        guard.processes.remove(s);
    }
    active.sort_by(|a, b| a.serial.cmp(&b.serial));
    (active, finished)
}

pub fn kill_all_sessions(manager: &SharedScrcpy) {
    let mut guard = manager.lock().unwrap_or_else(|e| e.into_inner());
    for (_, mut child) in guard.processes.drain() {
        let _ = child.start_kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_scrcpy_version_extracts_semver() {
        assert_eq!(
            parse_scrcpy_version("scrcpy 3.1 <https://github.com/Genymobile/scrcpy>"),
            Some("3.1".to_string())
        );
    }

    #[test]
    fn default_shortcut_mod_is_empty() {
        assert!(ScrcpyConfig::default().shortcut_mod.is_empty());
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    #[test]
    fn asset_matches_windows_x64_zip() {
        assert!(asset_matches_platform("scrcpy-win64-v3.1.zip"));
        assert!(!asset_matches_platform("scrcpy-win32-v3.1.zip"));
        assert!(!asset_matches_platform("scrcpy-linux-x86_64-v3.1.tar.gz"));
    }
}
