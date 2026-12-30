//! Optional tray icon (next to the clock): minimising hides the window there; click the icon to
//! bring it back, right-click for Show / Exit. Plain Win32 - nothing to do with the game.

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    static MSG_HWND: AtomicIsize = AtomicIsize::new(0);
    pub static QUIT: AtomicBool = AtomicBool::new(false);
    static CTX: OnceLock<eframe::egui::Context> = OnceLock::new();
    const WM_TRAY: u32 = WM_APP + 1;
    const ID_SHOW: usize = 1;
    const ID_EXIT: usize = 2;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn app_window() -> HWND {
        // the title changes with your character (see set_title), so look for the one it has now
        let t = wide(&super::current_title());
        unsafe {
            let mut h = std::ptr::null_mut();
            loop {
                h = FindWindowExW(std::ptr::null_mut(), h, std::ptr::null(), t.as_ptr());
                if h.is_null() {return h;}
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                if pid == std::process::id() {return h;}
            }
        }
    }

    pub fn show_app() {
        let h = app_window();
        if !h.is_null() {
            unsafe {
                ShowWindow(h, SW_SHOW);
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
            }
        }
        if let Some(c) = CTX.get() {
            c.request_repaint();
        }
    }

    pub fn hide_app() {
        let h = app_window();
        if !h.is_null() {
            unsafe {
                ShowWindow(h, SW_HIDE);
            }
        }
    }

    unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_TRAY {
            let ev = (lp & 0xffff) as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                show_app();
            } else if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                let m = CreatePopupMenu();
                let s = wide("Show EQL Helper");
                let e = wide("Exit");
                AppendMenuW(m, MF_STRING, ID_SHOW, s.as_ptr());
                AppendMenuW(m, MF_STRING, ID_EXIT, e.as_ptr());
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                SetForegroundWindow(h);
                let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, std::ptr::null());
                DestroyMenu(m);
                if cmd as usize == ID_SHOW {
                    show_app();
                } else if cmd as usize == ID_EXIT {
                    QUIT.store(true, Ordering::SeqCst);
                    show_app();
                }
            }
            return 0;
        }
        DefWindowProcW(h, msg, wp, lp)
    }

    fn data(h: HWND) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = h;
        d.uID = 1;
        d
    }

    pub fn start(ctx: &eframe::egui::Context) {
        if MSG_HWND.load(Ordering::SeqCst) != 0 {
            return;
        }
        let _ = CTX.set(ctx.clone());
        MSG_HWND.store(-1, Ordering::SeqCst);
        std::thread::spawn(|| unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let cls = wide("EQLQuestFinderTray");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(wndproc);
            wc.hInstance = inst;
            wc.lpszClassName = cls.as_ptr();
            RegisterClassW(&wc);
            let h = CreateWindowExW(0, cls.as_ptr(), cls.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), inst, std::ptr::null());
            if h.is_null() {
                MSG_HWND.store(0, Ordering::SeqCst);
                return;
            }
            MSG_HWND.store(h as isize, Ordering::SeqCst);
            let mut d = data(h);
            d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            d.uCallbackMessage = WM_TRAY;
            let mut icon = LoadIconW(inst, 1 as _);
            if icon.is_null() {
                icon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
            }
            d.hIcon = icon;
            for (i, c) in "EQL Helper - click to show".encode_utf16().take(127).enumerate() {
                d.szTip[i] = c;
            }
            Shell_NotifyIconW(NIM_ADD, &d);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    pub fn stop() {
        let h = MSG_HWND.swap(0, Ordering::SeqCst);
        if h > 0 {
            unsafe {
                let d = data(h as HWND);
                Shell_NotifyIconW(NIM_DELETE, &d);
                PostMessageW(h as HWND, WM_CLOSE, 0, 0);
            }
        }
    }

    pub fn quit_requested() -> bool {
        QUIT.swap(false, Ordering::SeqCst)
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn start(_: &eframe::egui::Context) {}
    pub fn stop() {}
    pub fn hide_app() {}
    pub fn quit_requested() -> bool {
        false
    }
}

pub const TITLE: &str = "EQL Helper";

static CUR_TITLE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The main window's title right now (the tray finds the window by it).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn current_title() -> String {
    let t = CUR_TITLE.lock().unwrap_or_else(|e| e.into_inner());
    if t.is_empty() { TITLE.to_string() } else { t.clone() }
}

/// Change the main window's title (only when it's different).
pub fn set_title(ctx: &eframe::egui::Context, title: &str) {
    let mut t = CUR_TITLE.lock().unwrap_or_else(|e| e.into_inner());
    let now = if t.is_empty() { TITLE } else { t.as_str() };
    if now != title {
        *t = title.to_string();
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Title(title.to_string()));
    }
}
pub use imp::*;
