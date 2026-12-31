pub(super) fn parent_remote_dir(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "/" {
        return "/".to_string();
    }
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(idx) => trimmed[..idx].to_string(),
        None => "/".to_string(),
    }
}

pub(super) fn fmt_kb(kb: Option<u64>) -> String {
    match kb {
        Some(v) if v >= 1024 * 1024 => format!("{:.2} GB", v as f64 / (1024.0 * 1024.0)),
        Some(v) if v >= 1024 => format!("{:.1} MB", v as f64 / 1024.0),
        Some(v) => format!("{v} KB"),
        None => "-".to_string(),
    }
}

pub(super) fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub(super) fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days} 天 {hours} 小时 {mins} 分")
    } else if hours > 0 {
        format!("{hours} 小时 {mins} 分")
    } else {
        format!("{mins} 分")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_remote_dir_handles_root_and_nested() {
        assert_eq!(parent_remote_dir("/"), "/");
        assert_eq!(parent_remote_dir("/sdcard"), "/");
        assert_eq!(parent_remote_dir("/sdcard/DCIM/"), "/sdcard");
    }

    #[test]
    fn fmt_kb_and_bytes_format_units() {
        assert_eq!(fmt_kb(None), "-");
        assert_eq!(fmt_kb(Some(512)), "512 KB");
        assert_eq!(fmt_kb(Some(2048)), "2.0 MB");
        assert_eq!(fmt_bytes(500), "500 B");
        assert_eq!(fmt_bytes(1024 * 1024 * 2), "2.0 MB");
    }

    #[test]
    fn format_uptime_formats_days_hours_mins() {
        assert_eq!(format_uptime(120), "2 分");
        assert_eq!(format_uptime(3660), "1 小时 1 分");
        assert_eq!(format_uptime(90060), "1 天 1 小时 1 分");
    }
}
