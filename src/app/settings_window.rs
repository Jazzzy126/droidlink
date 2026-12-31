use super::{AppBridge, SettingsTab};
use crate::downloader::DownloadStage;
use crate::theme::{self, AppearancePreference};
use crate::ui::{
    BAND_HEIGHT, CONTENT_MAX_W_NARROW, FONT_BODY, FONT_CAPTION, FONT_LABEL, FONT_ROW_TITLE,
    FONT_TITLE, RADIUS_LG, RADIUS_MD, RADIUS_XL, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS,
    SPACE_XXL, WakeBtnStyle, chip_btn, ms_icon, render_window_controls, wake_btn,
    wake_btn_loading, wake_input, zpx,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, Context, Entity, FocusHandle,
    FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, TaskExt as _, Window, WindowBounds,
    WindowControlArea, WindowOptions, div, prelude::FluentBuilder as _, px, size,
    component::{
        ActiveTheme as _, Sizable as _, TitleBar, h_flex,
        input::InputState,
        progress::Progress,
        scroll::ScrollableElement as _,
        spinner::Spinner,
        tooltip::Tooltip,
        v_flex,
    },
};
use std::time::{Duration, Instant};

pub fn open_settings(tab: SettingsTab, cx: &mut App) {
    let existing = cx
        .try_global::<AppBridge>()
        .and_then(|b| b.settings_window);

    if let Some(handle) = existing {
        let activated = handle
            .update(cx, |root, window, cx| {
                window.activate_window();
                if let Ok(settings) = root.downcast::<SettingsWindow>() {
                    settings.update(cx, |s, cx| {
                        s.tab = tab;
                        cx.notify();
                    });
                }
            })
            .is_ok();
        if activated {
            return;
        }
    }

    let bounds = Bounds::centered(None, size(px(900.), px(640.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(720.), px(520.))),
        ..TitleBar::window_options()
    };

    gpui_kit::open_window(options, cx, move |window, cx| {
        let view = cx.new(|cx| SettingsWindow::new(tab, window, cx));
        let handle = window.window_handle();
        if cx.has_global::<AppBridge>() {
            cx.global_mut::<AppBridge>().settings_window = Some(handle);
        }
        view
    })
    .detach_and_log_err(cx);
}

struct SettingsWindow {
    tab: SettingsTab,
    focus_handle: FocusHandle,
    adb_url_input: Entity<InputState>,
    scrcpy_url_input: Entity<InputState>,
    copied_key: Option<(String, Instant)>,
    disconnect_confirm_at: Option<Instant>,
}

impl SettingsWindow {
    fn new(tab: SettingsTab, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let (adb_url, scrcpy_url) = cx
            .try_global::<AppBridge>()
            .and_then(|b| b.main_app.upgrade())
            .map(|app| {
                let r = app.read(cx);
                (r.adb_custom_url.clone(), r.scrcpy_custom_url.clone())
            })
            .unwrap_or_default();

        let adb_url_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("可替换为镜像地址");
            if !adb_url.is_empty() {
                st.set_value(adb_url, window, cx);
            }
            st
        });
        let scrcpy_url_input = cx.new(|cx| {
            let mut st =
                InputState::new(window, cx).placeholder("留空自动下载 Genymobile/scrcpy 最新正式版");
            if !scrcpy_url.is_empty() {
                st.set_value(scrcpy_url, window, cx);
            }
            st
        });

        Self {
            tab,
            focus_handle,
            adb_url_input,
            scrcpy_url_input,
            copied_key: None,
            disconnect_confirm_at: None,
        }
    }

    fn copy_path(&mut self, key: &str, value: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(value));
        self.copied_key = Some((key.to_string(), Instant::now()));
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1600))
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.copied_key
                    .as_ref()
                    .is_some_and(|(_, at)| at.elapsed() >= Duration::from_millis(1550))
                {
                    s.copied_key = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn is_copied(&self, key: &str) -> bool {
        self.copied_key
            .as_ref()
            .is_some_and(|(k, at)| k == key && at.elapsed() < Duration::from_millis(1600))
    }

    fn arm_disconnect_confirm(&mut self, cx: &mut Context<Self>) {
        self.disconnect_confirm_at = Some(Instant::now());
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(3550))
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.disconnect_confirm_at
                    .is_some_and(|at| at.elapsed() >= Duration::from_millis(3500))
                {
                    s.disconnect_confirm_at = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn render_sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ring = cx.theme().ring;
        let wb = theme::workbench(cx.theme().mode.is_dark());

        let main_items = [
            (SettingsTab::Appearance, "palette", "外观"),
            (SettingsTab::Adb, "terminal", "ADB 管理"),
            (SettingsTab::Scrcpy, "cast", "scrcpy 管理"),
            (SettingsTab::Advanced, "tune", "高级操作"),
        ];

        let mut nav_item = |tab: SettingsTab, icon_name: &'static str, label: &'static str| {
            let active = self.tab == tab;
            let (nav_fh, nav_focused) =
                crate::ui::keyed_focus(format!("settings-nav-focus:{label}"), true, window, cx);
            h_flex()
                .id(label)
                .track_focus(&nav_fh)
                .w_full()
                .px(SPACE_MD)
                .py(SPACE_SM)
                .rounded(RADIUS_MD)
                .items_center()
                .gap(SPACE_SM)
                .when(nav_focused, |el| el.shadow(crate::ui::focus_ring_shadow(ring)))
                .map(|el| {
                    if active {
                        el.bg(wb.surface_high)
                            .text_color(wb.primary)
                            .font_weight(FontWeight::MEDIUM)
                    } else {
                        el.text_color(wb.on_surface_variant)
                            .hover(move |s| s.bg(wb.surface_high).text_color(wb.on_surface))
                    }
                })
                .on_key_down(cx.listener(move |this, ev: &gpui_kit::KeyDownEvent, _, cx| {
                    if crate::ui::is_activate_key(ev) {
                        cx.stop_propagation();
                        this.tab = tab;
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
                .child(ms_icon(icon_name, 18.))
                .child(div().text_size(FONT_ROW_TITLE).child(label))
        };

        v_flex()
            .w(zpx(240.))
            .h_full()
            .flex_shrink_0()
            .bg(wb.surface_low)
            .border_r_1()
            .border_color(wb.outline_variant)
            .p(SPACE_MD)
            .justify_between()
            .child(
                v_flex()
                    .gap(SPACE_XS)
                    .children(main_items.into_iter().map(|(t, i, l)| nav_item(t, i, l))),
            )
            .child(
                div()
                    .pt(SPACE_MD)
                    .border_t_1()
                    .border_color(wb.outline_variant)
                    .child(nav_item(
                        SettingsTab::About,
                        "info",
                        "关于 DroidLink",
                    )),
            )
            .into_any_element()
    }

    fn render_appearance(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let is_dark = theme.mode.is_dark();
        let wb = theme::workbench(is_dark);
        let cur_pref = theme::current_preference();
        let cur_accent = theme::current_accent();
        let cur_radius = theme::current_radius_style();
        let cur_zoom = crate::ui_zoom::percent();

        let theme_opts = [
            (AppearancePreference::System, "跟随系统"),
            (AppearancePreference::Light, "浅色"),
            (AppearancePreference::Dark, "深色"),
        ];

        v_flex()
            .w_full()
            .gap(SPACE_LG)
            .child(page_header(
                "外观",
                "配置应用主题、强调色、圆角风格与界面缩放比例",
                wb.on_surface,
                wb.on_surface_variant,
                wb.outline_variant,
            ))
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
                                            .child("主题"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("默认跟随系统外观切换"),
                                    ),
                            )
                            .child(h_flex().gap(SPACE_XS).children(
                                theme_opts.into_iter().map(|(pref, label)| {
                                    chip_btn(
                                        ("set-theme", pref.index()),
                                        label,
                                        cur_pref == pref,
                                        cx.listener(move |_, _, window, cx| {
                                            theme::set_appearance(pref, Some(window), cx);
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
                                            .child("主题色"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("选择应用强调色，所有预设均满足对比度标准"),
                                    ),
                            )
                            .child(h_flex().gap(SPACE_XS).flex_wrap().justify_end().children(
                                theme::AccentColor::ALL.into_iter().map(|accent| {
                                    let active = cur_accent == accent;
                                    let swatch = accent.swatch_color(is_dark);
                                    div()
                                        .id(("set-accent", accent.index()))
                                        .h(zpx(30.))
                                        .px(SPACE_SM)
                                        .rounded(RADIUS_LG)
                                        .flex()
                                        .items_center()
                                        .gap(zpx(6.))
                                        .cursor_pointer()
                                        .border_1()
                                        .map(|el| {
                                            if active {
                                                el.bg(wb.surface_high)
                                                    .border_color(wb.primary)
                                                    .text_color(wb.on_surface)
                                            } else {
                                                el.bg(wb.surface)
                                                    .border_color(wb.outline_variant)
                                                    .text_color(wb.on_surface_variant)
                                                    .hover(move |s| {
                                                        s.bg(wb.surface_high)
                                                            .text_color(wb.on_surface)
                                                    })
                                            }
                                        })
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            theme::set_accent_color(accent, cx);
                                            cx.notify();
                                        }))
                                        .child(div().size(zpx(10.)).rounded_full().bg(swatch))
                                        .child(
                                            div()
                                                .text_size(FONT_CAPTION)
                                                .font_weight(if active {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::MEDIUM
                                                })
                                                .child(accent.label()),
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
                                            .child("圆角风格"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("全局调整按钮、卡片与输入框的圆角弧度"),
                                    ),
                            )
                            .child(h_flex().gap(SPACE_XS).children(
                                theme::RadiusStyle::ALL.into_iter().map(|style| {
                                    chip_btn(
                                        ("set-radius", style.index()),
                                        style.label(),
                                        cur_radius == style,
                                        cx.listener(move |_, _, _, cx| {
                                            theme::set_radius_style(style, cx);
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
                                            .child("展开左侧导航栏"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("在左侧导航栏中同时显示图标与页面名称"),
                                    ),
                            )
                            .child(crate::ui::wb_switch(
                                "set-rail-expanded",
                                theme::rail_expanded(),
                                cx.listener(|_, v: &bool, _, cx| {
                                    theme::set_rail_expanded(*v, cx);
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
                                            .child("界面缩放"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child(format!(
                                                "快捷键 {} / {} / {}",
                                                crate::ui::shortcut_label("Ctrl+="),
                                                crate::ui::shortcut_label("Ctrl+-"),
                                                crate::ui::shortcut_label("Ctrl+0"),
                                            )),
                                    ),
                            )
                            .child(h_flex().gap(SPACE_XS).children(
                                crate::ui_zoom::PRESETS.into_iter().map(|pct| {
                                    chip_btn(
                                        ("set-zoom", pct as usize),
                                        format!("{pct}%"),
                                        cur_zoom == pct,
                                        cx.listener(move |_, _, _, cx| {
                                            crate::ui_zoom::set_percent(pct, cx);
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
                                            .child("减弱动态效果"),
                                    )
                                    .child(
                                        div()
                                            .text_size(FONT_CAPTION)
                                            .text_color(wb.on_surface_variant)
                                            .child("跳过侧栏与详情面板的展开/收起过渡动画"),
                                    ),
                            )
                            .child(crate::ui::wb_switch(
                                "set-reduced-motion",
                                crate::ui::reduced_motion(),
                                cx.listener(|_, v: &bool, _, cx| {
                                    crate::ui::set_reduced_motion(*v, cx);
                                    cx.notify();
                                }),
                                theme,
                            )),
                    ),
            )
            .into_any_element()
    }

    fn render_adb(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());

        let main_weak = cx.try_global::<AppBridge>().map(|b| b.main_app.clone());
        let (status, updating, progress) = main_weak
            .as_ref()
            .and_then(|w| w.upgrade())
            .map(|a| {
                let r = a.read(cx);
                (r.adb_status.clone(), r.adb_updating, r.adb_progress.clone())
            })
            .unwrap_or((None, false, None));

        let status_card: AnyElement = if let Some(s) = status {
            v_flex()
                .w_full()
                .rounded(RADIUS_XL)
                .bg(wb.surface_low)
                .border_1()
                .border_color(wb.outline_variant)
                .p(SPACE_LG)
                .gap(SPACE_SM)
                .child(info_row(
                    "状态",
                    format!(
                        "{} ({})",
                        if s.available { "可用" } else { "不可用" },
                        s.source.as_str()
                    ),
                    if s.available { wb.success } else { wb.error },
                    wb.on_surface_variant,
                    None,
                ))
                .child(info_row(
                    "版本",
                    s.version.unwrap_or_else(|| "-".into()),
                    wb.on_surface,
                    wb.on_surface_variant,
                    None,
                ))
                .child(info_row(
                    "路径",
                    s.path.clone().unwrap_or_else(|| "-".into()),
                    wb.on_surface,
                    wb.on_surface_variant,
                    s.path
                        .map(|p| self.copy_icon_btn("adb-path", p, wb.success, wb.on_surface_variant, cx)),
                ))
                .child(info_row(
                    "内置目录",
                    s.managed_dir.clone(),
                    wb.on_surface,
                    wb.on_surface_variant,
                    Some(self.copy_icon_btn(
                        "adb-dir",
                        s.managed_dir,
                        wb.success,
                        wb.on_surface_variant,
                        cx,
                    )),
                ))
                .into_any_element()
        } else {
            h_flex()
                .gap(SPACE_SM)
                .items_center()
                .py(SPACE_LG)
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
                .child(Spinner::new().with_size(zpx(14.)))
                .child("正在检测 ADB 状态")
                .into_any_element()
        };

        let progress_el = progress.map(|p| {
            let pct = p
                .total
                .filter(|&t| t > 0)
                .map(|t| (p.downloaded as f32 / t as f32) * 100.0)
                .unwrap_or(0.0);
            let indeterminate = p.stage == DownloadStage::Downloading && p.total.is_none();
            v_flex()
                .gap(SPACE_XS)
                .child(
                    Progress::new("set-adb-progress")
                        .value(pct)
                        .loading(indeterminate),
                )
                .child(
                    div()
                        .text_size(FONT_LABEL)
                        .text_color(wb.on_surface_variant)
                        .child(p.message),
                )
        });

        let weak_recheck = main_weak.clone();
        let weak_update = main_weak;
        let url_input = self.adb_url_input.clone();

        v_flex()
            .w_full()
            .gap(SPACE_LG)
            .child(page_header(
                "ADB 管理",
                "检测系统或内置 Android Platform-Tools，支持自定义镜像源",
                wb.on_surface,
                wb.on_surface_variant,
                wb.outline_variant,
            ))
            .child(status_card)
            .child(
                v_flex()
                    .gap(SPACE_XS)
                    .child(
                        div()
                            .text_size(FONT_CAPTION)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(wb.on_surface_variant)
                            .child("下载源 URL"),
                    )
                    .child(wake_input(&url_input)),
            )
            .children(progress_el)
            .child(
                h_flex()
                    .gap(SPACE_SM)
                    .justify_end()
                    .child(wake_btn(
                        "set-adb-recheck",
                        Some("refresh"),
                        "重新检测",
                        WakeBtnStyle::Subtle,
                        false,
                        cx.listener(move |_, _, _, cx| {
                            if let Some(app) = weak_recheck.as_ref().and_then(|w| w.upgrade()) {
                                app.read(cx).refresh_statuses();
                            }
                        }),
                        theme,
                    ))
                    .child(wake_btn_loading(
                        "set-adb-update",
                        Some("download"),
                        if updating {
                            "正在更新"
                        } else {
                            "下载 / 更新内置 ADB"
                        },
                        WakeBtnStyle::Primary,
                        updating,
                        updating,
                        cx.listener(move |this, _, _, cx| {
                            let url = this.adb_url_input.read(cx).value().to_string();
                            if let Some(app) = weak_update.as_ref().and_then(|w| w.upgrade()) {
                                app.update(cx, |a, cx| {
                                    a.adb_custom_url = url;
                                    a.start_adb_update();
                                    cx.notify();
                                });
                            }
                            cx.notify();
                        }),
                        theme,
                    )),
            )
            .into_any_element()
    }

    fn render_scrcpy(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());

        let main_weak = cx.try_global::<AppBridge>().map(|b| b.main_app.clone());
        let (status, updating, progress) = main_weak
            .as_ref()
            .and_then(|w| w.upgrade())
            .map(|a| {
                let r = a.read(cx);
                (
                    r.scrcpy_status.clone(),
                    r.scrcpy_updating,
                    r.scrcpy_progress.clone(),
                )
            })
            .unwrap_or((None, false, None));

        let status_card: AnyElement = if let Some(s) = status {
            v_flex()
                .w_full()
                .rounded(RADIUS_XL)
                .bg(wb.surface_low)
                .border_1()
                .border_color(wb.outline_variant)
                .p(SPACE_LG)
                .gap(SPACE_SM)
                .child(info_row(
                    "状态",
                    format!(
                        "{} ({})",
                        if s.available { "可用" } else { "未安装" },
                        s.source.as_str()
                    ),
                    if s.available { wb.success } else { wb.error },
                    wb.on_surface_variant,
                    None,
                ))
                .child(info_row(
                    "版本",
                    s.version.unwrap_or_else(|| "-".into()),
                    wb.on_surface,
                    wb.on_surface_variant,
                    None,
                ))
                .child(info_row(
                    "路径",
                    s.path.clone().unwrap_or_else(|| "-".into()),
                    wb.on_surface,
                    wb.on_surface_variant,
                    s.path
                        .map(|p| self.copy_icon_btn("sc-path", p, wb.success, wb.on_surface_variant, cx)),
                ))
                .child(info_row(
                    "内置目录",
                    s.managed_dir.clone(),
                    wb.on_surface,
                    wb.on_surface_variant,
                    Some(self.copy_icon_btn(
                        "sc-dir",
                        s.managed_dir,
                        wb.success,
                        wb.on_surface_variant,
                        cx,
                    )),
                ))
                .into_any_element()
        } else {
            h_flex()
                .gap(SPACE_SM)
                .items_center()
                .py(SPACE_LG)
                .text_size(FONT_CAPTION)
                .text_color(wb.on_surface_variant)
                .child(Spinner::new().with_size(zpx(14.)))
                .child("正在检测 scrcpy 状态")
                .into_any_element()
        };

        let progress_el = progress.map(|p| {
            let pct = p
                .total
                .filter(|&t| t > 0)
                .map(|t| (p.downloaded as f32 / t as f32) * 100.0)
                .unwrap_or(0.0);
            let indeterminate = p.stage == DownloadStage::Downloading && p.total.is_none();
            v_flex()
                .gap(SPACE_XS)
                .child(
                    Progress::new("set-scrcpy-progress")
                        .value(pct)
                        .loading(indeterminate),
                )
                .child(
                    div()
                        .text_size(FONT_LABEL)
                        .text_color(wb.on_surface_variant)
                        .child(p.message),
                )
        });

        let weak_recheck = main_weak.clone();
        let weak_update = main_weak;
        let url_input = self.scrcpy_url_input.clone();

        v_flex()
            .w_full()
            .gap(SPACE_LG)
            .child(page_header(
                "scrcpy 管理",
                "管理内置或系统 scrcpy 投屏组件",
                wb.on_surface,
                wb.on_surface_variant,
                wb.outline_variant,
            ))
            .child(status_card)
            .child(
                v_flex()
                    .gap(SPACE_XS)
                    .child(
                        div()
                            .text_size(FONT_CAPTION)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(wb.on_surface_variant)
                            .child("自定义 .zip 直链（留空自动获取最新版）"),
                    )
                    .child(wake_input(&url_input)),
            )
            .children(progress_el)
            .child(
                h_flex()
                    .gap(SPACE_SM)
                    .justify_end()
                    .child(wake_btn(
                        "set-scrcpy-recheck",
                        Some("refresh"),
                        "重新检测",
                        WakeBtnStyle::Subtle,
                        false,
                        cx.listener(move |_, _, _, cx| {
                            if let Some(app) = weak_recheck.as_ref().and_then(|w| w.upgrade()) {
                                app.read(cx).refresh_statuses();
                            }
                        }),
                        theme,
                    ))
                    .child(wake_btn_loading(
                        "set-scrcpy-update",
                        Some("download"),
                        if updating {
                            "正在下载/安装"
                        } else {
                            "一键下载 / 更新 scrcpy"
                        },
                        WakeBtnStyle::Primary,
                        updating,
                        updating,
                        cx.listener(move |this, _, _, cx| {
                            let url = this.scrcpy_url_input.read(cx).value().to_string();
                            if let Some(app) = weak_update.as_ref().and_then(|w| w.upgrade()) {
                                app.update(cx, |a, cx| {
                                    a.scrcpy_custom_url = url;
                                    a.start_scrcpy_update();
                                    cx.notify();
                                });
                            }
                            cx.notify();
                        }),
                        theme,
                    )),
            )
            .into_any_element()
    }

    fn render_advanced(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());

        let main_weak = cx.try_global::<AppBridge>().map(|b| b.main_app.clone());
        let w1 = main_weak.clone();
        let w2 = main_weak;
        let data_dir = crate::adb::app_data_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "-".into());

        v_flex()
            .w_full()
            .gap(SPACE_LG)
            .child(page_header(
                "高级操作",
                "全局 ADB 服务管理与本地数据目录",
                wb.on_surface,
                wb.on_surface_variant,
                wb.outline_variant,
            ))
            .child(
                v_flex()
                    .w_full()
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.outline_variant)
                    .p(SPACE_LG)
                    .gap(SPACE_MD)
                    .child(info_row(
                        "数据目录",
                        data_dir.clone(),
                        wb.on_surface,
                        wb.on_surface_variant,
                        Some(self.copy_icon_btn(
                            "adv-data-dir",
                            data_dir,
                            wb.success,
                            wb.on_surface_variant,
                            cx,
                        )),
                    ))
                    .child(
                        h_flex()
                            .gap(SPACE_SM)
                            .pt(SPACE_MD)
                            .border_t_1()
                            .border_color(wb.outline_variant)
                            .child(wake_btn(
                                "adv-restart-adb",
                                Some("refresh"),
                                "重启 ADB 服务",
                                WakeBtnStyle::Subtle,
                                false,
                                cx.listener(move |_, _, _, cx| {
                                    if let Some(app) = w1.as_ref().and_then(|w| w.upgrade()) {
                                        app.read(cx).restart_adb();
                                    }
                                }),
                                theme,
                            ))
                            .child({
                                let confirming = self
                                    .disconnect_confirm_at
                                    .is_some_and(|at| at.elapsed() < Duration::from_millis(3500));
                                wake_btn(
                                    "adv-disconnect-all",
                                    Some("link_off"),
                                    if confirming {
                                        "再次点击确认断开"
                                    } else {
                                        "断开所有无线连接"
                                    },
                                    if confirming {
                                        WakeBtnStyle::Danger
                                    } else {
                                        WakeBtnStyle::Subtle
                                    },
                                    false,
                                    cx.listener(move |this, _, _, cx| {
                                        let confirmed = this
                                            .disconnect_confirm_at
                                            .is_some_and(|at| {
                                                at.elapsed() < Duration::from_millis(3500)
                                            });
                                        if !confirmed {
                                            this.arm_disconnect_confirm(cx);
                                            return;
                                        }
                                        this.disconnect_confirm_at = None;
                                        if let Some(app) = w2.as_ref().and_then(|w| w.upgrade()) {
                                            app.read(cx).disconnect_all_wireless();
                                        }
                                        cx.notify();
                                    }),
                                    theme,
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_about(&self, cx: &Context<Self>) -> AnyElement {
        let wb = theme::workbench(cx.theme().mode.is_dark());
        let logo = std::sync::Arc::new(gpui_kit::Image::from_bytes(
            gpui_kit::ImageFormat::Png,
            include_bytes!("../../assets/icon.png").to_vec(),
        ));

        v_flex()
            .w_full()
            .pt(zpx(40.))
            .items_center()
            .gap(SPACE_SM)
            .child(gpui_kit::img(logo).size(zpx(72.)))
            .child(
                div()
                    .text_size(FONT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(wb.on_surface)
                    .child("DroidLink"),
            )
            .child(
                div()
                    .text_size(FONT_CAPTION)
                    .text_color(wb.on_surface_variant)
                    .child(format!("版本 {}", env!("CARGO_PKG_VERSION"))),
            )
            .child(
                div()
                    .pt(SPACE_XS)
                    .text_size(FONT_ROW_TITLE)
                    .text_color(wb.on_surface_variant)
                    .child("纯 Rust (GPUI) Android 无线调试、APK 安装与 scrcpy 投屏工具"),
            )
            .child(
                div()
                    .w(zpx(120.))
                    .my(SPACE_MD)
                    .h(px(1.))
                    .bg(wb.outline_variant),
            )
            .child(
                div()
                    .text_size(FONT_LABEL)
                    .text_color(wb.outline)
                    .child("MIT License · Precision Technical Workbench"),
            )
            .into_any_element()
    }

    fn copy_icon_btn(
        &self,
        key: &'static str,
        value: String,
        success: gpui_kit::Hsla,
        muted_fg: gpui_kit::Hsla,
        cx: &Context<Self>,
    ) -> AnyElement {
        let copied = self.is_copied(key);
        div()
            .id(key)
            .size(zpx(24.))
            .flex_shrink_0()
            .rounded(RADIUS_MD)
            .flex()
            .items_center()
            .justify_center()
            .tooltip(move |window, cx| {
                Tooltip::new(if copied { "已复制" } else { "复制" }).build(window, cx)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.copy_path(key, value.clone(), cx);
            }))
            .child(
                ms_icon(if copied { "check" } else { "content_copy" }, 14.)
                    .text_color(if copied { success } else { muted_fg }),
            )
            .into_any_element()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (wb, ring, win_controls) = {
            let theme = cx.theme();
            (
                theme::workbench(theme.mode.is_dark()),
                theme.ring,
                render_window_controls(window, theme),
            )
        };
        let (back_fh, back_focused) =
            crate::ui::keyed_focus("settings-back-btn-focus", true, window, cx);
        let content = match self.tab {
            SettingsTab::Appearance => self.render_appearance(cx),
            SettingsTab::Adb => self.render_adb(cx),
            SettingsTab::Scrcpy => self.render_scrcpy(cx),
            SettingsTab::Advanced => self.render_advanced(cx),
            SettingsTab::About => self.render_about(cx),
        };

        v_flex()
            .track_focus(&self.focus_handle)
            .size_full()
            .min_h_0()
            .bg(wb.surface)
            .text_color(wb.on_surface)
            .font(theme::ui_font())
            .on_action(cx.listener(|_, _: &super::CloseOverlay, window, _| {
                window.remove_window();
            }))
            .on_action(cx.listener(|_, _: &super::ZoomIn, _, cx| {
                crate::ui_zoom::step_in(cx);
            }))
            .on_action(cx.listener(|_, _: &super::ZoomOut, _, cx| {
                crate::ui_zoom::step_out(cx);
            }))
            .on_action(cx.listener(|_, _: &super::ZoomReset, _, cx| {
                crate::ui_zoom::reset(cx);
            }))
            .child(
                h_flex()
                    .w_full()
                    .h(BAND_HEIGHT)
                    .flex_shrink_0()
                    .px(SPACE_LG)
                    .bg(wb.surface_lowest)
                    .border_b_1()
                    .border_color(wb.outline_variant)
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .items_center()
                            .gap(SPACE_SM)
                            .child(
                                div()
                                    .id("settings-back-btn")
                                    .track_focus(&back_fh)
                                    .size(zpx(32.))
                                    .flex_shrink_0()
                                    .rounded(RADIUS_MD)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(back_focused, |el| {
                                        el.shadow(crate::ui::focus_ring_shadow(ring))
                                    })
                                    .text_color(wb.on_surface_variant)
                                    .hover(move |s| {
                                        s.bg(wb.surface_high).text_color(wb.on_surface)
                                    })
                                    .tooltip(|window, cx| {
                                        Tooltip::new("返回工作台").build(window, cx)
                                    })
                                    .on_key_down(|ev: &gpui_kit::KeyDownEvent, window, cx| {
                                        if crate::ui::is_activate_key(ev) {
                                            cx.stop_propagation();
                                            window.remove_window();
                                        }
                                    })
                                    .on_click(|_, window, _| {
                                        window.remove_window();
                                    })
                                    .child(ms_icon("arrow_back", 18.)),
                            )
                            .child(
                                div()
                                    .text_size(FONT_BODY)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(wb.on_surface)
                                    .child("系统设置"),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(win_controls),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_sidebar(window, cx))
                    .child(
                        div()
                            .id("settings-content-scroll")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scrollbar()
                            .child(
                                div()
                                    .w_full()
                                    .p(SPACE_XXL)
                                    .child(
                                        div()
                                            .w_full()
                                            .max_w(CONTENT_MAX_W_NARROW)
                                            .child(content),
                                    ),
                            ),
                    ),
            )
    }
}

fn page_header(
    title: &str,
    subtitle: &str,
    fg: gpui_kit::Hsla,
    muted_fg: gpui_kit::Hsla,
    border_col: gpui_kit::Hsla,
) -> AnyElement {
    v_flex()
        .pb(SPACE_LG)
        .border_b_1()
        .border_color(border_col)
        .gap(SPACE_XS)
        .child(
            div()
                .font_family(theme::headline_font())
                .text_size(FONT_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(FONT_ROW_TITLE)
                .text_color(muted_fg)
                .child(subtitle.to_string()),
        )
        .into_any_element()
}

fn info_row(
    label: &str,
    value: String,
    val_color: gpui_kit::Hsla,
    muted_fg: gpui_kit::Hsla,
    trailing: Option<AnyElement>,
) -> AnyElement {
    h_flex()
        .w_full()
        .gap(SPACE_MD)
        .items_center()
        .justify_between()
        .child(
            div()
                .flex_shrink_0()
                .text_size(FONT_CAPTION)
                .text_color(muted_fg)
                .child(label.to_string()),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .justify_end()
                .items_center()
                .gap(SPACE_XS)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(theme::mono_font())
                        .text_size(FONT_CAPTION)
                        .text_color(val_color)
                        .child(value),
                )
                .children(trailing),
        )
        .into_any_element()
}
