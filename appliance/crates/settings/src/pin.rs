//! The dashboard PIN: an argon2id hash in `pin.hash` (0600), set and verified here.
//!
//! The plain PIN is never stored. Rate limiting and lock-out are the caller's job
//! (`cakeos-attic-ctl`); this module only hashes and compares.

use std::path::Path;

use argon2::password_hash::{PasswordVerifier, phc::PasswordHash};
use argon2::{Argon2, PasswordHasher};

use crate::error::{Error, Result};
use crate::fsio;

pub const MIN_PIN_LEN: usize = 6;
pub const MAX_PIN_LEN: usize = 32;

/// The rule from the setup flow: digits only, at least six.
/// The message is meant to be shown next to the field (`pin`).
pub fn check_format(pin: &str) -> std::result::Result<(), String> {
    if pin.is_empty() || !pin.bytes().all(|b| b.is_ascii_digit()) {
        Err("The PIN is digits only.".into())
    } else if pin.len() < MIN_PIN_LEN {
        Err(format!("Use at least {MIN_PIN_LEN} digits."))
    } else if pin.len() > MAX_PIN_LEN {
        Err(format!("Use at most {MAX_PIN_LEN} digits."))
    } else {
        Ok(())
    }
}

/// Hash a PIN (argon2id, a fresh random salt each time). Returns the PHC string.
pub fn hash(pin: &str) -> Result<String> {
    Argon2::default()
        .hash_password(pin.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| Error::Hash(e.to_string()))
}

/// Check the format, hash, and write `path` atomically with mode 0600.
pub fn set(path: &Path, pin: &str) -> Result<()> {
    check_format(pin).map_err(|m| {
        crate::error::ValidationErrors(vec![crate::error::FieldError::new("pin", m)])
    })?;
    let mut line = hash(pin)?;
    line.push('\n');
    fsio::atomic_write_creating(path, line.as_bytes(), 0o600).map_err(|e| Error::io(path, e))
}

/// Whether a PIN has been set.
pub fn is_set(path: &Path) -> bool {
    path.is_file()
}

/// Compare `pin` with the stored hash. `Ok(false)` is a wrong PIN; an error means the
/// check could not be made (no PIN set, a loose file mode, a damaged file).
pub fn verify(path: &Path, pin: &str) -> Result<bool> {
    let stored = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(Error::PinNotSet(path.to_path_buf()));
        }
        Err(e) => return Err(Error::io(path, e)),
    };
    fsio::require_private(path)?;
    let stored = stored.trim();
    // A parse failure here is a damaged file, not a wrong PIN.
    PasswordHash::new(stored).map_err(|_| Error::PinHashCorrupt(path.to_path_buf()))?;
    if !stored.starts_with("$argon2id$") {
        return Err(Error::PinHashCorrupt(path.to_path_buf()));
    }
    Ok(Argon2::default()
        .verify_password(pin.as_bytes(), stored)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn format_rules() {
        assert!(check_format("123456").is_ok());
        assert!(check_format("12345678901234567890").is_ok());
        for bad in ["", "12345", "12a456", "123 456", "-123456", &"1".repeat(33)] {
            assert!(check_format(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn set_then_verify() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("pin.hash");
        assert!(!is_set(&p));
        set(&p, "482913").unwrap();
        assert!(is_set(&p));
        assert_eq!(std::fs::metadata(&p).unwrap().mode() & 0o7777, 0o600);
        let stored = std::fs::read_to_string(&p).unwrap();
        assert!(stored.starts_with("$argon2id$"), "{stored}");
        assert!(!stored.contains("482913"));
        assert!(verify(&p, "482913").unwrap());
        assert!(!verify(&p, "482914").unwrap());
        assert!(!verify(&p, "").unwrap());
    }

    #[test]
    fn same_pin_gets_a_different_salt() {
        assert_ne!(hash("482913").unwrap(), hash("482913").unwrap());
    }

    #[test]
    fn changing_the_pin_replaces_the_hash() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("pin.hash");
        set(&p, "111111").unwrap();
        set(&p, "222222").unwrap();
        assert!(!verify(&p, "111111").unwrap());
        assert!(verify(&p, "222222").unwrap());
    }

    #[test]
    fn a_bad_pin_is_not_stored() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("pin.hash");
        let e = set(&p, "12").unwrap_err();
        assert!(matches!(e, Error::Validation(ref v) if v.for_field("pin").is_some()));
        assert!(!p.exists());
    }

    #[test]
    fn verify_errors_say_why() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("pin.hash");
        assert!(matches!(verify(&p, "123456"), Err(Error::PinNotSet(_))));

        fsio::atomic_write(&p, b"plaintext\n", 0o600).unwrap();
        assert!(matches!(
            verify(&p, "123456"),
            Err(Error::PinHashCorrupt(_))
        ));

        set(&p, "123456").unwrap();
        let stored = std::fs::read(&p).unwrap();
        fsio::atomic_write(&p, &stored, 0o644).unwrap();
        assert!(matches!(
            verify(&p, "123456"),
            Err(Error::InsecurePermissions { .. })
        ));
    }
}
