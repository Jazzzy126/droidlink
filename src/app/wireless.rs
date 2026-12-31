use super::*;
use crate::adb;
use crate::mdns::{self, MdnsServiceKind};
use crate::theme;
use crate::ui::{
    CONTENT_MAX_W_NARROW, FONT_BODY, FONT_CAPTION, FONT_LABEL, FONT_ROW_TITLE, FONT_TITLE,
    ICON_TEXT_GAP, RADIUS_DEFAULT, RADIUS_LG, RADIUS_MD, RADIUS_XL, SPACE_LG,
    SPACE_MD, SPACE_SM, SPACE_XL, SPACE_XS, SPACE_XXL, SUBHEADER_HEIGHT, WakeBtnStyle,
    focus_ring_shadow, is_activate_key, keyed_focus, ms_icon, segment_on_shadow, wake_btn,
    wake_btn_loading, wake_input, zpx,
};
use gpui_kit::{
    AnyElement, Bounds, FontWeight, InteractiveElement as _, KeyDownEvent, MouseButton,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill,
    point, prelude::FluentBuilder as _, px, rgb, size,
    component::{
        ActiveTheme as _, Sizable as _, h_flex, scroll::ScrollableElement as _,
        spinner::Spinner, v_flex,
    },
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let ring = cx.theme().ring;
        let dark = cx.theme().mode.is_dark();
        let wb = theme::workbench(dark);
        let tabs = [
            (WirelessTab::Code, "配对码"),
            (WirelessTab::Qr, "扫码 QR"),
            (WirelessTab::Connect, "手动连接"),
        ];

        let focus_states: Vec<_> = tabs
            .iter()
            .map(|(tab, _)| keyed_focus(format!("wl-seg-focus:{}", tab.index()), true, window, cx))
            .collect();

        let segmented = h_flex()
            .h(zpx(32.))
            .p(zpx(3.))
            .rounded(RADIUS_LG)
            .bg(wb.surface_low)
            .border_1()
            .border_color(wb.outline_variant)
            .items_center()
            .gap(zpx(2.))
            .flex_shrink_0()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(tabs.into_iter().enumerate().map(|(i, (tab, label))| {
                let active = self.wireless_tab == tab;
                let (seg_fh, seg_focused) = focus_states[i].clone();
                h_flex()
                    .id(("wl-seg", tab.index()))
                    .track_focus(&seg_fh)
                    .h(zpx(24.))
                    .px(SPACE_MD)
                    .rounded(RADIUS_DEFAULT)
                    .items_center()
                    .justify_center()
                    .text_size(FONT_CAPTION)
                    .when(seg_focused, |el| el.shadow(focus_ring_shadow(ring)))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .map(|el| {
                        if active {
                            el.bg(if dark {
                                wb.surface_high
                            } else {
                                wb.surface_lowest
                            })
                            .shadow(segment_on_shadow(dark))
                            .text_color(wb.on_surface)
                        } else {
                            el.text_color(wb.on_surface_variant)
                                .hover(move |s| s.text_color(wb.on_surface))
                        }
                    })
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                        if is_activate_key(ev) {
                            cx.stop_propagation();
                            this.wireless_tab = tab;
                            this.pair_error = None;
                            this.connect_error = None;
                            if tab == WirelessTab::Qr && this.qr_session.is_none() {
                                this.qr_session =
                                    Some(mdns::create_qr_session(&this.mdns_state));
                            }
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.wireless_tab = tab;
                        this.pair_error = None;
                        this.connect_error = None;
                        if tab == WirelessTab::Qr && this.qr_session.is_none() {
                            this.qr_session =
                                Some(mdns::create_qr_session(&this.mdns_state));
                        }
                        cx.notify();
                    }))
                    .child(label)
            }));

        (segmented.into_any_element(), None)
    }

    pub(super) fn render_mdns_card(
        &self,
        id_prefix: &'static str,
        idx: usize,
        d: DiscoveredMdnsDevice,
        wb: theme::WorkbenchColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ring = cx.theme().ring;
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
            .p(SPACE_SM)
            .rounded(RADIUS_XL)
            .bg(wb.surface_low)
            .border_1()
            .border_color(wb.outline_variant)
            .gap(SPACE_XS)
            .when(card_focused, |el| el.shadow(focus_ring_shadow(ring)))
            .when(!is_pair && any_connecting && !connecting, |el| el.opacity(0.6))
            .when(interactive, |el| {
                el.hover(move |s| s.bg(wb.surface_high).border_color(wb.primary))
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                        if !is_activate_key(ev) {
                            return;
                        }
                        cx.stop_propagation();
                        if is_pair {
                            this.pair_address_input.update(cx, |input, cx| {
                                input.set_value(addr_key.clone(), window, cx);
                            });
                            this.pair_error = None;
                            this.wireless_tab = WirelessTab::Code;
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
                            this.pair_error = None;
                            this.wireless_tab = WirelessTab::Code;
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
                    .gap(SPACE_SM)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::mono_font())
                            .text_size(FONT_CAPTION)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(wb.on_surface)
                            .child(d.address),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(FONT_LABEL)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if connecting {
                                wb.on_surface_variant
                            } else if is_pair {
                                wb.secondary
                            } else {
                                wb.primary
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
                    .gap(ICON_TEXT_GAP)
                    .child(ms_icon("wifi", 14.).text_color(wb.on_surface_variant))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::mono_font())
                            .text_size(FONT_LABEL)
                            .text_color(wb.on_surface_variant)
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
        let wb = theme::workbench(cx.theme().mode.is_dark());
        let mdns_list = self.mdns_devices.clone();

        let header = h_flex()
            .w_full()
            .h(SUBHEADER_HEIGHT)
            .flex_shrink_0()
            .px(SPACE_MD)
            .items_center()
            .justify_between()
            .child(
                h_flex()
                    .items_center()
                    .gap(SPACE_SM)
                    .child(
                        div()
                            .text_size(FONT_BODY)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(wb.on_surface)
                            .child("局域网发现"),
                    )
                    .child(
                        div()
                            .px(zpx(6.))
                            .py(zpx(1.))
                            .rounded(RADIUS_DEFAULT)
                            .bg(wb.surface_high)
                            .text_size(FONT_LABEL)
                            .text_color(wb.on_surface_variant)
                            .child(mdns_list.len().to_string()),
                    ),
            )
            .child(
                div()
                    .text_size(FONT_LABEL)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(wb.success)
                    .child("mDNS 监听中"),
            );

        let body: AnyElement = if mdns_list.is_empty() {
            v_flex()
                .w_full()
                .py(zpx(40.))
                .px(SPACE_MD)
                .items_center()
                .gap(SPACE_SM)
                .child(Spinner::new().with_size(zpx(16.)).color(wb.on_surface_variant))
                .child(
                    div()
                        .text_size(FONT_CAPTION)
                        .text_color(wb.on_surface_variant)
                        .child("正在监听局域网设备"),
                )
                .child(
                    div()
                        .text_size(FONT_LABEL)
                        .text_color(wb.outline)
                        .child("_adb-tls-pairing / _adb-tls-connect"),
                )
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .px(SPACE_MD)
                .gap(SPACE_SM)
                .children(
                    mdns_list
                        .into_iter()
                        .enumerate()
                        .map(|(idx, d)| {
                            self.render_mdns_card("wl-mdns-row", idx, d, wb, window, cx)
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
                    .child(v_flex().w_full().pb(SPACE_MD).child(body)),
            )
            .into_any_element()
    }

    pub(super) fn render_wireless_pane(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let wb = theme::workbench(theme.mode.is_dark());

        let form: AnyElement = match self.wireless_tab {
            WirelessTab::Code => v_flex()
                .w_full()
                .gap(SPACE_LG)
                .child(
                    v_flex()
                        .gap(SPACE_XS)
                        .child(
                            div()
                                .font_family(theme::headline_font())
                                .text_size(FONT_TITLE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(wb.on_surface)
                                .child("使用配对码配对"),
                        )
                        .child(
                            div()
                                .text_size(FONT_ROW_TITLE)
                                .text_color(wb.on_surface_variant)
                                .child("在手机「开发者选项 → 无线调试 → 使用配对码配对设备」中查看 IP:端口 与 6 位配对码。"),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .p(SPACE_LG)
                        .rounded(RADIUS_XL)
                        .bg(wb.surface_low)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .gap(SPACE_LG)
                        .on_key_down(cx.listener(|this, ev: &gpui_kit::KeyDownEvent, _, cx| {
                            if ev.keystroke.key.as_str() == "enter" {
                                this.submit_pair(cx);
                            }
                        }))
                        .child(
                            h_flex()
                                .w_full()
                                .gap(SPACE_LG)
                                .items_end()
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(SPACE_XS)
                                        .child(
                                            div()
                                                .text_size(FONT_CAPTION)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(wb.on_surface_variant)
                                                .child("配对地址 (IP:端口)"),
                                        )
                                        .child(wake_input(&self.pair_address_input)),
                                )
                                .child(
                                    v_flex()
                                        .w(zpx(180.))
                                        .gap(SPACE_XS)
                                        .child(
                                            div()
                                                .text_size(FONT_CAPTION)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(wb.on_surface_variant)
                                                .child("6 位配对码"),
                                        )
                                        .child(wake_input(&self.pair_code_input)),
                                ),
                        )
                        .when_some(self.pair_error.clone(), |el, err| {
                            el.child(
                                div()
                                    .text_size(FONT_CAPTION)
                                    .text_color(wb.error)
                                    .child(err),
                            )
                        })
                        .child(
                            h_flex()
                                .pt(SPACE_MD)
                                .border_t_1()
                                .border_color(wb.outline_variant)
                                .justify_end()
                                .child(wake_btn_loading(
                                    "do-pair",
                                    Some("check"),
                                    if self.pair_busy {
                                        "正在配对"
                                    } else {
                                        "执行配对"
                                    },
                                    WakeBtnStyle::Primary,
                                    self.pair_busy,
                                    self.pair_busy,
                                    cx.listener(|this, _, _, cx| {
                                        this.submit_pair(cx);
                                    }),
                                    theme,
                                )),
                        ),
                )
                .into_any_element(),
            WirelessTab::Qr => {
                let info_banner = h_flex()
                    .w_full()
                    .p(SPACE_MD)
                    .rounded(RADIUS_XL)
                    .bg(wb.surface_low)
                    .border_1()
                    .border_color(wb.info)
                    .items_center()
                    .gap(SPACE_SM)
                    .child(ms_icon("info", 18.).text_color(wb.info))
                    .child(
                        div()
                            .flex_1()
                            .text_size(FONT_ROW_TITLE)
                            .text_color(wb.on_surface)
                            .child("请确保电脑与手机在同一局域网，且防火墙未拦截 mDNS (UDP 5353)。"),
                    );

                let qr_card = match self.qr_session.clone() {
                    Some(session) => h_flex()
                        .w_full()
                        .p(SPACE_LG)
                        .rounded(RADIUS_XL)
                        .bg(wb.surface_low)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .gap(SPACE_XL)
                        .items_center()
                        .child(
                            div()
                                .p(SPACE_MD)
                                .rounded(RADIUS_MD)
                                .bg(rgb(0xffffff))
                                .border_1()
                                .border_color(wb.outline_variant)
                                .child(render_qr_code(
                                    session.qr_width,
                                    session.qr_modules,
                                    136.,
                                )),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .gap(SPACE_MD)
                                .child(
                                    v_flex()
                                        .gap(SPACE_SM)
                                        .child(qr_meta_row(
                                            "状态",
                                            "等待手机扫码",
                                            wb.secondary,
                                            wb.on_surface_variant,
                                        ))
                                        .child(qr_meta_row(
                                            "服务名",
                                            &session.service_name,
                                            wb.on_surface,
                                            wb.on_surface_variant,
                                        ))
                                        .child(qr_meta_row(
                                            "配对密码",
                                            &session.password,
                                            wb.on_surface,
                                            wb.on_surface_variant,
                                        )),
                                )
                                .child(h_flex().child(wake_btn(
                                    "gen-qr",
                                    Some("qr_code_scanner"),
                                    "生成 / 刷新配对二维码",
                                    WakeBtnStyle::Subtle,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.qr_session =
                                            Some(mdns::create_qr_session(&this.mdns_state));
                                        cx.notify();
                                    }),
                                    theme,
                                ))),
                        )
                        .into_any_element(),
                    None => v_flex()
                        .w_full()
                        .p(SPACE_XL)
                        .rounded(RADIUS_XL)
                        .bg(wb.surface_low)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .items_center()
                        .gap(SPACE_MD)
                        .child(
                            div()
                                .size(zpx(48.))
                                .rounded(RADIUS_MD)
                                .bg(wb.surface_high)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(ms_icon("qr_code_2", 28.).text_color(wb.primary)),
                        )
                        .child(
                            div()
                                .text_size(FONT_CAPTION)
                                .text_color(wb.on_surface_variant)
                                .child("点击下方按钮生成配对二维码，使用 Android 手机「无线调试 → 使用二维码配对」扫描"),
                        )
                        .child(wake_btn(
                            "gen-qr",
                            Some("qr_code_scanner"),
                            "生成 / 刷新配对二维码",
                            WakeBtnStyle::Primary,
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.qr_session =
                                    Some(mdns::create_qr_session(&this.mdns_state));
                                cx.notify();
                            }),
                            theme,
                        ))
                        .into_any_element(),
                };

                v_flex()
                    .w_full()
                    .gap(SPACE_LG)
                    .child(info_banner)
                    .child(qr_card)
                    .into_any_element()
            }
            WirelessTab::Connect => v_flex()
                .w_full()
                .gap(SPACE_LG)
                .child(
                    v_flex()
                        .gap(SPACE_XS)
                        .child(
                            div()
                                .font_family(theme::headline_font())
                                .text_size(FONT_TITLE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(wb.on_surface)
                                .child("手动连接设备"),
                        )
                        .child(
                            div()
                                .text_size(FONT_ROW_TITLE)
                                .text_color(wb.on_surface_variant)
                                .child("输入手机「无线调试」页面显示的 IP:端口（或 USB 开启 tcpip 后的 IP:5555）。"),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .p(SPACE_LG)
                        .rounded(RADIUS_XL)
                        .bg(wb.surface_low)
                        .border_1()
                        .border_color(wb.outline_variant)
                        .gap(SPACE_SM)
                        .on_key_down(cx.listener(|this, ev: &gpui_kit::KeyDownEvent, _, cx| {
                            if ev.keystroke.key.as_str() == "enter" {
                                this.submit_connect(cx);
                            }
                        }))
                        .child(
                            h_flex()
                                .w_full()
                                .gap(SPACE_MD)
                                .items_end()
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(SPACE_XS)
                                        .child(
                                            div()
                                                .text_size(FONT_CAPTION)
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(wb.on_surface_variant)
                                                .child("连接地址 (IP:端口)"),
                                        )
                                        .child(wake_input(&self.connect_address_input)),
                                )
                                .child(wake_btn_loading(
                                    "do-connect",
                                    Some("wifi"),
                                    if self.connect_busy {
                                        "正在连接"
                                    } else {
                                        "连接设备"
                                    },
                                    WakeBtnStyle::Primary,
                                    self.connect_busy,
                                    self.connect_busy,
                                    cx.listener(|this, _, _, cx| {
                                        this.submit_connect(cx);
                                    }),
                                    theme,
                                )),
                        )
                        .when_some(self.connect_error.clone(), |el, err| {
                            el.child(
                                div()
                                    .text_size(FONT_CAPTION)
                                    .text_color(wb.error)
                                    .child(err),
                            )
                        }),
                )
                .into_any_element(),
        };

        div()
            .id("wireless-pane-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .w_full()
                    .p(SPACE_XXL)
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(CONTENT_MAX_W_NARROW)
                            .gap(SPACE_LG)
                            .child(form),
                    ),
            )
            .into_any_element()
    }
}

fn qr_meta_row(
    label: &str,
    val: &str,
    val_color: gpui_kit::Hsla,
    muted_fg: gpui_kit::Hsla,
) -> AnyElement {
    h_flex()
        .gap(SPACE_MD)
        .items_center()
        .child(
            div()
                .w(zpx(64.))
                .text_size(FONT_CAPTION)
                .text_color(muted_fg)
                .child(label.to_string()),
        )
        .child(
            div()
                .font_family(theme::mono_font())
                .text_size(FONT_ROW_TITLE)
                .font_weight(FontWeight::MEDIUM)
                .text_color(val_color)
                .child(val.to_string()),
        )
        .into_any_element()
}

fn render_qr_code(width: usize, modules: Vec<bool>, box_size: f32) -> impl IntoElement {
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
    .rounded(RADIUS_MD)
    .flex_shrink_0()
}
