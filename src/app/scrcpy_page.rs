use super::*;
use crate::mirror_hotkeys::MirrorHotkeyAction;
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{
    AntButton, AntChip, AntKbd, AntSelect, AntSwitch, ButtonSize, ButtonVariant, SelectOption,
    ant_input, ms_icon, zpx,
};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
    component::{h_flex, scroll::ScrollableElement as _, v_flex},
};

impl QuickLinkApp {
    pub(super) fn render_scrcpy_topbar_controls(
        &self,
        cx: &Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let ant = cx.ant_theme();
        let center = h_flex()
            .items_center()
            .gap(ant.map.size_xs)
            .child(ms_icon("tune", 16.).text_color(ant.map.color_primary))
            .child(
                div()
                    .text_size(ant.map.font_size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ant.map.color_text)
                    .child("投屏参数"),
            )
            .into_any_element();

        (center, None)
    }

    pub(super) fn render_scrcpy_page(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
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
                .mb(map.size)
                .p(map.size_sm)
                .rounded(map.border_radius_lg)
                .bg(map.color_warning_bg)
                .border_1()
                .border_color(map.color_warning_border)
                .items_center()
                .justify_between()
                .gap(map.size_sm)
                .child(
                    h_flex()
                        .items_center()
                        .gap(map.size_xs)
                        .child(ms_icon("info", 18.).text_color(map.color_warning))
                        .child(
                            div()
                                .text_size(map.font_size_sm)
                                .text_color(map.color_text)
                                .child("当前设备正在投屏，新参数将在下次投屏生效"),
                        ),
                )
                .child(
                    AntButton::new("sc-restart-mirror", "重启投屏")
                        .icon("refresh")
                        .primary()
                        .size(ButtonSize::Compact)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.stop_mirror(&s_restart, window, cx);
                            this.launch_mirror(&s_restart, m_restart.as_deref(), window, cx);
                        })),
                )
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
            .gap(map.size_xs)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(map.font_size_lg)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(map.color_text)
                    .child("画质与性能"),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("最大分辨率"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("--max-size"),
                                    ),
                            )
                            .child({
                                let weak = cx.weak_entity();
                                let cur_label = max_sizes
                                    .iter()
                                    .find(|(v, _)| *v == cfg.max_size)
                                    .map(|(_, l)| (*l).to_string())
                                    .unwrap_or_else(|| format!("{}p", cfg.max_size));
                                AntSelect::new(
                                    "sc-max-size-dd",
                                    cur_label,
                                    max_sizes
                                        .into_iter()
                                        .map(|(val, label)| {
                                            SelectOption::new(val, label, cfg.max_size == val)
                                        })
                                        .collect(),
                                )
                                .on_select(move |val, _, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.scrcpy_config.max_size = val;
                                        if selected_mirroring {
                                            this.scrcpy_dirty_while_mirroring = true;
                                        }
                                        cx.notify();
                                    });
                                })
                            }),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("最大帧率"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("--max-fps"),
                                    ),
                            )
                            .child({
                                let weak = cx.weak_entity();
                                let cur_label = max_fps_list
                                    .iter()
                                    .find(|(v, _)| *v == cfg.max_fps)
                                    .map(|(_, l)| (*l).to_string())
                                    .unwrap_or_else(|| cfg.max_fps.to_string());
                                AntSelect::new(
                                    "sc-max-fps-dd",
                                    cur_label,
                                    max_fps_list
                                        .into_iter()
                                        .map(|(val, label)| {
                                            SelectOption::new(val, label, cfg.max_fps == val)
                                        })
                                        .collect(),
                                )
                                .on_select(move |val, _, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.scrcpy_config.max_fps = val;
                                        if selected_mirroring {
                                            this.scrcpy_dirty_while_mirroring = true;
                                        }
                                        cx.notify();
                                    });
                                })
                            }),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("视频码率"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("--video-bit-rate"),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap(map.size_xxs)
                                    .items_center()
                                    .child(
                                        div()
                                            .w(zpx(80.))
                                            .font_family(theme::mono_font())
                                            .child(ant_input(&self.scrcpy_bitrate_input, cx)),
                                    )
                                    .children(
                                        ["4M", "8M", "12M", "16M"].into_iter().enumerate().map(
                                            |(i, br)| {
                                                let br_s = br.to_string();
                                                let active =
                                                    cfg.video_bit_rate.eq_ignore_ascii_case(br);
                                                AntChip::new(("sc-br", i), br, active).on_click(
                                                    cx.listener(move |this, _, window, cx| {
                                                        let v = br_s.clone();
                                                        this.scrcpy_config.video_bit_rate =
                                                            v.clone();
                                                        if selected_mirroring {
                                                            this.scrcpy_dirty_while_mirroring =
                                                                true;
                                                        }
                                                        this.scrcpy_bitrate_input.update(
                                                            cx,
                                                            |input, cx| {
                                                                input.set_value(v, window, cx);
                                                            },
                                                        );
                                                        cx.notify();
                                                    }),
                                                )
                                            },
                                        ),
                                    ),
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
            .gap(map.size_xs)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(map.font_size_lg)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(map.color_text)
                    .child("窗口与行为"),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .overflow_hidden()
                    .children(behavior_rows.into_iter().enumerate().map(
                        |(i, (id, title, flag, checked, idx))| {
                            h_flex()
                                .w_full()
                                .p(map.size)
                                .when(i > 0, |el| {
                                    el.border_t_1().border_color(alias.color_split)
                                })
                                .items_center()
                                .justify_between()
                                .child(
                                    v_flex()
                                        .gap(zpx(2.))
                                        .child(
                                            div()
                                                .text_size(map.font_size)
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(map.color_text)
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .font_family(theme::mono_font())
                                                .text_size(map.font_size_sm)
                                                .text_color(map.color_text_secondary)
                                                .child(flag),
                                        ),
                                )
                                .child(AntSwitch::new(id, checked).on_change(cx.listener(
                                    move |this, v: &bool, _, cx| {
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
                                    },
                                )))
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
            .gap(map.size_xs)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(map.font_size_lg)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(map.color_text)
                    .child("投屏快捷键"),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("scrcpy 原生修饰键"),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::mono_font())
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("--shortcut-mod（下次启动投屏生效）"),
                                    ),
                            )
                            .child({
                                let weak = cx.weak_entity();
                                let cur_val = cfg.shortcut_mod.trim();
                                let cur_label = shortcut_mods
                                    .iter()
                                    .find(|(v, _)| *v == cur_val)
                                    .map(|(_, l)| (*l).to_string())
                                    .unwrap_or_else(|| cur_val.to_string());
                                AntSelect::new(
                                    "sc-shortcut-mod-dd",
                                    cur_label,
                                    shortcut_mods
                                        .into_iter()
                                        .map(|(val, label)| {
                                            SelectOption::new(
                                                val.to_string(),
                                                label,
                                                cur_val == val,
                                            )
                                        })
                                        .collect(),
                                )
                                .on_select(move |val, _, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.scrcpy_config.shortcut_mod = val.clone();
                                        crate::prefs::update_prefs(|p| {
                                            p.scrcpy_shortcut_mod = val;
                                        });
                                        cx.notify();
                                    });
                                })
                            }),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("投屏侧边快捷工具栏"),
                                    )
                                    .child(
                                        div()
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("启动投屏时在窗口旁自动附着模拟器风格快捷按钮栏（截屏 / 电源 / 音量 / 导航）"),
                                    ),
                            )
                            .child(
                                AntSwitch::new("sc-sw-toolbar", self.mirror_toolbar_enabled)
                                    .on_change(cx.listener(|this, v: &bool, _, cx| {
                                        let enabled = *v;
                                        this.mirror_toolbar_enabled = enabled;
                                        crate::prefs::update_prefs(|p| {
                                            p.mirror_toolbar_enabled = enabled;
                                        });
                                        this.sync_mirror_toolbars(cx);
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("启用投屏窗口扩展快捷键"),
                                    )
                                    .child(
                                        div()
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child(hotkey_subtitle),
                                    ),
                            )
                            .child(
                                AntSwitch::new("sc-sw-hotkeys", self.mirror_hotkeys_enabled)
                                    .on_change(cx.listener(|this, v: &bool, _, cx| {
                                        let enabled = *v;
                                        this.mirror_hotkeys_enabled = enabled;
                                        this.mirror_hotkeys.set_enabled(enabled);
                                        crate::prefs::update_prefs(|p| {
                                            p.mirror_hotkeys_enabled = enabled;
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("截屏保存到文件"),
                                    )
                                    .child(
                                        div()
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("按 Ctrl+Shift+S 时保存 PNG 到下方目录"),
                                    ),
                            )
                            .child(
                                AntSwitch::new("sc-sw-ss-save", self.screenshot_save_file)
                                    .on_change(cx.listener(|this, v: &bool, _, cx| {
                                        let enabled = *v;
                                        this.screenshot_save_file = enabled;
                                        crate::prefs::update_prefs(|p| {
                                            p.screenshot_save_file = enabled;
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .p(map.size)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .items_center()
                            .justify_between()
                            .gap(map.size_sm)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("截屏复制到剪贴板"),
                                    )
                                    .child(
                                        div()
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("按 Ctrl+Shift+S 时同时将图片写入系统剪贴板"),
                                    ),
                            )
                            .child(
                                AntSwitch::new("sc-sw-ss-clip", self.screenshot_copy_clipboard)
                                    .on_change(cx.listener(|this, v: &bool, _, cx| {
                                        let enabled = *v;
                                        this.screenshot_copy_clipboard = enabled;
                                        crate::prefs::update_prefs(|p| {
                                            p.screenshot_copy_clipboard = enabled;
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .p(map.size)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .gap(map.size_xs)
                            .child(
                                v_flex()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .text_size(map.font_size)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(map.color_text)
                                            .child("截屏保存目录"),
                                    )
                                    .child(
                                        div()
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child("留空使用系统图片目录下的 DroidLink"),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap(map.size_xs)
                                    .items_center()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(ant_input(&self.screenshot_dir_input, cx)),
                                    )
                                    .child(
                                        AntButton::new("sc-pick-ss-dir", "选择目录")
                                            .icon("folder_open")
                                            .on_click(cx.listener(|this, _, _, _| {
                                                let tx = this.event_tx.clone();
                                                std::thread::spawn(move || {
                                                    if let Some(dir) =
                                                        rfd::FileDialog::new().pick_folder()
                                                    {
                                                        let _ = tx.send(
                                                            AppEvent::ScreenshotDirPicked(
                                                                dir.to_string_lossy().to_string(),
                                                            ),
                                                        );
                                                    }
                                                });
                                            })),
                                    )
                                    .when(!screenshot_dir_empty, |el| {
                                        el.child(
                                            AntButton::new("sc-clear-ss-dir", "默认")
                                                .variant(ButtonVariant::Text)
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.screenshot_dir.clear();
                                                    this.screenshot_dir_input.update(
                                                        cx,
                                                        |input, cx| {
                                                            input.set_value("", window, cx);
                                                        },
                                                    );
                                                    crate::prefs::update_prefs(|p| {
                                                        p.screenshot_dir.clear();
                                                    });
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .child(
                        div()
                            .w_full()
                            .px(map.size)
                            .py(map.size_sm)
                            .border_b_1()
                            .border_color(alias.color_split)
                            .text_size(map.font_size_sm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(map.color_text_secondary)
                            .child("扩展快捷键列表（聚焦投屏窗口时生效）"),
                    )
                    .children(
                        MirrorHotkeyAction::ALL.iter().enumerate().map(|(i, &action)| {
                            h_flex()
                                .w_full()
                                .px(map.size)
                                .py(map.size_xs)
                                .when(i > 0, |el| {
                                    el.border_t_1().border_color(alias.color_split)
                                })
                                .items_center()
                                .justify_between()
                                .gap(map.size_sm)
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap(map.size_xs)
                                        .child(
                                            div()
                                                .text_size(map.font_size)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(map.color_text)
                                                .child(action.label()),
                                        )
                                        .child(
                                            div()
                                                .font_family(theme::mono_font())
                                                .text_size(map.font_size_sm)
                                                .text_color(map.color_text_secondary)
                                                .child(action.adb_hint()),
                                        ),
                                )
                                .child(AntKbd::new(action.shortcut_display()).accent(true))
                        }),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .child(
                        div()
                            .w_full()
                            .px(map.size)
                            .py(map.size_sm)
                            .border_b_1()
                            .border_color(alias.color_split)
                            .text_size(map.font_size_sm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(map.color_text_secondary)
                            .child(format!("scrcpy 原生常用快捷键速查（MOD = {active_mod_label}）")),
                    )
                    .children(native_shortcuts.into_iter().enumerate().map(
                        |(i, (keys, desc))| {
                            h_flex()
                                .w_full()
                                .px(map.size)
                                .py(map.size_xs)
                                .when(i > 0, |el| {
                                    el.border_t_1().border_color(alias.color_split)
                                })
                                .items_center()
                                .justify_between()
                                .gap(map.size_sm)
                                .child(
                                    div()
                                        .text_size(map.font_size)
                                        .text_color(map.color_text)
                                        .child(desc),
                                )
                                .child(AntKbd::new(keys))
                        },
                    )),
            );

        let record_section = v_flex()
            .w_full()
            .gap(map.size_xs)
            .child(
                div()
                    .font_family(theme::headline_font())
                    .text_size(map.font_size_lg)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(map.color_text)
                    .child("录屏路径"),
            )
            .child(
                h_flex()
                    .w_full()
                    .p(map.size)
                    .rounded(map.border_radius_lg)
                    .bg(map.color_bg_container)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .gap(map.size_xs)
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(ant_input(&self.scrcpy_record_path_input, cx)),
                    )
                    .child(
                        AntButton::new("sc-pick-record", "选择路径")
                            .icon("folder_open")
                            .on_click(cx.listener(|this, _, _, _| {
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
                            })),
                    )
                    .when(
                        !self
                            .scrcpy_record_path_input
                            .read(cx)
                            .value()
                            .trim()
                            .is_empty(),
                        |el| {
                            el.child(
                                AntButton::new("sc-clear-record", "清除")
                                    .variant(ButtonVariant::Text)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.scrcpy_config.record_path.clear();
                                        this.scrcpy_record_path_input.update(cx, |input, cx| {
                                            input.set_value("", window, cx);
                                        });
                                        cx.notify();
                                    })),
                            )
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
                .gap(map.size_lg)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(map.size)
                        .child(quality_section)
                        .child(behavior_section)
                        .child(record_section)
                        .child(div().h(map.size_xxs)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(map.size)
                        .child(hotkeys_section)
                        .child(div().h(map.size_xxs)),
                )
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .max_w(layout.content_max_w)
                .mx_auto()
                .gap(map.size)
                .child(quality_section)
                .child(behavior_section)
                .child(hotkeys_section)
                .child(record_section)
                .child(div().h(map.size_xxs))
                .into_any_element()
        };

        let has_device = selected_dev.is_some();
        let target_label = selected_dev
            .as_ref()
            .map(|d| format!("{} ({})", d.model.as_deref().unwrap_or(&d.serial), d.serial))
            .unwrap_or_else(|| "未选择设备".to_string());
        let serial_for_btn = self.selected_serial.clone();
        let model_for_btn = selected_dev.as_ref().and_then(|d| d.model.clone());

        let subheader = h_flex()
            .w_full()
            .h(layout.subheader_height)
            .flex_shrink_0()
            .px(map.size_lg)
            .border_b_1()
            .border_color(alias.color_split)
            .items_center()
            .justify_between()
            .gap(map.size_sm)
            .child(
                h_flex()
                    .items_center()
                    .gap(map.size_xs)
                    .min_w_0()
                    .child(
                        div()
                            .size(zpx(8.))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(if has_device {
                                map.color_success
                            } else {
                                map.color_border
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
                            .child(format!("当前目标：{target_label}")),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(map.size_xs)
                    .child(
                        AntButton::new("scrcpy-open-settings", "管理 scrcpy")
                            .icon("download")
                            .size(ButtonSize::Compact)
                            .on_click(cx.listener(|_, _, _, cx| {
                                settings_window::open_settings(SettingsTab::Scrcpy, cx);
                            })),
                    )
                    .child(if selected_mirroring {
                        AntButton::new("scrcpy-stop-selected", "停止投屏")
                            .icon("stop")
                            .danger(true)
                            .size(ButtonSize::Compact)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.stop_mirror(&serial_for_btn, window, cx);
                            }))
                    } else {
                        AntButton::new("scrcpy-start-selected", "立即投屏")
                            .icon("play_arrow")
                            .primary()
                            .size(ButtonSize::Compact)
                            .disabled(!has_device)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.launch_mirror(
                                    &serial_for_btn,
                                    model_for_btn.as_deref(),
                                    window,
                                    cx,
                                );
                            }))
                    }),
            );

        let scroll_area = div()
            .id("scrcpy-full-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(
                div()
                    .w_full()
                    .px(map.size_lg)
                    .py(map.size)
                    .children(dirty_banner)
                    .child(body),
            );

        v_flex()
            .size_full()
            .min_h_0()
            .child(subheader)
            .child(scroll_area)
            .into_any_element()
    }
}
