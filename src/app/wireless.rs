use super::*;
use crate::adb;
use crate::mdns::{self, MdnsServiceKind};
use crate::theme::{self, ActiveAntTheme as _};
use crate::ui::{
    AntButton, AntEmpty, AntSegmented, ant_input, focus_ring_shadow, is_activate_key,
    keyed_focus, ms_icon, zpx,
};
use gpui_kit::{
    AnyElement, Bounds, FontWeight, InteractiveElement as _, KeyDownEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill,
    point, prelude::FluentBuilder as _, px, rgb, size,
    component::{Sizable as _, h_flex, scroll::ScrollableElement as _, spinner::Spinner, v_flex},
};

impl QuickLinkApp {
    fn submit_pair(&mut self, cx: &mut Context<Self>) {
        if self.pair_busy {
            return;
        }
        let addr = self.pair_address_input.read(cx).value().trim().to_string();
        let code = self.pair_code_input.read(cx).value().trim().to_string();
        if addr.is_empty() || !addr.contains(':') {
            self.pair_error = Some("请输入有效的配对地址（格式：IP:端口）".to_string());
            cx.notify();
            return;
        }
        if code.is_empty() {
            self.pair_error = Some("请输入 6 位配对码".to_string());
            cx.notify();
            return;
        }
        self.pair_error = None;
        self.pair_busy = true;
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let res = adb::pair_device(addr, code).await;
            let _ = tx.send(AppEvent::WirelessOpFinished {
                op: WirelessOp::Pair,
                context: "配对设备".into(),
                result: res,
            });
        });
        cx.notify();
    }

    fn submit_connect(&mut self, cx: &mut Context<Self>) {
        if self.connect_busy {
            return;
        }
        let addr = self.connect_address_input.read(cx).value().trim().to_string();
        if addr.is_empty() || !addr.contains(':') {
            self.connect_error = Some("请输入有效的连接地址（格式：IP:端口）".to_string());
            cx.notify();
            return;
        }
        self.connect_error = None;
        self.connect_busy = true;
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let res = adb::connect_device(addr).await;
            let _ = tx.send(AppEvent::WirelessOpFinished {
                op: WirelessOp::Connect,
                context: "连接设备".into(),
                result: res,
            });
        });
        cx.notify();
    }

    pub(super) fn render_wireless_topbar_controls(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let ant = cx.ant_theme();
        let center = h_flex()
            .items_center()
            .gap(ant.map.size_xs)
            .child(ms_icon("wifi", 16.).text_color(ant.map.color_primary))
            .child(
                div()
                    .text_size(ant.map.font_size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ant.map.color_text)
                    .child("无线调试"),
            )
            .into_any_element();
        (center, None)
    }

    fn render_wireless_segment_tabs(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = [
            (WirelessTab::Code, "lock", "配对码"),
            (WirelessTab::Qr, "qr_code_2", "扫码 QR"),
            (WirelessTab::Connect, "link", "手动连接"),
        ];
        let weak = cx.weak_entity();
        let segmented = AntSegmented::new(
            "wl-seg",
            &tabs,
            self.wireless_tab,
            self.wireless_tab_pos_now(),
            96.,
        )
        .on_select(move |tab, _, cx| {
            let _ = weak.update(cx, |this, cx| this.set_wireless_tab(tab, cx));
        });

        let ant = cx.ant_theme();
        h_flex()
            .w_full()
            .h(ant.components.layout.subheader_height)
            .flex_shrink_0()
            .px(ant.map.size_lg)
            .border_b_1()
            .border_color(ant.alias.color_split)
            .items_center()
            .child(segmented)
            .into_any_element()
    }

    pub(super) fn render_mdns_card(
        &self,
        id_prefix: &'static str,
        idx: usize,
        d: DiscoveredMdnsDevice,
        ant: &theme::AntTheme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let map = ant.map;
        let alias = ant.alias;
        let ring = map.color_primary;
        let is_pair = d.service_kind == MdnsServiceKind::Pairing;
        let addr = d.address.clone();
        let addr_key = d.address.clone();
        let connecting = self.mdns_connecting_addr.as_deref() == Some(addr.as_str());
        let any_connecting = self.mdns_connecting_addr.is_some();
        let interactive = is_pair || !any_connecting;
        let (card_fh, card_focused) =
            keyed_focus(format!("{id_prefix}-focus:{idx}"), interactive, window, cx);
        v_flex()
            .id((id_prefix, idx))
            .track_focus(&card_fh)
            .w_full()
            .h(zpx(64.))
            .flex_shrink_0()
            .px(map.size_sm)
            .py(zpx(10.))
            .justify_center()
            .rounded(map.border_radius_lg)
            .bg(map.color_bg_container)
            .border_1()
            .border_color(map.color_border_secondary)
            .gap(map.size_xxs)
            .when(card_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .when(!is_pair && any_connecting && !connecting, |el| el.opacity(0.6))
            .when(interactive, |el| {
                el.cursor_pointer()
                    .hover(move |s| {
                        s.bg(alias.control_item_bg_hover)
                            .border_color(map.color_primary_border)
                    })
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                        if !is_activate_key(ev) {
                            return;
                        }
                        cx.stop_propagation();
                        if is_pair {
                            this.pair_address_input.update(cx, |input, cx| {
                                input.set_value(addr_key.clone(), window, cx);
                            });
                            this.set_wireless_tab(WirelessTab::Code, cx);
                            this.active_nav = NavTab::Wireless;
                            cx.notify();
                        } else if this.mdns_connecting_addr.is_none() {
                            let a = addr_key.clone();
                            this.mdns_connecting_addr = Some(a.clone());
                            let tx = this.event_tx.clone();
                            this.rt.spawn(async move {
                                let addr_done = a.clone();
                                let res = adb::connect_device(a).await;
                                let _ = tx.send(AppEvent::WirelessOpFinished {
                                    op: WirelessOp::MdnsConnect(addr_done),
                                    context: "连接设备".into(),
                                    result: res,
                                });
                            });
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if is_pair {
                            this.pair_address_input.update(cx, |input, cx| {
                                input.set_value(addr.clone(), window, cx);
                            });
                            this.set_wireless_tab(WirelessTab::Code, cx);
                            this.active_nav = NavTab::Wireless;
                            cx.notify();
                        } else {
                            if this.mdns_connecting_addr.is_some() {
                                return;
                            }
                            let a = addr.clone();
                            this.mdns_connecting_addr = Some(a.clone());
                            let tx = this.event_tx.clone();
                            this.rt.spawn(async move {
                                let addr_done = a.clone();
                                let res = adb::connect_device(a).await;
                                let _ = tx.send(AppEvent::WirelessOpFinished {
                                    op: WirelessOp::MdnsConnect(addr_done),
                                    context: "连接设备".into(),
                                    result: res,
                                });
                            });
                            cx.notify();
                        }
                    }))
            })
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(map.size_xs)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::mono_font())
                            .text_size(map.font_size_sm)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(map.color_text)
                            .child(d.address),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(map.font_size_sm)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if connecting {
                                map.color_text_tertiary
                            } else if is_pair {
                                map.color_warning_text
                            } else {
                                map.color_primary_text
                            })
                            .child(if connecting {
                                "连接中"
                            } else if is_pair {
                                "填入配对"
                            } else {
                                "立即连接"
                            }),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(zpx(6.))
                    .child(ms_icon("wifi", 14.).text_color(alias.color_icon))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::mono_font())
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
                            .child(d.instance_name),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_wireless_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;
        let mdns_list = self.mdns_devices.clone();

        let header = h_flex()
            .w_full()
            .h(layout.subheader_height)
            .flex_shrink_0()
            .px(map.size_sm)
            .border_b_1()
            .border_color(alias.color_split)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap(map.size_xs)
                    .child(
                        div()
                            .text_size(map.font_size)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(map.color_text)
                            .child("局域网发现"),
                    )
                    .child(
                        div()
                            .px(zpx(6.))
                            .py(zpx(1.))
                            .rounded(map.border_radius_xs)
                            .bg(map.color_fill_tertiary)
                            .text_size(map.font_size_sm)
                            .text_color(map.color_text_secondary)
                            .child(mdns_list.len().to_string()),
                    ),
            )
            .child(
                div()
                    .text_size(map.font_size_sm)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(map.color_success)
                    .child("mDNS 监听中"),
            );

        let body: AnyElement = if mdns_list.is_empty() {
            v_flex()
                .w_full()
                .py(zpx(40.))
                .px(map.size_sm)
                .items_center()
                .gap(map.size_xs)
                .child(Spinner::new().with_size(zpx(16.)).color(map.color_text_tertiary))
                .child(
                    div()
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text_secondary)
                        .child("正在监听局域网设备"),
                )
                .child(
                    div()
                        .text_size(map.font_size_sm)
                        .text_color(map.color_text_tertiary)
                        .child("_adb-tls-pairing / _adb-tls-connect"),
                )
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .px(map.size_sm)
                .gap(map.size_xs)
                .children(
                    mdns_list
                        .into_iter()
                        .enumerate()
                        .map(|(idx, d)| {
                            self.render_mdns_card("wl-mdns-row", idx, d, &ant, window, cx)
                        }),
                )
                .into_any_element()
        };

        v_flex()
            .size_full()
            .min_h_0()
            .child(header)
            .child(
                div()
                    .id("wireless-mdns-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(v_flex().w_full().pt(map.size_sm).pb(map.size_sm).child(body)),
            )
            .into_any_element()
    }

    pub(super) fn render_wireless_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let seg_bar = self.render_wireless_segment_tabs(window, cx);
        let ant = cx.ant_theme().clone();
        let map = ant.map;
        let alias = ant.alias;
        let layout = ant.components.layout;

        let form: AnyElement = match self.wireless_tab {
            WirelessTab::Code => v_flex()
                .w_full()
                .gap(map.size)
                .child(
                    v_flex()
                        .gap(map.size_xxs)
                        .child(
                            div()
                                .font_family(theme::headline_font())
                                .text_size(map.font_size_xl)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(map.color_text)
                                .child("使用配对码配对"),
                        )
                        .child(
                            div()
                                .text_size(map.font_size)
                                .text_color(map.color_text_secondary)
                                .child("在手机「开发者选项 → 无线调试 → 使用配对码配对设备」中查看 IP:端口 与 6 位配对码。"),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .p(map.size)
                        .rounded(map.border_radius_lg)
                        .bg(map.color_bg_container)
                        .border_1()
                        .border_color(map.color_border_secondary)
                        .gap(map.size)
                        .on_key_down(cx.listener(|this, ev: &gpui_kit::KeyDownEvent, _, cx| {
                            if ev.keystroke.key.as_str() == "enter" {
                                this.submit_pair(cx);
                            }
                        }))
                        .child(
                            h_flex()
                                .w_full()
                                .gap(map.size)
                                .items_end()
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(map.size_xxs)
                                        .child(
                                            div()
                                                .text_size(map.font_size_sm)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(map.color_text_secondary)
                                                .child("配对地址 (IP:端口)"),
                                        )
                                        .child(ant_input(&self.pair_address_input, cx)),
                                )
                                .child(
                                    v_flex()
                                        .w(zpx(180.))
                                        .gap(map.size_xxs)
                                        .child(
                                            div()
                                                .text_size(map.font_size_sm)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(map.color_text_secondary)
                                                .child("6 位配对码"),
                                        )
                                        .child(ant_input(&self.pair_code_input, cx)),
                                ),
                        )
                        .when_some(self.pair_error.clone(), |el, err| {
                            el.child(
                                div()
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_error_text)
                                    .child(err),
                            )
                        })
                        .child(
                            h_flex()
                                .pt(map.size_sm)
                                .border_t_1()
                                .border_color(alias.color_split)
                                .justify_end()
                                .child(
                                    AntButton::new(
                                        "do-pair",
                                        if self.pair_busy {
                                            "正在配对"
                                        } else {
                                            "执行配对"
                                        },
                                    )
                                    .icon("check")
                                    .primary()
                                    .loading(self.pair_busy)
                                    .disabled(self.pair_busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_pair(cx);
                                    })),
                                ),
                        ),
                )
                .into_any_element(),
            WirelessTab::Qr => {
                let info_banner = h_flex()
                    .w_full()
                    .p(map.size_sm)
                    .rounded(map.border_radius_lg)
                    .bg(map.color_info_bg)
                    .border_1()
                    .border_color(map.color_info_border)
                    .items_center()
                    .gap(map.size_xs)
                    .child(ms_icon("info", 18.).text_color(map.color_info))
                    .child(
                        div()
                            .flex_1()
                            .text_size(map.font_size)
                            .text_color(map.color_text)
                            .child("请确保电脑与手机在同一局域网，且防火墙未拦截 mDNS (UDP 5353)。"),
                    );

                let qr_card = match self.qr_session.clone() {
                    Some(session) => h_flex()
                        .w_full()
                        .p(map.size)
                        .rounded(map.border_radius_lg)
                        .bg(map.color_bg_container)
                        .border_1()
                        .border_color(map.color_border_secondary)
                        .gap(map.size_lg)
                        .items_center()
                        .child(
                            div()
                                .p(map.size_sm)
                                .rounded(map.border_radius)
                                .bg(rgb(0xffffff))
                                .child(render_qr_code(
                                    session.qr_width,
                                    session.qr_modules,
                                    136.,
                                    map.border_radius,
                                )),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .gap(map.size_sm)
                                .child(
                                    v_flex()
                                        .gap(map.size_xs)
                                        .child(qr_meta_row(
                                            "状态",
                                            "等待手机扫码",
                                            map.color_warning_text,
                                            map.color_text_secondary,
                                            map.font_size_sm,
                                            map.font_size,
                                        ))
                                        .child(qr_meta_row(
                                            "服务名",
                                            &session.service_name,
                                            map.color_text,
                                            map.color_text_secondary,
                                            map.font_size_sm,
                                            map.font_size,
                                        ))
                                        .child(qr_meta_row(
                                            "配对密码",
                                            &session.password,
                                            map.color_text,
                                            map.color_text_secondary,
                                            map.font_size_sm,
                                            map.font_size,
                                        )),
                                )
                                .child(
                                    h_flex().child(
                                        AntButton::new("gen-qr", "生成 / 刷新配对二维码")
                                            .icon("qr_code_scanner")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.qr_session =
                                                    Some(mdns::create_qr_session(&this.mdns_state));
                                                cx.notify();
                                            })),
                                    ),
                                ),
                        )
                        .into_any_element(),
                    None => {
                        let action = AntButton::new("gen-qr", "生成 / 刷新配对二维码")
                            .icon("qr_code_scanner")
                            .primary()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.qr_session =
                                    Some(mdns::create_qr_session(&this.mdns_state));
                                cx.notify();
                            }));
                        div()
                            .w_full()
                            .rounded(map.border_radius_lg)
                            .bg(map.color_bg_container)
                            .border_1()
                            .border_color(map.color_border_secondary)
                            .child(
                                AntEmpty::new("qr_code_2", "生成配对二维码")
                                    .description("使用 Android 手机「无线调试 → 使用二维码配对」扫描")
                                    .action(action),
                            )
                            .into_any_element()
                    }
                };

                v_flex()
                    .w_full()
                    .gap(map.size)
                    .child(info_banner)
                    .child(qr_card)
                    .into_any_element()
            }
            WirelessTab::Connect => v_flex()
                .w_full()
                .gap(map.size)
                .child(
                    v_flex()
                        .gap(map.size_xxs)
                        .child(
                            div()
                                .font_family(theme::headline_font())
                                .text_size(map.font_size_xl)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(map.color_text)
                                .child("手动连接设备"),
                        )
                        .child(
                            div()
                                .text_size(map.font_size)
                                .text_color(map.color_text_secondary)
                                .child("输入手机「无线调试」页面显示的 IP:端口（或 USB 开启 tcpip 后的 IP:5555）。"),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .p(map.size)
                        .rounded(map.border_radius_lg)
                        .bg(map.color_bg_container)
                        .border_1()
                        .border_color(map.color_border_secondary)
                        .gap(map.size_xs)
                        .on_key_down(cx.listener(|this, ev: &gpui_kit::KeyDownEvent, _, cx| {
                            if ev.keystroke.key.as_str() == "enter" {
                                this.submit_connect(cx);
                            }
                        }))
                        .child(
                            h_flex()
                                .w_full()
                                .gap(map.size_sm)
                                .items_end()
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(map.size_xxs)
                                        .child(
                                            div()
                                                .text_size(map.font_size_sm)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(map.color_text_secondary)
                                                .child("连接地址 (IP:端口)"),
                                        )
                                        .child(ant_input(&self.connect_address_input, cx)),
                                )
                                .child(
                                    AntButton::new(
                                        "do-connect",
                                        if self.connect_busy {
                                            "正在连接"
                                        } else {
                                            "连接设备"
                                        },
                                    )
                                    .icon("wifi")
                                    .primary()
                                    .loading(self.connect_busy)
                                    .disabled(self.connect_busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_connect(cx);
                                    })),
                                ),
                        )
                        .when_some(self.connect_error.clone(), |el, err| {
                            el.child(
                                div()
                                    .text_size(map.font_size_sm)
                                    .text_color(map.color_error_text)
                                    .child(err),
                            )
                        }),
                )
                .into_any_element(),
        };

        let scroll_area = div()
            .id("wireless-pane-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .w_full()
                    .px(map.size_lg)
                    .py(map.size)
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(layout.content_max_w_narrow)
                            .gap(map.size)
                            .child(form),
                    ),
            );

        v_flex()
            .size_full()
            .min_h_0()
            .child(seg_bar)
            .child(scroll_area)
            .into_any_element()
    }
}

fn qr_meta_row(
    label: &str,
    val: &str,
    val_color: gpui_kit::Hsla,
    muted_fg: gpui_kit::Hsla,
    label_size: Pixels,
    val_size: Pixels,
) -> AnyElement {
    h_flex()
        .gap(zpx(12.))
        .items_center()
        .child(
            div()
                .w(zpx(64.))
                .text_size(label_size)
                .text_color(muted_fg)
                .child(label.to_string()),
        )
        .child(
            div()
                .font_family(theme::mono_font())
                .text_size(val_size)
                .font_weight(FontWeight::MEDIUM)
                .text_color(val_color)
                .child(val.to_string()),
        )
        .into_any_element()
}

fn render_qr_code(
    width: usize,
    modules: Vec<bool>,
    box_size: f32,
    radius: Pixels,
) -> impl IntoElement {
    let scaled = box_size * crate::ui_zoom::factor();
    canvas(
        move |_bounds, _window, _cx| (width, modules),
        move |bounds, (w, mods), window, _cx| {
            window.paint_quad(fill(bounds, rgb(0xffffff)));
            if w == 0 || mods.len() < w * w {
                return;
            }
            let quiet = 4usize;
            let total_modules = w + quiet * 2;
            let cell_px = scaled / total_modules as f32;

            for y in 0..w {
                for x in 0..w {
                    if mods[y * w + x] {
                        let origin = point(
                            bounds.origin.x + px((x + quiet) as f32 * cell_px),
                            bounds.origin.y + px((y + quiet) as f32 * cell_px),
                        );
                        let cell_bounds =
                            Bounds::new(origin, size(px(cell_px + 0.35), px(cell_px + 0.35)));
                        window.paint_quad(fill(cell_bounds, rgb(0x000000)));
                    }
                }
            }
        },
    )
    .size(px(scaled))
    .rounded(radius)
    .flex_shrink_0()
}
