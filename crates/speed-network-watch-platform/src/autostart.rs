//! Launch-on-startup via HKCU `...\CurrentVersion\Run` (no admin elevation needed for current user).

use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

use crate::facade::PlatformError;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "SpeedNetworkWatch";

fn wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn format_run_value_bytes(exe: &Path) -> Vec<u8> {
    let cmd = format!("\"{}\"", exe.display());
    let wide = wide_nul(&cmd);
    // SAFETY: `u16` has no padding and size 2; viewing a live `Vec<u16>` as `u8` slice is valid for the
    // lifetime of `wide` and `RegSetValueExW` copies the bytes synchronously before returning.
    unsafe {
        std::slice::from_raw_parts(
            wide.as_ptr().cast::<u8>(),
            wide.len() * std::mem::size_of::<u16>(),
        )
    }
    .to_vec()
}

struct RegGuard(HKEY);

impl Drop for RegGuard {
    fn drop(&mut self) {
        // SAFETY: handle opened by RegOpenKeyExW/RegCreateKeyExW and closed exactly once here.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open_run_key(
    access: windows::Win32::System::Registry::REG_SAM_FLAGS,
    create: bool,
) -> Result<RegGuard, PlatformError> {
    let subkey = wide_nul(RUN_KEY);
    let mut hkey = HKEY::default();
    // SAFETY: `subkey` is NUL-terminated UTF-16 and `&mut hkey` is a valid out-pointer.
    let rc: WIN32_ERROR = unsafe {
        if create {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                access,
                None,
                &mut hkey,
                None,
            )
        } else {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                None,
                access,
                &mut hkey,
            )
        }
    };
    if rc != ERROR_SUCCESS {
        return Err(PlatformError::Os(format!(
            "registry open Run key failed: code {}",
            rc.0
        )));
    }
    Ok(RegGuard(hkey))
}

pub fn get_enabled() -> Result<bool, PlatformError> {
    let key = match open_run_key(KEY_QUERY_VALUE, false) {
        Ok(k) => k,
        Err(_) => return Ok(false), // Run key missing means autostart disabled.
    };
    let val = wide_nul(VALUE_NAME);
    // SAFETY: `key.0` is open with KEY_QUERY_VALUE and `val` is NUL-terminated.
    let rc = unsafe { RegQueryValueExW(key.0, PCWSTR(val.as_ptr()), None, None, None, None) };
    Ok(rc == ERROR_SUCCESS)
}

pub fn set_enabled(enabled: bool) -> Result<(), PlatformError> {
    let key = open_run_key(KEY_SET_VALUE, enabled)?;
    let val = wide_nul(VALUE_NAME);
    if enabled {
        let exe = std::env::current_exe().map_err(|e| PlatformError::Os(e.to_string()))?;
        let bytes = format_run_value_bytes(&exe);
        // SAFETY: `key.0` opened with KEY_SET_VALUE; `bytes` is a valid `REG_SZ` byte slice (incl. NUL).
        let rc = unsafe { RegSetValueExW(key.0, PCWSTR(val.as_ptr()), None, REG_SZ, Some(&bytes)) };
        if rc != ERROR_SUCCESS {
            return Err(PlatformError::Os(format!(
                "RegSetValueExW failed: {}",
                rc.0
            )));
        }
        Ok(())
    } else {
        // SAFETY: `key.0` opened with KEY_SET_VALUE; `val` is NUL-terminated UTF-16.
        let rc = unsafe { RegDeleteValueW(key.0, PCWSTR(val.as_ptr())) };
        if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(PlatformError::Os(format!(
                "RegDeleteValueW failed: {}",
                rc.0
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_value_quotes_paths_with_spaces() {
        let bytes = format_run_value_bytes(Path::new("some dir/app exe.bin"));
        let u16s: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16(&u16s[..u16s.len() - 1]).unwrap();
        assert_eq!(text, "\"some dir/app exe.bin\"");
    }
}
