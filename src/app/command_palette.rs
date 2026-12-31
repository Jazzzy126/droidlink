use super::*;
use crate::adb;
use crate::mdns::MdnsServiceKind;
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{AntButton, AntKbd, AntTag, ButtonSize, ButtonVariant, TagColor, ms_icon, shortcut_label, zpx};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
    component::{
        ActiveTheme as _, h_flex, input::Input, scroll::ScrollableElement as _, v_flex,
    },
};

#[derive(Clone)]
enum PaletteAction {
    SelectDevice(String),
    ConnectMdns(String),
    FillPairMdns(String),
    ToggleMirrorCurrent,
    EnableTcpipCurrent,
    RestartAdb,
    DisconnectAll,
    Refresh,
    Navigate(NavTab),
    OpenSettings(SettingsTab),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PaletteCategory {
    Command,
    Device,
    Navigation,
}

#[derive(Clone)]
struct PaletteEntry {
    label: String,
    subtitle: String,
    icon: &'static str,
    badge: String,
    category: PaletteCategory,
    action: PaletteAction,
}

impl QuickLinkApp {
    pub(super) fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = true;
        self.palette_selected = 0;
        self.palette_filter = PaletteFilter::All;
        self.palette_query_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn build_all_palette_entries(&self) -> Vec<PaletteEntry> {
        let mut entries = Vec::new();

        if let Some(dev) = self.current_device() {
            let mirroring = self.is_mirroring(&dev.serial);
            let model = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
            let mut cmd_sub = format!("scrcpy -s {}", dev.serial);
            if self.scrcpy_config.max_size > 0 {
                cmd_sub.push_str(&format!(" --max-size {}", self.scrcpy_config.max_size));
            }
            if self.scrcpy_config.max_fps > 0 {
                cmd_sub.push_str(&format!(" --max-fps {}", self.scrcpy_config.max_fps));
            }
            entries.push(PaletteEntry {
                label: if mirroring {
                    format!("停止当前设备投屏 ({model})")
                } else {
                    format!("立即启动 scrcpy 投屏 ({model})")
                },
                subtitle: cmd_sub,
                icon: if mirroring { "stop" } else { "cast" },
                badge: "命令".to_string(),
                category: PaletteCategory::Command,
                action: PaletteAction::ToggleMirrorCurrent,
            });
            if !dev.is_wireless && dev.state == "device" {
                entries.push(PaletteEntry {
                    label: "开启无线调试 (adb tcpip 5555)".to_string(),
                    subtitle: dev.serial.clone(),
                    icon: "wifi",
                    badge: "命令".to_string(),
                    category: PaletteCategory::Command,
                    action: PaletteAction::EnableTcpipCurrent,
                });
            }
        }

        entries.extend([
            PaletteEntry {
                label: "打开投屏参数设置".to_string(),
                subtitle: "分辨率、帧率、码率与窗口行为".to_string(),
                icon: "tune",
                badge: shortcut_label("Ctrl+4"),
                category: PaletteCategory::Navigation,
                action: PaletteAction::Navigate(NavTab::Scrcpy),
            },
            PaletteEntry {
                label: "安装本地 APK 至当前设备".to_string(),
                subtitle: "拖拽或选择 .apk 安装包".to_string(),
                icon: "deployed_code",
                badge: shortcut_label("Ctrl+3"),
                category: PaletteCategory::Navigation,
                action: PaletteAction::Navigate(NavTab::Apk),
            },
            PaletteEntry {
                label: "刷新设备列表".to_string(),
                subtitle: "adb devices -l".to_string(),
                icon: "refresh",
                badge: shortcut_label("Ctrl+R"),
                category: PaletteCategory::Command,
                action: PaletteAction::Refresh,
            },
            PaletteEntry {
                label: "重启 ADB 服务".to_string(),
                subtitle: "adb kill-server && start-server".to_string(),
                icon: "terminal",
                badge: "ADB".to_string(),
                category: PaletteCategory::Command,
                action: PaletteAction::RestartAdb,
            },
            PaletteEntry {
                label: "断开所有无线设备".to_string(),
                subtitle: "adb disconnect".to_string(),
                icon: "link_off",
                badge: "ADB".to_string(),
                category: PaletteCategory::Command,
                action: PaletteAction::DisconnectAll,
            },
            PaletteEntry {
                label: "切换到：设备管理".to_string(),
                subtitle: "查看概览、调试开关与文件浏览".to_string(),
                icon: "smartphone",
                badge: shortcut_label("Ctrl+1"),
                category: PaletteCategory::Navigation,
                action: PaletteAction::Navigate(NavTab::Devices),
            },
            PaletteEntry {
                label: "切换到：无线调试配对".to_string(),
                subtitle: "配对码、扫码 QR 或手动连接".to_string(),
                icon: "wifi",
                badge: shortcut_label("Ctrl+2"),
                category: PaletteCategory::Navigation,
                action: PaletteAction::Navigate(NavTab::Wireless),
            },
            PaletteEntry {
                label: "打开系统设置".to_string(),
                subtitle: "外观、ADB / scrcpy 管理".to_string(),
                icon: "settings",
                badge: shortcut_label("Ctrl+,"),
                category: PaletteCategory::Navigation,
                action: PaletteAction::OpenSettings(SettingsTab::Appearance),
            },
        ]);

        for dev in &self.devices {
            let name = dev.model.clone().unwrap_or_else(|| dev.serial.clone());
            entries.push(PaletteEntry {
                label: name,
                subtitle: format!(
                    "{} · {}",
                    dev.serial,
                    if dev.is_wireless { "无线" } else { "USB" }
                ),
                icon: if dev.is_wireless { "wifi" } else { "usb" },
                badge: "设备".to_string(),
                category: PaletteCategory::Device,
                action: PaletteAction::SelectDevice(dev.serial.clone()),
            });
        }

        for m in &self.mdns_devices {
            let is_pair = m.service_kind == MdnsServiceKind::Pairing;
            entries.push(PaletteEntry {
                label: m.address.clone(),
                subtitle: format!("{} · 局域网 mDNS", m.instance_name),
                icon: "wifi",
                badge: if is_pair { "配对" } else { "直连" }.to_string(),
                category: PaletteCategory::Device,
                action: if is_pair {
                    PaletteAction::FillPairMdns(m.address.clone())
                } else {
                    PaletteAction::ConnectMdns(m.address.clone())
                },
            });
        }

        entries
    }

    fn execute_palette_action(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette_open = false;
        window.focus(&self.focus_handle, cx);
        match action {
            PaletteAction::SelectDevice(serial) => {
                self.active_nav = NavTab::Devices;
                self.select_device(serial, window, cx);
            }
            PaletteAction::ConnectMdns(addr) => {
                let tx = self.event_tx.clone();
                self.rt.spawn(async move {
                    let res = adb::connect_device(addr).await;
                    let _ = tx.send(AppEvent::CommandFeedback {
                        context: "连接设备".into(),
                        result: res,
                        refresh_devices: true,
                    });
                });
            }
            PaletteAction::FillPairMdns(addr) => {
                self.pair_address_input
                    .update(cx, |input, cx| input.set_value(addr, window, cx));
                self.wireless_tab = WirelessTab::Code;
                self.active_nav = NavTab::Wireless;
            }
            PaletteAction::ToggleMirrorCurrent => {
                if let Some(dev) = self.current_device().cloned() {
                    if self.is_mirroring(&dev.serial) {
                        self.stop_mirror(&dev.serial, window, cx);
                    } else {
                        self.launch_mirror(&dev.serial, dev.model.as_deref(), window, cx);
                    }
                }
            }
            PaletteAction::EnableTcpipCurrent => {
                let serial = self.selected_serial.clone();
                let port = self.tcpip_port;
                let tx = self.event_tx.clone();
                self.rt.spawn(async move {
                    let res = adb::enable_tcpip(serial, port).await;
                    let _ = tx.send(AppEvent::CommandFeedback {
                        context: "开启 TCP/IP".into(),
                        result: res,
                        refresh_devices: false,
                    });
                });
            }
            PaletteAction::RestartAdb => self.restart_adb(),
            PaletteAction::DisconnectAll => self.disconnect_all_wireless(),
            PaletteAction::Refresh => self.refresh_current_page(cx),
            PaletteAction::Navigate(tab) => {
                self.active_nav = tab;
            }
            PaletteAction::OpenSettings(tab) => {
                settings_window::open_settings(tab, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn render_command_palette(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let overlay = cx.theme().overlay;
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let primary_fg = ant.components.button.primary_fg;
        let query = self.palette_query_input.read(cx).value().to_string();
        let q = query.trim().to_lowercase();

        let matched_all: Vec<PaletteEntry> = self
            .build_all_palette_entries()
            .into_iter()
            .filter(|e| {
                q.is_empty()
                    || e.label.to_lowercase().contains(&q)
                    || e.subtitle.to_lowercase().contains(&q)
                    || e.badge.to_lowercase().contains(&q)
            })
            .collect();
        let total_count = matched_all.len();

        let entries: Vec<PaletteEntry> = matched_all
            .into_iter()
            .filter(|e| match self.palette_filter {
                PaletteFilter::All => true,
                PaletteFilter::Devices => e.category == PaletteCategory::Device,
                PaletteFilter::Commands => e.category == PaletteCategory::Command,
                PaletteFilter::Navigation => e.category == PaletteCategory::Navigation,
            })
            .collect();

        let max_idx = entries.len().saturating_sub(1);
        if self.palette_selected > max_idx {
            self.palette_selected = max_idx;
        }
        let selected = self.palette_selected;

        let filter_tabs = [
            (PaletteFilter::All, format!("全部 ({total_count})")),
            (PaletteFilter::Devices, "设备".to_string()),
            (PaletteFilter::Commands, "ADB 命令".to_string()),
            (PaletteFilter::Navigation, "页面跳转".to_string()),
        ];

        let filter_bar = h_flex()
            .h(zpx(32.))
            .p(zpx(3.))
            .rounded(map.border_radius_lg)
            .bg(map.color_fill_tertiary)
            .items_center()
            .gap(zpx(2.))
            .children(filter_tabs.into_iter().enumerate().map(|(i, (f, label))| {
                let active = self.palette_filter == f;
                div()
                    .id(("pal-filter", i))
                    .h(zpx(24.))
                    .px(map.size_sm)
                    .rounded(map.border_radius_sm)
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_size(map.font_size_sm)
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .map(|el| {
                        if active {
                            el.bg(map.color_primary).text_color(primary_fg)
                        } else {
                            el.text_color(map.color_text_secondary)
                                .hover(move |s| s.text_color(map.color_text))
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.palette_filter = f;
                        this.palette_selected = 0;
                        cx.notify();
                    }))
                    .child(label)
            }));

        let rows: AnyElement = if entries.is_empty() {
            div()
                .w_full()
                .py(zpx(32.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(map.font_size_sm)
                .text_color(map.color_text_tertiary)
                .child("没有匹配的设备或命令")
                .into_any_element()
        } else {
            let entries_for_render = entries.clone();
            let mut action_rows: Vec<AnyElement> = Vec::new();
            let mut device_rows: Vec<AnyElement> = Vec::new();

            for (idx, entry) in entries_for_render.into_iter().enumerate() {
                let is_sel = idx == selected;
                let action = entry.action.clone();
                let badge_is_success = entry.badge == "直连";
                let category = entry.category;
                let row = h_flex()
                    .id(("palette-row", idx))
                    .w_full()
                    .p(map.size_xs)
                    .rounded(map.border_radius_lg)
                    .border_1()
                    .cursor_pointer()
                    .items_center()
                    .justify_between()
                    .gap(map.size_sm)
                    .map(|el| {
                        if is_sel {
                            el.bg(alias.control_item_bg_active)
                                .border_color(map.color_primary_border)
                        } else {
                            el.bg(gpui_kit::transparent_black())
                                .border_color(gpui_kit::transparent_black())
                                .hover(move |s| s.bg(alias.control_item_bg_hover))
                        }
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.execute_palette_action(action.clone(), window, cx);
                    }))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap(map.size_xs)
                            .child(
                                div()
                                    .size(zpx(32.))
                                    .flex_shrink_0()
                                    .rounded(map.border_radius_sm)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(if is_sel {
                                        map.color_primary
                                    } else {
                                        map.color_fill_tertiary
                                    })
                                    .child(ms_icon(entry.icon, 18.).text_color(if is_sel {
                                        primary_fg
                                    } else if badge_is_success {
                                        map.color_success
                                    } else {
                                        alias.color_icon
                                    })),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(zpx(2.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(map.font_size)
                                            .font_weight(if is_sel {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(map.color_text)
                                            .child(entry.label),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .font_family(theme::mono_font())
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_secondary)
                                            .child(entry.subtitle),
                                    ),
                            ),
                    )
                    .child(if is_sel {
                        AntKbd::new("Enter").accent(true).into_any_element()
                    } else if badge_is_success {
                        AntTag::new(entry.badge)
                            .color(TagColor::Success)
                            .into_any_element()
                    } else {
                        AntTag::new(entry.badge).into_any_element()
                    })
                    .into_any_element();

                if category == PaletteCategory::Device {
                    device_rows.push(row);
                } else {
                    action_rows.push(row);
                }
            }

            div()
                .id("palette-list")
                .track_scroll(&self.palette_scroll_handle)
                .max_h(zpx(340.))
                .overflow_y_scrollbar()
                .child(
                    v_flex()
                        .gap(map.size_sm)
                        .when(!action_rows.is_empty(), |el| {
                            el.child(
                                v_flex()
                                    .gap(map.size_xxs)
                                    .child(
                                        div()
                                            .px(map.size_xs)
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_tertiary)
                                            .child("常用指令"),
                                    )
                                    .children(action_rows),
                            )
                        })
                        .when(!device_rows.is_empty(), |el| {
                            el.child(
                                v_flex()
                                    .gap(map.size_xxs)
                                    .child(
                                        div()
                                            .px(map.size_xs)
                                            .text_size(map.font_size_sm)
                                            .text_color(map.color_text_tertiary)
                                            .child("已发现设备"),
                                    )
                                    .children(device_rows),
                            )
                        }),
                )
                .into_any_element()
        };

        let entries_for_keys = entries;
        div()
            .id("command-palette-backdrop")
            .absolute()
            .inset_0()
            .bg(overlay)
            .flex()
            .justify_center()
            .pt(zpx(96.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.palette_open = false;
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(move |this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "escape" => {
                        this.palette_open = false;
                        window.focus(&this.focus_handle, cx);
                        cx.notify();
                    }
                    "tab" => {
                        this.palette_filter = this.palette_filter.next();
                        this.palette_selected = 0;
                        cx.notify();
                    }
                    "down" => {
                        if !entries_for_keys.is_empty() {
                            this.palette_selected =
                                (this.palette_selected + 1) % entries_for_keys.len();
                            this.palette_scroll_handle
                                .scroll_to_item(this.palette_selected);
                            cx.notify();
                        }
                    }
                    "up" => {
                        if !entries_for_keys.is_empty() {
                            this.palette_selected = if this.palette_selected == 0 {
                                entries_for_keys.len() - 1
                            } else {
                                this.palette_selected - 1
                            };
                            this.palette_scroll_handle
                                .scroll_to_item(this.palette_selected);
                            cx.notify();
                        }
                    }
                    "enter" => {
                        if let Some(entry) = entries_for_keys.get(this.palette_selected) {
                            let action = entry.action.clone();
                            this.execute_palette_action(action, window, cx);
                        }
                    }
                    _ => {}
                }
            }))
            .child(
                v_flex()
                    .id("command-palette-dialog")
                    .w(zpx(672.))
                    .max_h(zpx(540.))
                    .p(map.size)
                    .gap(map.size_sm)
                    .bg(map.color_bg_elevated)
                    .border_1()
                    .border_color(map.color_border_secondary)
                    .rounded(map.border_radius_xl)
                    .shadow_lg()
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        h_flex()
                            .w_full()
                            .h(zpx(44.))
                            .px(map.size_sm)
                            .gap(map.size_xs)
                            .rounded(map.border_radius_lg)
                            .bg(map.color_bg_container)
                            .border_1()
                            .border_color(map.color_primary)
                            .items_center()
                            .child(ms_icon("search", 20.).text_color(map.color_primary))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(map.font_size)
                                    .child(Input::new(&self.palette_query_input).appearance(false)),
                            )
                            .child(AntKbd::new("Esc")),
                    )
                    .child(h_flex().child(filter_bar))
                    .child(rows)
                    .child(
                        h_flex()
                            .w_full()
                            .pt(map.size_xs)
                            .border_t_1()
                            .border_color(alias.color_split)
                            .items_center()
                            .justify_between()
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
                            .child(
                                h_flex()
                                    .gap(map.size_sm)
                                    .items_center()
                                    .child(
                                        h_flex()
                                            .gap(map.size_xxs)
                                            .items_center()
                                            .child(AntKbd::new("↑↓"))
                                            .child("选择"),
                                    )
                                    .child(
                                        h_flex()
                                            .gap(map.size_xxs)
                                            .items_center()
                                            .child(AntKbd::new("Enter"))
                                            .child("执行"),
                                    )
                                    .child(
                                        h_flex()
                                            .gap(map.size_xxs)
                                            .items_center()
                                            .child(AntKbd::new("Tab"))
                                            .child("切换分组"),
                                    ),
                            )
                            .child(
                                AntButton::new("palette-close-btn", "返回工作台")
                                    .variant(ButtonVariant::Text)
                                    .size(ButtonSize::Small)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.palette_open = false;
                                        window.focus(&this.focus_handle, cx);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
