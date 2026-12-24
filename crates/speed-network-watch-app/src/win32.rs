//! Designated Win32 shell integration module (`unsafe` permitted with `// SAFETY:` comments).

#[cfg(windows)]
pub mod imp {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};

    use speed_network_watch_core::settings::{PositionPreset, WidgetCorner};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, POINT, RECT,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MonitorFromWindow, SetWindowRgn,
        HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::System::Console::{AllocConsole, AttachConsole, ATTACH_PARENT_PROCESS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, ShellExecuteW, QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowLongW,
        GetWindowRect, SetForegroundWindow, SetWindowLongW, SetWindowPos, ShowWindow,
        SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, HWND_NOTOPMOST, HWND_TOPMOST,
        SPI_GETWORKAREA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, WS_BORDER, WS_CAPTION, WS_DLGFRAME,
        WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_POPUP, WS_THICKFRAME,
    };

    static DRAG_ACTIVE: AtomicBool = AtomicBool::new(false);
    static RESIZE_ACTIVE: AtomicBool = AtomicBool::new(false);

    fn wide_nul(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub struct SingleInstanceGuard(HANDLE);

    impl SingleInstanceGuard {
        pub fn acquire(name: &str) -> Result<Option<Self>, String> {
            let wide = wide_nul(name);
            // SAFETY: `wide` is NUL-terminated UTF-16 valid for the duration of the synchronous call.
            let handle = unsafe { CreateMutexW(None, true, PCWSTR(wide.as_ptr())) }
                .map_err(|e| format!("CreateMutexW failed: {}", e.message()))?;
            // SAFETY: `GetLastError` reads the calling thread's error slot immediately after `CreateMutexW`.
            let last_err = unsafe { GetLastError() };
            if last_err == ERROR_ALREADY_EXISTS {
                // SAFETY: `handle` is valid and owned by this branch; close immediately without holding ownership.
                unsafe {
                    let _ = CloseHandle(handle);
                }
                return Ok(None);
            }
            Ok(Some(Self(handle)))
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` was created by `CreateMutexW` and is closed exactly once on drop.
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    pub fn attach_or_alloc_console() {
        // SAFETY: safe Win32 console attach/alloc called once early in `main` when `--console` is passed.
        unsafe {
            if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
                let _ = AllocConsole();
            }
        }
    }

    pub fn find_window_by_title(title: &str) -> Option<HWND> {
        let wide = wide_nul(title);
        // SAFETY: `wide` is NUL-terminated UTF-16 valid during the synchronous `FindWindowW` call.
        let hwnd = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) }.ok()?;
        if hwnd.0.is_null() {
            None
        } else {
            Some(hwnd)
        }
    }

    pub fn show_window(title: &str) {
        if let Some(hwnd) = find_window_by_title(title) {
            // SAFETY: `hwnd` was returned by `FindWindowW`; `ShowWindow` and `SetForegroundWindow` tolerate stale HWNDs.
            unsafe {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }

    pub fn hide_window(title: &str) {
        if let Some(hwnd) = find_window_by_title(title) {
            // SAFETY: `hwnd` was returned by `FindWindowW`; `SW_HIDE` hides without destroying the view.
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    pub fn set_topmost(title: &str, topmost: bool) {
        if let Some(hwnd) = find_window_by_title(title) {
            let z = if topmost {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            // SAFETY: `hwnd` came from `FindWindowW`; SWP_NOMOVE | SWP_NOSIZE updates only z-order.
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(z),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    /// Non-blocking pointer-tracking drag run strictly on a worker thread (zero GPUI `RefCell`
    /// re-entrancy into `WindowProc`). Uses a 4 px deadzone so double-click keeps working cleanly.
    pub fn begin_drag(title: &str) {
        if DRAG_ACTIVE.swap(true, Ordering::AcqRel) {
            return;
        }
        struct ResetGuard;
        impl Drop for ResetGuard {
            fn drop(&mut self) {
                DRAG_ACTIVE.store(false, Ordering::Release);
            }
        }
        let _guard = ResetGuard;

        let Some(hwnd) = find_window_by_title(title) else {
            return;
        };
        let Some((win_x, win_y, win_w, win_h)) = get_window_rect(title) else {
            return;
        };
        let mut start = POINT::default();
        // SAFETY: `start` is valid writable stack storage for `GetCursorPos`.
        if unsafe { GetCursorPos(&mut start) }.is_err() {
            return;
        }
        let wa = work_area();
        let mut dragging = false;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while std::time::Instant::now() < deadline {
            // SAFETY: `GetAsyncKeyState` queries the live physical left mouse button state.
            let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } as u16 & 0x8000 != 0;
            if !down {
                break;
            }
            let mut cur = POINT::default();
            // SAFETY: `cur` is valid writable stack storage for `GetCursorPos`.
            if unsafe { GetCursorPos(&mut cur) }.is_ok() {
                let dx = cur.x - start.x;
                let dy = cur.y - start.y;
                if !dragging && (dx.abs() >= 4 || dy.abs() >= 4) {
                    dragging = true;
                }
                if dragging {
                    let mut nx = win_x + dx;
                    let mut ny = win_y + dy;
                    if let Some(area) = wa {
                        nx = nx.clamp(area.left, (area.right - win_w).max(area.left));
                        ny = ny.clamp(area.top, (area.bottom - win_h).max(area.top));
                    }
                    // SAFETY: moves our owned widget HWND strictly within work-area bounds without resize or focus theft.
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            nx,
                            ny,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    }

    /// Worker-thread drag-to-scale from the widget's bottom-right corner grip (`70..=150%`).
    pub fn begin_resize_scale(
        title: &str,
        start_scale_pct: u8,
        on_scale: impl Fn(u8),
    ) -> Option<u8> {
        if RESIZE_ACTIVE.swap(true, Ordering::AcqRel) {
            return None;
        }
        struct ResetGuard;
        impl Drop for ResetGuard {
            fn drop(&mut self) {
                RESIZE_ACTIVE.store(false, Ordering::Release);
            }
        }
        let _guard = ResetGuard;

        find_window_by_title(title)?;
        let mut start = POINT::default();
        // SAFETY: `start` is valid writable stack storage for `GetCursorPos`.
        if unsafe { GetCursorPos(&mut start) }.is_err() {
            return None;
        }
        let mut last = start_scale_pct.clamp(70, 150);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < deadline {
            // SAFETY: queries live physical left mouse button state.
            let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } as u16 & 0x8000 != 0;
            if !down {
                break;
            }
            let mut cur = POINT::default();
            // SAFETY: `cur` is valid writable stack storage for `GetCursorPos`.
            if unsafe { GetCursorPos(&mut cur) }.is_ok() {
                let delta_px = (cur.x - start.x) + (cur.y - start.y);
                let step = (delta_px as f32 / 3.0).round() as i32;
                let next = (i32::from(start_scale_pct) + step).clamp(70, 150) as u8;
                if next != last {
                    last = next;
                    on_scale(next);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        Some(last)
    }

    pub fn get_window_rect(title: &str) -> Option<(i32, i32, i32, i32)> {
        let hwnd = find_window_by_title(title)?;
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid writable storage for `GetWindowRect`.
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        Some((
            rect.left,
            rect.top,
            (rect.right - rect.left).max(1),
            (rect.bottom - rect.top).max(1),
        ))
    }

    pub fn resize_window(title: &str, logical_w: f32, logical_h: f32) {
        let Some(hwnd) = find_window_by_title(title) else {
            return;
        };
        // SAFETY: `GetDpiForWindow` safely returns DPI (defaults to 96 on error/zero).
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        let w = (logical_w * scale).round() as i32;
        let h = (logical_h * scale).round() as i32;
        // SAFETY: updates only width/height while keeping position and z-order unchanged.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                w,
                h,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Strips Windows caption/thickframe/border styles so the widget HWND has zero hidden frame inset
    /// (`client_rect == window_rect`), preventing GPUI right/bottom clipping at all sizes and DPIs.
    pub fn apply_widget_region(title: &str, logical_w: f32, logical_h: f32, corner: WidgetCorner) {
        let Some(hwnd) = find_window_by_title(title) else {
            return;
        };
        // SAFETY: `GetWindowLongW`/`SetWindowLongW` strip non-client frame bits on our owned popup HWND.
        unsafe {
            let cur = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let strip = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_BORDER.0 | WS_DLGFRAME.0;
            let desired = (cur & !strip) | WS_POPUP.0;
            if desired != cur {
                SetWindowLongW(hwnd, GWL_STYLE, desired as i32);
            }
        }
        // SAFETY: `GetDpiForWindow` returns current DPI (or 0 on failure).
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        let w = (logical_w * scale).round().max(1.0) as i32;
        let h = (logical_h * scale).round().max(1.0) as i32;
        // SAFETY: re-applies exact frameless bounds with `SWP_FRAMECHANGED` so client area matches `(w, h)`.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                w,
                h,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        // Read actual client rect after `SWP_FRAMECHANGED` so region matches rendered pixels at every DPI.
        let mut cr = RECT::default();
        // SAFETY: `cr` is writable stack storage for `GetClientRect`.
        let (rw, rh) = if unsafe { GetClientRect(hwnd, &mut cr) }.is_ok()
            && cr.right > cr.left
            && cr.bottom > cr.top
        {
            (cr.right - cr.left, cr.bottom - cr.top)
        } else {
            (w, h)
        };
        let diam = match corner {
            WidgetCorner::Sharp => (4.0 * scale).round() as i32,
            WidgetCorner::Rounded => (16.0 * scale).round().min(rh as f32) as i32,
            WidgetCorner::Pill => rh,
        };
        // SAFETY: `CreateRoundRectRgn` allocates a valid GDI region; on nonzero `SetWindowRgn` Windows takes ownership
        // (we only delete the region if `SetWindowRgn` returns 0).
        unsafe {
            let rgn = CreateRoundRectRgn(0, 0, rw + 1, rh + 1, diam, diam);
            if !rgn.is_invalid() && SetWindowRgn(hwnd, Some(rgn), true) == 0 {
                let _ = DeleteObject(HGDIOBJ(rgn.0));
            }
        }
    }

    pub fn work_area() -> Option<RECT> {
        let mut rc = RECT::default();
        // SAFETY: `SPI_GETWORKAREA` fills a valid `RECT` pointer excluding the taskbar.
        unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&mut rc as *mut RECT).cast()),
                Default::default(),
            )
        }
        .ok()?;
        Some(rc)
    }

    pub fn move_window_to(title: &str, x: i32, y: i32) {
        let Some(hwnd) = find_window_by_title(title) else {
            return;
        };
        let (mut nx, mut ny) = (x, y);
        if let (Some(wa), Some((_, _, w, h))) = (work_area(), get_window_rect(title)) {
            nx = nx.clamp(wa.left, (wa.right - w).max(wa.left));
            ny = ny.clamp(wa.top, (wa.bottom - h).max(wa.top));
        }
        // SAFETY: moves window within valid work-area coordinates without changing size or focus.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                nx,
                ny,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub fn move_window_preset(title: &str, preset: PositionPreset) {
        let (Some(wa), Some((_, _, w, h))) = (work_area(), get_window_rect(title)) else {
            return;
        };
        let pad = 12;
        let (x, y) = match preset {
            PositionPreset::TopLeft => (wa.left + pad, wa.top + pad),
            PositionPreset::TopRight => (wa.right - w - pad, wa.top + pad),
            PositionPreset::BottomLeft => (wa.left + pad, wa.bottom - h - pad),
            PositionPreset::BottomRight => (wa.right - w - pad, wa.bottom - h - pad),
            PositionPreset::NearTaskbar => (wa.right - w - 16, wa.bottom - h - 4),
            PositionPreset::Center => (
                wa.left + (wa.right - wa.left - w) / 2,
                wa.top + (wa.bottom - wa.top - h) / 2,
            ),
        };
        move_window_to(title, x, y);
    }

    /// Toggles click-through (`WS_EX_TRANSPARENT | WS_EX_LAYERED`) on the floating widget so clicks pass through to apps behind it.
    pub fn set_click_through(title: &str, enabled: bool) {
        let Some(hwnd) = find_window_by_title(title) else {
            return;
        };
        // SAFETY: updates only extended hit-test style bits on our owned popup widget HWND.
        unsafe {
            let cur = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let bits = WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0;
            let desired = if enabled {
                cur | bits
            } else {
                cur & !WS_EX_TRANSPARENT.0
            };
            if desired != cur {
                SetWindowLongW(hwnd, GWL_EXSTYLE, desired as i32);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
        }
    }

    /// Returns true if another app occupies fullscreen (checked first via `SHQueryUserNotificationState`).
    pub fn is_fullscreen_other_app(main_title: &str, widget_title: &str) -> bool {
        // SAFETY: parameterless query returning the Windows shell fullscreen/presentation state.
        if let Ok(state) = unsafe { SHQueryUserNotificationState() } {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_BUSY {
                return true;
            }
        }
        // SAFETY: `GetForegroundWindow` returns the current foreground HWND or null.
        let fg = unsafe { GetForegroundWindow() };
        if fg.0.is_null() {
            return false;
        }
        if find_window_by_title(main_title) == Some(fg)
            || find_window_by_title(widget_title) == Some(fg)
        {
            return false;
        }
        let mut wr = RECT::default();
        // SAFETY: `wr` is writable stack storage for `GetWindowRect`.
        if unsafe { GetWindowRect(fg, &mut wr) }.is_err() {
            return false;
        }
        // SAFETY: `MonitorFromWindow` accepts any HWND and returns a valid monitor handle with default fallback.
        let mon = unsafe { MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `mi.cbSize` is initialized and `mi` is writable stack storage.
        if !unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
            return false;
        }
        let mr = mi.rcMonitor;
        // Ignore the Windows desktop shell covering the screen by checking classic class equality isn't needed
        // if we simply avoid matching tiny/off-screen windows and require exact full monitor coverage.
        let covers = wr.left <= mr.left
            && wr.top <= mr.top
            && wr.right >= mr.right
            && wr.bottom >= mr.bottom;
        let is_shell = {
            let mut buf = [0u16; 64];
            // SAFETY: `buf` holds 64 UTF-16 code units; `GetClassNameW` writes NUL-terminated text.
            let len =
                unsafe { windows::Win32::UI::WindowsAndMessaging::GetClassNameW(fg, &mut buf) };
            if len > 0 {
                let cls = String::from_utf16_lossy(&buf[..len as usize]);
                matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
            } else {
                false
            }
        };
        covers && !is_shell
    }

    pub fn open_folder(path: &Path) -> Result<(), String> {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let target = wide_nul(&canonical.to_string_lossy());
        // SAFETY: `target` is NUL-terminated UTF-16; `"open"` opens Explorer without invoking `cmd.exe`.
        let res = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(target.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            Err(format!("ShellExecuteW failed with code {}", res.0 as isize))
        } else {
            Ok(())
        }
    }

    pub fn open_github_url(url: &str) -> Result<(), String> {
        const ALLOWED_PREFIX: &str = "https://github.com/primahagantha/speed-network-watch/";
        if !url.starts_with(ALLOWED_PREFIX) || url.chars().any(char::is_whitespace) {
            return Err("refused to open non-repository URL".to_owned());
        }
        let target = wide_nul(url);
        // SAFETY: `target` is NUL-terminated UTF-16 restricted to the repository's HTTPS origin.
        let res = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(target.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            Err(format!("ShellExecuteW failed with code {}", res.0 as isize))
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
pub mod imp {
    use speed_network_watch_core::settings::{PositionPreset, WidgetCorner};
    use std::path::Path;

    pub struct SingleInstanceGuard;

    impl SingleInstanceGuard {
        pub fn acquire(_name: &str) -> Result<Option<Self>, String> {
            Ok(Some(Self))
        }
    }

    pub fn attach_or_alloc_console() {}
    pub fn show_window(_title: &str) {}
    pub fn hide_window(_title: &str) {}
    pub fn set_topmost(_title: &str, _topmost: bool) {}
    pub fn begin_drag(_title: &str) {}
    pub fn begin_resize_scale(
        _title: &str,
        _start_scale_pct: u8,
        _on_scale: impl Fn(u8),
    ) -> Option<u8> {
        None
    }
    pub fn get_window_rect(_title: &str) -> Option<(i32, i32, i32, i32)> {
        None
    }
    pub fn resize_window(_title: &str, _logical_w: f32, _logical_h: f32) {}
    pub fn apply_widget_region(
        _title: &str,
        _logical_w: f32,
        _logical_h: f32,
        _corner: WidgetCorner,
    ) {
    }
    pub fn move_window_to(_title: &str, _x: i32, _y: i32) {}
    pub fn move_window_preset(_title: &str, _preset: PositionPreset) {}
    pub fn set_click_through(_title: &str, _enabled: bool) {}
    pub fn is_fullscreen_other_app(_main_title: &str, _widget_title: &str) -> bool {
        false
    }
    pub fn open_folder(_path: &Path) -> Result<(), String> {
        Err("open_folder is only implemented on Windows".to_owned())
    }
    pub fn open_github_url(_url: &str) -> Result<(), String> {
        Err("open_github_url is only implemented on Windows".to_owned())
    }
}

pub use imp::*;
