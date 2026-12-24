//! Memory-safe wrapper for sensitive strings (WiFi passphrases, tokens).
//!
//! - `Debug` prints `<redacted>` (never leaks into logs/panics).
//! - Does NOT implement `Serialize` or `Deserialize` (never persisted to settings JSON).
//! - Zeroizes its backing buffer on drop via the `zeroize` crate.
//! - Callers must use `.expose()` deliberately, never store it in globals or long-lived caches.

#![forbid(unsafe_code)]

use std::fmt;

use zeroize::Zeroize;

pub struct SecretString(String);

impl SecretString {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Explicit escape hatch for plaintext access at the point of use (reveal/QR copy).
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretString(\"<redacted>\")")
    }
}

impl Drop for SecretString {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_prints_plaintext() {
        let s = SecretString::new("super-secret-passphrase");
        let dbg = format!("{s:?}");
        assert!(!dbg.contains("super-secret"));
        assert!(dbg.contains("<redacted>"));
        assert_eq!(s.expose(), "super-secret-passphrase");
    }
}
