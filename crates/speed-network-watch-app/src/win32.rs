//! Designated Win32 shell integration module (`unsafe` permitted with `// SAFETY:` comments).

#[cfg(windows)]
pub mod imp {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use speed_network_watch_core::settings::{PositionPreset, WidgetCorner};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, POINT, RECT,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow,
        SetWindowRgn, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::System::Console::{AllocConsole, AttachConsole, ATTACH_PARENT_PROCESS};
    use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, ShellExecuteW, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, GetClassNameW, GetClientRect, GetCursorPos,
        GetForegroundWindow, GetSystemMetrics, GetWindow, GetWindowLongW, GetWindowRect, IsIconic,
        IsWindow, IsWindowVisible, IsZoomed, SetForegroundWindow, SetWindowLongW, SetWindowPos,
        ShowWindow, SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, GW_HWNDPREV, HWND_NOTOPMOST,
        HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETWORKAREA, SWP_ASYNCWINDOWPOS,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE,
        SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, WS_BORDER, WS_CAPTION, WS_DLGFRAME,
        WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_POPUP, WS_THICKFRAME,
    };

    static DRAG_ACTIVE: AtomicBool = AtomicBool::new(false);
    static RESIZE_ACTIVE: AtomicBool = AtomicBool::new(false);
    static TOPMOST_ENABLED: AtomicBool = AtomicBool::new(true);
    static HIDDEN_FOR_FULLSCREEN: AtomicBool = AtomicBool::new(false);
    static WIDGET_HWND: AtomicUsize = AtomicUsize::new(0);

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

    pub fn show_window_noactivate(title: &str) {
        if let Some(hwnd) = find_window_by_title(title) {
            WIDGET_HWND.store(hwnd.0 as usize, Ordering::Release);
            // SAFETY: `hwnd` came from `FindWindowW`; `SW_SHOWNOACTIVATE` restores visibility without stealing focus.
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    pub fn set_fullscreen_hidden(hidden: bool) {
        HIDDEN_FOR_FULLSCREEN.store(hidden, Ordering::Release);
    }

    fn cached_widget_hwnd(fallback_title: Option<&str>) -> Option<HWND> {
        let raw = WIDGET_HWND.load(Ordering::Acquire);
        if raw != 0 {
            let hwnd = HWND(raw as *mut std::ffi::c_void);
            // SAFETY: `IsWindow` safely validates whether a cached HWND is still alive.
            if unsafe { IsWindow(Some(hwnd)) }.as_bool() {
                return Some(hwnd);
            }
            WIDGET_HWND.store(0, Ordering::Release);
        }
        let hwnd = find_window_by_title(fallback_title?)?;
        WIDGET_HWND.store(hwnd.0 as usize, Ordering::Release);
        Some(hwnd)
    }

    fn ensure_toolwindow_style(hwnd: HWND) {
        // SAFETY: updates only taskbar/Alt+Tab visibility bits on our owned popup widget HWND.
        unsafe {
            let cur = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let desired = (cur | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
            if desired != cur {
                SetWindowLongW(hwnd, GWL_EXSTYLE, desired as i32);
            }
        }
    }

    fn z_order_args() -> (Option<HWND>, SET_WINDOW_POS_FLAGS) {
        if TOPMOST_ENABLED.load(Ordering::Acquire) && !HIDDEN_FOR_FULLSCREEN.load(Ordering::Acquire)
        {
            (Some(HWND_TOPMOST), SWP_NOACTIVATE)
        } else {
            (None, SWP_NOZORDER | SWP_NOACTIVATE)
        }
    }

    fn has_overlapping_window_above(hwnd: HWND) -> bool {
        let mut wr = RECT::default();
        // SAFETY: `wr` is valid writable stack storage for `GetWindowRect`.
        if unsafe { GetWindowRect(hwnd, &mut wr) }.is_err() {
            return false;
        }
        let mut cur = hwnd;
        for _ in 0..64 {
            // SAFETY: walks sibling z-order handles upward from our widget HWND.
            let Ok(prev) = (unsafe { GetWindow(cur, GW_HWNDPREV) }) else {
                return false;
            };
            if prev.0.is_null() {
                return false;
            }
            cur = prev;
            // SAFETY: `prev` is a live sibling HWND returned by `GetWindow`.
            if !unsafe { IsWindowVisible(prev) }.as_bool() {
                continue;
            }
            let mut pr = RECT::default();
            // SAFETY: `pr` is valid writable stack storage for `GetWindowRect`.
            if unsafe { GetWindowRect(prev, &mut pr) }.is_err() {
                continue;
            }
            if super::rects_overlap(
                (wr.left, wr.top, wr.right, wr.bottom),
                (pr.left, pr.top, pr.right, pr.bottom),
            ) {
                return true;
            }
        }
        false
    }

    pub fn is_window_visible(title: &str) -> bool {
        let Some(hwnd) = find_window_by_title(title) else {
            return false;
        };
        // SAFETY: `hwnd` was returned by `FindWindowW`; `IsWindowVisible` safely returns false for stale handles.
        unsafe { IsWindowVisible(hwnd).as_bool() }
    }

    /// Gently hints Windows to trim unused pages from this process working set when hiding the main window to tray.
    pub fn trim_working_set() {
        // SAFETY: `GetCurrentProcess` returns a pseudo-handle valid for the calling process; `K32EmptyWorkingSet` is best-effort.
        unsafe {
            let _ = K32EmptyWorkingSet(GetCurrentProcess());
        }
    }

    /// Keeps the widget strictly on the topmost layer (even above the Windows taskbar)
    /// without stealing focus. Skipped while dragging, resizing, hidden, or menu-open.
    pub fn ensure_topmost(title: &str) {
        raise_topmost_if_needed(Some(title), false, false);
    }

    /// Re-asserts `HWND_TOPMOST` when enabled and visible. `async_pos` uses `SWP_ASYNCWINDOWPOS`
    /// so cross-thread calls from `SetWinEventHook` on the tray thread never deadlock the UI loop.
    pub fn raise_topmost_if_needed(fallback_title: Option<&str>, force: bool, async_pos: bool) {
        if !TOPMOST_ENABLED.load(Ordering::Acquire)
            || HIDDEN_FOR_FULLSCREEN.load(Ordering::Acquire)
            || DRAG_ACTIVE.load(Ordering::Acquire)
            || RESIZE_ACTIVE.load(Ordering::Acquire)
            || crate::tray::is_context_menu_open()
        {
            return;
        }
        let Some(hwnd) = cached_widget_hwnd(fallback_title) else {
            return;
        };
        // SAFETY: `hwnd` was validated via `IsWindow` or `FindWindowW`.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return;
        }
        // SAFETY: reads extended style bits on our validated widget HWND.
        let has_topmost_bit =
            (unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0) != 0;
        if !force && has_topmost_bit && !has_overlapping_window_above(hwnd) {
            return;
        }
        let flags = SWP_NOMOVE
            | SWP_NOSIZE
            | SWP_NOACTIVATE
            | if async_pos {
                SWP_ASYNCWINDOWPOS
            } else {
                SET_WINDOW_POS_FLAGS(0)
            };
        // SAFETY: updates only z-order of our owned widget HWND without stealing focus.
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        }
    }

    pub fn set_topmost(title: &str, topmost: bool) {
        TOPMOST_ENABLED.store(topmost, Ordering::Release);
        if let Some(hwnd) = find_window_by_title(title) {
            WIDGET_HWND.store(hwnd.0 as usize, Ordering::Release);
            ensure_toolwindow_style(hwnd);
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
    ///
    /// When `allow_taskbar_overlap` is `true`, clamps against the full monitor rect (`rcMonitor`)
    /// so the widget slides smoothly across and onto the Windows taskbar.
    pub fn begin_drag(title: &str, allow_taskbar_overlap: bool) {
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
        let mut dragging = false;
        let mut raised_on_drag = false;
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
                    let bounds = if allow_taskbar_overlap {
                        monitor_bounds_for_point(cur.x, cur.y).or_else(virtual_screen_bounds)
                    } else {
                        monitor_work_area_for_point(cur.x, cur.y).or_else(work_area)
                    };
                    if let Some(area) = bounds {
                        nx = nx.clamp(area.left, (area.right - win_w).max(area.left));
                        ny = ny.clamp(area.top, (area.bottom - win_h).max(area.top));
                    }
                    let want_raise = TOPMOST_ENABLED.load(Ordering::Acquire)
                        && (!raised_on_drag || has_overlapping_window_above(hwnd));
                    let (z_after, z_flags) = if want_raise {
                        raised_on_drag = true;
                        (Some(HWND_TOPMOST), SWP_NOSIZE | SWP_NOACTIVATE)
                    } else {
                        (None, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)
                    };
                    // SAFETY: moves our owned widget HWND strictly within monitor/work-area bounds without resize or focus theft.
                    unsafe {
                        let _ = SetWindowPos(hwnd, z_after, nx, ny, 0, 0, z_flags);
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
        let (z_after, z_flags) = z_order_args();
        // SAFETY: updates width/height while preserving topmost layer when enabled.
        unsafe {
            let _ = SetWindowPos(hwnd, z_after, 0, 0, w, h, SWP_NOMOVE | z_flags);
        }
    }

    /// Strips Windows caption/thickframe/border styles so the widget HWND has zero hidden frame inset
    /// (`client_rect == window_rect`), preventing GPUI right/bottom clipping at all sizes and DPIs.
    pub fn apply_widget_region(
        title: &str,
        logical_w: f32,
        logical_h: f32,
        corner: WidgetCorner,
        custom_radius_px: Option<f32>,
    ) {
        let Some(hwnd) = find_window_by_title(title) else {
            return;
        };
        WIDGET_HWND.store(hwnd.0 as usize, Ordering::Release);
        ensure_toolwindow_style(hwnd);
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
        let (z_after, z_flags) = z_order_args();
        // SAFETY: re-applies exact frameless bounds with `SWP_FRAMECHANGED` so client area matches `(w, h)`.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                z_after,
                0,
                0,
                w,
                h,
                SWP_NOMOVE | SWP_FRAMECHANGED | z_flags,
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
        let diam = if let Some(radius) = custom_radius_px {
            let scaled = (radius.max(0.0) * scale) * 2.0;
            scaled.round().clamp(0.0, rw.min(rh) as f32) as i32
        } else {
            match corner {
                WidgetCorner::Sharp => (4.0 * scale).round() as i32,
                WidgetCorner::Rounded => (16.0 * scale).round().min(rh as f32) as i32,
                WidgetCorner::Pill => rh,
            }
        };
        // SAFETY: `CreateRoundRectRgn` allocates a valid GDI region; on nonzero `SetWindowRgn` Windows takes ownership
        // (we only delete the region if `SetWindowRgn` returns 0).
        unsafe {
            let rgn = CreateRoundRectRgn(0, 0, rw, rh, diam, diam);
            if !rgn.is_invalid() && SetWindowRgn(hwnd, Some(rgn), true) == 0 {
                let _ = DeleteObject(HGDIOBJ(rgn.0));
            }
        }
    }

    pub fn monitor_bounds_for_point(x: i32, y: i32) -> Option<RECT> {
        let pt = POINT { x, y };
        // SAFETY: `MonitorFromPoint` safely resolves the nearest monitor for any screen coordinate.
        let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `mi.cbSize` is initialized and `mi` is writable stack storage.
        if unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
            Some(mi.rcMonitor)
        } else {
            None
        }
    }

    pub fn monitor_work_area_for_point(x: i32, y: i32) -> Option<RECT> {
        let pt = POINT { x, y };
        // SAFETY: `MonitorFromPoint` safely resolves the nearest monitor for any screen coordinate.
        let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `mi.cbSize` is initialized and `mi` is writable stack storage.
        if unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
            Some(mi.rcWork)
        } else {
            None
        }
    }

    pub fn virtual_screen_bounds() -> Option<RECT> {
        // SAFETY: parameterless queries for the full virtual desktop bounding rectangle.
        let (x, y, w, h) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        if w > 0 && h > 0 {
            Some(RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            })
        } else {
            None
        }
    }

    pub fn taskbar_rect() -> Option<RECT> {
        // SAFETY: finds the primary Windows taskbar window (`Shell_TrayWnd`) and reads its screen rect.
        let hwnd = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()?;
        if hwnd.0.is_null() {
            return None;
        }
        let mut rc = RECT::default();
        // SAFETY: `rc` is valid writable stack storage for `GetWindowRect`.
        unsafe { GetWindowRect(hwnd, &mut rc) }.ok()?;
        if rc.right > rc.left && rc.bottom > rc.top {
            Some(rc)
        } else {
            None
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

    /// Returns a compact topology signature for multi-monitor widget anchor persistence.
    pub fn monitor_topology_key() -> String {
        if let Some(v) = virtual_screen_bounds() {
            format!(
                "{}x{}@{},{}",
                v.right - v.left,
                v.bottom - v.top,
                v.left,
                v.top
            )
        } else {
            "default".to_owned()
        }
    }

    pub fn move_window_to(title: &str, x: i32, y: i32, allow_taskbar_overlap: bool) {
        let Some(hwnd) = find_window_by_title(title) else {
            return;
        };
        let (mut nx, mut ny) = (x, y);
        let bounds = if allow_taskbar_overlap {
            monitor_bounds_for_point(x, y).or_else(virtual_screen_bounds)
        } else {
            monitor_work_area_for_point(x, y).or_else(work_area)
        };
        if let (Some(area), Some((_, _, w, h))) = (bounds, get_window_rect(title)) {
            nx = nx.clamp(area.left, (area.right - w).max(area.left));
            ny = ny.clamp(area.top, (area.bottom - h).max(area.top));
        }
        let (z_after, z_flags) = z_order_args();
        // SAFETY: moves window within valid monitor/work-area coordinates without changing size or focus.
        unsafe {
            let _ = SetWindowPos(hwnd, z_after, nx, ny, 0, 0, SWP_NOSIZE | z_flags);
        }
    }

    pub fn move_window_preset(title: &str, preset: PositionPreset, allow_taskbar_overlap: bool) {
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
        move_window_to(title, x, y, allow_taskbar_overlap);
    }

    /// Places the floating widget vertically centered inside the Windows taskbar strip near the
    /// notification tray area and re-asserts `HWND_TOPMOST`.
    pub fn snap_widget_to_taskbar(title: &str) {
        let (Some(hwnd), Some((_, _, w, h))) =
            (find_window_by_title(title), get_window_rect(title))
        else {
            return;
        };
        TOPMOST_ENABLED.store(true, Ordering::Release);
        WIDGET_HWND.store(hwnd.0 as usize, Ordering::Release);
        ensure_toolwindow_style(hwnd);
        let Some(tb) = taskbar_rect() else {
            move_window_preset(title, PositionPreset::NearTaskbar, true);
            set_topmost(title, true);
            return;
        };
        let tb_w = tb.right - tb.left;
        let tb_h = tb.bottom - tb.top;
        let (mut nx, mut ny) = if tb_w >= tb_h {
            let mut target_x = tb.right - w - 180;
            // SAFETY: finds `Shell_TrayWnd` and its `TrayNotifyWnd` child to position cleanly beside the system tray.
            let tray_left = unsafe {
                FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
                    .ok()
                    .and_then(|tb_hwnd| {
                        FindWindowExW(Some(tb_hwnd), None, w!("TrayNotifyWnd"), PCWSTR::null()).ok()
                    })
                    .and_then(|tray_hwnd| {
                        if tray_hwnd.0.is_null() {
                            return None;
                        }
                        let mut tr = RECT::default();
                        GetWindowRect(tray_hwnd, &mut tr).ok()?;
                        Some(tr.left)
                    })
            };
            if let Some(left) = tray_left {
                if left > tb.left + w + 16 {
                    target_x = left - w - 8;
                }
            }
            let x = target_x.clamp(tb.left, (tb.right - w).max(tb.left));
            let y = tb.top + (tb_h - h) / 2;
            (x, y)
        } else {
            let x = tb.left + (tb_w - w) / 2;
            let y = (tb.bottom - h - 140).clamp(tb.top, (tb.bottom - h).max(tb.top));
            (x, y)
        };
        if let Some(mon) = monitor_bounds_for_point(nx, ny).or_else(virtual_screen_bounds) {
            nx = nx.clamp(mon.left, (mon.right - w).max(mon.left));
            ny = ny.clamp(mon.top, (mon.bottom - h).max(mon.top));
        }
        // SAFETY: places our owned widget HWND inside the taskbar strip and re-asserts `HWND_TOPMOST`.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                nx,
                ny,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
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
                let (z_after, z_flags) = z_order_args();
                SetWindowLongW(hwnd, GWL_EXSTYLE, desired as i32);
                let _ = SetWindowPos(
                    hwnd,
                    z_after,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | z_flags,
                );
            }
        }
    }

    /// Returns true if another app occupies true fullscreen (D3D exclusive or non-maximized borderless monitor cover).
    pub fn is_fullscreen_other_app(main_title: &str, widget_title: &str) -> bool {
        // SAFETY: parameterless query returning the Windows shell fullscreen state.
        // Intentionally avoids `QUNS_BUSY`, which false-positives on normal Windows 11 transitions.
        if let Ok(state) = unsafe { SHQueryUserNotificationState() } {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return true;
            }
        }
        // SAFETY: `GetForegroundWindow` returns the current foreground HWND or null.
        let fg = unsafe { GetForegroundWindow() };
        if fg.0.is_null() {
            return false;
        }
        // Ignore hidden, minimized, or normal maximized windows (e.g., maximized browser with auto-hide taskbar).
        // SAFETY: `fg` is a non-null HWND returned by `GetForegroundWindow`.
        if unsafe {
            !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() || IsZoomed(fg).as_bool()
        } {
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
        let covers = wr.left <= mr.left
            && wr.top <= mr.top
            && wr.right >= mr.right
            && wr.bottom >= mr.bottom;
        let is_shell = {
            let mut buf = [0u16; 64];
            // SAFETY: `buf` holds 64 UTF-16 code units; `GetClassNameW` writes NUL-terminated text.
            let len = unsafe { GetClassNameW(fg, &mut buf) };
            if len > 0 {
                let cls = String::from_utf16_lossy(&buf[..len as usize]);
                matches!(
                    cls.as_str(),
                    "Progman"
                        | "WorkerW"
                        | "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "Windows.UI.Core.CoreWindow"
                        | "XamlExplorerHostIslandWindow"
                        | "TopLevelWindowForOverflowXamlIsland"
                        | "NotifyIconOverflowWindow"
                )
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
        if !url.starts_with(ALLOWED_PREFIX)
            || url.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err("refused to open non-repository URL".to_owned());
        }
        shell_open_https_url(url)
    }

    pub fn open_community_url(url: &str) -> Result<(), String> {
        if !super::is_allowed_community_url(url) {
            return Err("refused to open non-community URL".to_owned());
        }
        shell_open_https_url(url)
    }

    fn shell_open_https_url(url: &str) -> Result<(), String> {
        let target = wide_nul(url);
        // SAFETY: `target` is NUL-terminated UTF-16 strictly restricted to allowed HTTPS origins.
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
    pub fn find_window_by_title(_title: &str) -> Option<()> {
        Some(())
    }
    pub fn show_window(_title: &str) {}
    pub fn hide_window(_title: &str) {}
    pub fn show_window_noactivate(_title: &str) {}
    pub fn set_fullscreen_hidden(_hidden: bool) {}
    pub fn is_window_visible(_title: &str) -> bool {
        true
    }
    pub fn trim_working_set() {}
    pub fn ensure_topmost(_title: &str) {}
    pub fn set_topmost(_title: &str, _topmost: bool) {}
    pub fn begin_drag(_title: &str, _allow_taskbar_overlap: bool) {}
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
    pub fn monitor_topology_key() -> String {
        "linux".to_owned()
    }
    pub fn resize_window(_title: &str, _logical_w: f32, _logical_h: f32) {}
    pub fn apply_widget_region(
        _title: &str,
        _logical_w: f32,
        _logical_h: f32,
        _corner: WidgetCorner,
        _custom_radius_px: Option<f32>,
    ) {
    }
    pub fn move_window_to(_title: &str, _x: i32, _y: i32, _allow_taskbar_overlap: bool) {}
    pub fn move_window_preset(_title: &str, _preset: PositionPreset, _allow_taskbar_overlap: bool) {
    }
    pub fn snap_widget_to_taskbar(_title: &str) {}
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
    pub fn open_community_url(_url: &str) -> Result<(), String> {
        Err("open_community_url is only implemented on Windows".to_owned())
    }
}

pub use imp::*;

#[cfg(any(windows, test))]
pub(crate) fn rects_overlap(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    let a_valid = a.2 > a.0 && a.3 > a.1;
    let b_valid = b.2 > b.0 && b.3 > b.1;
    a_valid && b_valid && a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1
}

#[cfg(any(windows, test))]
pub(crate) fn is_allowed_community_url(url: &str) -> bool {
    const ALLOWED_PREFIXES: [&str; 2] = [
        "https://github.com/primahagantha/speed-network-watch/",
        "https://primahagantha.github.io/speed-network-watch/",
    ];
    const ALLOWED_EXACT: &str = "https://github.com/primahagantha/";
    (url == ALLOWED_EXACT || ALLOWED_PREFIXES.iter().any(|p| url.starts_with(p)))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[cfg(test)]
mod tests {
    use super::{is_allowed_community_url, rects_overlap};

    #[test]
    fn rects_overlap_ignores_empty_and_disjoint_rects() {
        assert!(rects_overlap((10, 10, 100, 50), (80, 40, 200, 90)));
        assert!(!rects_overlap((10, 10, 100, 50), (100, 10, 200, 50)));
        assert!(!rects_overlap((10, 10, 100, 50), (0, 0, 0, 0)));
        assert!(!rects_overlap((50, 50, 50, 90), (0, 0, 200, 200)));
    }

    #[test]
    fn community_url_allowlist_accepts_only_repo_and_pages_origins() {
        assert!(is_allowed_community_url(
            "https://github.com/primahagantha/speed-network-watch/"
        ));
        assert!(is_allowed_community_url(
            "https://github.com/primahagantha/speed-network-watch/discussions"
        ));
        assert!(is_allowed_community_url(
            "https://github.com/primahagantha/"
        ));
        assert!(is_allowed_community_url(
            "https://primahagantha.github.io/speed-network-watch/"
        ));
        assert!(is_allowed_community_url(
            "https://primahagantha.github.io/speed-network-watch/guides/"
        ));
        assert!(!is_allowed_community_url(
            "https://github.com/primahagantha/speed-network-watch-evil/"
        ));
        assert!(!is_allowed_community_url(
            "http://primahagantha.github.io/speed-network-watch/"
        ));
        assert!(!is_allowed_community_url(
            "https://primahagantha.github.io/speed-network-watch/ with space"
        ));
        assert!(!is_allowed_community_url("https://example.com/"));
    }
}
