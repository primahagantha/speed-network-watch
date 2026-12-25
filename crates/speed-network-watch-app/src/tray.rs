//! Rich Win32 system tray icon and shared context menu for both tray and floating widget.
//!
//! Zero promotional links, zero ads: includes only real Speed Network Watch actions and submenus.

use speed_network_watch_core::settings::{Language, ThemeMode};

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub struct TrayMenuState {
    pub always_on_top: bool,
    pub lock_position: bool,
    pub allow_taskbar_overlap: bool,
    pub paused: bool,
    pub refresh_ms: u32,
    pub auto_adapter: bool,
    pub all_adapters: bool,
    pub widget_layout_idx: u8,
    pub widget_scale_pct: u8,
    pub widget_preset_idx: u8,
    pub app_theme: ThemeMode,
    pub app_skin_idx: u8,
    pub language: Language,
}

impl Default for TrayMenuState {
    fn default() -> Self {
        Self {
            always_on_top: true,
            lock_position: false,
            allow_taskbar_overlap: false,
            paused: false,
            refresh_ms: 1_000,
            auto_adapter: true,
            all_adapters: false,
            widget_layout_idx: 0,
            widget_scale_pct: 90,
            widget_preset_idx: 0,
            app_theme: ThemeMode::Dark,
            app_skin_idx: 0,
            language: Language::Id,
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::OnceLock;
    use std::thread::{self, JoinHandle};

    use crossbeam_channel::Sender;
    use parking_lot::Mutex;
    use speed_network_watch_core::selection::AdapterMode;
    use speed_network_watch_core::settings::{
        AppSkin, PositionPreset, ThemeMode, WidgetLayout, WIDGET_COLOR_PRESETS,
    };
    use speed_network_watch_ui::events::{NavTarget, UiCommand};
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, GetCursorPos, KillTimer, LoadIconW, PostMessageW, PostQuitMessage,
        RegisterClassW, SetForegroundWindow, SetTimer, TrackPopupMenu, TranslateMessage,
        CW_USEDEFAULT, EVENT_SYSTEM_FOREGROUND, HICON, HMENU, HWND_MESSAGE, IDI_APPLICATION,
        MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RETURNCMD, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_DESTROY,
        WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    };

    use super::TrayMenuState;

    const WM_TRAY_ICON: u32 = WM_APP + 42;
    const WM_OPEN_MENU: u32 = WM_APP + 43;
    const TIMER_REASSERT_TOPMOST: usize = 9101;
    const TRAY_UID: u32 = 1;

    const CMD_TOGGLE_WIDGET: usize = 1001;
    const CMD_DASHBOARD: usize = 1002;
    const CMD_SETTINGS: usize = 1003;
    const CMD_LOGS: usize = 1004;
    const CMD_REFRESH: usize = 1005;
    const CMD_PAUSE: usize = 1006;
    const CMD_TOPMOST: usize = 1007;
    const CMD_LOCK_POS: usize = 1008;
    const CMD_RESET_WIDGET: usize = 1009;
    const CMD_SPEEDTEST: usize = 1010;
    const CMD_USAGE: usize = 1011;
    const CMD_WIFI: usize = 1012;
    const CMD_PROCESSES: usize = 1013;
    const CMD_STOPWATCH: usize = 1014;
    const CMD_ABOUT: usize = 1015;
    const CMD_QUIT: usize = 1016;
    const CMD_QUICK_SPEEDTEST: usize = 1017;
    const CMD_COPY_LOCAL_IP: usize = 1018;
    const CMD_SNAP_TASKBAR: usize = 1019;
    const CMD_ALLOW_OVERLAP: usize = 1020;
    const CMD_COMMUNITY_DOCS: usize = 1021;

    const CMD_REF_500: usize = 2001;
    const CMD_REF_1000: usize = 2002;
    const CMD_REF_2000: usize = 2003;
    const CMD_REF_5000: usize = 2004;
    const HOTKEY_TOGGLE_WIDGET: i32 = 9001;

    const CMD_MODE_AUTO: usize = 2101;
    const CMD_MODE_ALL: usize = 2102;
    const CMD_ADAPTERS_PAGE: usize = 2103;

    const CMD_LAY_BASE: usize = 2200;

    const CMD_POS_TL: usize = 2301;
    const CMD_POS_TR: usize = 2302;
    const CMD_POS_BL: usize = 2303;
    const CMD_POS_BR: usize = 2304;
    const CMD_POS_TASKBAR: usize = 2305;
    const CMD_POS_CENTER: usize = 2306;

    const CMD_SCALE_75: usize = 2401;
    const CMD_SCALE_85: usize = 2402;
    const CMD_SCALE_100: usize = 2403;
    const CMD_SCALE_120: usize = 2404;
    const CMD_SCALE_140: usize = 2405;

    const CMD_PRESET_BASE: usize = 2500;
    const CMD_THEME_DARK: usize = 2601;
    const CMD_THEME_LIGHT: usize = 2602;
    const CMD_THEME_SYS: usize = 2603;
    const CMD_SKIN_BASE: usize = 2700;

    const COMMUNITY_DOCS_URL: &str = "https://primahagantha.github.io/speed-network-watch/";

    static TRAY_TX: OnceLock<Sender<UiCommand>> = OnceLock::new();
    static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
    static MENU_OPEN: AtomicBool = AtomicBool::new(false);
    static MENU_STATE: OnceLock<Mutex<TrayMenuState>> = OnceLock::new();

    pub fn is_context_menu_open() -> bool {
        MENU_OPEN.load(Ordering::Acquire)
    }

    // SAFETY: WinEvent callback registered with `WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`
    // on the tray message thread; triggers an async non-blocking topmost re-assert.
    unsafe extern "system" fn foreground_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        _hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _id_event_thread: u32,
        _event_time: u32,
    ) {
        if event != EVENT_SYSTEM_FOREGROUND {
            return;
        }
        crate::win32::raise_topmost_if_needed(None, true, true);
        let raw = TRAY_HWND.load(Ordering::Acquire);
        if raw != 0 {
            // One-shot follow-up catches newly opened windows that finish raising shortly after focus.
            // SAFETY: `raw` is the live tray message-only HWND on this thread.
            unsafe {
                let _ = SetTimer(
                    Some(HWND(raw as *mut c_void)),
                    TIMER_REASSERT_TOPMOST,
                    120,
                    None,
                );
            }
        }
    }

    pub fn update_menu_state(state: TrayMenuState) {
        let cell = MENU_STATE.get_or_init(|| Mutex::new(TrayMenuState::default()));
        *cell.lock() = state;
    }

    pub fn open_context_menu_at_cursor() {
        let raw = TRAY_HWND.load(Ordering::Acquire);
        if raw != 0 {
            // SAFETY: `raw` is the live tray message-only HWND; posting `WM_OPEN_MENU` shows the menu on its thread.
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut c_void)),
                    WM_OPEN_MENU,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub struct TrayIcon {
        thread: Option<JoinHandle<()>>,
    }

    impl TrayIcon {
        pub fn start(tx: Sender<UiCommand>) -> Self {
            let _ = TRAY_TX.set(tx);
            let _ = MENU_STATE.get_or_init(|| Mutex::new(TrayMenuState::default()));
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
                // SAFETY: `raw` was created by `CreateWindowExW` and stays valid until `DestroyWindow` runs on the tray thread.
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

    fn checked_flag(on: bool) -> windows::Win32::UI::WindowsAndMessaging::MENU_ITEM_FLAGS {
        if on {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        }
    }

    // SAFETY: Win32 window procedure registered via `WNDCLASSW`; Windows guarantees valid `hwnd` and message params.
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
            WM_OPEN_MENU => {
                show_context_menu(hwnd);
                LRESULT(0)
            }
            WM_HOTKEY => {
                if wparam.0 as i32 == HOTKEY_TOGGLE_WIDGET {
                    if let Some(tx) = TRAY_TX.get() {
                        let _ = tx.try_send(UiCommand::ToggleWidgetWindow);
                    }
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_REASSERT_TOPMOST {
                    // SAFETY: kills the one-shot timer owned by this tray HWND and checks z-order asynchronously.
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_REASSERT_TOPMOST);
                    }
                    crate::win32::raise_topmost_if_needed(None, false, true);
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
                // SAFETY: `hwnd` and `TRAY_UID` match the icon and hotkey registered by this thread.
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_REASSERT_TOPMOST);
                    let _ = UnregisterHotKey(Some(hwnd), HOTKEY_TOGGLE_WIDGET);
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            // SAFETY: delegates unhandled messages to Windows default procedure.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn show_context_menu(hwnd: HWND) {
        let st = *MENU_STATE
            .get_or_init(|| Mutex::new(TrayMenuState::default()))
            .lock();
        let is_id = matches!(
            st.language,
            speed_network_watch_core::settings::Language::Id
        );
        let tr = |id: &str, en: &str| -> Vec<u16> {
            let s = if is_id { id } else { en };
            s.encode_utf16().chain(std::iter::once(0)).collect()
        };
        let p = |buf: &[u16]| windows::core::PCWSTR(buf.as_ptr());
        // SAFETY: popup menus and submenus are created, tracked modally, and destroyed on the tray thread;
        // every `Vec<u16>` label is NUL-terminated and outlives the synchronous `AppendMenuW` call.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_TOGGLE_WIDGET,
                p(&tr("Tampilkan / Sembunyikan Widget", "Show / Hide Widget")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_DASHBOARD,
                p(&tr("Buka Beranda", "Open Home")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_SETTINGS,
                p(&tr("Pengaturan", "Settings")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_LOGS,
                p(&tr("Catatan Aktivitas", "Activity Log")),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_REFRESH,
                p(&tr("Segarkan Koneksi", "Refresh Connection")),
            );
            let _ = AppendMenuW(
                menu,
                checked_flag(st.paused),
                CMD_PAUSE,
                p(&tr("Jeda Pantauan", "Pause Monitoring")),
            );
            let _ = AppendMenuW(
                menu,
                checked_flag(st.always_on_top),
                CMD_TOPMOST,
                p(&tr("Selalu di Atas", "Always On Top")),
            );
            let _ = AppendMenuW(
                menu,
                checked_flag(st.lock_position),
                CMD_LOCK_POS,
                p(&tr("Kunci Posisi Widget", "Lock Widget Position")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_SNAP_TASKBAR,
                p(&tr("Tempel ke Taskbar", "Snap to Taskbar")),
            );
            let _ = AppendMenuW(
                menu,
                checked_flag(st.allow_taskbar_overlap),
                CMD_ALLOW_OVERLAP,
                p(&tr("Izinkan di Atas Taskbar", "Allow Taskbar Overlap")),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_QUICK_SPEEDTEST,
                p(&tr("Tes Kecepatan Cepat", "Quick Speed Test")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_COPY_LOCAL_IP,
                p(&tr("Salin IP Lokal", "Copy Local IP")),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            if let Ok(sub_lay) = CreatePopupMenu() {
                let groups: [&[WidgetLayout]; 3] = [
                    &[
                        WidgetLayout::TwoRow,
                        WidgetLayout::OneRow,
                        WidgetLayout::Mini,
                        WidgetLayout::TaskbarStrip,
                        WidgetLayout::Ticker,
                        WidgetLayout::BadgeIcon,
                    ],
                    &[
                        WidgetLayout::SplitCard,
                        WidgetLayout::GraphCard,
                        WidgetLayout::RingGauge,
                        WidgetLayout::BarMeter,
                        WidgetLayout::DualSpark,
                        WidgetLayout::CompactHud,
                        WidgetLayout::VerticalStack,
                    ],
                    &[WidgetLayout::Custom],
                ];
                for (gi, group) in groups.iter().enumerate() {
                    if gi > 0 {
                        let _ = AppendMenuW(sub_lay, MF_SEPARATOR, 0, None);
                    }
                    for &lay in *group {
                        let idx = WidgetLayout::ALL
                            .iter()
                            .position(|&l| l == lay)
                            .unwrap_or(0);
                        let (id_lbl, en_lbl) = layout_label(lay);
                        let _ = AppendMenuW(
                            sub_lay,
                            checked_flag(st.widget_layout_idx as usize == idx),
                            CMD_LAY_BASE + idx,
                            p(&tr(id_lbl, en_lbl)),
                        );
                    }
                }
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_lay.0 as usize,
                    p(&tr("Bentuk Widget", "Widget Shape")),
                );
            }

            if let Ok(sub_sz) = CreatePopupMenu() {
                for (pct, cmd_id, id_lbl, en_lbl) in [
                    (75u8, CMD_SCALE_75, "XS (75%)", "XS (75%)"),
                    (85, CMD_SCALE_85, "S (85%)", "S (85%)"),
                    (100, CMD_SCALE_100, "M (100%)", "M (100%)"),
                    (120, CMD_SCALE_120, "L (120%)", "L (120%)"),
                    (140, CMD_SCALE_140, "XL (140%)", "XL (140%)"),
                ] {
                    let _ = AppendMenuW(
                        sub_sz,
                        checked_flag(st.widget_scale_pct == pct),
                        cmd_id,
                        p(&tr(id_lbl, en_lbl)),
                    );
                }
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_sz.0 as usize,
                    p(&tr("Ukuran Widget", "Widget Size")),
                );
            }

            if let Ok(sub_wtheme) = CreatePopupMenu() {
                for (idx, preset) in WIDGET_COLOR_PRESETS.iter().enumerate() {
                    let _ = AppendMenuW(
                        sub_wtheme,
                        checked_flag(st.widget_preset_idx as usize == idx),
                        CMD_PRESET_BASE + idx,
                        p(&tr(preset.name, preset.name)),
                    );
                }
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_wtheme.0 as usize,
                    p(&tr("Tema Widget", "Widget Theme")),
                );
            }

            if let Ok(sub_atheme) = CreatePopupMenu() {
                let _ = AppendMenuW(
                    sub_atheme,
                    checked_flag(st.app_theme == ThemeMode::Dark),
                    CMD_THEME_DARK,
                    p(&tr("Gelap", "Dark")),
                );
                let _ = AppendMenuW(
                    sub_atheme,
                    checked_flag(st.app_theme == ThemeMode::Light),
                    CMD_THEME_LIGHT,
                    p(&tr("Terang", "Light")),
                );
                let _ = AppendMenuW(
                    sub_atheme,
                    checked_flag(st.app_theme == ThemeMode::System),
                    CMD_THEME_SYS,
                    p(&tr("Ikuti Windows", "Match Windows")),
                );
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_atheme.0 as usize,
                    p(&tr("Tema Aplikasi", "App Theme")),
                );
            }

            if let Ok(sub_skin) = CreatePopupMenu() {
                for (idx, &skin) in AppSkin::ALL.iter().enumerate() {
                    let (id_lbl, en_lbl) = skin_label(skin);
                    let _ = AppendMenuW(
                        sub_skin,
                        checked_flag(st.app_skin_idx as usize == idx),
                        CMD_SKIN_BASE + idx,
                        p(&tr(id_lbl, en_lbl)),
                    );
                }
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_skin.0 as usize,
                    p(&tr("Skin Aplikasi", "App Skin")),
                );
            }

            if let Ok(sub_pos) = CreatePopupMenu() {
                let _ = AppendMenuW(
                    sub_pos,
                    MF_STRING,
                    CMD_POS_TASKBAR,
                    p(&tr("Dekat Taskbar", "Near Taskbar")),
                );
                let _ = AppendMenuW(
                    sub_pos,
                    MF_STRING,
                    CMD_POS_TR,
                    p(&tr("Kanan Atas", "Top Right")),
                );
                let _ = AppendMenuW(
                    sub_pos,
                    MF_STRING,
                    CMD_POS_TL,
                    p(&tr("Kiri Atas", "Top Left")),
                );
                let _ = AppendMenuW(
                    sub_pos,
                    MF_STRING,
                    CMD_POS_BR,
                    p(&tr("Kanan Bawah", "Bottom Right")),
                );
                let _ = AppendMenuW(
                    sub_pos,
                    MF_STRING,
                    CMD_POS_BL,
                    p(&tr("Kiri Bawah", "Bottom Left")),
                );
                let _ = AppendMenuW(
                    sub_pos,
                    MF_STRING,
                    CMD_POS_CENTER,
                    p(&tr("Tengah", "Center")),
                );
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_pos.0 as usize,
                    p(&tr("Pindahkan Widget ke", "Move Widget To")),
                );
            }

            if let Ok(sub_ref) = CreatePopupMenu() {
                let _ = AppendMenuW(
                    sub_ref,
                    checked_flag(st.refresh_ms == 500),
                    CMD_REF_500,
                    p(&tr("Cepat (0,5 dtk)", "Fast (0.5 s)")),
                );
                let _ = AppendMenuW(
                    sub_ref,
                    checked_flag(st.refresh_ms == 1_000),
                    CMD_REF_1000,
                    p(&tr("Normal (1 dtk)", "Normal (1 s)")),
                );
                let _ = AppendMenuW(
                    sub_ref,
                    checked_flag(st.refresh_ms == 2_000),
                    CMD_REF_2000,
                    p(&tr("Hemat (2 dtk)", "Slow (2 s)")),
                );
                let _ = AppendMenuW(
                    sub_ref,
                    checked_flag(st.refresh_ms == 5_000),
                    CMD_REF_5000,
                    p(&tr("Hemat Baterai (5 dtk)", "Battery Saver (5 s)")),
                );
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_ref.0 as usize,
                    p(&tr("Kecepatan Perbarui", "Update Speed")),
                );
            }

            if let Ok(sub_mode) = CreatePopupMenu() {
                let _ = AppendMenuW(
                    sub_mode,
                    checked_flag(st.auto_adapter),
                    CMD_MODE_AUTO,
                    p(&tr("Otomatis Pilih yang Aktif", "Auto Select Active")),
                );
                let _ = AppendMenuW(
                    sub_mode,
                    checked_flag(st.all_adapters),
                    CMD_MODE_ALL,
                    p(&tr("Pantau Semua Koneksi", "Monitor All Connections")),
                );
                let _ = AppendMenuW(sub_mode, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(
                    sub_mode,
                    MF_STRING,
                    CMD_ADAPTERS_PAGE,
                    p(&tr("Pilih Koneksi...", "Choose Connection...")),
                );
                let _ = AppendMenuW(
                    menu,
                    MF_POPUP,
                    sub_mode.0 as usize,
                    p(&tr("Mode Koneksi", "Connection Mode")),
                );
            }

            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_RESET_WIDGET,
                p(&tr("Kembalikan Widget Default", "Reset Widget Layout")),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_SPEEDTEST,
                p(&tr("Tes Kecepatan", "Speed Test")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_USAGE,
                p(&tr("Pemakaian Data", "Data Usage")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_WIFI,
                p(&tr("Detail Wi-Fi", "Wi-Fi Details")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_PROCESSES,
                p(&tr("Aplikasi Aktif", "Running Apps")),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_STOPWATCH,
                p(&tr("Penghitung Waktu", "Stopwatch")),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_COMMUNITY_DOCS,
                p(&tr("Komunitas & Panduan", "Community & Docs")),
            );
            let _ = AppendMenuW(menu, MF_STRING, CMD_ABOUT, p(&tr("Tentang", "About")));
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, p(&tr("Keluar", "Exit")));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            MENU_OPEN.store(true, Ordering::Release);
            let picked = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                None,
                hwnd,
                None,
            );
            MENU_OPEN.store(false, Ordering::Release);
            // `DestroyMenu` recursively destroys attached child submenus.
            let _ = DestroyMenu(HMENU(menu.0));

            dispatch_menu_cmd(picked.0 as usize);
        }
    }

    fn layout_label(layout: WidgetLayout) -> (&'static str, &'static str) {
        match layout {
            WidgetLayout::TwoRow => ("Dua Baris", "Two Row"),
            WidgetLayout::OneRow => ("Satu Baris", "One Row Strip"),
            WidgetLayout::Mini => ("Kapsul Mini", "Mini Pill"),
            WidgetLayout::SplitCard => ("Kartu Terpisah", "Split Meter"),
            WidgetLayout::TaskbarStrip => ("Pita Taskbar", "Taskbar Strip"),
            WidgetLayout::GraphCard => ("Kartu Grafik", "Graph Card"),
            WidgetLayout::RingGauge => ("Cincin Meter", "Ring Gauge"),
            WidgetLayout::BarMeter => ("Meter Batang", "Bar Meter"),
            WidgetLayout::Ticker => ("Pita Ticker", "Ticker Strip"),
            WidgetLayout::VerticalStack => ("Tumpuk Vertikal", "Vertical Stack"),
            WidgetLayout::BadgeIcon => ("Lencana Ringkas", "Badge Icon"),
            WidgetLayout::DualSpark => ("Grafik Ganda", "Dual Spark"),
            WidgetLayout::CompactHud => ("HUD Ringkas", "Compact HUD"),
            WidgetLayout::Capsule => ("Kapsul", "Capsule"),
            WidgetLayout::CapsuleStack => ("Tumpuk Kapsul", "Capsule Stack"),
            WidgetLayout::ChamferHud => ("HUD Miring", "Chamfer HUD"),
            WidgetLayout::HexBadge => ("Lencana Heksagon", "Hex Badge"),
            WidgetLayout::OrbitalRing => ("Cincin Orbit", "Orbital Ring"),
            WidgetLayout::SpeedometerArc => ("Lengkung Speedometer", "Speedometer Arc"),
            WidgetLayout::DockShelf => ("Rak Dock", "Dock Shelf"),
            WidgetLayout::TelemetryDeck => ("Dek Telemetri", "Telemetry Deck"),
            WidgetLayout::MatrixGrid => ("Grid Matriks", "Matrix Grid"),
            WidgetLayout::LedgerList => ("Daftar Buku Besar", "Ledger List"),
            WidgetLayout::MinimalHairline => ("Garis Minimalis", "Minimal Hairline"),
            WidgetLayout::RetroTerminal => ("Terminal Retro", "Retro Terminal"),
            WidgetLayout::NeonFrame => ("Bingkai Neon", "Neon Frame"),
            WidgetLayout::VerticalBars => ("Batang Vertikal", "Vertical Bars"),
            WidgetLayout::PingSpeedDuo => ("Duo Ping & Kecepatan", "Ping & Speed Duo"),
            WidgetLayout::GpuMonitorBar => ("Bar Monitor GPU", "GPU Monitor Bar"),
            WidgetLayout::MemoryFocus => ("Fokus Memori", "Memory Focus"),
            WidgetLayout::ClockSpeedBar => ("Bar Jam & Kecepatan", "Clock Speed Bar"),
            WidgetLayout::WaveformRibbon => ("Pita Gelombang", "Waveform Ribbon"),
            WidgetLayout::CornerRibbon => ("Pita Sudut", "Corner Ribbon"),
            WidgetLayout::Custom => ("Bentuk Kustom", "Custom Shape"),
        }
    }

    fn skin_label(skin: AppSkin) -> (&'static str, &'static str) {
        let en = speed_network_watch_ui::theme::skin_label(skin);
        let id = match skin {
            AppSkin::Graphite => "Graphite (Gelap)",
            AppSkin::Paper => "Paper (Terang)",
            AppSkin::Custom => "Tema Kustom",
            _ => en,
        };
        (id, en)
    }

    fn dispatch_menu_cmd(id: usize) {
        let Some(tx) = TRAY_TX.get() else {
            return;
        };
        let st = *MENU_STATE
            .get_or_init(|| Mutex::new(TrayMenuState::default()))
            .lock();
        let cmd = match id {
            CMD_TOGGLE_WIDGET => UiCommand::ToggleWidgetWindow,
            CMD_DASHBOARD => UiCommand::OpenMainPage(NavTarget::Dashboard),
            CMD_SETTINGS => UiCommand::OpenMainPage(NavTarget::Settings),
            CMD_LOGS => UiCommand::OpenMainPage(NavTarget::Logs),
            CMD_REFRESH => UiCommand::RefreshNetworkInfo,
            CMD_PAUSE => UiCommand::TogglePauseMonitoring,
            CMD_TOPMOST => UiCommand::ToggleAlwaysOnTop,
            CMD_LOCK_POS => UiCommand::ToggleLockPosition,
            CMD_SNAP_TASKBAR => UiCommand::SnapWidgetToTaskbar,
            CMD_ALLOW_OVERLAP => UiCommand::ToggleAllowTaskbarOverlap(!st.allow_taskbar_overlap),
            CMD_QUICK_SPEEDTEST => UiCommand::StartSpeedTest,
            CMD_COPY_LOCAL_IP => UiCommand::CopyLocalIp,
            CMD_COMMUNITY_DOCS => UiCommand::OpenCommunityUrl(COMMUNITY_DOCS_URL.to_owned()),
            CMD_RESET_WIDGET => UiCommand::ResetWidgetDefaults,
            CMD_SPEEDTEST => UiCommand::OpenMainPage(NavTarget::SpeedTest),
            CMD_USAGE => UiCommand::OpenMainPage(NavTarget::UsageStats),
            CMD_WIFI => UiCommand::OpenMainPage(NavTarget::WiFi),
            CMD_PROCESSES => UiCommand::OpenMainPage(NavTarget::ActiveProcess),
            CMD_STOPWATCH => UiCommand::OpenMainPage(NavTarget::StopWatch),
            CMD_ABOUT => UiCommand::OpenMainPage(NavTarget::About),
            CMD_QUIT => UiCommand::QuitApplication,
            CMD_REF_500 => UiCommand::SetRefreshIntervalMs(500),
            CMD_REF_1000 => UiCommand::SetRefreshIntervalMs(1_000),
            CMD_REF_2000 => UiCommand::SetRefreshIntervalMs(2_000),
            CMD_REF_5000 => UiCommand::SetRefreshIntervalMs(5_000),
            CMD_MODE_AUTO => UiCommand::SetAdapterMode(AdapterMode::Auto),
            CMD_MODE_ALL => UiCommand::SetAdapterMode(AdapterMode::All),
            CMD_ADAPTERS_PAGE => UiCommand::OpenMainPage(NavTarget::AdapterConfig),
            id if (CMD_LAY_BASE..CMD_LAY_BASE + WidgetLayout::ALL.len()).contains(&id) => {
                UiCommand::SetWidgetLayout(WidgetLayout::ALL[id - CMD_LAY_BASE])
            }
            CMD_POS_TL => UiCommand::MoveWidgetTo(PositionPreset::TopLeft),
            CMD_POS_TR => UiCommand::MoveWidgetTo(PositionPreset::TopRight),
            CMD_POS_BL => UiCommand::MoveWidgetTo(PositionPreset::BottomLeft),
            CMD_POS_BR => UiCommand::MoveWidgetTo(PositionPreset::BottomRight),
            CMD_POS_TASKBAR => UiCommand::MoveWidgetTo(PositionPreset::NearTaskbar),
            CMD_POS_CENTER => UiCommand::MoveWidgetTo(PositionPreset::Center),
            CMD_SCALE_75 => UiCommand::SetWidgetScale(75),
            CMD_SCALE_85 => UiCommand::SetWidgetScale(85),
            CMD_SCALE_100 => UiCommand::SetWidgetScale(100),
            CMD_SCALE_120 => UiCommand::SetWidgetScale(120),
            CMD_SCALE_140 => UiCommand::SetWidgetScale(140),
            CMD_THEME_DARK => UiCommand::SetAppTheme(ThemeMode::Dark),
            CMD_THEME_LIGHT => UiCommand::SetAppTheme(ThemeMode::Light),
            CMD_THEME_SYS => UiCommand::SetAppTheme(ThemeMode::System),
            id if (CMD_SKIN_BASE..CMD_SKIN_BASE + AppSkin::ALL.len()).contains(&id) => {
                UiCommand::SetAppSkin(AppSkin::ALL[id - CMD_SKIN_BASE])
            }
            id if (CMD_PRESET_BASE..CMD_PRESET_BASE + WIDGET_COLOR_PRESETS.len()).contains(&id) => {
                let idx = id - CMD_PRESET_BASE;
                UiCommand::SetWidgetColorPreset(WIDGET_COLOR_PRESETS[idx].name.to_owned())
            }
            _ => return,
        };
        let _ = tx.try_send(cmd);
    }

    fn run_tray_loop() {
        // SAFETY: registers a message-only window class owned by this module and runs its message pump.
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
            // Global shortcut Ctrl+Alt+W toggles the floating speed widget (best-effort if unbound).
            let _ = RegisterHotKey(
                Some(hwnd),
                HOTKEY_TOGGLE_WIDGET,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                u32::from(b'W'),
            );

            // Hook foreground changes (new apps, taskbar clicks, Alt+Tab) to re-assert topmost instantaneously.
            let fg_hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );

            let mut msg = MSG::default();
            while windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, None, 0, 0)
                .as_bool()
            {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !fg_hook.is_invalid() {
                let _ = UnhookWinEvent(fg_hook);
            }
            let _ = DestroyWindow(hwnd);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayMenuState;
    use crossbeam_channel::Sender;
    use speed_network_watch_ui::events::UiCommand;

    pub fn is_context_menu_open() -> bool {
        false
    }
    pub fn update_menu_state(_state: TrayMenuState) {}
    pub fn open_context_menu_at_cursor() {}

    pub struct TrayIcon;

    impl TrayIcon {
        pub fn start(_tx: Sender<UiCommand>) -> Self {
            Self
        }
    }
}

pub use imp::{is_context_menu_open, open_context_menu_at_cursor, update_menu_state, TrayIcon};
