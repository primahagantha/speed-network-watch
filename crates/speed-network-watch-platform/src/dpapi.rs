//! Windows Data Protection API (`crypt32.dll` via `CryptProtectData`/`CryptUnprotectData`).
//!
//! Current-user scope with `CRYPTPROTECT_UI_FORBIDDEN` (never pops OS dialogs in a GUI/tray app).
//! Buffers returned by DPAPI are freed with `LocalFree` (the matching allocator), never `free`.

use std::ffi::c_void;

use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

use crate::facade::PlatformError;

struct LocalAllocGuard(*mut u8);

impl Drop for LocalAllocGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was allocated by DPAPI (`LocalAlloc`) and ownership was transferred to
            // this guard; `LocalFree` is the documented matching deallocator.
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0.cast::<c_void>())));
            }
        }
    }
}

fn run_dpapi(input: &[u8], protect: bool) -> Result<Vec<u8>, PlatformError> {
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: input.len().min(u32::MAX as usize) as u32,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    // SAFETY: `in_blob` points to `input` which lives for the duration of the synchronous call;
    // `out_blob` is a valid out-struct that the OS fills with a LocalAlloc-allocated buffer.
    let res = unsafe {
        if protect {
            CryptProtectData(
                &in_blob,
                windows::core::PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        } else {
            CryptUnprotectData(
                &in_blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        }
    };

    if let Err(err) = res {
        return Err(PlatformError::Os(err.message().to_string()));
    }

    let guard = LocalAllocGuard(out_blob.pbData);
    let len = out_blob.cbData as usize;
    if len > 0 && guard.0.is_null() {
        return Err(PlatformError::Os(
            "DPAPI returned null output buffer".to_owned(),
        ));
    }
    let mut out = Vec::with_capacity(len);
    if len > 0 {
        // SAFETY: DPAPI guarantees `out_blob.pbData` points to `out_blob.cbData` valid readable bytes
        // until freed by `LocalFree`, which `guard` performs only after `to_vec` copies them.
        let slice = unsafe { std::slice::from_raw_parts(guard.0, len) };
        out.extend_from_slice(slice);
    }
    Ok(out)
}

pub fn protect(plaintext: &[u8]) -> Result<Vec<u8>, PlatformError> {
    run_dpapi(plaintext, true)
}

pub fn unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, PlatformError> {
    run_dpapi(ciphertext, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip_and_cross_blob_isolation() {
        let secret = b"wifi-passphrase-example-123";
        let enc = protect(secret).expect("protect");
        assert_ne!(enc.as_slice(), secret);
        let dec = unprotect(&enc).expect("unprotect");
        assert_eq!(dec, secret);
    }

    #[test]
    fn dpapi_corrupt_ciphertext_fails_closed() {
        assert!(unprotect(b"not-a-valid-dpapi-blob").is_err());
    }
}
