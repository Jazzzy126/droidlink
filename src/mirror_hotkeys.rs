use crate::scrcpy::ActiveMirrorSession;
use tokio::sync::mpsc::UnboundedSender;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MirrorHotkeyAction {
    Screenshot,
    Back,
    Home,
    Recents,
    Power,
    Sleep,
    VolumeUp,
    VolumeDown,
    VolumeMute,
}

impl MirrorHotkeyAction {
    pub const ALL: &'static [Self] = &[
        Self::Screenshot,
        Self::Back,
        Self::Home,
        Self::Recents,
        Self::Power,
        Self::Sleep,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::VolumeMute,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Screenshot => "一键截屏",
            Self::Back => "返回键",
            Self::Home => "Home 键",
            Self::Recents => "最近任务",
            Self::Power => "电源键",
            Self::Sleep => "息屏",
            Self::VolumeUp => "音量加",
            Self::VolumeDown => "音量减",
            Self::VolumeMute => "静音切换",
        }
    }

    #[allow(dead_code)]
    pub fn category(self) -> &'static str {
        match self {
            Self::Screenshot => "截屏",
            Self::Back | Self::Home | Self::Recents | Self::Power | Self::Sleep => "导航与电源",
            Self::VolumeUp | Self::VolumeDown | Self::VolumeMute => "音量控制",
        }
    }

    pub fn shortcut_display(self) -> &'static str {
        match self {
            Self::Screenshot => "Ctrl+Shift+S",
            Self::Back => "Ctrl+Shift+B",
            Self::Home => "Ctrl+Shift+H",
            Self::Recents => "Ctrl+Shift+R",
            Self::Power => "Ctrl+Shift+P",
            Self::Sleep => "Ctrl+Shift+O",
            Self::VolumeUp => "Ctrl+Shift+↑",
            Self::VolumeDown => "Ctrl+Shift+↓",
            Self::VolumeMute => "Ctrl+Shift+M",
        }
    }

    pub fn adb_hint(self) -> &'static str {
        match self {
            Self::Screenshot => "exec-out screencap -p",
            Self::Back => "KEYCODE_BACK",
            Self::Home => "KEYCODE_HOME",
            Self::Recents => "KEYCODE_APP_SWITCH",
            Self::Power => "KEYCODE_POWER",
            Self::Sleep => "KEYCODE_SLEEP",
            Self::VolumeUp => "KEYCODE_VOLUME_UP",
            Self::VolumeDown => "KEYCODE_VOLUME_DOWN",
            Self::VolumeMute => "KEYCODE_VOLUME_MUTE",
        }
    }

    #[cfg(any(target_os = "windows", test))]
    pub fn allows_repeat(self) -> bool {
        matches!(self, Self::VolumeUp | Self::VolumeDown)
    }
}

#[derive(Debug, Clone)]
pub struct MirrorHotkeyEvent {
    pub serial: String,
    pub action: MirrorHotkeyAction,
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn map_vk_to_action(vk_code: u32) -> Option<MirrorHotkeyAction> {
    match vk_code {
        0x53 => Some(MirrorHotkeyAction::Screenshot), // S
        0x42 => Some(MirrorHotkeyAction::Back),       // B
        0x48 => Some(MirrorHotkeyAction::Home),       // H
        0x52 => Some(MirrorHotkeyAction::Recents),    // R
        0x50 => Some(MirrorHotkeyAction::Power),      // P
        0x4F => Some(MirrorHotkeyAction::Sleep),      // O
        0x26 => Some(MirrorHotkeyAction::VolumeUp),   // VK_UP
        0x28 => Some(MirrorHotkeyAction::VolumeDown), // VK_DOWN
        0x4D => Some(MirrorHotkeyAction::VolumeMute), // M
        _ => None,
    }
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn match_window_title_serial(title: &str, serials: &[String]) -> Option<String> {
    if !title.starts_with("scrcpy - ") {
        return None;
    }
    for serial in serials {
        if serial.is_empty() {
            continue;
        }
        let paren = format!("({serial})");
        let suffix = format!(" - {serial}");
        if title.contains(&paren) || title.ends_with(&suffix) {
            return Some(serial.clone());
        }
    }
    None
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::thread::JoinHandle;

    type Hwnd = *mut c_void;
    type Hhook = *mut c_void;
    type Hinstance = *mut c_void;
    type HookProc = unsafe extern "system" fn(code: i32, wparam: usize, lparam: isize) -> isize;

    const WH_KEYBOARD_LL: i32 = 13;
    const HC_ACTION: i32 = 0;
    const WM_QUIT: u32 = 0x0012;
    const WM_KEYDOWN: usize = 0x0100;
    const WM_KEYUP: usize = 0x0101;
    const WM_SYSKEYDOWN: usize = 0x0104;
    const WM_SYSKEYUP: usize = 0x0105;
    const VK_SHIFT: i32 = 0x10;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: i32 = 0x12;

    #[repr(C)]
    struct KbdLlHookStruct {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
        l_private: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowsHookExW(
            id_hook: i32,
            lpfn: HookProc,
            hmod: Hinstance,
            dw_thread_id: u32,
        ) -> Hhook;
        fn UnhookWindowsHookEx(hhk: Hhook) -> i32;
        fn CallNextHookEx(hhk: Hhook, n_code: i32, wparam: usize, lparam: isize) -> isize;
        fn GetMessageW(lp_msg: *mut Msg, hwnd: Hwnd, w_msg_filter_min: u32, w_msg_filter_max: u32) -> i32;
        fn TranslateMessage(lp_msg: *const Msg) -> i32;
        fn DispatchMessageW(lp_msg: *const Msg) -> isize;
        fn PostThreadMessageW(id_thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn GetForegroundWindow() -> Hwnd;
        fn GetWindowThreadProcessId(hwnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        fn GetWindowTextW(hwnd: Hwnd, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetAsyncKeyState(v_key: i32) -> i16;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[derive(Default)]
    struct HookState {
        pid_to_serial: HashMap<u32, String>,
        active_serials: Vec<String>,
        tx: Option<UnboundedSender<MirrorHotkeyEvent>>,
    }

    static ENABLED: AtomicBool = AtomicBool::new(false);
    static HAS_SESSIONS: AtomicBool = AtomicBool::new(false);
    static PRESSED_VK_LO: AtomicU64 = AtomicU64::new(0);
    static PRESSED_VK_HI: AtomicU64 = AtomicU64::new(0);
    static HOOK_STATE: OnceLock<Mutex<HookState>> = OnceLock::new();

    fn hook_state() -> &'static Mutex<HookState> {
        HOOK_STATE.get_or_init(|| Mutex::new(HookState::default()))
    }

    fn test_and_set_vk(vk_code: u32) -> bool {
        if vk_code < 64 {
            let bit = 1u64 << vk_code;
            (PRESSED_VK_LO.fetch_or(bit, Ordering::Relaxed) & bit) != 0
        } else if vk_code < 128 {
            let bit = 1u64 << (vk_code - 64);
            (PRESSED_VK_HI.fetch_or(bit, Ordering::Relaxed) & bit) != 0
        } else {
            false
        }
    }

    fn clear_vk(vk_code: u32) {
        if vk_code < 64 {
            PRESSED_VK_LO.fetch_and(!(1u64 << vk_code), Ordering::Relaxed);
        } else if vk_code < 128 {
            PRESSED_VK_HI.fetch_and(!(1u64 << (vk_code - 64)), Ordering::Relaxed);
        }
    }

    unsafe fn foreground_window_title(hwnd: Hwnd) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    unsafe fn is_key_down(vk: i32) -> bool {
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: usize, lparam: isize) -> isize {
        if code != HC_ACTION || lparam == 0 {
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        }

        let kb = unsafe { &*(lparam as *const KbdLlHookStruct) };
        let vk_code = kb.vk_code;

        if wparam == WM_KEYUP || wparam == WM_SYSKEYUP {
            clear_vk(vk_code);
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        }

        if wparam != WM_KEYDOWN && wparam != WM_SYSKEYDOWN {
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        }

        if !ENABLED.load(Ordering::Relaxed) || !HAS_SESSIONS.load(Ordering::Relaxed) {
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        }

        let Some(action) = map_vk_to_action(vk_code) else {
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        };

        let ctrl = unsafe { is_key_down(VK_CONTROL) };
        let shift = unsafe { is_key_down(VK_SHIFT) };
        let alt = unsafe { is_key_down(VK_MENU) };
        if !ctrl || !shift || alt {
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        }

        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        }

        let mut fg_pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut fg_pid) };

        let matched = if let Ok(guard) = hook_state().try_lock() {
            let serial = guard.pid_to_serial.get(&fg_pid).cloned().or_else(|| {
                let title = unsafe { foreground_window_title(hwnd) };
                match_window_title_serial(&title, &guard.active_serials)
            });
            match (serial, guard.tx.clone()) {
                (Some(s), Some(tx)) => Some((s, tx)),
                _ => None,
            }
        } else {
            None
        };

        if let Some((serial, tx)) = matched {
            if !action.allows_repeat() && test_and_set_vk(vk_code) {
                return 1;
            }
            let _ = tx.send(MirrorHotkeyEvent { serial, action });
            return 1;
        }

        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }

    pub struct MirrorHotkeyManager {
        thread_id: Option<u32>,
        join_handle: Option<JoinHandle<()>>,
    }

    impl MirrorHotkeyManager {
        pub fn start(enabled: bool, tx: UnboundedSender<MirrorHotkeyEvent>) -> Self {
            ENABLED.store(enabled, Ordering::Relaxed);
            HAS_SESSIONS.store(false, Ordering::Relaxed);
            PRESSED_VK_LO.store(0, Ordering::Relaxed);
            PRESSED_VK_HI.store(0, Ordering::Relaxed);
            {
                let mut guard = hook_state().lock().unwrap_or_else(|e| e.into_inner());
                guard.pid_to_serial.clear();
                guard.active_serials.clear();
                guard.tx = Some(tx);
            }

            let (tid_tx, tid_rx) = std::sync::mpsc::channel();
            let join_handle = std::thread::Builder::new()
                .name("mirror-hotkeys".to_string())
                .spawn(move || unsafe {
                    let tid = GetCurrentThreadId();
                    let _ = tid_tx.send(tid);
                    let hook = SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        keyboard_proc,
                        std::ptr::null_mut(),
                        0,
                    );
                    if hook.is_null() {
                        return;
                    }
                    let mut msg = Msg {
                        hwnd: std::ptr::null_mut(),
                        message: 0,
                        wparam: 0,
                        lparam: 0,
                        time: 0,
                        pt: Point { x: 0, y: 0 },
                        l_private: 0,
                    };
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    let _ = UnhookWindowsHookEx(hook);
                })
                .ok();

            let thread_id = tid_rx.recv().ok();
            Self {
                thread_id,
                join_handle,
            }
        }

        pub fn set_enabled(&self, enabled: bool) {
            ENABLED.store(enabled, Ordering::Relaxed);
            if !enabled {
                PRESSED_VK_LO.store(0, Ordering::Relaxed);
                PRESSED_VK_HI.store(0, Ordering::Relaxed);
            }
        }

        pub fn update_sessions(&self, sessions: &[ActiveMirrorSession]) {
            let mut guard = hook_state().lock().unwrap_or_else(|e| e.into_inner());
            guard.pid_to_serial.clear();
            guard.active_serials.clear();
            for s in sessions {
                if s.pid != 0 {
                    guard.pid_to_serial.insert(s.pid, s.serial.clone());
                }
                guard.active_serials.push(s.serial.clone());
            }
            HAS_SESSIONS.store(!guard.active_serials.is_empty(), Ordering::Relaxed);
        }

        pub fn stop(&mut self) {
            ENABLED.store(false, Ordering::Relaxed);
            HAS_SESSIONS.store(false, Ordering::Relaxed);
            if let Ok(mut guard) = hook_state().lock() {
                guard.tx = None;
                guard.pid_to_serial.clear();
                guard.active_serials.clear();
            }
            if let Some(tid) = self.thread_id.take() {
                unsafe {
                    let _ = PostThreadMessageW(tid, WM_QUIT, 0, 0);
                }
            }
            if let Some(handle) = self.join_handle.take() {
                let _ = handle.join();
            }
        }
    }

    impl Drop for MirrorHotkeyManager {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    pub struct MirrorHotkeyManager;

    impl MirrorHotkeyManager {
        pub fn start(_enabled: bool, _tx: UnboundedSender<MirrorHotkeyEvent>) -> Self {
            Self
        }

        pub fn set_enabled(&self, _enabled: bool) {}

        pub fn update_sessions(&self, _sessions: &[ActiveMirrorSession]) {}

        pub fn stop(&mut self) {}
    }

    impl Drop for MirrorHotkeyManager {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

pub use imp::MirrorHotkeyManager;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_vk_covers_all_configured_actions() {
        assert_eq!(map_vk_to_action(0x53), Some(MirrorHotkeyAction::Screenshot));
        assert_eq!(map_vk_to_action(0x42), Some(MirrorHotkeyAction::Back));
        assert_eq!(map_vk_to_action(0x48), Some(MirrorHotkeyAction::Home));
        assert_eq!(map_vk_to_action(0x52), Some(MirrorHotkeyAction::Recents));
        assert_eq!(map_vk_to_action(0x50), Some(MirrorHotkeyAction::Power));
        assert_eq!(map_vk_to_action(0x4F), Some(MirrorHotkeyAction::Sleep));
        assert_eq!(map_vk_to_action(0x26), Some(MirrorHotkeyAction::VolumeUp));
        assert_eq!(map_vk_to_action(0x28), Some(MirrorHotkeyAction::VolumeDown));
        assert_eq!(map_vk_to_action(0x4D), Some(MirrorHotkeyAction::VolumeMute));
        assert_eq!(map_vk_to_action(0x41), None);
    }

    #[test]
    fn match_window_title_handles_labeled_and_plain_titles() {
        let serials = vec!["192.168.1.5:5555".to_string(), "emulator-5554".to_string()];
        assert_eq!(
            match_window_title_serial("scrcpy - Pixel 9 (192.168.1.5:5555)", &serials),
            Some("192.168.1.5:5555".to_string())
        );
        assert_eq!(
            match_window_title_serial("scrcpy - emulator-5554", &serials),
            Some("emulator-5554".to_string())
        );
        assert_eq!(
            match_window_title_serial("Notepad - emulator-5554", &serials),
            None
        );
    }

    #[test]
    fn only_volume_up_and_down_allow_repeat() {
        for action in MirrorHotkeyAction::ALL {
            let expected = matches!(
                action,
                MirrorHotkeyAction::VolumeUp | MirrorHotkeyAction::VolumeDown
            );
            assert_eq!(action.allows_repeat(), expected);
        }
    }
}
