//! Designated Win32 shell integration module (the only file in `app` allowed to use `unsafe`).
//!
//! Covers:
//! - Single-instance named mutex (`Local\SpeedNetworkWatch.SingleInstance`)
//! - Borderless widget drag (`ReleaseCapture` + `WM_NCLBUTTONDOWN/HTCAPTION`)
//! - Show/hide & topmost toggling by window handle
//! - Safe folder opening via `ShellExecuteW` (zero `cmd.exe` popups)

#[cfg(windows)]
pub mod imp {
    use std::path::Path;

    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND,
    };
    use windows::Win32::System::Console::{AllocConsole, AttachConsole, ATTACH_PARENT_PROCESS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, HTCAPTION,
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_RESTORE, SW_SHOW,
        SW_SHOWNORMAL, WM_NCLBUTTONDOWN,
    };

    fn wide_nul(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub struct SingleInstanceGuard(HANDLE);

    impl SingleInstanceGuard {
        /// Returns `Ok(Some(guard))` for the primary instance, `Ok(None)` if another instance owns
        /// the mutex, or `Err` on unexpected OS error.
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
            // SAFETY: `hwnd` was returned by `FindWindowW`; `ShowWindow` and `SetForegroundWindow` tolerate stale HWNDs safely.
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
                let _ = SetWindowPos(hwnd, Some(z), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            }
        }
    }

    pub fn begin_drag(title: &str) {
        if let Some(hwnd) = find_window_by_title(title) {
            // SAFETY: `ReleaseCapture` + `WM_NCLBUTTONDOWN/HTCAPTION` hands window dragging directly to DWM.
            unsafe {
                let _ = ReleaseCapture();
                let _ = SendMessageW(
                    hwnd,
                    WM_NCLBUTTONDOWN,
                    Some(windows::Win32::Foundation::WPARAM(HTCAPTION as usize)),
                    None,
                );
            }
        }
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
    pub fn open_folder(_path: &Path) -> Result<(), String> {
        Err("open_folder is only implemented on Windows".to_owned())
    }
    pub fn open_github_url(_url: &str) -> Result<(), String> {
        Err("open_github_url is only implemented on Windows".to_owned())
    }
}

pub use imp::*;
