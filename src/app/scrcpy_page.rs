use super::*;
use crate::mirror_hotkeys::MirrorHotkeyAction;
use crate::theme;
use crate::ui::{
    CONTENT_MAX_W, FONT_BODY, FONT_CAPTION, FONT_HEADING, RADIUS_XL, SPACE_LG, SPACE_MD,
    SPACE_SM, SPACE_XL, SPACE_XS, SPACE_XXL, WakeBtnStyle, chip_btn, kbd_badge, ms_icon, wake_btn,
    wake_btn_compact, wake_btn_xs, wake_input, wake_input_sm, wb_switch, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, ParentElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _,
    component::{ActiveTheme as _, h_flex, scroll::ScrollableElement as _, v_flex},
};

impl QuickLinkApp {
    pub(super) fn render_scrcpy_topbar_controls(
        &self,
        cx: &Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());
        let has_device = !self.selected_serial.is_empty();
        let selected_label = self
            .devices
            .iter()
            .find(|d| d.serial == self.selected_serial)
            .and_then(|d| d.model.clone());
        let mirroring = has_device && self.is_mirroring(&self.selected_serial);
        let serial = self.selected_serial.clone();

        let center = div()
            .text_size(FONT_BODY)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(wb.on_surface)
            .child("投屏参数")
            .into_any_element();

        let right = h_flex()
            .flex_shrink_0()
            .items_center()
            .gap(SPACE_SM)
            .child(wake_btn_compact(
                "scrcpy-open-settings",
                Some("download"),
                "管理 scrcpy",
                WakeBtnStyle::Subtle,
                false,
                cx.listener(|_, _, _, cx| {
                    settings_window::open_settings(SettingsTab::Scrcpy, cx);
                }),
                theme,
            ))
            .child(if mirroring {
                wake_btn_compact(
                    "scrcpy-stop-selected",
                    Some("stop"),
                    "停止投屏",
                    WakeBtnStyle::Danger,
                    false,
                    cx.listener(move |this, _, window, cx| {
                        this.stop_mirror(&serial, window, cx);
                    }),
                    theme,
                )
            } else {
                wake_btn_compact(
                    "scrcpy-start-selected",
                    Some("play_arrow"),
                    "立即投屏",
                    WakeBtnStyle::Primary,
                    !has_device,
                    cx.listener(move |this, _, window, cx| {
                        this.launch_mirror(&serial, selected_label.as_deref(), window, cx);
                    }),
                    theme,
                )
            })
            .into_any_element();

        (center, Some(right))
    }

    pub(super) fn render_scrcpy_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());
        let cfg = self.scrcpy_config.clone();
        let selected_dev = self.current_device().cloned();
        let selected_mirroring = selected_dev
            .as_ref()
            .is_some_and(|d| self.is_mirroring(&d.serial));

        let dirty_banner = (selected_mirroring && self.scrcpy_dirty_while_mirroring).then(|| {
            let (s_restart, m_restart) = selected_dev
                .as_ref()
                .map(|d| (d.serial.clone(), d.model.clone()))
                .unwrap_or_default();
            h_flex()
                .w_full()
                .max_w(zpx(1280.))
                .mx_auto()
                .mb(SPACE_LG)
                .p(SPACE_MD)
                .rounded(RADIUS_XL)
                .bg(wb.surface_high)
                .border_1()
                .border_color(wb.warning)
                .items_center()
                .justify_between()
                .gap(SPACE_MD)
                .child(
                    h_flex()
                        .items_center()
                        .gap(SPACE_SM)
                        .child(ms_icon("info", 18.).text_color(wb.warning))
                        .child(
                            div()
                                .text_size(FONT_CAPTION)
                                .text_color(wb.on_surface)
                                .child("当前设备正在投屏，新参数将在下次投屏生效"),
                        ),
                )
                .child(wake_btn_xs(
                    "sc-restart-mirror",
                    Some("refresh"),
                    "重启投屏",
                    WakeBtnStyle::Primary,
                    28.,
                    false,
                    false,
                    cx.listener(move |this, _, window, cx| {
                        this.stop_mirror(&s_restart, window, cx);
                        this.launch_mirror(&s_restart, m_restart.as_deref(), window, cx);
                    }),
                    theme,
                ))
        });

        let max_sizes = [
            (0u32, "原始"),
            (800, "800p"),
            (1024, "1024p"),
            (1280, "1280p"),
            (1920, "1920p"),
        ];
        let max_fps_list = [
            (0u32, "不限"),
            (30, "30"),
            (60, "60"),
            (90, "90"),
            (120, "120"),
        ];

        let quality_section = v_flex()
            .w_full()
            .gap(SPACE_SM)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(FONT_HEADING)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.primary)
                    .child("画质与性能"),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .child(
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("最大分辨率"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("--max-size"),
                                    ),
                            )
                            .child(h_flex().gap(SPACE_XS).flex_wrap().children(
                                max_sizes.into_iter().map(|(val, label)| {
                                    chip_btn(
                                        ("sc-max-size", val as usize),
                                        label,
                                        cfg.max_size == val,
                                        cx.listener(move |this, _, _, cx| {
                                            this.scrcpy_config.max_size = val;
                                            if selected_mirroring {
                                                this.scrcpy_dirty_while_mirroring = true;
                                            }
                                            cx.notify();
                                        }),
                                        theme,
                                    )
                                }),
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("最大帧率"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("--max-fps"),
                                    ),
                            )
                            .child(h_flex().gap(SPACE_XS).flex_wrap().children(
                                max_fps_list.into_iter().map(|(val, label)| {
                                    chip_btn(
                                        ("sc-max-fps", val as usize),
                                        label,
                                        cfg.max_fps == val,
                                        cx.listener(move |this, _, _, cx| {
                                            this.scrcpy_config.max_fps = val;
                                            if selected_mirroring {
                                                this.scrcpy_dirty_while_mirroring = true;
                                            }
                                            cx.notify();
                                        }),
                                        theme,
                                    )
                                }),
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("视频码率"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("--video-bit-rate"),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap(SPACE_XS)
                                    .items_center()
                                    .child(
                                        div()
                                            .w(zpx(80.))
                                            .font_family(theme::mono_font())
                                            .child(wake_input_sm(&self.scrcpy_bitrate_input)),
                                    )
                                    .children(["4M", "8M", "12M", "16M"].into_iter().enumerate().map(
                                        |(i, br)| {
                                            let br_s = br.to_string();
                                            let active =
                                                cfg.video_bit_rate.eq_ignore_ascii_case(br);
                                            chip_btn(
                                                ("sc-br", i),
                                                br,
                                                active,
                                                cx.listener(move |this, _, window, cx| {
                                                    let v = br_s.clone();
                                                    this.scrcpy_config.video_bit_rate = v.clone();
                                                    if selected_mirroring {
                                                        this.scrcpy_dirty_while_mirroring = true;
                                                    }
                                                    this.scrcpy_bitrate_input.update(
                                                        cx,
                                                        |input, cx| {
                                                            input.set_value(v, window, cx);
                                                        },
                                                    );
                                                    cx.notify();
                                                }),
                                                theme,
                                            )
                                        },
                                    )),
                            ),
                    ),
            );

        let behavior_rows = [
            ("sc-sw-awake", "保持常亮", "--stay-awake", cfg.stay_awake, 0u8),
            ("sc-sw-off", "手机息屏投屏", "--turn-screen-off", cfg.turn_screen_off, 1),
            ("sc-sw-top", "窗口置顶", "--always-on-top", cfg.always_on_top, 2),
            ("sc-sw-noaudio", "禁用音频转发", "--no-audio", cfg.no_audio, 3),
            ("sc-sw-fs", "全屏启动", "--fullscreen", cfg.fullscreen, 4),
            ("sc-sw-border", "无边框窗口", "--window-borderless", cfg.borderless, 5),
            ("sc-sw-touches", "显示触摸点", "--show-touches", cfg.show_touches, 6),
        ];

        let behavior_section = v_flex()
            .w_full()
            .gap(SPACE_SM)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(FONT_HEADING)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.primary)
                    .child("窗口与行为"),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .overflow_hidden()
                    .children(behavior_rows.into_iter().enumerate().map(
                        |(i, (id, title, flag, checked, idx))| {
                            h_flex()
                                .w_full()
                                .p(SPACE_LG)
                                .when(i > 0, |el| {
                                    el.border_t_1().border_color(wb.outline_variant)
                                })
                                .items_center()
                                .justify_between()
                                .child(
                                    v_flex()
                                        .gap(zpx(2.))
                                        .child(
                                            div()
                                                .text_size(FONT_BODY)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(wb.on_surface)
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .font_family(theme::mono_font())
                                                .text_size(FONT_CAPTION)
                                                .text_color(wb.on_surface_variant)
                                                .child(flag),
                                        ),
                                )
                                .child(wb_switch(
                                    id,
                                    checked,
                                    cx.listener(move |this, v: &bool, _, cx| {
                                        match idx {
                                            0 => this.scrcpy_config.stay_awake = *v,
                                            1 => this.scrcpy_config.turn_screen_off = *v,
                                            2 => this.scrcpy_config.always_on_top = *v,
                                            3 => this.scrcpy_config.no_audio = *v,
                                            4 => this.scrcpy_config.fullscreen = *v,
                                            5 => this.scrcpy_config.borderless = *v,
                                            _ => this.scrcpy_config.show_touches = *v,
                                        }
                                        if selected_mirroring {
                                            this.scrcpy_dirty_while_mirroring = true;
                                        }
                                        cx.notify();
                                    }),
                                    theme,
                                ))
                        },
                    )),
            );

        let shortcut_mods = [
            ("", "默认 Alt/Win"),
            ("lalt", "Left Alt"),
            ("lctrl", "Left Ctrl"),
            ("lsuper", "Left Win"),
            ("ralt", "Right Alt"),
            ("rctrl", "Right Ctrl"),
            ("lctrl+lalt", "Ctrl+Alt"),
        ];

        let active_mod_label = match cfg.shortcut_mod.trim() {
            "" => "Alt / Win",
            "lalt" => "Left Alt",
            "lctrl" => "Left Ctrl",
            "lsuper" => "Left Win",
            "ralt" => "Right Alt",
            "rctrl" => "Right Ctrl",
            "lctrl+lalt" => "Ctrl+Alt",
            other => other,
        };

        let native_shortcuts: Vec<(String, &str)> = vec![
            (format!("{active_mod_label}+F"), "切换全屏"),
            (format!("{active_mod_label}+R"), "旋转屏幕"),
            (format!("{active_mod_label}+G"), "恢复 1:1 原始比例"),
            (format!("{active_mod_label}+W"), "去除窗口黑边"),
            (format!("{active_mod_label}+N"), "展开通知栏"),
            (format!("{active_mod_label}+O"), "仅手机息屏"),
            (format!("{active_mod_label}+Shift+O"), "点亮手机屏幕"),
            (format!("{active_mod_label}+C / V"), "剪贴板同步"),
        ];

        let hotkey_subtitle = if cfg!(target_os = "windows") {
            "仅在聚焦由本工具启动的 scrcpy 投屏窗口时拦截并触发（不干扰其他应用）"
        } else {
            "扩展热键目前仅支持 Windows，请使用下方 scrcpy 原生快捷键"
        };

        let screenshot_dir_empty = self
            .screenshot_dir_input
            .read(cx)
            .value()
            .trim()
            .is_empty();

        let hotkeys_section = v_flex()
            .w_full()
            .gap(SPACE_SM)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(FONT_HEADING)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.primary)
                    .child("投屏快捷键"),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .child(
                        v_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .gap(SPACE_SM)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("scrcpy 原生修饰键"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("--shortcut-mod（下次启动投屏生效）"),
                                    ),
                            )
                            .child(h_flex().gap(SPACE_XS).flex_wrap().children(
                                shortcut_mods.into_iter().enumerate().map(|(i, (val, label))| {
                                    let val_s = val.to_string();
                                    let active = cfg.shortcut_mod.trim() == val;
                                    chip_btn(
                                        ("sc-shortcut-mod", i),
                                        label,
                                        active,
                                        cx.listener(move |this, _, _, cx| {
                                            let v = val_s.clone();
                                            this.scrcpy_config.shortcut_mod = v.clone();
                                            crate::prefs::update_prefs(|p| {
                                                p.scrcpy_shortcut_mod = v;
                                            });
                                            cx.notify();
                                        }),
                                        theme,
                                    )
                                }),
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("投屏侧边快捷工具栏"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("启动投屏时在窗口旁自动附着模拟器风格快捷按钮栏（截屏 / 电源 / 音量 / 导航）"),
                                    ),
                            )
                            .child(wb_switch(
                                "sc-sw-toolbar",
                                self.mirror_toolbar_enabled,
                                cx.listener(|this, v: &bool, _, cx| {
                                    let enabled = *v;
                                    this.mirror_toolbar_enabled = enabled;
                                    crate::prefs::update_prefs(|p| {
                                        p.mirror_toolbar_enabled = enabled;
                                    });
                                    this.sync_mirror_toolbars(cx);
                                    cx.notify();
                                }),
                                theme,
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("启用投屏窗口扩展快捷键"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child(hotkey_subtitle),
                                    ),
                            )
                            .child(wb_switch(
                                "sc-sw-hotkeys",
                                self.mirror_hotkeys_enabled,
                                cx.listener(|this, v: &bool, _, cx| {
                                    let enabled = *v;
                                    this.mirror_hotkeys_enabled = enabled;
                                    this.mirror_hotkeys.set_enabled(enabled);
                                    crate::prefs::update_prefs(|p| {
                                        p.mirror_hotkeys_enabled = enabled;
                                    });
                                    cx.notify();
                                }),
                                theme,
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("截屏保存到文件"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("按 Ctrl+Shift+S 时保存 PNG 到下方目录"),
                                    ),
                            )
                            .child(wb_switch(
                                "sc-sw-ss-save",
                                self.screenshot_save_file,
                                cx.listener(|this, v: &bool, _, cx| {
                                    let enabled = *v;
                                    this.screenshot_save_file = enabled;
                                    crate::prefs::update_prefs(|p| {
                                        p.screenshot_save_file = enabled;
                                    });
                                    cx.notify();
                                }),
                                theme,
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .items_center()
                            .justify_between()
                            .gap(SPACE_MD)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("截屏复制到剪贴板"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("按 Ctrl+Shift+S 时同时将图片写入系统剪贴板"),
                                    ),
                            )
                            .child(wb_switch(
                                "sc-sw-ss-clip",
                                self.screenshot_copy_clipboard,
                                cx.listener(|this, v: &bool, _, cx| {
                                    let enabled = *v;
                                    this.screenshot_copy_clipboard = enabled;
                                    crate::prefs::update_prefs(|p| {
                                        p.screenshot_copy_clipboard = enabled;
                                    });
                                    cx.notify();
                                }),
                                theme,
                            )),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .p(SPACE_LG)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .gap(SPACE_SM)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(FONT_BODY)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(wb.on_surface)
                                            .child("截屏保存目录"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("留空使用系统图片目录下的 DroidLink"),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap(SPACE_SM)
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(wake_input(&self.screenshot_dir_input)),
                                    )
                                    .child(wake_btn(
                                        "sc-pick-ss-dir",
                                        Some("folder_open"),
                                        "选择目录",
                                        WakeBtnStyle::Subtle,
                                        false,
                                        cx.listener(|this, _, _, _| {
                                            let tx = this.event_tx.clone();
                                            std::thread::spawn(move || {
                                                if let Some(dir) =
                                                    rfd::FileDialog::new().pick_folder()
                                                {
                                                    let _ = tx.send(AppEvent::ScreenshotDirPicked(
                                                        dir.to_string_lossy().to_string(),
                                                    ));
                                                }
                                            });
                                        }),
                                        theme,
                                    ))
                                    .when(!screenshot_dir_empty, |el| {
                                        el.child(wake_btn(
                                            "sc-clear-ss-dir",
                                            None,
                                            "默认",
                                            WakeBtnStyle::Ghost,
                                            false,
                                            cx.listener(|this, _, window, cx| {
                                                this.screenshot_dir.clear();
                                                this.screenshot_dir_input.update(cx, |input, cx| {
                                                    input.set_value("", window, cx);
                                                });
                                                crate::prefs::update_prefs(|p| {
                                                    p.screenshot_dir.clear();
                                                });
                                                cx.notify();
                                            }),
                                            theme,
                                        ))
                                    }),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .child(
                        div()
                            .w_full()
                            .px(SPACE_LG)
                            .py(SPACE_MD)
                            .border_b_1()
                            .border_color(wb.outline_variant)
                            .text_size(FONT_CAPTION)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(wb.on_surface_variant)
                            .child("扩展快捷键列表（聚焦投屏窗口时生效）"),
                    )
                    .children(
                        MirrorHotkeyAction::ALL.iter().enumerate().map(|(i, &action)| {
                            h_flex()
                                .w_full()
                                .px(SPACE_LG)
                                .py(SPACE_SM)
                                .when(i > 0, |el| {
                                    el.border_t_1().border_color(wb.outline_variant)
                                })
                                .items_center()
                                .justify_between()
                                .gap(SPACE_MD)
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap(SPACE_SM)
                                        .child(
                                            div()
                                                .text_size(FONT_BODY)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(wb.on_surface)
                                                .child(action.label()),
                                        )
                                        .child(
                                            div()
                                                .font_family(theme::mono_font())
                                                .text_size(FONT_CAPTION)
                                                .text_color(wb.on_surface_variant)
                                                .child(action.adb_hint()),
                                        ),
                                )
                                .child(kbd_badge(action.shortcut_display(), true, theme))
                        }),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .child(
                        div()
                            .w_full()
                            .px(SPACE_LG)
                            .py(SPACE_MD)
                            .border_b_1()
                            .border_color(wb.outline_variant)
                            .text_size(FONT_CAPTION)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(wb.on_surface_variant)
                            .child(format!("scrcpy 原生常用快捷键速查（MOD = {active_mod_label}）")),
                    )
                    .children(native_shortcuts.into_iter().enumerate().map(
                        |(i, (keys, desc))| {
                            h_flex()
                                .w_full()
                                .px(SPACE_LG)
                                .py(SPACE_SM)
                                .when(i > 0, |el| {
                                    el.border_t_1().border_color(wb.outline_variant)
                                })
                                .items_center()
                                .justify_between()
                                .gap(SPACE_MD)
                                .child(
                                    div()
                                        .text_size(FONT_BODY)
                                        .text_color(wb.on_surface)
                                        .child(desc),
                                )
                                .child(kbd_badge(keys, false, theme))
                        },
                    )),
            );

        let record_section = v_flex()
            .w_full()
            .gap(SPACE_SM)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(FONT_HEADING)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.primary)
                    .child("录屏路径"),
            )
            .child(
                h_flex()
                    .w_full()
                    .p(SPACE_LG)
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .gap(SPACE_SM)
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(wake_input(&self.scrcpy_record_path_input)),
                    )
                    .child(wake_btn(
                        "sc-pick-record",
                        Some("folder_open"),
                        "选择路径",
                        WakeBtnStyle::Subtle,
                        false,
                        cx.listener(|this, _, _, _| {
                            let tx = this.event_tx.clone();
                            std::thread::spawn(move || {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("MP4 / MKV", &["mp4", "mkv"])
                                    .set_file_name("scrcpy-record.mp4")
                                    .save_file()
                                {
                                    let _ = tx.send(AppEvent::RecordPathPicked(
                                        path.to_string_lossy().to_string(),
                                    ));
                                }
                            });
                        }),
                        theme,
                    ))
                    .when(
                        !self
                            .scrcpy_record_path_input
                            .read(cx)
                            .value()
                            .trim()
                            .is_empty(),
                        |el| {
                            el.child(wake_btn(
                                "sc-clear-record",
                                None,
                                "清除",
                                WakeBtnStyle::Ghost,
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.scrcpy_config.record_path.clear();
                                    this.scrcpy_record_path_input.update(cx, |input, cx| {
                                        input.set_value("", window, cx);
                                    });
                                    cx.notify();
                                }),
                                theme,
                            ))
                        },
                    ),
            );

        let two_col = f32::from(self.viewport_width) >= 980. * crate::ui_zoom::factor();

        let body = if two_col {
            h_flex()
                .w_full()
                .max_w(zpx(1280.))
                .mx_auto()
                .items_start()
                .gap(SPACE_XL)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(SPACE_XL)
                        .child(quality_section)
                        .child(behavior_section)
                        .child(record_section)
                        .child(div().h(SPACE_XS)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(SPACE_XL)
                        .child(hotkeys_section)
                        .child(div().h(SPACE_XS)),
                )
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .max_w(CONTENT_MAX_W)
                .mx_auto()
                .gap(SPACE_XL)
                .child(quality_section)
                .child(behavior_section)
                .child(hotkeys_section)
                .child(record_section)
                .child(div().h(SPACE_XS))
                .into_any_element()
        };

        div()
            .id("scrcpy-full-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(div().w_full().p(SPACE_XXL).children(dirty_banner).child(body))
            .into_any_element()
    }
}
