#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![cfg_attr(test, allow(clippy::unwrap_used))]

mod adb;
mod app;
mod downloader;
mod fonts;
mod mdns;
mod mirror_hotkeys;
mod prefs;
mod scrcpy;
mod theme;
mod tools;
mod ui;
mod ui_zoom;

use gpui_kit::{
    AppContext as _, Bounds, KeyBinding, TaskExt as _, WindowBounds, WindowOptions,
    component::TitleBar,
    px, size,
};

fn app_keybindings() -> Vec<KeyBinding> {
    #[cfg(target_os = "macos")]
    {
        vec![
            KeyBinding::new("cmd-\\", app::ToggleRail, None),
            KeyBinding::new("alt-cmd-b", app::ToggleInspector, None),
            KeyBinding::new("cmd-k", app::OpenCommandPalette, None),
            KeyBinding::new("cmd-1", app::ShowDevices, None),
            KeyBinding::new("cmd-2", app::ShowWireless, None),
            KeyBinding::new("cmd-3", app::ShowApk, None),
            KeyBinding::new("cmd-4", app::ShowScrcpy, None),
            KeyBinding::new("cmd-r", app::RefreshCurrent, None),
            KeyBinding::new("cmd-,", app::OpenSettings, None),
            KeyBinding::new("cmd-=", app::ZoomIn, None),
            KeyBinding::new("cmd-shift-=", app::ZoomIn, None),
            KeyBinding::new("cmd--", app::ZoomOut, None),
            KeyBinding::new("cmd-0", app::ZoomReset, None),
            KeyBinding::new("escape", app::CloseOverlay, None),
        ]
    }
    #[cfg(not(target_os = "macos"))]
    {
        vec![
            KeyBinding::new("ctrl-\\", app::ToggleRail, None),
            KeyBinding::new("alt-ctrl-b", app::ToggleInspector, None),
            KeyBinding::new("ctrl-k", app::OpenCommandPalette, None),
            KeyBinding::new("ctrl-1", app::ShowDevices, None),
            KeyBinding::new("ctrl-2", app::ShowWireless, None),
            KeyBinding::new("ctrl-3", app::ShowApk, None),
            KeyBinding::new("ctrl-4", app::ShowScrcpy, None),
            KeyBinding::new("ctrl-r", app::RefreshCurrent, None),
            KeyBinding::new("ctrl-,", app::OpenSettings, None),
            KeyBinding::new("ctrl-=", app::ZoomIn, None),
            KeyBinding::new("ctrl-shift-=", app::ZoomIn, None),
            KeyBinding::new("ctrl--", app::ZoomOut, None),
            KeyBinding::new("ctrl-0", app::ZoomReset, None),
            KeyBinding::new("escape", app::CloseOverlay, None),
        ]
    }
}

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("无法初始化 Tokio 运行时");

    let rt_handle = runtime.handle().clone();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::load_embedded_fonts(cx);

            let saved = prefs::load_prefs();
            ui_zoom::init(saved.ui_zoom);
            ui::init_reduced_motion(saved.reduced_motion);
            theme::init_design_prefs(
                theme::AccentColor::parse(&saved.accent_color),
                theme::RadiusStyle::parse(&saved.radius_style),
                saved.rail_expanded,
            );
            let pref = theme::AppearancePreference::parse(&saved.appearance);
            theme::apply_appearance(pref, None, cx);

            cx.bind_keys(app_keybindings());

            let bounds = Bounds::centered(None, size(px(1280.), px(840.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(940.), px(620.))),
                ..TitleBar::window_options()
            };

            let rt = rt_handle;
            gpui_kit::open_window(options, cx, move |window, cx| {
                let entity = cx.new(|cx| app::QuickLinkApp::new(window, cx, rt));
                app::register_main_app(&entity, window, cx);
                entity
            })
            .detach_and_log_err(cx);
        });

    drop(runtime);
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_app_keybindings_parse_without_panic() {
        let bindings = super::app_keybindings();
        assert!(!bindings.is_empty());
    }
}
