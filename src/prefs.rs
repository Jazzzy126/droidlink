use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_ZOOM: u16 = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppPrefs {
    pub appearance: String,
    pub accent_color: String,
    pub radius_style: String,
    pub rail_expanded: bool,
    pub ui_zoom: u16,
    pub list_collapsed: bool,
    pub inspector_open: bool,
    pub reduced_motion: bool,
    pub scrcpy_shortcut_mod: String,
    pub mirror_hotkeys_enabled: bool,
    pub mirror_toolbar_enabled: bool,
    pub screenshot_save_file: bool,
    pub screenshot_copy_clipboard: bool,
    pub screenshot_dir: String,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            appearance: "system".to_string(),
            accent_color: "blue".to_string(),
            radius_style: "default".to_string(),
            rail_expanded: false,
            ui_zoom: DEFAULT_ZOOM,
            list_collapsed: false,
            inspector_open: true,
            reduced_motion: false,
            scrcpy_shortcut_mod: String::new(),
            mirror_hotkeys_enabled: true,
            mirror_toolbar_enabled: true,
            screenshot_save_file: true,
            screenshot_copy_clipboard: true,
            screenshot_dir: String::new(),
        }
    }
}

fn prefs_path() -> Result<PathBuf, String> {
    Ok(crate::adb::app_data_dir()?.join("prefs.json"))
}

pub fn load_prefs() -> AppPrefs {
    let Ok(path) = prefs_path() else {
        return AppPrefs::default();
    };
    let Ok(content) = std::fs::read_to_string(path) else {
        return AppPrefs::default();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

pub fn save_prefs(prefs: &AppPrefs) {
    let Ok(path) = prefs_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_string_pretty(prefs) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &json).is_ok() {
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::write(&path, json);
        }
    } else {
        let _ = std::fs::write(&path, json);
    }
}

pub fn update_prefs(f: impl FnOnce(&mut AppPrefs)) {
    let mut prefs = load_prefs();
    f(&mut prefs);
    save_prefs(&prefs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_prefs_match_wake_spec() {
        let p = AppPrefs::default();
        assert_eq!(p.appearance, "system");
        assert_eq!(p.accent_color, "blue");
        assert_eq!(p.radius_style, "default");
        assert!(!p.rail_expanded);
        assert_eq!(p.ui_zoom, 100);
        assert!(!p.list_collapsed);
        assert!(p.inspector_open);
        assert!(!p.reduced_motion);
        assert!(p.scrcpy_shortcut_mod.is_empty());
        assert!(p.mirror_hotkeys_enabled);
        assert!(p.mirror_toolbar_enabled);
        assert!(p.screenshot_save_file);
        assert!(p.screenshot_copy_clipboard);
        assert!(p.screenshot_dir.is_empty());
    }

    #[test]
    fn deserialize_partial_json_uses_defaults() {
        let p: AppPrefs = serde_json::from_str(r#"{"appearance":"dark"}"#).unwrap();
        assert_eq!(p.appearance, "dark");
        assert_eq!(p.accent_color, "blue");
        assert_eq!(p.radius_style, "default");
        assert!(!p.rail_expanded);
        assert_eq!(p.ui_zoom, 100);
        assert!(!p.list_collapsed);
        assert!(p.inspector_open);
        assert!(!p.reduced_motion);
        assert!(p.scrcpy_shortcut_mod.is_empty());
        assert!(p.mirror_hotkeys_enabled);
        assert!(p.mirror_toolbar_enabled);
        assert!(p.screenshot_save_file);
        assert!(p.screenshot_copy_clipboard);
        assert!(p.screenshot_dir.is_empty());
    }
}
