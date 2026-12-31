use super::AppEvent;
use crate::mirror_hotkeys::{MirrorHotkeyAction, MirrorHotkeyEvent};
use crate::theme::ActiveAntTheme as _;
use crate::ui::{ms_icon, zpx};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TaskExt as _,
    TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions,
    component::v_flex,
    div, prelude::FluentBuilder as _, px, size,
};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

const TOOLBAR_WIDTH: f32 = 60.0;
const TOOLBAR_HEIGHT: f32 = 480.0;
#[cfg(any(target_os = "windows", test))]
const TOOLBAR_GAP_PX: i32 = 6;

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn compute_toolbar_origin(
    target: ScreenRect,
    toolbar_size: (i32, i32),
    work_area: ScreenRect,
    gap: i32,
) -> (i32, i32) {
    let (tb_w, tb_h) = toolbar_size;
    let right_x = target.right + gap;
    let left_x = target.left - gap - tb_w;

    let mut x = if right_x + tb_w <= work_area.right {
        right_x
    } else if left_x >= work_area.left {
        left_x
    } else {
        right_x
    };
    let max_x = (work_area.right - tb_w).max(work_area.left);
    x = x.clamp(work_area.left, max_x);

    let max_y = (work_area.bottom - tb_h).max(work_area.top);
    let y = target.top.clamp(work_area.top, max_y);

    (x, y)
}

#[cfg(target_os = "windows")]
mod win_sync {
    use super::{ScreenRect, TOOLBAR_GAP_PX, compute_toolbar_origin};
    use std::ffi::c_void;

    type Hwnd = *mut c_void;
    type Hmonitor = *mut c_void;
    type EnumProc = unsafe extern "system" fn(hwnd: Hwnd, lparam: isize) -> i32;

    const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOPMOST: i32 = 0x0000_0008;
    const GW_HWNDPREV: u32 = 3;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    const SW_HIDE: i32 = 0;
    const HWND_TOP: isize = 0;
    const HWND_TOPMOST: isize = -1;
    const HWND_NOTOPMOST: isize = -2;

    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    impl From<Rect> for ScreenRect {
        fn from(r: Rect) -> Self {
            Self {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
            }
        }
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(lp_enum_func: EnumProc, lparam: isize) -> i32;
        fn IsWindow(hwnd: Hwnd) -> i32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn IsIconic(hwnd: Hwnd) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowRect(hwnd: Hwnd, lp_rect: *mut Rect) -> i32;
        fn GetWindowLongW(hwnd: Hwnd, n_index: i32) -> i32;
        fn GetWindow(hwnd: Hwnd, u_cmd: u32) -> Hwnd;
        fn GetForegroundWindow() -> Hwnd;
        fn SetWindowPos(
            hwnd: Hwnd,
            hwnd_insert_after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
        fn MonitorFromWindow(hwnd: Hwnd, dw_flags: u32) -> Hmonitor;
        fn GetMonitorInfoW(hmonitor: Hmonitor, lpmi: *mut MonitorInfo) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetWindowAttribute(
            hwnd: Hwnd,
            dw_attribute: u32,
            pv_attribute: *mut c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    unsafe fn window_title(hwnd: Hwnd) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    unsafe fn visual_bounds(hwnd: Hwnd) -> Option<Rect> {
        let mut rect = Rect::default();
        let hr = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&mut rect as *mut Rect).cast::<c_void>(),
                std::mem::size_of::<Rect>() as u32,
            )
        };
        if hr == 0 && rect.right > rect.left && rect.bottom > rect.top {
            return Some(rect);
        }
        if unsafe { GetWindowRect(hwnd, &mut rect) } != 0 {
            Some(rect)
        } else {
            None
        }
    }

    struct FindToolbarCtx<'a> {
        own_pid: u32,
        title: &'a str,
        found: Hwnd,
    }

    unsafe extern "system" fn find_toolbar_proc(hwnd: Hwnd, lparam: isize) -> i32 {
        let ctx = unsafe { &mut *(lparam as *mut FindToolbarCtx<'_>) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid != ctx.own_pid {
            return 1;
        }
        if unsafe { window_title(hwnd) } == ctx.title {
            ctx.found = hwnd;
            return 0;
        }
        1
    }

    struct FindScrcpyCtx<'a> {
        target_pid: u32,
        serial: &'a str,
        exclude_hwnd: Hwnd,
        found_by_pid: Hwnd,
        found_by_title: Hwnd,
    }

    unsafe extern "system" fn find_scrcpy_proc(hwnd: Hwnd, lparam: isize) -> i32 {
        let ctx = unsafe { &mut *(lparam as *mut FindScrcpyCtx<'_>) };
        if hwnd == ctx.exclude_hwnd || unsafe { IsWindowVisible(hwnd) } == 0 {
            return 1;
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if ctx.target_pid != 0 && pid == ctx.target_pid {
            ctx.found_by_pid = hwnd;
            return 0;
        }
        if ctx.found_by_title.is_null() {
            let title = unsafe { window_title(hwnd) };
            let serial_slice = [ctx.serial.to_string()];
            if crate::mirror_hotkeys::match_window_title_serial(&title, &serial_slice).is_some() {
                ctx.found_by_title = hwnd;
            }
        }
        1
    }

    pub struct ToolbarSyncState {
        scrcpy_pid: u32,
        serial: String,
        toolbar_title: String,
        toolbar_hwnd: isize,
        scrcpy_hwnd: isize,
        topmost_cleared: bool,
        last_visible: Option<bool>,
        last_pos: Option<(i32, i32)>,
        last_z_after: Option<isize>,
    }

    impl ToolbarSyncState {
        pub fn new(scrcpy_pid: u32, serial: String, toolbar_title: String) -> Self {
            Self {
                scrcpy_pid,
                serial,
                toolbar_title,
                toolbar_hwnd: 0,
                scrcpy_hwnd: 0,
                topmost_cleared: false,
                last_visible: None,
                last_pos: None,
                last_z_after: None,
            }
        }

        pub fn tick(&mut self) {
            unsafe {
                if self.toolbar_hwnd == 0 || IsWindow(self.toolbar_hwnd as Hwnd) == 0 {
                    let mut ctx = FindToolbarCtx {
                        own_pid: GetCurrentProcessId(),
                        title: &self.toolbar_title,
                        found: std::ptr::null_mut(),
                    };
                    EnumWindows(find_toolbar_proc, (&mut ctx as *mut FindToolbarCtx<'_>) as isize);
                    if !ctx.found.is_null() {
                        self.toolbar_hwnd = ctx.found as isize;
                        self.topmost_cleared = false;
                        self.last_visible = None;
                        self.last_pos = None;
                        self.last_z_after = None;
                    }
                }

                let tb_hwnd = self.toolbar_hwnd as Hwnd;
                if tb_hwnd.is_null() {
                    return;
                }

                if self.scrcpy_hwnd == 0 || IsWindow(self.scrcpy_hwnd as Hwnd) == 0 {
                    let mut ctx = FindScrcpyCtx {
                        target_pid: self.scrcpy_pid,
                        serial: &self.serial,
                        exclude_hwnd: tb_hwnd,
                        found_by_pid: std::ptr::null_mut(),
                        found_by_title: std::ptr::null_mut(),
                    };
                    EnumWindows(find_scrcpy_proc, (&mut ctx as *mut FindScrcpyCtx<'_>) as isize);
                    let found = if !ctx.found_by_pid.is_null() {
                        ctx.found_by_pid
                    } else {
                        ctx.found_by_title
                    };
                    self.scrcpy_hwnd = found as isize;
                }

                let sc_hwnd = self.scrcpy_hwnd as Hwnd;
                if sc_hwnd.is_null()
                    || IsWindowVisible(sc_hwnd) == 0
                    || IsIconic(sc_hwnd) != 0
                {
                    if self.last_visible != Some(false) {
                        ShowWindow(tb_hwnd, SW_HIDE);
                        self.last_visible = Some(false);
                    }
                    return;
                }

                let Some(sc_rect) = visual_bounds(sc_hwnd) else {
                    return;
                };
                let mut tb_rect = Rect::default();
                if GetWindowRect(tb_hwnd, &mut tb_rect) == 0 {
                    return;
                }
                let tb_w = (tb_rect.right - tb_rect.left).max(1);
                let tb_h = (tb_rect.bottom - tb_rect.top).max(1);

                let monitor = MonitorFromWindow(sc_hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MonitorInfo {
                    cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                    rc_monitor: Rect::default(),
                    rc_work: Rect::default(),
                    dw_flags: 0,
                };
                let work_area = if !monitor.is_null() && GetMonitorInfoW(monitor, &mut mi) != 0 {
                    mi.rc_work.into()
                } else {
                    ScreenRect {
                        left: 0,
                        top: 0,
                        right: 1920,
                        bottom: 1080,
                    }
                };

                let (x, y) = compute_toolbar_origin(
                    sc_rect.into(),
                    (tb_w, tb_h),
                    work_area,
                    TOOLBAR_GAP_PX,
                );

                let sc_topmost = (GetWindowLongW(sc_hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST) != 0;
                let fg = GetForegroundWindow();

                let (z_after, use_nozorder) = if sc_topmost {
                    self.topmost_cleared = false;
                    (HWND_TOPMOST, false)
                } else if !self.topmost_cleared {
                    self.topmost_cleared = true;
                    (HWND_NOTOPMOST, false)
                } else if fg == sc_hwnd || fg == tb_hwnd {
                    (HWND_TOP, false)
                } else {
                    let prev = GetWindow(sc_hwnd, GW_HWNDPREV);
                    if prev == tb_hwnd {
                        (self.last_z_after.unwrap_or(HWND_TOP), true)
                    } else if !prev.is_null() {
                        (prev as isize, false)
                    } else {
                        (HWND_TOP, false)
                    }
                };

                let need_show = self.last_visible != Some(true);
                let need_move = self.last_pos != Some((x, y));
                let need_z = !use_nozorder && self.last_z_after != Some(z_after);

                if need_show || need_move || need_z {
                    let mut flags = SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
                    if !need_z {
                        flags |= SWP_NOZORDER;
                    }
                    SetWindowPos(tb_hwnd, z_after as Hwnd, x, y, 0, 0, flags);
                    self.last_visible = Some(true);
                    self.last_pos = Some((x, y));
                    if need_z {
                        self.last_z_after = Some(z_after);
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win_sync {
    pub struct ToolbarSyncState;

    impl ToolbarSyncState {
        pub fn new(_scrcpy_pid: u32, _serial: String, _toolbar_title: String) -> Self {
            Self
        }

        pub fn tick(&mut self) {}
    }
}

pub fn open_mirror_toolbar(
    serial: String,
    pid: u32,
    event_tx: UnboundedSender<AppEvent>,
    cx: &mut App,
) {
    let unique_title = format!("droidlink-toolbar-{serial}-{pid}");
    let zoom = crate::ui_zoom::factor();
    let w = TOOLBAR_WIDTH * zoom;
    let h = TOOLBAR_HEIGHT * zoom;
    let bounds = Bounds::centered(None, size(px(w), px(h)), cx);

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(w), px(h))),
        titlebar: Some(TitlebarOptions {
            title: Some(unique_title.clone().into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..WindowOptions::default()
    };

    let tx_open = event_tx.clone();
    let serial_open = serial.clone();
    gpui_kit::open_window(options, cx, move |window, cx| {
        let handle = window.window_handle();
        let _ = tx_open.send(AppEvent::MirrorToolbarOpened {
            serial: serial_open.clone(),
            handle,
        });
        cx.new(|cx| MirrorToolbarWindow::new(serial, pid, unique_title, event_tx, window, cx))
    })
    .detach_and_log_err(cx);
}

struct MirrorToolbarWindow {
    serial: String,
    event_tx: UnboundedSender<AppEvent>,
    sync_state: win_sync::ToolbarSyncState,
    last_clicked: Option<(&'static str, Instant)>,
}

impl MirrorToolbarWindow {
    fn new(
        serial: String,
        pid: u32,
        toolbar_title: String,
        event_tx: UnboundedSender<AppEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut sync_state = win_sync::ToolbarSyncState::new(pid, serial.clone(), toolbar_title);
        sync_state.tick();

        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let ok = this
                    .update_in(cx, |view, _, _| {
                        view.sync_state.tick();
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        Self {
            serial,
            event_tx,
            sync_state,
            last_clicked: None,
        }
    }

    fn flash(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.last_clicked = Some((key, Instant::now()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(190))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view
                    .last_clicked
                    .is_some_and(|(k, at)| k == key && at.elapsed() >= Duration::from_millis(180))
                {
                    view.last_clicked = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn is_flashing(&self, key: &'static str) -> bool {
        self.last_clicked
            .is_some_and(|(k, at)| k == key && at.elapsed() < Duration::from_millis(180))
    }

    fn action_btn(
        &self,
        id: &'static str,
        icon_name: &'static str,
        short_label: &'static str,
        action: MirrorHotkeyAction,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ant = cx.ant_theme();
        let active = self.is_flashing(id);
        let hover_bg = ant.alias.color_bg_text_hover;
        let active_bg = ant.map.color_primary_bg;
        let icon_color = if active {
            ant.map.color_primary_text
        } else {
            ant.map.color_text_secondary
        };
        let active_fg = ant.map.color_text;
        let radius = ant.map.border_radius;

        v_flex()
            .id(id)
            .w(zpx(48.))
            .h(zpx(40.))
            .rounded(radius)
            .items_center()
            .justify_center()
            .gap(zpx(2.))
            .when(active, |el| el.bg(active_bg))
            .hover(move |s| s.bg(hover_bg).text_color(active_fg))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.flash(id, cx);
                let _ = this.event_tx.send(AppEvent::MirrorHotkey(MirrorHotkeyEvent {
                    serial: this.serial.clone(),
                    action,
                }));
            }))
            .child(ms_icon(icon_name, 16.).text_color(icon_color))
            .child(
                div()
                    .text_size(zpx(11.))
                    .line_height(zpx(13.))
                    .text_color(icon_color)
                    .child(short_label),
            )
            .into_any_element()
    }
}

impl Render for MirrorToolbarWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ant = cx.ant_theme();
        let split = ant.alias.color_split;
        let border = ant.map.color_border_secondary;
        let bg = ant.map.color_bg_container;
        let radius_lg = ant.map.border_radius_lg;
        let radius = ant.map.border_radius;
        let err_hover_bg = ant.map.color_error_bg;
        let err_hover_fg = ant.map.color_error_text;
        let secondary_text = ant.map.color_text_secondary;
        let divider = move || div().w(zpx(32.)).h(px(1.)).my(zpx(2.)).bg(split);

        v_flex()
            .size_full()
            .p(zpx(5.))
            .gap(zpx(2.))
            .items_center()
            .justify_center()
            .rounded(radius_lg)
            .bg(bg)
            .border_1()
            .border_color(border)
            .child(self.action_btn(
                "tb-ss",
                "photo_camera",
                "截屏",
                MirrorHotkeyAction::Screenshot,
                cx,
            ))
            .child(divider())
            .child(self.action_btn(
                "tb-power",
                "power_settings_new",
                "电源",
                MirrorHotkeyAction::Power,
                cx,
            ))
            .child(self.action_btn(
                "tb-sleep",
                "bedtime",
                "息屏",
                MirrorHotkeyAction::Sleep,
                cx,
            ))
            .child(self.action_btn(
                "tb-vol-up",
                "volume_up",
                "音量+",
                MirrorHotkeyAction::VolumeUp,
                cx,
            ))
            .child(self.action_btn(
                "tb-vol-down",
                "volume_down",
                "音量-",
                MirrorHotkeyAction::VolumeDown,
                cx,
            ))
            .child(self.action_btn(
                "tb-vol-mute",
                "volume_off",
                "静音",
                MirrorHotkeyAction::VolumeMute,
                cx,
            ))
            .child(divider())
            .child(self.action_btn(
                "tb-back",
                "arrow_back",
                "返回",
                MirrorHotkeyAction::Back,
                cx,
            ))
            .child(self.action_btn(
                "tb-home",
                "home",
                "主页",
                MirrorHotkeyAction::Home,
                cx,
            ))
            .child(self.action_btn(
                "tb-recents",
                "crop_square",
                "任务",
                MirrorHotkeyAction::Recents,
                cx,
            ))
            .child(divider())
            .child(
                v_flex()
                    .id("tb-stop")
                    .w(zpx(48.))
                    .h(zpx(40.))
                    .rounded(radius)
                    .items_center()
                    .justify_center()
                    .gap(zpx(2.))
                    .hover(move |s| s.bg(err_hover_bg).text_color(err_hover_fg))
                    .on_click(cx.listener(|this, _, _, _| {
                        let _ = this
                            .event_tx
                            .send(AppEvent::StopMirrorRequested(this.serial.clone()));
                    }))
                    .child(ms_icon("close", 16.).text_color(secondary_text))
                    .child(
                        div()
                            .text_size(zpx(11.))
                            .line_height(zpx(13.))
                            .text_color(secondary_text)
                            .child("关闭"),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_toolbar_origin_docks_right_when_space_available() {
        let work = ScreenRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let target = ScreenRect {
            left: 100,
            top: 80,
            right: 520,
            bottom: 900,
        };
        assert_eq!(
            compute_toolbar_origin(target, (46, 412), work, 6),
            (526, 80)
        );
    }

    #[test]
    fn compute_toolbar_origin_flips_left_when_right_edge_blocked() {
        let work = ScreenRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let target = ScreenRect {
            left: 1480,
            top: 100,
            right: 1900,
            bottom: 900,
        };
        assert_eq!(
            compute_toolbar_origin(target, (46, 412), work, 6),
            (1428, 100)
        );
    }

    #[test]
    fn compute_toolbar_origin_clamps_to_work_area() {
        let work = ScreenRect {
            left: 0,
            top: 0,
            right: 800,
            bottom: 600,
        };
        let target = ScreenRect {
            left: 20,
            top: 500,
            right: 780,
            bottom: 590,
        };
        assert_eq!(
            compute_toolbar_origin(target, (46, 412), work, 6),
            (754, 188)
        );
    }
}
