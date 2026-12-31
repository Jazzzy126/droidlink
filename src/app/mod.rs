mod apk;
mod bootstrap;
mod command_palette;
mod device_files;
mod device_workbench;
mod devices;
mod format;
mod inspector;
mod mirror_toolbar;
mod scrcpy_page;
mod settings_window;
mod shell;
mod wireless;

use crate::adb::{self, AdbDevice, AdbStatus, CommandResult};
use crate::downloader::DownloadProgress;
use bootstrap::BootstrapItemState;
use crate::mdns::{self, DiscoveredMdnsDevice, MdnsManager, MdnsUiEvent, QrSession, SharedMdns};
use crate::mirror_hotkeys::{MirrorHotkeyAction, MirrorHotkeyEvent, MirrorHotkeyManager};
use crate::scrcpy::{
    self, ActiveMirrorSession, ScrcpyConfig, ScrcpyManager, ScrcpyStatus, SharedScrcpy,
};
use crate::tools::{self, DebugToggleKey, DebugToggleState, DeviceAction, DeviceDetails, RemoteFileEntry};
use crate::theme::ActiveAntTheme as _;
use crate::ui::{DOCK_MIN_READER, PanelAnim, zpx};
use futures_util::future::{Either, select};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ClipboardEntry, ClipboardItem, Context, Entity,
    ExternalPaths, FocusHandle, Global, Image, ImageFormat, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Styled as _, WeakEntity, Window, div,
    component::{ActiveTheme as _, WindowExt as _, input::InputState, notification::Notification},
};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{self, UnboundedSender};

gpui_kit::actions!(
    quick_link,
    [
        ToggleRail,
        ToggleInspector,
        OpenCommandPalette,
        ShowDevices,
        ShowWireless,
        ShowApk,
        ShowScrcpy,
        RefreshCurrent,
        OpenSettings,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        CloseOverlay,
    ]
);

pub struct AppBridge {
    pub main_app: WeakEntity<QuickLinkApp>,
    pub settings_window: Option<AnyWindowHandle>,
}

impl Global for AppBridge {}

pub fn register_main_app(entity: &Entity<QuickLinkApp>, window: &mut Window, cx: &mut App) {
    cx.set_global(AppBridge {
        main_app: entity.downgrade(),
        settings_window: None,
    });
    window
        .observe_window_appearance(|window, cx| {
            if crate::theme::current_preference() == crate::theme::AppearancePreference::System {
                crate::theme::apply_appearance(
                    crate::theme::AppearancePreference::System,
                    Some(window),
                    cx,
                );
            }
        })
        .detach();
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NavTab {
    Devices,
    Wireless,
    Apk,
    Scrcpy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeviceFilter {
    All,
    Usb,
    Wireless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeviceSegment {
    Overview,
    Debug,
    Files,
}

impl DeviceSegment {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Overview => 0,
            Self::Debug => 1,
            Self::Files => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WirelessTab {
    Code,
    Qr,
    Connect,
}

impl WirelessTab {
    pub(super) fn index(self) -> usize {
        match self {
            Self::Code => 0,
            Self::Qr => 1,
            Self::Connect => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FileSortCol {
    Name,
    Size,
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsTab {
    Appearance,
    Adb,
    Scrcpy,
    Advanced,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ApkInstallStage {
    Idle,
    Validating,
    Pushing,
    Installing,
    Finished(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaletteFilter {
    All,
    Devices,
    Commands,
    Navigation,
}

impl PaletteFilter {
    pub(super) fn next(self) -> Self {
        match self {
            Self::All => Self::Devices,
            Self::Devices => Self::Commands,
            Self::Commands => Self::Navigation,
            Self::Navigation => Self::All,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub(super) enum WirelessOp {
    Pair,
    Connect,
    MdnsConnect(String),
}

pub(super) enum AppEvent {
    AdbStatus(Result<AdbStatus, String>),
    ScrcpyStatus(Result<ScrcpyStatus, String>),
    Devices(Result<Vec<AdbDevice>, String>),
    DevicesRefreshError(String),
    CommandFeedback {
        context: String,
        result: Result<CommandResult, String>,
        refresh_devices: bool,
    },
    WirelessOpFinished {
        op: WirelessOp,
        context: String,
        result: Result<CommandResult, String>,
    },
    ApkInstallStage(ApkInstallStage),
    ApkInstallLog(&'static str, String),
    InstallApkResult(Result<CommandResult, String>),
    AdbUpdateProgress(DownloadProgress),
    AdbUpdateFinished(Result<AdbStatus, String>),
    ScrcpyUpdateProgress(DownloadProgress),
    ScrcpyUpdateFinished(Result<ScrcpyStatus, String>),
    FontUpdateProgress(DownloadProgress),
    FontUpdateFinished(Result<Vec<u8>, String>),
    DeviceDetails {
        serial: String,
        result: Result<Box<DeviceDetails>, String>,
    },
    DebugToggles {
        serial: String,
        result: Result<DebugToggleState, String>,
    },
    ToggleChanged(Result<CommandResult, String>),
    DeviceActionResult(Result<CommandResult, String>),
    RemoteFiles {
        serial: String,
        path: String,
        result: Result<Vec<RemoteFileEntry>, String>,
    },
    FileTransferStarted,
    FileTransferResult {
        result: Result<CommandResult, String>,
        refresh_dir: bool,
    },
    ApkFilePicked(String),
    RecordPathPicked(String),
    ScreenshotDirPicked(String),
    MirrorHotkey(MirrorHotkeyEvent),
    MirrorHotkeyActionResult {
        result: Result<CommandResult, String>,
    },
    MirrorScreenshotResult {
        serial: String,
        result: Result<tools::ScreenshotOutput, String>,
    },
    MirrorToolbarOpened {
        serial: String,
        handle: AnyWindowHandle,
    },
    StopMirrorRequested(String),
    Mdns(MdnsUiEvent),
    ClearCopyFeedback,
}

pub struct QuickLinkApp {
    pub(super) rt: tokio::runtime::Handle,
    pub(super) event_tx: UnboundedSender<AppEvent>,
    pub(super) focus_handle: FocusHandle,

    pub(super) mdns_state: SharedMdns,
    pub(super) scrcpy_manager: SharedScrcpy,

    // Layout & Shell state
    pub(super) viewport_width: Pixels,
    pub(super) active_nav: NavTab,
    pub(super) rail_anim: Option<PanelAnim>,
    pub(super) last_rail_expanded: bool,
    pub(super) inspector_open: bool,
    pub(super) inspector_overlay_open: bool,
    pub(super) inspector_anim: Option<PanelAnim>,
    pub(super) device_filter: DeviceFilter,

    // Command palette (Ctrl+K)
    pub(super) palette_open: bool,
    pub(super) palette_query_input: Entity<InputState>,
    pub(super) palette_selected: usize,
    pub(super) palette_filter: PaletteFilter,
    pub(super) palette_scroll_handle: gpui_kit::ScrollHandle,

    // Statuses
    pub(super) adb_status: Option<AdbStatus>,
    pub(super) scrcpy_status: Option<ScrcpyStatus>,
    pub(super) devices: Vec<AdbDevice>,
    pub(super) selected_serial: String,
    pub(super) loading_devices: bool,
    pub(super) last_refresh_error: Option<String>,
    last_auto_refresh: Instant,

    // Device workbench state
    pub(super) device_segment: DeviceSegment,
    pub(super) device_seg_anim: Option<PanelAnim>,
    pub(super) device_details: Option<DeviceDetails>,
    pub(super) details_serial: String,
    pub(super) details_loading: bool,
    pub(super) debug_toggles: DebugToggleState,
    pub(super) toggles_loading: bool,
    pub(super) last_action_output: String,
    pub(super) remote_dir: String,
    pub(super) remote_dir_input: Entity<InputState>,
    pub(super) file_search_input: Entity<InputState>,
    pub(super) file_sort_col: FileSortCol,
    pub(super) file_sort_asc: bool,
    pub(super) remote_files: Vec<RemoteFileEntry>,
    pub(super) files_loading: bool,
    pub(super) files_error: Option<String>,
    pub(super) file_transferring: bool,
    pub(super) file_transferring_path: Option<String>,

    // Wireless pairing
    pub(super) wireless_tab: WirelessTab,
    pub(super) wireless_tab_anim: Option<PanelAnim>,
    pub(super) pair_address_input: Entity<InputState>,
    pub(super) pair_code_input: Entity<InputState>,
    pub(super) connect_address_input: Entity<InputState>,
    pub(super) qr_session: Option<QrSession>,
    pub(super) mdns_devices: Vec<DiscoveredMdnsDevice>,
    pub(super) tcpip_port: u16,
    pub(super) pair_busy: bool,
    pub(super) connect_busy: bool,
    pub(super) pair_error: Option<String>,
    pub(super) connect_error: Option<String>,
    pub(super) mdns_connecting_addr: Option<String>,

    // APK Installer
    pub(super) apk_path_input: Entity<InputState>,
    pub(super) apk_replace: bool,
    pub(super) apk_downgrade: bool,
    pub(super) installing_apk: bool,
    pub(super) apk_result: Option<(bool, String)>,
    pub(super) apk_stage: ApkInstallStage,
    pub(super) apk_logs: Vec<(String, &'static str, String)>,
    pub(super) apk_logs_scroll: gpui_kit::ScrollHandle,
    pub(super) apk_install_task: Option<tokio::task::JoinHandle<()>>,
    pub(super) apk_install_started_at: Option<Instant>,

    // Scrcpy
    pub(super) scrcpy_config: ScrcpyConfig,
    pub(super) scrcpy_bitrate_input: Entity<InputState>,
    pub(super) scrcpy_record_path_input: Entity<InputState>,
    pub(super) active_mirrors: Vec<ActiveMirrorSession>,
    pub(super) scrcpy_dirty_while_mirroring: bool,
    last_mirror_poll: Instant,

    // Mirror window hotkeys, toolbar & screenshot
    mirror_hotkeys: MirrorHotkeyManager,
    pub(super) mirror_hotkeys_enabled: bool,
    pub(super) mirror_toolbar_enabled: bool,
    mirror_toolbars: std::collections::HashMap<String, AnyWindowHandle>,
    opening_toolbars: std::collections::HashSet<String>,
    pub(super) screenshot_save_file: bool,
    pub(super) screenshot_copy_clipboard: bool,
    pub(super) screenshot_dir: String,
    pub(super) screenshot_dir_input: Entity<InputState>,

    // Tool updaters (shared with Settings window)
    pub(super) adb_custom_url: String,
    pub(super) adb_updating: bool,
    pub(super) adb_progress: Option<DownloadProgress>,
    pub(super) scrcpy_custom_url: String,
    pub(super) scrcpy_updating: bool,
    pub(super) scrcpy_progress: Option<DownloadProgress>,

    // Startup bootstrap
    pub(super) bootstrap_active: bool,
    bootstrap_font: BootstrapItemState,
    bootstrap_adb: BootstrapItemState,
    bootstrap_scrcpy: BootstrapItemState,
    pub(super) font_updating: bool,
    pub(super) font_progress: Option<DownloadProgress>,

    // Inline copy checkmark feedback (no toast)
    pub(super) copied_key: Option<(String, Instant)>,
}

impl QuickLinkApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, rt: tokio::runtime::Handle) -> Self {
        let saved = crate::prefs::load_prefs();
        let (event_tx, mut event_rx) = mpsc::unbounded_channel();
        let mdns_state: SharedMdns = Arc::new(Mutex::new(MdnsManager::default()));
        let scrcpy_manager: SharedScrcpy = Arc::new(Mutex::new(ScrcpyManager::default()));

        let (mdns_tx, mut mdns_rx) = mpsc::unbounded_channel();
        let fwd_tx = event_tx.clone();
        rt.spawn(async move {
            while let Some(ev) = mdns_rx.recv().await {
                let _ = fwd_tx.send(AppEvent::Mdns(ev));
            }
        });
        mdns::start_mdns_discovery(mdns_state.clone(), mdns_tx, rt.clone());

        let scrcpy_config = ScrcpyConfig {
            shortcut_mod: saved.scrcpy_shortcut_mod.clone(),
            ..Default::default()
        };

        let (hotkey_tx, mut hotkey_rx) = mpsc::unbounded_channel();
        let hotkey_fwd_tx = event_tx.clone();
        rt.spawn(async move {
            while let Some(ev) = hotkey_rx.recv().await {
                let _ = hotkey_fwd_tx.send(AppEvent::MirrorHotkey(ev));
            }
        });
        let mirror_hotkeys = MirrorHotkeyManager::start(saved.mirror_hotkeys_enabled, hotkey_tx);

        let default_ss_dir = tools::default_screenshot_dir().to_string_lossy().to_string();

        let palette_query_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索设备、mDNS 或快捷命令…"));
        let pair_address_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("192.168.1.100:37099"));
        let pair_code_input = cx.new(|cx| InputState::new(window, cx).placeholder("123456"));
        let connect_address_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("192.168.1.100:5555"));
        let apk_path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("点击浏览或直接将 .apk 拖入窗口")
        });
        let scrcpy_bitrate_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("8M")
                .default_value(scrcpy_config.video_bit_rate.clone())
        });
        let scrcpy_record_path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("留空不录屏，例如 D:\\record.mp4")
        });
        let screenshot_dir_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(format!("默认：{default_ss_dir}"))
                .default_value(saved.screenshot_dir.clone())
        });
        let remote_dir_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("/sdcard")
                .default_value("/sdcard")
        });
        let file_search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("过滤当前目录文件…"));

        cx.subscribe(&pair_address_input, |this, _, ev: &gpui_kit::component::input::InputEvent, cx| {
            if matches!(ev, gpui_kit::component::input::InputEvent::Change)
                && this.pair_error.take().is_some()
            {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&pair_code_input, |this, _, ev: &gpui_kit::component::input::InputEvent, cx| {
            if matches!(ev, gpui_kit::component::input::InputEvent::Change)
                && this.pair_error.take().is_some()
            {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&connect_address_input, |this, _, ev: &gpui_kit::component::input::InputEvent, cx| {
            if matches!(ev, gpui_kit::component::input::InputEvent::Change)
                && this.connect_error.take().is_some()
            {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&file_search_input, |_, _, ev: &gpui_kit::component::input::InputEvent, cx| {
            if matches!(ev, gpui_kit::component::input::InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();

        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let mut app = Self {
            rt,
            event_tx,
            focus_handle,
            mdns_state,
            scrcpy_manager,
            viewport_width: window.viewport_size().width,
            active_nav: NavTab::Devices,
            rail_anim: None,
            last_rail_expanded: saved.rail_expanded,
            inspector_open: saved.inspector_open,
            inspector_overlay_open: false,
            inspector_anim: None,
            device_filter: DeviceFilter::All,
            palette_open: false,
            palette_query_input,
            palette_selected: 0,
            palette_filter: PaletteFilter::All,
            palette_scroll_handle: gpui_kit::ScrollHandle::new(),
            adb_status: None,
            scrcpy_status: None,
            devices: Vec::new(),
            selected_serial: String::new(),
            loading_devices: false,
            last_refresh_error: None,
            last_auto_refresh: Instant::now(),
            device_segment: DeviceSegment::Overview,
            device_seg_anim: None,
            device_details: None,
            details_serial: String::new(),
            details_loading: false,
            debug_toggles: DebugToggleState::default(),
            toggles_loading: false,
            last_action_output: String::new(),
            remote_dir: "/sdcard".to_string(),
            remote_dir_input,
            file_search_input,
            file_sort_col: FileSortCol::Name,
            file_sort_asc: true,
            remote_files: Vec::new(),
            files_loading: false,
            files_error: None,
            file_transferring: false,
            file_transferring_path: None,
            wireless_tab: WirelessTab::Code,
            wireless_tab_anim: None,
            pair_address_input,
            pair_code_input,
            connect_address_input,
            qr_session: None,
            mdns_devices: Vec::new(),
            tcpip_port: 5555,
            pair_busy: false,
            connect_busy: false,
            pair_error: None,
            connect_error: None,
            mdns_connecting_addr: None,
            apk_path_input,
            apk_replace: true,
            apk_downgrade: false,
            installing_apk: false,
            apk_result: None,
            apk_stage: ApkInstallStage::Idle,
            apk_logs: Vec::new(),
            apk_logs_scroll: gpui_kit::ScrollHandle::new(),
            apk_install_task: None,
            apk_install_started_at: None,
            scrcpy_config,
            scrcpy_bitrate_input,
            scrcpy_record_path_input,
            active_mirrors: Vec::new(),
            scrcpy_dirty_while_mirroring: false,
            last_mirror_poll: Instant::now(),
            mirror_hotkeys,
            mirror_hotkeys_enabled: saved.mirror_hotkeys_enabled,
            mirror_toolbar_enabled: saved.mirror_toolbar_enabled,
            mirror_toolbars: std::collections::HashMap::new(),
            opening_toolbars: std::collections::HashSet::new(),
            screenshot_save_file: saved.screenshot_save_file,
            screenshot_copy_clipboard: saved.screenshot_copy_clipboard,
            screenshot_dir: saved.screenshot_dir,
            screenshot_dir_input,
            adb_custom_url: String::new(),
            adb_updating: false,
            adb_progress: None,
            scrcpy_custom_url: String::new(),
            scrcpy_updating: false,
            scrcpy_progress: None,
            bootstrap_active: true,
            bootstrap_font: BootstrapItemState::Checking,
            bootstrap_adb: BootstrapItemState::Checking,
            bootstrap_scrcpy: BootstrapItemState::Checking,
            font_updating: false,
            font_progress: None,
            copied_key: None,
        };

        app.start_bootstrap();

        cx.spawn_in(window, async move |this, cx| {
            let mut next_tick = Duration::from_secs(1);
            loop {
                let incoming = {
                    let sleep_fut = pin!(cx.background_executor().timer(next_tick));
                    let recv_fut = pin!(event_rx.recv());
                    match select(recv_fut, sleep_fut).await {
                        Either::Left((Some(ev), _)) => Some(ev),
                        Either::Left((None, _)) => break,
                        Either::Right((_, _)) => None,
                    }
                };

                let mut batch = Vec::new();
                if let Some(ev) = incoming {
                    batch.push(ev);
                    while let Ok(more) = event_rx.try_recv() {
                        batch.push(more);
                    }
                }

                let keep_going = this
                    .update_in(cx, |app, window, cx| {
                        let mut dirty = false;
                        for ev in batch {
                            app.handle_event(ev, window, cx);
                            dirty = true;
                        }

                        if app.last_mirror_poll.elapsed() >= Duration::from_secs(1) {
                            app.last_mirror_poll = Instant::now();
                            let (active, finished) = scrcpy::poll_sessions(&app.scrcpy_manager);
                            if active.len() != app.active_mirrors.len() || !finished.is_empty() {
                                app.active_mirrors = active;
                                app.mirror_hotkeys.update_sessions(&app.active_mirrors);
                                app.sync_mirror_toolbars(cx);
                                dirty = true;
                            }
                            if let Some(last) = finished.last() {
                                app.notify(
                                    ToastKind::Info,
                                    format!("投屏窗口已关闭：{last}"),
                                    window,
                                    cx,
                                );
                                dirty = true;
                            }
                        }

                        if !app.bootstrap_active
                            && app.last_auto_refresh.elapsed() >= Duration::from_secs(4)
                        {
                            app.refresh_devices();
                            dirty = true;
                        }

                        if app.installing_apk {
                            dirty = true;
                        }

                        if dirty {
                            cx.notify();
                            cx.refresh_windows();
                        }
                    })
                    .is_ok();

                if !keep_going {
                    break;
                }
                next_tick = Duration::from_secs(1);
            }
        })
        .detach();

        app
    }

    pub(super) fn notify(
        &self,
        kind: ToastKind,
        text: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let msg = text.into();
        let notification = match kind {
            ToastKind::Info => Notification::info(msg),
            ToastKind::Success => Notification::success(msg),
            ToastKind::Error => Notification::error(msg),
        };
        window.push_notification(notification, cx);
    }

    pub(super) fn copy_inline(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        let key_s = key.into();
        let val_s = value.into();
        cx.write_to_clipboard(ClipboardItem::new_string(val_s));
        self.copied_key = Some((key_s, Instant::now()));
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(1600)).await;
            let _ = tx.send(AppEvent::ClearCopyFeedback);
        });
        cx.notify();
    }

    pub(super) fn is_copied(&self, key: &str) -> bool {
        self.copied_key
            .as_ref()
            .is_some_and(|(k, at)| k == key && at.elapsed() < Duration::from_millis(1600))
    }

    pub(super) fn tools_need_attention(&self) -> bool {
        let adb_bad = self.adb_status.as_ref().is_some_and(|s| !s.available);
        let scrcpy_bad = self.scrcpy_status.as_ref().is_some_and(|s| !s.available);
        adb_bad || scrcpy_bad
    }

    pub(super) fn refresh_statuses(&self) {
        let tx1 = self.event_tx.clone();
        self.rt.spawn(async move {
            let _ = tx1.send(AppEvent::AdbStatus(adb::get_adb_status().await));
        });
        let tx2 = self.event_tx.clone();
        self.rt.spawn(async move {
            let _ = tx2.send(AppEvent::ScrcpyStatus(scrcpy::get_scrcpy_status().await));
        });
    }

    pub(super) fn refresh_devices(&mut self) {
        if self.loading_devices {
            return;
        }
        self.loading_devices = true;
        self.last_auto_refresh = Instant::now();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            match adb::list_devices().await {
                Ok(list) => {
                    let _ = tx.send(AppEvent::Devices(Ok(list)));
                }
                Err(err) => {
                    let _ = tx.send(AppEvent::DevicesRefreshError(err));
                }
            }
        });
    }

    pub(super) fn refresh_current_page(&mut self, cx: &mut Context<Self>) {
        match self.active_nav {
            NavTab::Devices => {
                self.refresh_devices();
                if !self.selected_serial.is_empty() {
                    let serial = self.selected_serial.clone();
                    match self.device_segment {
                        DeviceSegment::Overview => self.load_device_details(&serial),
                        DeviceSegment::Debug => self.load_debug_toggles(&serial),
                        DeviceSegment::Files => {
                            let dir = self.remote_dir.clone();
                            self.load_remote_files(&serial, &dir);
                        }
                    }
                }
            }
            NavTab::Wireless | NavTab::Apk | NavTab::Scrcpy => {
                self.refresh_devices();
                self.refresh_statuses();
            }
        }
        cx.notify();
    }

    pub(super) fn select_device(&mut self, serial: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_serial == serial && self.details_serial == serial {
            return;
        }
        let changed = self.selected_serial != serial;
        self.selected_serial = serial.clone();
        if changed {
            self.device_details = None;
            self.details_serial.clear();
            self.last_action_output.clear();
            self.remote_files.clear();
            self.files_error = None;
            self.remote_dir = "/sdcard".to_string();
            self.remote_dir_input
                .update(cx, |input, cx| input.set_value("/sdcard", window, cx));
        }
        if self.devices.iter().any(|d| d.serial == serial && d.state == "device") {
            self.load_device_details(&serial);
            self.load_debug_toggles(&serial);
            if self.device_segment == DeviceSegment::Files {
                self.load_remote_files(&serial, "/sdcard");
            }
        }
        cx.notify();
    }

    pub(super) fn device_seg_pos_now(&self) -> f32 {
        match self.device_seg_anim {
            Some(anim) => anim.sample().0,
            None => self.device_segment.index() as f32,
        }
    }

    pub(super) fn wireless_tab_pos_now(&self) -> f32 {
        match self.wireless_tab_anim {
            Some(anim) => anim.sample().0,
            None => self.wireless_tab.index() as f32,
        }
    }

    pub(super) fn set_device_segment(&mut self, seg: DeviceSegment, cx: &mut Context<Self>) {
        if self.device_segment != seg {
            let from = self.device_seg_pos_now();
            self.device_segment = seg;
            self.device_seg_anim = Some(PanelAnim::new(from, seg.index() as f32));
        }
        if seg == DeviceSegment::Files && !self.selected_serial.is_empty() {
            let s = self.selected_serial.clone();
            let d = self.remote_dir.clone();
            self.load_remote_files(&s, &d);
        }
        cx.notify();
    }

    pub(super) fn set_wireless_tab(&mut self, tab: WirelessTab, cx: &mut Context<Self>) {
        if self.wireless_tab != tab {
            let from = self.wireless_tab_pos_now();
            self.wireless_tab = tab;
            self.wireless_tab_anim = Some(PanelAnim::new(from, tab.index() as f32));
        }
        self.pair_error = None;
        self.connect_error = None;
        if tab == WirelessTab::Qr && self.qr_session.is_none() {
            self.qr_session = Some(mdns::create_qr_session(&self.mdns_state));
        }
        cx.notify();
    }

    pub(super) fn start_bootstrap(&mut self) {
        if crate::fonts::is_cjk_font_cached() {
            self.bootstrap_font = BootstrapItemState::Ready("已缓存".to_string());
        } else {
            self.bootstrap_font = BootstrapItemState::Downloading;
            self.start_font_download();
        }
        self.bootstrap_adb = BootstrapItemState::Checking;
        self.bootstrap_scrcpy = BootstrapItemState::Checking;
        self.refresh_statuses();
    }

    pub(super) fn start_font_download(&mut self) {
        if self.font_updating {
            return;
        }
        self.font_updating = true;
        self.font_progress = None;
        let tx = self.event_tx.clone();
        let (ptx, mut prx) = mpsc::unbounded_channel();
        let p_fwd = tx.clone();
        self.rt.spawn(async move {
            while let Some(p) = prx.recv().await {
                let _ = p_fwd.send(AppEvent::FontUpdateProgress(p));
            }
        });
        self.rt.spawn(async move {
            let res = crate::fonts::download_cjk_font(ptx).await;
            let _ = tx.send(AppEvent::FontUpdateFinished(res));
        });
    }

    fn maybe_finish_bootstrap(&mut self) {
        if !self.bootstrap_active {
            return;
        }
        let all_ready = matches!(self.bootstrap_font, BootstrapItemState::Ready(_))
            && matches!(self.bootstrap_adb, BootstrapItemState::Ready(_))
            && matches!(self.bootstrap_scrcpy, BootstrapItemState::Ready(_));
        if all_ready {
            self.bootstrap_active = false;
            self.refresh_devices();
        }
    }

    pub(super) fn retry_failed_bootstrap(&mut self, cx: &mut Context<Self>) {
        if matches!(self.bootstrap_font, BootstrapItemState::Failed(_)) {
            self.bootstrap_font = BootstrapItemState::Downloading;
            self.start_font_download();
        }
        if matches!(self.bootstrap_adb, BootstrapItemState::Failed(_)) {
            self.bootstrap_adb = BootstrapItemState::Downloading;
            self.start_adb_update();
        }
        if matches!(self.bootstrap_scrcpy, BootstrapItemState::Failed(_)) {
            self.bootstrap_scrcpy = BootstrapItemState::Downloading;
            self.start_scrcpy_update();
        }
        cx.notify();
    }

    pub(super) fn skip_bootstrap(&mut self, cx: &mut Context<Self>) {
        self.bootstrap_active = false;
        self.refresh_devices();
        cx.notify();
    }

    pub(super) fn start_adb_update(&mut self) {
        if self.adb_updating {
            return;
        }
        self.adb_updating = true;
        self.adb_progress = None;
        let url_text = self.adb_custom_url.trim().to_string();
        let url = if url_text.is_empty() {
            None
        } else {
            Some(url_text)
        };
        let tx = self.event_tx.clone();
        let (ptx, mut prx) = mpsc::unbounded_channel();
        let p_fwd = tx.clone();
        self.rt.spawn(async move {
            while let Some(p) = prx.recv().await {
                let _ = p_fwd.send(AppEvent::AdbUpdateProgress(p));
            }
        });
        self.rt.spawn(async move {
            let res = adb::update_platform_tools(url, ptx).await;
            let _ = tx.send(AppEvent::AdbUpdateFinished(res));
        });
    }

    pub(super) fn start_scrcpy_update(&mut self) {
        if self.scrcpy_updating {
            return;
        }
        self.scrcpy_updating = true;
        self.scrcpy_progress = None;
        let url_text = self.scrcpy_custom_url.trim().to_string();
        let url = if url_text.is_empty() {
            None
        } else {
            Some(url_text)
        };
        let tx = self.event_tx.clone();
        let (ptx, mut prx) = mpsc::unbounded_channel();
        let p_fwd = tx.clone();
        self.rt.spawn(async move {
            while let Some(p) = prx.recv().await {
                let _ = p_fwd.send(AppEvent::ScrcpyUpdateProgress(p));
            }
        });
        let manager = self.scrcpy_manager.clone();
        self.rt.spawn(async move {
            let res = scrcpy::update_scrcpy(url, manager, ptx).await;
            let _ = tx.send(AppEvent::ScrcpyUpdateFinished(res));
        });
    }

    pub(super) fn restart_adb(&self) {
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let res = adb::restart_adb_server().await;
            let _ = tx.send(AppEvent::CommandFeedback {
                context: "重启 ADB 服务".into(),
                result: res,
                refresh_devices: true,
            });
        });
    }

    pub(super) fn disconnect_all_wireless(&self) {
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let res = adb::disconnect_device(None).await;
            let _ = tx.send(AppEvent::CommandFeedback {
                context: "断开无线连接".into(),
                result: res,
                refresh_devices: true,
            });
        });
    }

    pub(super) fn sync_scrcpy_inputs(&mut self, cx: &Context<Self>) {
        let br = self.scrcpy_bitrate_input.read(cx).value().trim().to_string();
        if !br.is_empty() {
            self.scrcpy_config.video_bit_rate = br;
        }
        self.scrcpy_config.record_path = self
            .scrcpy_record_path_input
            .read(cx)
            .value()
            .trim()
            .to_string();
    }

    pub(super) fn launch_mirror(
        &mut self,
        serial: &str,
        label: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scrcpy_status.as_ref().is_some_and(|s| !s.available) {
            self.notify(
                ToastKind::Error,
                "未检测到 scrcpy，请在设置中下载安装",
                window,
                cx,
            );
            settings_window::open_settings(SettingsTab::Scrcpy, cx);
            return;
        }
        self.sync_scrcpy_inputs(cx);
        match scrcpy::start_mirror(&self.scrcpy_manager, serial, label, &self.scrcpy_config) {
            Ok(session) => {
                self.notify(
                    ToastKind::Success,
                    format!("已启动投屏：{} (PID {})", session.serial, session.pid),
                    window,
                    cx,
                );
                let (active, _) = scrcpy::poll_sessions(&self.scrcpy_manager);
                self.active_mirrors = active;
                self.scrcpy_dirty_while_mirroring = false;
                self.mirror_hotkeys.update_sessions(&self.active_mirrors);
                self.sync_mirror_toolbars(cx);
            }
            Err(e) => {
                self.notify(ToastKind::Error, e, window, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn stop_mirror(&mut self, serial: &str, window: &mut Window, cx: &mut Context<Self>) {
        if scrcpy::stop_mirror(&self.scrcpy_manager, serial) {
            self.notify(ToastKind::Info, format!("已停止投屏：{serial}"), window, cx);
            let (active, _) = scrcpy::poll_sessions(&self.scrcpy_manager);
            self.active_mirrors = active;
            self.scrcpy_dirty_while_mirroring = false;
            self.mirror_hotkeys.update_sessions(&self.active_mirrors);
            self.sync_mirror_toolbars(cx);
            cx.notify();
        }
    }

    pub(super) fn sync_mirror_toolbars(&mut self, cx: &mut Context<Self>) {
        if !self.mirror_toolbar_enabled {
            self.opening_toolbars.clear();
            let handles: Vec<AnyWindowHandle> =
                self.mirror_toolbars.drain().map(|(_, h)| h).collect();
            for handle in handles {
                let _ = handle.update(cx, |_, w, _| w.remove_window());
            }
            return;
        }

        let active_serials: std::collections::HashSet<&str> = self
            .active_mirrors
            .iter()
            .map(|s| s.serial.as_str())
            .collect();

        self.opening_toolbars
            .retain(|s| active_serials.contains(s.as_str()));

        let stale: Vec<String> = self
            .mirror_toolbars
            .keys()
            .filter(|s| !active_serials.contains(s.as_str()))
            .cloned()
            .collect();
        for serial in stale {
            if let Some(handle) = self.mirror_toolbars.remove(&serial) {
                let _ = handle.update(cx, |_, w, _| w.remove_window());
            }
        }

        for session in &self.active_mirrors {
            if !self.mirror_toolbars.contains_key(&session.serial)
                && self.opening_toolbars.insert(session.serial.clone())
            {
                mirror_toolbar::open_mirror_toolbar(
                    session.serial.clone(),
                    session.pid,
                    self.event_tx.clone(),
                    cx,
                );
            }
        }
    }

    pub(super) fn load_device_details(&mut self, serial: &str) {
        self.details_loading = true;
        self.details_serial = serial.to_string();
        let s = serial.to_string();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let res = tools::get_device_details(s.clone()).await.map(Box::new);
            let _ = tx.send(AppEvent::DeviceDetails {
                serial: s,
                result: res,
            });
        });
    }

    pub(super) fn load_debug_toggles(&mut self, serial: &str) {
        self.toggles_loading = true;
        let s = serial.to_string();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let res = tools::get_debug_toggles(s.clone()).await;
            let _ = tx.send(AppEvent::DebugToggles {
                serial: s,
                result: res,
            });
        });
    }

    pub(super) fn set_debug_toggle(&mut self, serial: &str, key: DebugToggleKey, value: &str) {
        let s = serial.to_string();
        let v = value.to_string();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let _ = tx.send(AppEvent::ToggleChanged(
                tools::set_debug_toggle(s, key, v).await,
            ));
        });
    }

    pub(super) fn run_device_action(&mut self, serial: &str, action: DeviceAction) {
        let s = serial.to_string();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let _ = tx.send(AppEvent::DeviceActionResult(
                tools::run_device_action(s, action).await,
            ));
        });
    }

    pub(super) fn load_remote_files(&mut self, serial: &str, path: &str) {
        self.files_loading = true;
        self.files_error = None;
        let s = serial.to_string();
        let p = path.to_string();
        let tx = self.event_tx.clone();
        self.rt.spawn(async move {
            let res = tools::list_remote_files(s.clone(), p.clone()).await;
            let _ = tx.send(AppEvent::RemoteFiles {
                serial: s,
                path: p,
                result: res,
            });
        });
    }

    pub(super) fn is_mirroring(&self, serial: &str) -> bool {
        self.active_mirrors.iter().any(|s| s.serial == serial)
    }

    pub(super) fn current_device(&self) -> Option<&AdbDevice> {
        self.devices.iter().find(|d| d.serial == self.selected_serial)
    }

    pub(super) fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        let from = self.rail_width_now();
        let next = !crate::theme::rail_expanded();
        crate::theme::set_rail_expanded(next, cx);
        self.last_rail_expanded = next;
        let to = if next {
            shell::RAIL_EXPANDED_W
        } else {
            shell::RAIL_COLLAPSED_W
        };
        self.rail_anim = Some(PanelAnim::new(from, to));
        cx.notify();
    }

    pub(super) fn inspector_docked(&self, cx: &App) -> bool {
        self.reader_area(cx) >= zpx(DOCK_MIN_READER)
    }

    pub(super) fn inspector_visible(&self, cx: &App) -> bool {
        if self.inspector_docked(cx) {
            self.inspector_open
        } else {
            self.inspector_overlay_open
        }
    }

    pub(super) fn toggle_inspector(&mut self, cx: &mut Context<Self>) {
        if self.inspector_docked(cx) {
            let from = self.inspector_width_now(cx);
            self.inspector_open = !self.inspector_open;
            let to = if self.inspector_open {
                cx.ant_theme().components.layout.inspector_width_f32
            } else {
                0.
            };
            self.inspector_anim = Some(PanelAnim::new(from, to));
            let open = self.inspector_open;
            crate::prefs::update_prefs(|p| p.inspector_open = open);
        } else {
            let from = self.inspector_width_now(cx);
            self.inspector_overlay_open = !self.inspector_overlay_open;
            let to = if self.inspector_overlay_open {
                cx.ant_theme().components.layout.inspector_width_f32
            } else {
                0.
            };
            self.inspector_anim = Some(PanelAnim::new(from, to));
        }
        cx.notify();
    }

    pub(super) fn push_apk_log(&mut self, tag: &'static str, msg: impl Into<String>) {
        let elapsed = self
            .apk_install_started_at
            .map(|t| t.elapsed())
            .unwrap_or_default();
        let secs = elapsed.as_secs();
        let mins = secs / 60;
        let rem_secs = secs % 60;
        let millis = elapsed.subsec_millis();
        let ts = format!("{mins:02}:{rem_secs:02}.{millis:03}");
        self.apk_logs.push((ts, tag, msg.into()));
        self.apk_logs_scroll.scroll_to_bottom();
    }

    pub(super) fn start_apk_install(&mut self, cx: &mut Context<Self>) {
        let serial = self.selected_serial.clone();
        let path = self.apk_path_input.read(cx).value().trim().to_string();
        if serial.is_empty() || path.is_empty() || self.installing_apk {
            return;
        }
        let replace = self.apk_replace;
        let downgrade = self.apk_downgrade;

        self.installing_apk = true;
        self.apk_result = None;
        self.apk_logs.clear();
        self.apk_install_started_at = Some(Instant::now());
        self.apk_stage = ApkInstallStage::Validating;

        let file_name = std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&path)
            .to_string();
        let file_size = std::fs::metadata(&path).map(|m| m.len()).ok();
        let size_text = file_size
            .map(format::fmt_bytes)
            .unwrap_or_else(|| "未知大小".to_string());

        let mut flags = Vec::new();
        if replace {
            flags.push("-r");
        }
        if downgrade {
            flags.push("-d");
        }
        let cmd_str = format!(
            "adb -s {serial} install {} \"{path}\"",
            if flags.is_empty() {
                String::new()
            } else {
                flags.join(" ")
            }
        );

        self.push_apk_log("INFO", format!("开始校验安装包：{file_name} ({size_text})"));
        self.push_apk_log("ADB", cmd_str);

        let tx = self.event_tx.clone();
        let handle = self.rt.spawn(async move {
            let _ = tx.send(AppEvent::ApkInstallStage(ApkInstallStage::Pushing));
            let _ = tx.send(AppEvent::ApkInstallLog(
                "STREAM",
                format!("正在推送 {file_name} 至目标设备 {serial}"),
            ));
            let _ = tx.send(AppEvent::ApkInstallStage(ApkInstallStage::Installing));
            let _ = tx.send(AppEvent::ApkInstallLog(
                "ADB",
                "正在执行 pm install".to_string(),
            ));
            let res = adb::install_apk(serial, path, replace, downgrade).await;
            let _ = tx.send(AppEvent::InstallApkResult(res));
        });
        self.apk_install_task = Some(handle);
        cx.notify();
    }

    pub(super) fn cancel_apk_install(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.apk_install_task.take() {
            handle.abort();
        }
        if self.installing_apk {
            self.installing_apk = false;
            self.apk_stage = ApkInstallStage::Finished(false);
            self.apk_result = Some((false, "已取消 APK 安装".to_string()));
            self.push_apk_log("ERR", "用户取消了安装任务");
            cx.notify();
        }
    }

    pub(super) fn pick_apk_file(&self) {
        let tx = self.event_tx.clone();
        std::thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Android APK", &["apk"])
                .pick_file()
            {
                let _ = tx.send(AppEvent::ApkFilePicked(
                    path.to_string_lossy().to_string(),
                ));
            }
        });
    }

    fn handle_drop(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        if self.bootstrap_active {
            return;
        }
        if let Some(apk) = paths
            .paths()
            .iter()
            .find(|p| p.to_string_lossy().to_lowercase().ends_with(".apk"))
        {
            let apk_str = apk.to_string_lossy().to_string();
            self.apk_path_input
                .update(cx, |input, cx| input.set_value(apk_str, window, cx));
            self.active_nav = NavTab::Apk;
            self.apk_result = None;
            self.notify(ToastKind::Info, "已加载拖入的 APK 文件", window, cx);
            cx.notify();
        }
    }

    fn handle_event(&mut self, ev: AppEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            AppEvent::AdbStatus(Ok(status)) => {
                if self.adb_custom_url.trim().is_empty() {
                    self.adb_custom_url = status.default_download_url.clone();
                }
                let available = status.available;
                let detail = status.version.clone().unwrap_or_default();
                self.adb_status = Some(status);
                if self.bootstrap_active {
                    if available {
                        self.bootstrap_adb = BootstrapItemState::Ready(detail);
                        self.maybe_finish_bootstrap();
                    } else {
                        self.bootstrap_adb = BootstrapItemState::Downloading;
                        self.start_adb_update();
                    }
                }
            }
            AppEvent::AdbStatus(Err(e)) => {
                if self.bootstrap_active {
                    self.bootstrap_adb = BootstrapItemState::Failed(e);
                } else {
                    self.notify(ToastKind::Error, e, window, cx);
                }
            }
            AppEvent::ScrcpyStatus(Ok(status)) => {
                let available = status.available;
                let detail = status.version.clone().unwrap_or_default();
                self.scrcpy_status = Some(status);
                if self.bootstrap_active {
                    if available {
                        self.bootstrap_scrcpy = BootstrapItemState::Ready(detail);
                        self.maybe_finish_bootstrap();
                    } else {
                        self.bootstrap_scrcpy = BootstrapItemState::Downloading;
                        self.start_scrcpy_update();
                    }
                }
            }
            AppEvent::ScrcpyStatus(Err(e)) => {
                if self.bootstrap_active {
                    self.bootstrap_scrcpy = BootstrapItemState::Failed(e);
                } else {
                    self.notify(ToastKind::Error, e, window, cx);
                }
            }
            AppEvent::Devices(Ok(list)) => {
                self.loading_devices = false;
                self.last_refresh_error = None;
                let prev_selected = self.selected_serial.clone();
                let still_exists = list.iter().any(|d| d.serial == self.selected_serial);
                if !still_exists {
                    self.selected_serial = list
                        .iter()
                        .find(|d| d.state == "device")
                        .or_else(|| list.first())
                        .map(|d| d.serial.clone())
                        .unwrap_or_default();
                }
                self.devices = list;

                if !self.selected_serial.is_empty()
                    && (self.selected_serial != prev_selected
                        || self.details_serial != self.selected_serial)
                    && self
                        .devices
                        .iter()
                        .any(|d| d.serial == self.selected_serial && d.state == "device")
                {
                    let s = self.selected_serial.clone();
                    self.load_device_details(&s);
                    self.load_debug_toggles(&s);
                }
            }
            AppEvent::Devices(Err(e)) => {
                self.loading_devices = false;
                self.last_refresh_error = Some(e.clone());
                self.notify(ToastKind::Error, e, window, cx);
            }
            AppEvent::DevicesRefreshError(e) => {
                self.loading_devices = false;
                self.last_refresh_error = Some(e);
            }
            AppEvent::CommandFeedback {
                context,
                result,
                refresh_devices,
            } => match result {
                Ok(res) => {
                    let kind = if res.success {
                        ToastKind::Success
                    } else {
                        ToastKind::Error
                    };
                    self.notify(kind, res.message, window, cx);
                    if refresh_devices {
                        self.refresh_devices();
                    }
                }
                Err(e) => {
                    self.notify(ToastKind::Error, format!("{context}: {e}"), window, cx);
                }
            },
            AppEvent::WirelessOpFinished {
                op,
                context,
                result,
            } => {
                match op {
                    WirelessOp::Pair => self.pair_busy = false,
                    WirelessOp::Connect => self.connect_busy = false,
                    WirelessOp::MdnsConnect(addr) => {
                        if self.mdns_connecting_addr.as_deref() == Some(addr.as_str()) {
                            self.mdns_connecting_addr = None;
                        }
                    }
                }
                match result {
                    Ok(res) => {
                        let kind = if res.success {
                            ToastKind::Success
                        } else {
                            ToastKind::Error
                        };
                        self.notify(kind, res.message, window, cx);
                        self.refresh_devices();
                    }
                    Err(e) => {
                        self.notify(ToastKind::Error, format!("{context}: {e}"), window, cx);
                    }
                }
            }
            AppEvent::ApkInstallStage(stage) => {
                self.apk_stage = stage;
            }
            AppEvent::ApkInstallLog(tag, msg) => {
                self.push_apk_log(tag, msg);
            }
            AppEvent::InstallApkResult(result) => {
                self.installing_apk = false;
                self.apk_install_task = None;
                match result {
                    Ok(res) => {
                        self.apk_stage = ApkInstallStage::Finished(res.success);
                        self.apk_result = Some((res.success, res.message.clone()));
                        self.push_apk_log(
                            if res.success { "STREAM" } else { "ERR" },
                            res.message.clone(),
                        );
                        let kind = if res.success {
                            ToastKind::Success
                        } else {
                            ToastKind::Error
                        };
                        self.notify(kind, res.message, window, cx);
                    }
                    Err(e) => {
                        self.apk_stage = ApkInstallStage::Finished(false);
                        self.apk_result = Some((false, e.clone()));
                        self.push_apk_log("ERR", e.clone());
                        self.notify(ToastKind::Error, e, window, cx);
                    }
                }
            }
            AppEvent::AdbUpdateProgress(p) => {
                self.adb_progress = Some(p);
            }
            AppEvent::AdbUpdateFinished(res) => {
                self.adb_updating = false;
                match res {
                    Ok(status) => {
                        let detail = status.version.clone().unwrap_or_default();
                        self.adb_status = Some(status);
                        if self.bootstrap_active {
                            self.bootstrap_adb = BootstrapItemState::Ready(detail);
                            self.maybe_finish_bootstrap();
                        } else {
                            self.notify(ToastKind::Success, "ADB platform-tools 更新完成", window, cx);
                            self.refresh_devices();
                        }
                    }
                    Err(e) => {
                        if self.bootstrap_active {
                            self.bootstrap_adb = BootstrapItemState::Failed(e);
                        } else {
                            self.notify(ToastKind::Error, e, window, cx);
                        }
                    }
                }
            }
            AppEvent::ScrcpyUpdateProgress(p) => {
                self.scrcpy_progress = Some(p);
            }
            AppEvent::ScrcpyUpdateFinished(res) => {
                self.scrcpy_updating = false;
                match res {
                    Ok(status) => {
                        let detail = status.version.clone().unwrap_or_default();
                        self.scrcpy_status = Some(status);
                        if self.bootstrap_active {
                            self.bootstrap_scrcpy = BootstrapItemState::Ready(detail);
                            self.maybe_finish_bootstrap();
                        } else {
                            self.notify(ToastKind::Success, "scrcpy 安装/更新完成", window, cx);
                        }
                    }
                    Err(e) => {
                        if self.bootstrap_active {
                            self.bootstrap_scrcpy = BootstrapItemState::Failed(e);
                        } else {
                            self.notify(ToastKind::Error, e, window, cx);
                        }
                    }
                }
            }
            AppEvent::FontUpdateProgress(p) => {
                self.font_progress = Some(p);
            }
            AppEvent::FontUpdateFinished(res) => {
                self.font_updating = false;
                match res {
                    Ok(bytes) => {
                        crate::theme::register_cjk_font_bytes(bytes, cx);
                        self.bootstrap_font = BootstrapItemState::Ready("已下载".to_string());
                        self.maybe_finish_bootstrap();
                    }
                    Err(e) => {
                        self.bootstrap_font = BootstrapItemState::Failed(e);
                    }
                }
            }
            AppEvent::DeviceDetails { serial, result } => {
                if serial != self.selected_serial {
                    return;
                }
                self.details_loading = false;
                match result {
                    Ok(d) => self.device_details = Some(*d),
                    Err(e) => {
                        self.notify(ToastKind::Error, format!("获取设备信息失败: {e}"), window, cx);
                    }
                }
            }
            AppEvent::DebugToggles { serial, result } => {
                if serial != self.selected_serial {
                    return;
                }
                self.toggles_loading = false;
                match result {
                    Ok(t) => self.debug_toggles = t,
                    Err(e) => {
                        self.notify(ToastKind::Error, format!("读取调试开关失败: {e}"), window, cx);
                    }
                }
            }
            AppEvent::ToggleChanged(res) => match res {
                Ok(r) => {
                    self.notify(ToastKind::Success, r.message, window, cx);
                    if !self.selected_serial.is_empty() {
                        let s = self.selected_serial.clone();
                        self.load_debug_toggles(&s);
                    }
                }
                Err(e) => self.notify(ToastKind::Error, e, window, cx),
            },
            AppEvent::DeviceActionResult(res) => match res {
                Ok(r) => {
                    self.last_action_output = r.message.clone();
                    self.notify(ToastKind::Success, r.message, window, cx);
                }
                Err(e) => self.notify(ToastKind::Error, e, window, cx),
            },
            AppEvent::RemoteFiles {
                serial,
                path,
                result,
            } => {
                if serial != self.selected_serial {
                    return;
                }
                self.files_loading = false;
                match result {
                    Ok(entries) => {
                        self.remote_dir = path.clone();
                        self.remote_dir_input
                            .update(cx, |input, cx| input.set_value(path, window, cx));
                        self.remote_files = entries;
                        self.files_error = None;
                    }
                    Err(e) => {
                        self.files_error = Some(e);
                    }
                }
            }
            AppEvent::FileTransferStarted => {
                self.file_transferring = true;
            }
            AppEvent::FileTransferResult {
                result,
                refresh_dir,
            } => {
                self.file_transferring = false;
                self.file_transferring_path = None;
                match result {
                Ok(r) => {
                    let kind = if r.success {
                        ToastKind::Success
                    } else {
                        ToastKind::Error
                    };
                    self.notify(kind, r.message, window, cx);
                    if refresh_dir && !self.selected_serial.is_empty() {
                        let s = self.selected_serial.clone();
                        let dir = self.remote_dir.clone();
                        self.load_remote_files(&s, &dir);
                    }
                }
                Err(e) => self.notify(ToastKind::Error, e, window, cx),
            }
            }
            AppEvent::ApkFilePicked(path) => {
                self.apk_path_input
                    .update(cx, |input, cx| input.set_value(path, window, cx));
                self.apk_result = None;
            }
            AppEvent::RecordPathPicked(path) => {
                self.scrcpy_config.record_path = path.clone();
                self.scrcpy_record_path_input
                    .update(cx, |input, cx| input.set_value(path, window, cx));
            }
            AppEvent::ScreenshotDirPicked(dir) => {
                self.screenshot_dir = dir.clone();
                self.screenshot_dir_input
                    .update(cx, |input, cx| input.set_value(dir.clone(), window, cx));
                crate::prefs::update_prefs(|p| p.screenshot_dir = dir);
            }
            AppEvent::MirrorHotkey(ev) => {
                if ev.action == MirrorHotkeyAction::Screenshot {
                    let custom_dir = self
                        .screenshot_dir_input
                        .read(cx)
                        .value()
                        .trim()
                        .to_string();
                    self.screenshot_dir = custom_dir.clone();
                    let save_file = self.screenshot_save_file;
                    let copy_clipboard = self.screenshot_copy_clipboard;
                    if !save_file && !copy_clipboard {
                        self.notify(
                            ToastKind::Error,
                            "请至少开启「保存到文件」或「复制到剪贴板」其中一项",
                            window,
                            cx,
                        );
                        return;
                    }
                    let serial = ev.serial;
                    let tx = self.event_tx.clone();
                    self.rt.spawn(async move {
                        let result = tools::capture_device_screenshot(
                            serial.clone(),
                            save_file,
                            copy_clipboard,
                            custom_dir,
                        )
                        .await;
                        let _ = tx.send(AppEvent::MirrorScreenshotResult { serial, result });
                    });
                } else {
                    let serial = ev.serial;
                    let action = ev.action;
                    let tx = self.event_tx.clone();
                    self.rt.spawn(async move {
                        let result = tools::send_mirror_keyevent(serial, action).await;
                        let _ = tx.send(AppEvent::MirrorHotkeyActionResult { result });
                    });
                }
            }
            AppEvent::MirrorHotkeyActionResult { result } => match result {
                Ok(r) => {
                    self.last_action_output = r.message;
                }
                Err(e) => {
                    self.notify(ToastKind::Error, e, window, cx);
                }
            },
            AppEvent::MirrorScreenshotResult { serial, result } => match result {
                Ok(out) => {
                    let mut parts: Vec<String> = Vec::new();
                    if let Some(bytes) = out.png_bytes {
                        cx.write_to_clipboard(ClipboardItem {
                            entries: vec![ClipboardEntry::Image(Image::from_bytes(
                                ImageFormat::Png,
                                bytes,
                            ))],
                        });
                        parts.push("已复制到剪贴板".to_string());
                    }
                    if let Some(path) = out.saved_path {
                        let name = path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.to_string_lossy().to_string());
                        parts.push(format!("已保存：{name}"));
                    }
                    let summary = if parts.is_empty() {
                        format!("截屏完成：{serial}")
                    } else {
                        format!("截屏完成（{serial}）：{}", parts.join("，"))
                    };
                    self.notify(ToastKind::Success, summary, window, cx);
                }
                Err(e) => {
                    self.notify(ToastKind::Error, e, window, cx);
                }
            },
            AppEvent::MirrorToolbarOpened { serial, handle } => {
                self.opening_toolbars.remove(&serial);
                let still_active = self.mirror_toolbar_enabled
                    && self.active_mirrors.iter().any(|s| s.serial == serial);
                if !still_active {
                    let _ = handle.update(cx, |_, w, _| w.remove_window());
                    return;
                }
                if let Some(old) = self.mirror_toolbars.insert(serial, handle) {
                    let _ = old.update(cx, |_, w, _| w.remove_window());
                }
            }
            AppEvent::StopMirrorRequested(serial) => {
                self.stop_mirror(&serial, window, cx);
            }
            AppEvent::Mdns(mdns_ev) => match mdns_ev {
                MdnsUiEvent::DevicesUpdated(list) => {
                    self.mdns_devices = list;
                }
                MdnsUiEvent::QrPairResult { success, message } => {
                    let kind = if success {
                        ToastKind::Success
                    } else {
                        ToastKind::Error
                    };
                    self.notify(kind, message, window, cx);
                    if success {
                        self.qr_session = None;
                        self.refresh_devices();
                    }
                }
            },
            AppEvent::ClearCopyFeedback => {
                if self
                    .copied_key
                    .as_ref()
                    .is_some_and(|(_, at)| at.elapsed() >= Duration::from_millis(1550))
                {
                    self.copied_key = None;
                }
            }
        }
    }
}

impl Render for QuickLinkApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_width = window.viewport_size().width;
        let theme = cx.theme();
        let bg = theme.background;
        let fg = theme.foreground;

        let root = div()
            .id("root-shell")
            .key_context("QuickLinkApp")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg)
            .text_color(fg)
            .font(crate::theme::ui_font())
            .drag_over::<ExternalPaths>(|s, _, _, cx| {
                let primary = cx.ant_theme().map.color_primary;
                s.border_2().border_color(primary)
            })
            .on_drop(cx.listener(Self::handle_drop))
            .on_action(cx.listener(|this, _: &ToggleRail, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.toggle_rail(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleInspector, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.toggle_inspector(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenCommandPalette, window, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.open_command_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowDevices, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.active_nav = NavTab::Devices;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowWireless, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.active_nav = NavTab::Wireless;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowApk, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.active_nav = NavTab::Apk;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowScrcpy, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.active_nav = NavTab::Scrcpy;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &RefreshCurrent, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                this.refresh_current_page(cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                if this.bootstrap_active {
                    return;
                }
                settings_window::open_settings(SettingsTab::Appearance, cx);
            }))
            .on_action(cx.listener(|_, _: &ZoomIn, _, cx| {
                crate::ui_zoom::step_in(cx);
            }))
            .on_action(cx.listener(|_, _: &ZoomOut, _, cx| {
                crate::ui_zoom::step_out(cx);
            }))
            .on_action(cx.listener(|_, _: &ZoomReset, _, cx| {
                crate::ui_zoom::reset(cx);
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, window, cx| {
                if this.bootstrap_active {
                    return;
                }
                if this.palette_open {
                    this.palette_open = false;
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                } else if this.inspector_overlay_open {
                    this.inspector_overlay_open = false;
                    this.inspector_anim = Some(PanelAnim::new(this.inspector_width_now(cx), 0.));
                    cx.notify();
                }
            }));

        if self.bootstrap_active {
            return root.child(self.render_bootstrap_screen(window, cx));
        }

        let shell_el = self.render_shell(window, cx);
        let palette_el = self.palette_open.then(|| self.render_command_palette(window, cx));

        root.child(shell_el).children(palette_el)
    }
}

impl Drop for QuickLinkApp {
    fn drop(&mut self) {
        self.mirror_hotkeys.stop();
        scrcpy::kill_all_sessions(&self.scrcpy_manager);
    }
}
