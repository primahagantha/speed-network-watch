//! Minimal Win32 system tray icon (`Shell_NotifyIconW`) running on its own message-loop thread.
//!
//! Designated Win32 shell file (`unsafe` permitted with `// SAFETY:` comments).
//! Cleans up the tray icon deterministically on `Drop` so no ghost icon lingers in the notification area.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::OnceLock;
    use std::thread::{self, JoinHandle};

    use crossbeam_channel::Sender;
    use speed_network_watch_ui::events::UiCommand;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, GetCursorPos, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW,
        SetForegroundWindow, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HICON, HWND_MESSAGE,
        IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RETURNCMD, WM_APP, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW,
    };

    const WM_TRAY_ICON: u32 = WM_APP + 42;
    const CMD_SHOW: usize = 1001;
    const CMD_WIDGET: usize = 1002;
    const CMD_QUIT: usize = 1003;
    const TRAY_UID: u32 = 1;

    static TRAY_TX: OnceLock<Sender<UiCommand>> = OnceLock::new();
    static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);

    pub struct TrayIcon {
        thread: Option<JoinHandle<()>>,
    }

    impl TrayIcon {
        pub fn start(tx: Sender<UiCommand>) -> Self {
            let _ = TRAY_TX.set(tx);
            let handle = thread::Builder::new()
                .name("snw-tray".to_owned())
                .spawn(run_tray_loop)
                .ok();
            Self { thread: handle }
        }
    }

    impl Drop for TrayIcon {
        fn drop(&mut self) {
            let raw = TRAY_HWND.swap(0, Ordering::AcqRel);
            if raw != 0 {
                // SAFETY: `raw` was produced by `CreateWindowExW` and stays valid until `DestroyWindow`
                // executes on the tray thread after receiving `WM_DESTROY`/quit request.
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(raw as *mut c_void)),
                        WM_DESTROY,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            if let Some(h) = self.thread.take() {
                let _ = h.join();
            }
        }
    }

    fn copy_tip(buf: &mut [u16; 128], text: &str) {
        for (dst, ch) in buf.iter_mut().zip(text.encode_utf16()) {
            *dst = ch;
        }
        buf[buf.len() - 1] = 0;
    }

    // SAFETY: Win32 window procedure registered via `WNDCLASSW`; Windows guarantees valid `hwnd`
    // and message-specific `wparam`/`lparam` on the tray thread owning this window.
    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAY_ICON => {
                let ev = lparam.0 as u32;
                if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONUP {
                    if let Some(tx) = TRAY_TX.get() {
                        let _ = tx.try_send(UiCommand::ShowMainWindow);
                    }
                    return LRESULT(0);
                }
                if ev == WM_RBUTTONUP {
                    show_context_menu(hwnd);
                    return LRESULT(0);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: TRAY_UID,
                    ..Default::default()
                };
                // SAFETY: `hwnd` and `TRAY_UID` match the icon registered by `NIM_ADD`.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            // SAFETY: delegates unhandled window messages to Windows default procedure.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn show_context_menu(hwnd: HWND) {
        // SAFETY: Win32 popup menu creation, population, modal tracking, and destruction on tray thread.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW, w!("Show Speed Network Watch"));
            let _ = AppendMenuW(menu, MF_STRING, CMD_WIDGET, w!("Toggle Floating Widget"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Exit"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let picked = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                None,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);

            if let Some(tx) = TRAY_TX.get() {
                match picked.0 as usize {
                    CMD_SHOW => {
                        let _ = tx.try_send(UiCommand::ShowMainWindow);
                    }
                    CMD_WIDGET => {
                        let _ = tx.try_send(UiCommand::ToggleWidgetWindow);
                    }
                    CMD_QUIT => {
                        let _ = tx.try_send(UiCommand::QuitApplication);
                    }
                    _ => {}
                }
            }
        }
    }

    fn run_tray_loop() {
        // SAFETY: registers a message-only window class owned by this module and runs its GetMessage loop.
        unsafe {
            let Ok(hinstance) = GetModuleHandleW(None) else {
                return;
            };
            let class_name = w!("SpeedNetworkWatchTrayClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let Ok(hwnd) = CreateWindowExW(
                Default::default(),
                class_name,
                w!("Speed Network Watch Tray"),
                Default::default(),
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(hinstance.into()),
                None,
            ) else {
                return;
            };
            TRAY_HWND.store(hwnd.0 as usize, Ordering::Release);

            let icon = LoadIconW(Some(hinstance.into()), w!("#1"))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or(HICON::default());

            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_UID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAY_ICON,
                hIcon: icon,
                ..Default::default()
            };
            copy_tip(&mut nid.szTip, "Speed Network Watch");
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let mut msg = MSG::default();
            while windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, None, 0, 0)
                .as_bool()
            {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = DestroyWindow(hwnd);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use crossbeam_channel::Sender;
    use speed_network_watch_ui::events::UiCommand;

    pub struct TrayIcon;

    impl TrayIcon {
        pub fn start(_tx: Sender<UiCommand>) -> Self {
            Self
        }
    }
}

pub use imp::TrayIcon;
