use crate::adb::{CommandResult, app_data_dir, new_hidden_command, resolve_adb_executable};
use crate::mirror_hotkeys::MirrorHotkeyAction;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Binder transaction code for `SYSPROPS_TRANSACTION` (`IBinder.SYSPROPS_TRANSACTION`),
/// used to ask `activity` service to reload system properties like `debug.layout`.
const SYSPROPS_TRANSACTION: &str = "1599295570";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugToggleKey {
    LayoutBounds,
    PointerLocation,
    ShowTouches,
    DarkMode,
    AnimationScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceAction {
    ForegroundActivity,
    Wakeup,
    Sleep,
    KeyHome,
    KeyBack,
    Reboot,
}

#[derive(Debug, Clone)]
pub struct DeviceDetails {
    pub brand: String,
    pub model: String,
    pub device_codename: String,
    pub os_version: Option<String>,
    pub soc: String,
    pub cpu_cores: Option<u32>,
    pub android_version: String,
    pub sdk_version: String,
    pub security_patch: String,
    pub build_id: String,
    pub build_type: String,
    pub fingerprint: String,
    pub locale_timezone: String,
    pub kernel_version: String,
    pub uptime_seconds: Option<u64>,
    pub selinux: String,
    pub bootloader_state: String,
    pub ab_slot: String,
    pub treble_vndk: String,
    pub rooted: bool,
    pub abi: String,
    pub abi_list: String,
    pub opengles_version: Option<String>,
    pub baseband: Option<String>,
    pub resolution: String,
    pub density: String,
    pub refresh_rate: Option<f32>,
    pub battery_level: Option<u8>,
    pub battery_charge_type: String,
    pub battery_temp_c: Option<f32>,
    pub battery_voltage_mv: Option<u32>,
    pub battery_health: String,
    pub ram_total_kb: Option<u64>,
    pub ram_available_kb: Option<u64>,
    pub storage_total_kb: Option<u64>,
    pub storage_used_kb: Option<u64>,
    pub storage_avail_kb: Option<u64>,
    pub wifi_ip: Option<String>,
    pub wifi_ssid: Option<String>,
    pub wifi_rssi: Option<i32>,
    pub wifi_link_speed_mbps: Option<u32>,
    pub operator: Option<String>,
    pub hardware_serial: String,
}

#[derive(Debug, Clone, Default)]
pub struct DebugToggleState {
    pub layout_bounds: bool,
    pub pointer_location: bool,
    pub show_touches: bool,
    pub dark_mode: bool,
    pub animation_scale: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub permissions: String,
    pub modified: String,
}

async fn run_adb_shell(adb_path: &str, serial: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = new_hidden_command(adb_path);
    cmd.arg("-s").arg(serial).arg("shell").args(args);
    let output = cmd
        .output()
        .await
        .map_err(|e| format!("执行 adb shell 失败: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() && stdout.is_empty() {
        return Err(if stderr.is_empty() {
            "adb shell 命令执行失败".to_string()
        } else {
            stderr
        });
    }
    Ok(stdout)
}

fn parse_sections(output: &str) -> HashMap<String, String> {
    const PREFIX: &str = "===QL_SEC:";
    const SUFFIX: &str = "===";
    let mut sections = HashMap::new();
    let mut current_key: Option<String> = None;
    let mut current_buf = String::new();

    for line in output.lines() {
        if let Some(rest) = line.trim().strip_prefix(PREFIX)
            && let Some(key) = rest.strip_suffix(SUFFIX)
        {
            if let Some(prev) = current_key.replace(key.to_string()) {
                sections.insert(prev, current_buf.trim().to_string());
                current_buf.clear();
            }
            continue;
        }
        if current_key.is_some() {
            current_buf.push_str(line);
            current_buf.push('\n');
        }
    }
    if let Some(last) = current_key {
        sections.insert(last, current_buf.trim().to_string());
    }
    sections
}

fn parse_prop_value(props: &str, key: &str) -> Option<String> {
    let prefix = format!("[{key}]: [");
    for line in props.lines() {
        if let Some(rest) = line.strip_prefix(&prefix)
            && let Some(val) = rest.strip_suffix(']')
        {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn parse_wm_value(output: &str, label: &str) -> String {
    let mut override_val: Option<String> = None;
    let mut physical_val: Option<String> = None;
    for line in output.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix(&format!("Override {label}:")) {
            override_val = Some(v.trim().to_string());
        } else if let Some(v) = l.strip_prefix(&format!("Physical {label}:")) {
            physical_val = Some(v.trim().to_string());
        }
    }
    match (override_val, physical_val) {
        (Some(o), Some(p)) if o != p => format!("{o} (物理: {p})"),
        (Some(o), _) => o,
        (_, Some(p)) => p,
        _ => "-".to_string(),
    }
}

struct BatteryInfo {
    level: Option<u8>,
    charge_type: String,
    temp_c: Option<f32>,
    voltage_mv: Option<u32>,
    health: String,
}

fn parse_battery(output: &str) -> BatteryInfo {
    let mut level: Option<u8> = None;
    let mut charge_type = "未充电".to_string();
    let mut temp_c: Option<f32> = None;
    let mut voltage_mv: Option<u32> = None;
    let mut health = "-".to_string();

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(v) = trimmed.strip_prefix("level:") {
            level = v.trim().parse::<u8>().ok();
        } else if let Some(v) = trimmed.strip_prefix("AC powered:") {
            if v.trim() == "true" {
                charge_type = "AC 充电".to_string();
            }
        } else if let Some(v) = trimmed.strip_prefix("USB powered:") {
            if v.trim() == "true" && charge_type == "未充电" {
                charge_type = "USB 充电".to_string();
            }
        } else if let Some(v) = trimmed.strip_prefix("Wireless powered:") {
            if v.trim() == "true" && charge_type == "未充电" {
                charge_type = "无线充电".to_string();
            }
        } else if let Some(v) = trimmed.strip_prefix("temperature:") {
            if let Ok(raw) = v.trim().parse::<f32>() {
                // Android reports battery temperature in tenths of a degree Celsius.
                temp_c = Some(raw.round() / 10.0);
            }
        } else if let Some(v) = trimmed.strip_prefix("voltage:") {
            if let Ok(raw) = v.trim().parse::<u32>() {
                voltage_mv = Some(if raw > 100_000 { raw / 1000 } else { raw });
            }
        } else if let Some(v) = trimmed.strip_prefix("health:") {
            health = match v.trim() {
                "2" => "良好",
                "3" => "过热",
                "4" => "损坏",
                "5" => "过压",
                "6" => "未知故障",
                "7" => "过冷",
                _ => "-",
            }
            .to_string();
        }
    }

    BatteryInfo {
        level,
        charge_type,
        temp_c,
        voltage_mv,
        health,
    }
}

fn parse_meminfo(output: &str) -> (Option<u64>, Option<u64>) {
    let mut total: Option<u64> = None;
    let mut available: Option<u64> = None;
    let mut free: Option<u64> = None;

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("MemTotal:") {
            total = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        } else if let Some(rest) = trimmed.strip_prefix("MemAvailable:") {
            available = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        } else if let Some(rest) = trimmed.strip_prefix("MemFree:") {
            free = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        }
    }

    (total, available.or(free))
}

fn parse_df_data(output: &str) -> (Option<u64>, Option<u64>, Option<u64>) {
    let mut last_line: Option<&str> = None;
    for line in output.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with("Filesystem") {
            last_line = Some(trimmed);
        }
    }
    let Some(line) = last_line else {
        return (None, None, None);
    };
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() >= 4 {
        let total = cols[1].parse::<u64>().ok();
        let used = cols[2].parse::<u64>().ok();
        let avail = cols[3].parse::<u64>().ok();
        return (total, used, avail);
    }
    (None, None, None)
}

fn parse_uptime(output: &str) -> Option<u64> {
    let first = output.split_whitespace().next()?;
    first.parse::<f64>().ok().map(|v| v.max(0.0) as u64)
}

fn parse_wifi_status(cmd_out: &str) -> (Option<String>, Option<i32>) {
    let mut ssid: Option<String> = None;
    let mut rssi: Option<i32> = None;

    for line in cmd_out.lines() {
        if ssid.is_none()
            && let Some(idx) = line.find("SSID:")
        {
            let after = line[idx + 5..].trim();
            let raw = if let Some(stripped) = after.strip_prefix('"') {
                stripped.split('"').next().unwrap_or("")
            } else {
                after.split(',').next().unwrap_or(after).trim()
            };
            if !raw.is_empty() && raw != "<unknown ssid>" && raw != "null" {
                ssid = Some(raw.to_string());
            }
        }
        if rssi.is_none()
            && let Some(idx) = line.find("RSSI:")
        {
            let after = line[idx + 5..].trim();
            let token = after
                .split(|c: char| c.is_whitespace() || c == ',')
                .next()
                .unwrap_or("");
            if let Ok(val) = token.parse::<i32>()
                && val > -127
                && val < 0
            {
                rssi = Some(val);
            }
        }
    }

    (ssid, rssi)
}

fn parse_refresh_rate(peak_out: &str, display_out: &str) -> Option<f32> {
    for line in display_out.lines() {
        let trimmed = line.trim();
        if (trimmed.contains("mActiveMode")
            || trimmed.contains("renderFrameRate")
            || trimmed.contains("fps="))
            && let Some(idx) = trimmed.find("fps=")
        {
            let after = &trimmed[idx + 4..];
            let num_str: String = after
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if let Ok(fps) = num_str.parse::<f32>()
                && (30.0..=240.0).contains(&fps)
            {
                return Some(fps);
            }
        }
    }
    if let Ok(peak) = peak_out.trim().parse::<f32>()
        && (30.0..=240.0).contains(&peak)
    {
        return Some(peak);
    }
    None
}

fn parse_wifi_ip(route_out: &str, addr_out: &str) -> Option<String> {
    for line in route_out.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if let Some(pos) = parts.iter().position(|&p| p == "src")
            && let Some(ip) = parts.get(pos + 1)
            && ip.contains('.')
        {
            return Some((*ip).to_string());
        }
    }
    for line in addr_out.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("inet ")
            && let Some(ip_cidr) = rest.split_whitespace().next()
        {
            let ip = ip_cidr.split('/').next().unwrap_or(ip_cidr);
            if ip != "127.0.0.1" {
                return Some(ip.to_string());
            }
        }
    }
    None
}

fn parse_os_version(props: &str) -> Option<String> {
    if let Some(v) = parse_prop_value(props, "ro.mi.os.version.name") {
        let inc = parse_prop_value(props, "ro.mi.os.version.incremental");
        return Some(match inc {
            Some(i) if !i.is_empty() => format!("HyperOS {v} ({i})"),
            _ => format!("HyperOS {v}"),
        });
    }
    if let Some(v) = parse_prop_value(props, "ro.miui.ui.version.name") {
        let inc = parse_prop_value(props, "ro.build.version.incremental");
        return Some(match inc {
            Some(i) if !i.is_empty() => format!("MIUI {v} ({i})"),
            _ => format!("MIUI {v}"),
        });
    }
    if let Some(v) = parse_prop_value(props, "ro.build.version.oneui") {
        let formatted = if let Ok(num) = v.parse::<u32>() {
            format!("{}.{}", num / 10000, (num % 10000) / 100)
        } else {
            v
        };
        return Some(format!("One UI {formatted}"));
    }
    if let Some(v) = parse_prop_value(props, "ro.build.version.oplusrom")
        .or_else(|| parse_prop_value(props, "ro.build.version.opporom"))
    {
        return Some(format!("ColorOS {v}"));
    }
    if let Some(v) = parse_prop_value(props, "ro.vivo.os.build.display.id")
        .or_else(|| parse_prop_value(props, "ro.vivo.os.version"))
    {
        return Some(format!("OriginOS / FuntouchOS {v}"));
    }
    if let Some(v) = parse_prop_value(props, "ro.build.version.magic") {
        return Some(format!("MagicOS {v}"));
    }
    if let Some(v) = parse_prop_value(props, "hw_sc.build.platform.version") {
        return Some(format!("HarmonyOS {v}"));
    }
    if let Some(v) = parse_prop_value(props, "ro.build.version.emui") {
        return Some(v);
    }
    if let Some(v) = parse_prop_value(props, "ro.build.display.id")
        && v.to_lowercase().contains("flyme")
    {
        return Some(v);
    }
    if let Some(v) = parse_prop_value(props, "ro.lineage.version") {
        return Some(format!("LineageOS {v}"));
    }
    None
}

fn parse_opengles_version(raw: &str) -> Option<String> {
    let val = raw.trim().parse::<u32>().ok()?;
    let major = val >> 16;
    let minor = val & 0xFFFF;
    if major == 0 {
        return None;
    }
    Some(format!("{major}.{minor}"))
}

fn parse_bootloader_state(props: &str) -> String {
    let vbs = parse_prop_value(props, "ro.boot.verifiedbootstate");
    let locked = parse_prop_value(props, "ro.boot.flash.locked");
    let lock_label = match (locked.as_deref(), vbs.as_deref()) {
        (Some("1"), _) | (_, Some("green")) => "已锁定",
        (Some("0"), _) | (_, Some("orange")) => "已解锁",
        (_, Some("yellow")) => "已锁定 (自定义密钥)",
        _ => "未知",
    };
    match vbs {
        Some(state) if !state.is_empty() => format!("{lock_label} ({state})"),
        _ => lock_label.to_string(),
    }
}

fn parse_ab_slot(props: &str) -> String {
    let ab = parse_prop_value(props, "ro.build.ab_update");
    let slot = parse_prop_value(props, "ro.boot.slot_suffix");
    match (ab.as_deref(), slot) {
        (Some("true"), Some(s)) if !s.is_empty() => {
            format!("A/B (槽位 {})", s.trim_start_matches('_').to_uppercase())
        }
        (Some("true"), _) => "A/B".to_string(),
        (_, Some(s)) if !s.is_empty() => {
            format!("槽位 {}", s.trim_start_matches('_').to_uppercase())
        }
        _ => "A-only".to_string(),
    }
}

fn parse_wifi_link_speed(out: &str) -> Option<u32> {
    for line in out.lines() {
        if let Some(idx) = line.find("Link speed:") {
            let rest = line[idx + "Link speed:".len()..].trim();
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(mbps) = digits.parse::<u32>() {
                return Some(mbps);
            }
        }
    }
    None
}

pub async fn get_device_details(serial: String) -> Result<DeviceDetails, String> {
    let (_, adb_path) = resolve_adb_executable();
    // Batch lightweight commands into a single shell call to avoid spawning extra adb processes on Windows.
    let batch_script = "\
echo ===QL_SEC:size===; wm size; \
echo ===QL_SEC:density===; wm density; \
echo ===QL_SEC:mem===; cat /proc/meminfo; \
echo ===QL_SEC:df===; df -k /data; \
echo ===QL_SEC:uname===; uname -r; \
echo ===QL_SEC:uptime===; cat /proc/uptime; \
echo ===QL_SEC:selinux===; getenforce; \
echo ===QL_SEC:nproc===; nproc; \
echo ===QL_SEC:su===; command -v su 2>/dev/null || true; \
echo ===QL_SEC:route===; ip route; \
echo ===QL_SEC:addr===; ip -f inet addr show wlan0; \
echo ===QL_SEC:peak_fps===; settings get system peak_refresh_rate";

    let batch_args = [batch_script];
    let (batch_res, props_res, battery_res, wifi_res, display_res) = tokio::join!(
        run_adb_shell(&adb_path, &serial, &batch_args),
        run_adb_shell(&adb_path, &serial, &["getprop"]),
        run_adb_shell(&adb_path, &serial, &["dumpsys", "battery"]),
        run_adb_shell(&adb_path, &serial, &["cmd", "wifi", "status"]),
        run_adb_shell(&adb_path, &serial, &["dumpsys", "display"]),
    );

    let sections = parse_sections(&batch_res.unwrap_or_default());
    let get_sec = |k: &str| sections.get(k).map(String::as_str).unwrap_or("");

    let props = props_res.unwrap_or_default();
    let battery_out = battery_res.unwrap_or_default();
    let wifi_out = wifi_res.unwrap_or_default();
    let display_out = display_res.unwrap_or_default();

    let battery = parse_battery(&battery_out);
    let (ram_total_kb, ram_available_kb) = parse_meminfo(get_sec("mem"));
    let (storage_total_kb, storage_used_kb, storage_avail_kb) = parse_df_data(get_sec("df"));
    let (wifi_ssid, wifi_rssi) = parse_wifi_status(&wifi_out);
    let wifi_link_speed_mbps = parse_wifi_link_speed(&wifi_out);

    let abi = parse_prop_value(&props, "ro.product.cpu.abi").unwrap_or_else(|| "-".into());
    let abi_list =
        parse_prop_value(&props, "ro.product.cpu.abilist").unwrap_or_else(|| abi.clone());
    let soc = parse_prop_value(&props, "ro.soc.model")
        .or_else(|| parse_prop_value(&props, "ro.hardware.chipname"))
        .or_else(|| parse_prop_value(&props, "ro.board.platform"))
        .or_else(|| parse_prop_value(&props, "ro.hardware"))
        .unwrap_or_else(|| "-".into());
    let cpu_cores = get_sec("nproc").trim().parse::<u32>().ok().filter(|&n| n > 0);
    let rooted = !get_sec("su").trim().is_empty();
    let uname_out = get_sec("uname");
    let selinux_out = get_sec("selinux");

    let locale = parse_prop_value(&props, "persist.sys.locale")
        .or_else(|| parse_prop_value(&props, "ro.product.locale"));
    let tz = parse_prop_value(&props, "persist.sys.timezone");
    let locale_timezone = match (locale, tz) {
        (Some(l), Some(t)) => format!("{l} · {t}"),
        (Some(l), None) => l,
        (None, Some(t)) => t,
        (None, None) => "-".into(),
    };

    let treble = parse_prop_value(&props, "ro.treble.enabled").as_deref() == Some("true");
    let vndk = parse_prop_value(&props, "ro.vndk.version");
    let treble_vndk = match (treble, vndk) {
        (true, Some(v)) if !v.is_empty() => format!("支持 · VNDK {v}"),
        (true, _) => "支持".into(),
        (false, Some(v)) if !v.is_empty() => format!("不支持 · VNDK {v}"),
        (false, _) => "不支持".into(),
    };

    let opengles_version =
        parse_prop_value(&props, "ro.opengles.version").and_then(|v| parse_opengles_version(&v));
    let baseband = parse_prop_value(&props, "gsm.version.baseband")
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());
    let operator = parse_prop_value(&props, "gsm.operator.alpha")
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .filter(|s| !s.is_empty());

    Ok(DeviceDetails {
        brand: parse_prop_value(&props, "ro.product.brand").unwrap_or_else(|| "-".into()),
        model: parse_prop_value(&props, "ro.product.model").unwrap_or_else(|| "-".into()),
        device_codename: parse_prop_value(&props, "ro.product.device")
            .unwrap_or_else(|| "-".into()),
        os_version: parse_os_version(&props),
        soc,
        cpu_cores,
        android_version: parse_prop_value(&props, "ro.build.version.release")
            .unwrap_or_else(|| "-".into()),
        sdk_version: parse_prop_value(&props, "ro.build.version.sdk").unwrap_or_else(|| "-".into()),
        security_patch: parse_prop_value(&props, "ro.build.version.security_patch")
            .unwrap_or_else(|| "-".into()),
        build_id: parse_prop_value(&props, "ro.build.display.id")
            .or_else(|| parse_prop_value(&props, "ro.build.id"))
            .unwrap_or_else(|| "-".into()),
        build_type: parse_prop_value(&props, "ro.build.type").unwrap_or_else(|| "-".into()),
        fingerprint: parse_prop_value(&props, "ro.build.fingerprint").unwrap_or_else(|| "-".into()),
        locale_timezone,
        kernel_version: if uname_out.is_empty() {
            "-".into()
        } else {
            uname_out.to_string()
        },
        uptime_seconds: parse_uptime(get_sec("uptime")),
        selinux: if selinux_out.is_empty() {
            "-".into()
        } else {
            selinux_out.to_string()
        },
        bootloader_state: parse_bootloader_state(&props),
        ab_slot: parse_ab_slot(&props),
        treble_vndk,
        rooted,
        abi,
        abi_list,
        opengles_version,
        baseband,
        resolution: parse_wm_value(get_sec("size"), "size"),
        density: parse_wm_value(get_sec("density"), "density"),
        refresh_rate: parse_refresh_rate(get_sec("peak_fps"), &display_out),
        battery_level: battery.level,
        battery_charge_type: battery.charge_type,
        battery_temp_c: battery.temp_c,
        battery_voltage_mv: battery.voltage_mv,
        battery_health: battery.health,
        ram_total_kb,
        ram_available_kb,
        storage_total_kb,
        storage_used_kb,
        storage_avail_kb,
        wifi_ip: parse_wifi_ip(get_sec("route"), get_sec("addr")),
        wifi_ssid,
        wifi_rssi,
        wifi_link_speed_mbps,
        operator,
        hardware_serial: parse_prop_value(&props, "ro.serialno").unwrap_or(serial),
    })
}

pub async fn get_debug_toggles(serial: String) -> Result<DebugToggleState, String> {
    let (_, adb_path) = resolve_adb_executable();
    let batch_script = "\
echo ===QL_SEC:layout===; getprop debug.layout; \
echo ===QL_SEC:pointer===; settings get system pointer_location; \
echo ===QL_SEC:touches===; settings get system show_touches; \
echo ===QL_SEC:night===; cmd uimode night; \
echo ===QL_SEC:anim===; settings get global window_animation_scale";

    let out = run_adb_shell(&adb_path, &serial, &[batch_script]).await?;
    let sections = parse_sections(&out);
    let get_sec = |k: &str| sections.get(k).map(String::as_str).unwrap_or("");

    let anim_raw = get_sec("anim");
    let anim_clean = if anim_raw == "null" || anim_raw.is_empty() {
        "1.0".to_string()
    } else {
        anim_raw.to_string()
    };

    Ok(DebugToggleState {
        layout_bounds: get_sec("layout").eq_ignore_ascii_case("true"),
        pointer_location: get_sec("pointer").trim() == "1",
        show_touches: get_sec("touches").trim() == "1",
        dark_mode: get_sec("night").to_lowercase().contains("yes"),
        animation_scale: anim_clean,
    })
}

pub async fn set_debug_toggle(
    serial: String,
    key: DebugToggleKey,
    value: String,
) -> Result<CommandResult, String> {
    let (_, adb_path) = resolve_adb_executable();

    let msg = match key {
        DebugToggleKey::LayoutBounds => {
            let enabled = value == "true" || value == "1";
            run_adb_shell(
                &adb_path,
                &serial,
                &[
                    "setprop",
                    "debug.layout",
                    if enabled { "true" } else { "false" },
                ],
            )
            .await?;
            let _ = run_adb_shell(
                &adb_path,
                &serial,
                &["service", "call", "activity", SYSPROPS_TRANSACTION],
            )
            .await;
            if enabled {
                "已开启布局边界（部分页面需重新绘制生效）"
            } else {
                "已关闭布局边界"
            }
        }
        DebugToggleKey::PointerLocation => {
            let v = if value == "true" || value == "1" {
                "1"
            } else {
                "0"
            };
            run_adb_shell(
                &adb_path,
                &serial,
                &["settings", "put", "system", "pointer_location", v],
            )
            .await?;
            if v == "1" {
                "已开启指针位置"
            } else {
                "已关闭指针位置"
            }
        }
        DebugToggleKey::ShowTouches => {
            let v = if value == "true" || value == "1" {
                "1"
            } else {
                "0"
            };
            run_adb_shell(
                &adb_path,
                &serial,
                &["settings", "put", "system", "show_touches", v],
            )
            .await?;
            if v == "1" {
                "已开启显示触摸点"
            } else {
                "已关闭显示触摸点"
            }
        }
        DebugToggleKey::DarkMode => {
            let mode = if value == "true" || value == "1" {
                "yes"
            } else {
                "no"
            };
            run_adb_shell(&adb_path, &serial, &["cmd", "uimode", "night", mode]).await?;
            if mode == "yes" {
                "已切换为深色模式"
            } else {
                "已切换为浅色模式"
            }
        }
        DebugToggleKey::AnimationScale => {
            let scale = match value.as_str() {
                "0" | "0.0" => "0",
                "0.5" => "0.5",
                "1" | "1.0" => "1",
                "2" | "2.0" => "2",
                "5" | "5.0" => "5",
                _ => return Err("不支持的动画缩放比例".to_string()),
            };
            for setting in [
                "window_animation_scale",
                "transition_animation_scale",
                "animator_duration_scale",
            ] {
                run_adb_shell(
                    &adb_path,
                    &serial,
                    &["settings", "put", "global", setting, scale],
                )
                .await?;
            }
            return Ok(CommandResult {
                success: true,
                message: format!("已将系统动画缩放设为 {scale}x"),
            });
        }
    };

    Ok(CommandResult {
        success: true,
        message: msg.to_string(),
    })
}

pub async fn run_device_action(
    serial: String,
    action: DeviceAction,
) -> Result<CommandResult, String> {
    let (_, adb_path) = resolve_adb_executable();

    match action {
        DeviceAction::ForegroundActivity => {
            let out = run_adb_shell(&adb_path, &serial, &["dumpsys", "window", "displays"]).await?;
            let mut found: Option<String> = None;
            for line in out.lines() {
                let t = line.trim();
                if t.contains("mCurrentFocus=") || t.contains("mFocusedApp=") {
                    found = Some(t.to_string());
                    if t.contains("mCurrentFocus=") {
                        break;
                    }
                }
            }
            let summary =
                found.unwrap_or_else(|| "未能解析当前前台窗口（可能处于锁屏状态）".into());
            Ok(CommandResult {
                success: true,
                message: summary,
            })
        }
        DeviceAction::Wakeup => {
            run_adb_shell(&adb_path, &serial, &["input", "keyevent", "KEYCODE_WAKEUP"]).await?;
            Ok(CommandResult {
                success: true,
                message: "已发送唤醒屏幕指令".into(),
            })
        }
        DeviceAction::Sleep => {
            run_adb_shell(&adb_path, &serial, &["input", "keyevent", "KEYCODE_SLEEP"]).await?;
            Ok(CommandResult {
                success: true,
                message: "已发送息屏指令".into(),
            })
        }
        DeviceAction::KeyHome => {
            run_adb_shell(&adb_path, &serial, &["input", "keyevent", "KEYCODE_HOME"]).await?;
            Ok(CommandResult {
                success: true,
                message: "已发送 Home 键".into(),
            })
        }
        DeviceAction::KeyBack => {
            run_adb_shell(&adb_path, &serial, &["input", "keyevent", "KEYCODE_BACK"]).await?;
            Ok(CommandResult {
                success: true,
                message: "已发送返回键".into(),
            })
        }
        DeviceAction::Reboot => {
            let output = new_hidden_command(&adb_path)
                .arg("-s")
                .arg(&serial)
                .arg("reboot")
                .output()
                .await
                .map_err(|e| format!("重启设备失败: {e}"))?;
            if output.status.success() {
                Ok(CommandResult {
                    success: true,
                    message: "已发送重启设备指令".into(),
                })
            } else {
                Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
            }
        }
    }
}

pub struct ScreenshotOutput {
    pub saved_path: Option<PathBuf>,
    pub png_bytes: Option<Vec<u8>>,
}

pub fn default_screenshot_dir() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|u| u.picture_dir().map(|p| p.join("DroidLink")))
        .or_else(|| app_data_dir().ok().map(|d| d.join("screenshots")))
        .unwrap_or_else(|| PathBuf::from("screenshots"))
}

/// Howard Hinnant's civil-from-days algorithm (UTC calendar date from days since 1970-01-01).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

pub fn build_screenshot_filename(serial: &str, epoch_secs: u64) -> String {
    let sanitized: String = serial
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let days = (epoch_secs / 86_400) as i64;
    let secs_of_day = epoch_secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    format!("scrcpy_{sanitized}_{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}.png")
}

pub async fn send_mirror_keyevent(
    serial: String,
    action: MirrorHotkeyAction,
) -> Result<CommandResult, String> {
    let keycode = match action {
        MirrorHotkeyAction::Screenshot => {
            return Err("截屏操作应通过 capture_device_screenshot 执行".to_string());
        }
        MirrorHotkeyAction::Back => "KEYCODE_BACK",
        MirrorHotkeyAction::Home => "KEYCODE_HOME",
        MirrorHotkeyAction::Recents => "KEYCODE_APP_SWITCH",
        MirrorHotkeyAction::Power => "KEYCODE_POWER",
        MirrorHotkeyAction::Sleep => "KEYCODE_SLEEP",
        MirrorHotkeyAction::VolumeUp => "KEYCODE_VOLUME_UP",
        MirrorHotkeyAction::VolumeDown => "KEYCODE_VOLUME_DOWN",
        MirrorHotkeyAction::VolumeMute => "KEYCODE_VOLUME_MUTE",
    };
    let (_, adb_path) = resolve_adb_executable();
    run_adb_shell(&adb_path, &serial, &["input", "keyevent", keycode]).await?;
    Ok(CommandResult {
        success: true,
        message: format!("已发送：{}", action.label()),
    })
}

pub async fn capture_device_screenshot(
    serial: String,
    save_file: bool,
    copy_clipboard: bool,
    custom_dir: String,
) -> Result<ScreenshotOutput, String> {
    let (_, adb_path) = resolve_adb_executable();
    let output = new_hidden_command(&adb_path)
        .arg("-s")
        .arg(&serial)
        .arg("exec-out")
        .arg("screencap")
        .arg("-p")
        .output()
        .await
        .map_err(|e| format!("截屏命令执行失败: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "设备截屏失败".to_string()
        } else {
            format!("设备截屏失败: {stderr}")
        });
    }

    const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
    if !output.stdout.starts_with(PNG_MAGIC) {
        return Err("截屏返回数据不是有效的 PNG 图片（设备可能处于安全锁屏界面）".to_string());
    }

    let saved_path = if save_file {
        let target_dir = {
            let trimmed = custom_dir.trim();
            if trimmed.is_empty() {
                default_screenshot_dir()
            } else {
                PathBuf::from(trimmed)
            }
        };
        tokio::fs::create_dir_all(&target_dir)
            .await
            .map_err(|e| format!("创建截屏目录失败: {e}"))?;
        let epoch_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let file_path = target_dir.join(build_screenshot_filename(&serial, epoch_secs));
        tokio::fs::write(&file_path, &output.stdout)
            .await
            .map_err(|e| format!("保存截屏文件失败: {e}"))?;
        Some(file_path)
    } else {
        None
    };

    Ok(ScreenshotOutput {
        saved_path,
        png_bytes: copy_clipboard.then_some(output.stdout),
    })
}

fn quote_posix_arg(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Skip exactly `count` whitespace-delimited columns and return the remainder of the line.
/// Preserves spaces inside the trailing filename column even when earlier columns share substrings.
fn skip_columns(line: &str, count: usize) -> Option<&str> {
    let mut rest = line;
    for _ in 0..count {
        rest = rest.trim_start();
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(char::is_whitespace)?;
        rest = &rest[end..];
    }
    Some(rest.trim_start())
}

pub fn parse_ls_la(output: &str, target_dir: &str) -> Vec<RemoteFileEntry> {
    let mut entries: Vec<RemoteFileEntry> = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("total ") {
            continue;
        }
        let first_char = trimmed.chars().next().unwrap_or(' ');
        if !matches!(first_char, 'd' | '-' | 'l') {
            continue;
        }

        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 8 {
            continue;
        }

        // Treat symlinks as navigable directories so common Android links like `/sdcard` remain usable.
        let is_symlink = first_char == 'l';
        let is_dir = first_char == 'd' || is_symlink;
        let size = if is_dir {
            None
        } else {
            tokens.get(4).and_then(|s| s.parse::<u64>().ok())
        };

        let Some(name_part) = skip_columns(trimmed, 7) else {
            continue;
        };
        let raw_name = name_part.split(" -> ").next().unwrap_or(name_part).trim();
        if raw_name.is_empty() || raw_name == "." || raw_name == ".." {
            continue;
        }

        let full_path = if target_dir == "/" {
            format!("/{raw_name}")
        } else {
            format!("{target_dir}/{raw_name}")
        };

        let permissions = tokens[0].to_string();
        let modified = format!("{} {}", tokens[5], tokens[6]);

        entries.push(RemoteFileEntry {
            name: raw_name.to_string(),
            path: full_path,
            is_dir,
            size,
            permissions,
            modified,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

pub async fn list_remote_files(
    serial: String,
    path: String,
) -> Result<Vec<RemoteFileEntry>, String> {
    let (_, adb_path) = resolve_adb_executable();
    let normalized = if path.trim().is_empty() {
        "/sdcard".to_string()
    } else {
        path.trim().trim_end_matches('/').to_string()
    };
    let target = if normalized.is_empty() {
        "/"
    } else {
        &normalized
    };

    let quoted = quote_posix_arg(target);
    let out = run_adb_shell(&adb_path, &serial, &[&format!("ls -la {quoted}")]).await?;
    Ok(parse_ls_la(&out, target))
}

pub async fn push_file(
    serial: String,
    local_path: String,
    remote_dir: String,
) -> Result<CommandResult, String> {
    let (_, adb_path) = resolve_adb_executable();
    let dest = if remote_dir.trim().is_empty() {
        "/sdcard/Download/".to_string()
    } else {
        remote_dir.trim().to_string()
    };

    let output = new_hidden_command(&adb_path)
        .arg("-s")
        .arg(&serial)
        .arg("push")
        .arg(&local_path)
        .arg(&dest)
        .output()
        .await
        .map_err(|e| format!("执行 adb push 失败: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let raw = if stdout.is_empty() { stderr } else { stdout };

    Ok(CommandResult {
        success: output.status.success(),
        message: if output.status.success() {
            format!("已推送到 {dest}")
        } else if raw.is_empty() {
            "推送失败".into()
        } else {
            raw
        },
    })
}

pub async fn pull_file(
    serial: String,
    remote_path: String,
    local_path: String,
) -> Result<CommandResult, String> {
    let (_, adb_path) = resolve_adb_executable();
    let output = new_hidden_command(&adb_path)
        .arg("-s")
        .arg(&serial)
        .arg("pull")
        .arg(&remote_path)
        .arg(&local_path)
        .output()
        .await
        .map_err(|e| format!("执行 adb pull 失败: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let raw = if stdout.is_empty() { stderr } else { stdout };

    Ok(CommandResult {
        success: output.status.success(),
        message: if output.status.success() {
            format!("已下载到 {local_path}")
        } else if raw.is_empty() {
            "下载失败".into()
        } else {
            raw
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_prop_value_extracts_matching_key() {
        let props = "[ro.product.model]: [Pixel 8]\n[ro.build.version.sdk]: [35]\n";
        assert_eq!(parse_prop_value(props, "ro.product.model"), Some("Pixel 8".into()));
        assert_eq!(parse_prop_value(props, "missing"), None);
    }

    #[test]
    fn parse_wm_value_prefers_override_with_physical_hint() {
        let out = "Physical size: 1440x3120\nOverride size: 1080x2340";
        assert_eq!(parse_wm_value(out, "size"), "1080x2340 (物理: 1440x3120)");
    }

    #[test]
    fn parse_battery_converts_temp_and_voltage() {
        let out = "\
  AC powered: false
  USB powered: true
  level: 82
  voltage: 4123000
  temperature: 315
  health: 2
";
        let info = parse_battery(out);
        assert_eq!(info.level, Some(82));
        assert_eq!(info.charge_type, "USB 充电");
        assert_eq!(info.temp_c, Some(31.5));
        assert_eq!(info.voltage_mv, Some(4123));
        assert_eq!(info.health, "良好");
    }

    #[test]
    fn parse_meminfo_falls_back_to_memfree() {
        let out = "MemTotal: 8000000 kB\nMemFree: 1234567 kB\n";
        assert_eq!(parse_meminfo(out), (Some(8_000_000), Some(1_234_567)));
    }

    #[test]
    fn parse_df_data_reads_last_row() {
        let out = "Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/block/dm-5 110000 50000 60000 46% /data\n";
        assert_eq!(parse_df_data(out), (Some(110_000), Some(50_000), Some(60_000)));
    }

    #[test]
    fn parse_uptime_parses_seconds() {
        assert_eq!(parse_uptime("3661.45 7000.12"), Some(3661));
    }

    #[test]
    fn parse_wifi_status_parses_ssid_and_rssi() {
        let out = "Wifi is connected to \"My Home WiFi\"\nSSID: \"My Home WiFi\", BSSID: aa:bb, RSSI: -54, Link speed: 866Mbps";
        assert_eq!(
            parse_wifi_status(out),
            (Some("My Home WiFi".into()), Some(-54))
        );
    }

    #[test]
    fn parse_refresh_rate_reads_active_mode_or_peak() {
        assert_eq!(parse_refresh_rate("60", "mActiveMode={id=1, fps=120.0}"), Some(120.0));
        assert_eq!(parse_refresh_rate("90", ""), Some(90.0));
    }

    #[test]
    fn parse_wifi_ip_prefers_route_src() {
        assert_eq!(
            parse_wifi_ip("192.168.1.0/24 dev wlan0 proto kernel scope link src 192.168.1.42", ""),
            Some("192.168.1.42".into())
        );
    }

    #[test]
    fn quote_posix_arg_escapes_single_quotes() {
        assert_eq!(quote_posix_arg("/sdcard/a'b"), "'/sdcard/a'\\''b'");
    }

    #[test]
    fn parse_ls_la_handles_spaces_symlinks_and_duplicate_tokens() {
        let out = "\
total 12
drwxrwxrwx 2 root root 4096 2026-01-01 12:00 .
drwxrwxrwx 2 root root 4096 2026-01-01 12:00 ..
drwxrwxrwx 2 root root 4096 2026-01-01 12:00 DCIM
lrwxrwxrwx 1 root root   11 2026-01-01 12:00 sdcard -> /storage/self/primary
-rw-rw---- 1 u0_a1 media 12:00 2026-01-01 12:00 my photo 2026.jpg
";
        let entries = parse_ls_la(out, "/sdcard");
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "DCIM");
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].permissions, "drwxrwxrwx");
        assert_eq!(entries[0].modified, "2026-01-01 12:00");
        assert_eq!(entries[1].name, "sdcard");
        assert!(entries[1].is_dir);
        assert_eq!(entries[2].name, "my photo 2026.jpg");
        assert!(!entries[2].is_dir);
    }

    #[test]
    fn parse_sections_splits_by_markers() {
        let raw = "===QL_SEC:a===\nhello\n===QL_SEC:b===\nworld\n";
        let map = parse_sections(raw);
        assert_eq!(map.get("a").map(String::as_str), Some("hello"));
        assert_eq!(map.get("b").map(String::as_str), Some("world"));
    }

    #[test]
    fn build_screenshot_filename_sanitizes_serial_and_formats_utc() {
        // 1970-01-01 00:00:00 UTC
        assert_eq!(
            build_screenshot_filename("192.168.1.10:5555", 0),
            "scrcpy_192_168_1_10_5555_19700101_000000.png"
        );
        // 2026-12-30 09:38:49 UTC
        assert_eq!(
            build_screenshot_filename("emulator-5554", 1_798_623_529),
            "scrcpy_emulator-5554_20261230_093849.png"
        );
    }

    #[test]
    fn parse_os_version_detects_major_vendor_roms() {
        let hyper = "[ro.mi.os.version.name]: [OS2.0]\n[ro.mi.os.version.incremental]: [OS2.0.10.0.VNCCNXM]";
        assert_eq!(
            parse_os_version(hyper),
            Some("HyperOS OS2.0 (OS2.0.10.0.VNCCNXM)".into())
        );

        let oneui = "[ro.build.version.oneui]: [60101]";
        assert_eq!(parse_os_version(oneui), Some("One UI 6.1".into()));

        let color = "[ro.build.version.oplusrom]: [V14.0.0]";
        assert_eq!(parse_os_version(color), Some("ColorOS V14.0.0".into()));

        let lineage = "[ro.lineage.version]: [21.0-20260101-NIGHTLY]";
        assert_eq!(
            parse_os_version(lineage),
            Some("LineageOS 21.0-20260101-NIGHTLY".into())
        );

        assert_eq!(parse_os_version("[ro.product.brand]: [google]"), None);
    }

    #[test]
    fn parse_opengles_bootloader_slot_and_link_speed() {
        assert_eq!(parse_opengles_version("196610"), Some("3.2".into()));
        assert_eq!(parse_opengles_version("131072"), Some("2.0".into()));
        assert_eq!(parse_opengles_version("bad"), None);

        assert_eq!(
            parse_bootloader_state("[ro.boot.flash.locked]: [0]\n[ro.boot.verifiedbootstate]: [orange]"),
            "已解锁 (orange)"
        );
        assert_eq!(
            parse_bootloader_state("[ro.boot.flash.locked]: [1]\n[ro.boot.verifiedbootstate]: [green]"),
            "已锁定 (green)"
        );

        assert_eq!(
            parse_ab_slot("[ro.build.ab_update]: [true]\n[ro.boot.slot_suffix]: [_a]"),
            "A/B (槽位 A)"
        );
        assert_eq!(parse_ab_slot(""), "A-only");

        assert_eq!(
            parse_wifi_link_speed("Wifi is connected to \"MyNet\"\nLink speed: 866Mbps, RSSI: -52"),
            Some(866)
        );
    }
}
