//! Validation of everything a client sends that is not a settings form (those go through
//! `cakeos_attic_settings`). Each check is an allow-list: the accepted shapes are narrow on
//! purpose, because the values end up in command lines and file names run as root.

use crate::error::{CtlError, CtlResult};

/// Nix's base-32 alphabet (no `e`, `o`, `u`, `t`).
pub const NIX_BASE32: &[u8; 32] = b"0123456789abcdfghijklmnpqrsvwxyz";

/// `/nix/store/<32 base-32 characters>-<name>` with nix's name rules and nothing after.
pub fn store_path(s: &str) -> CtlResult<&str> {
    let bad = || CtlError::bad_request("That is not a Nix store path.");
    let rest = s.strip_prefix("/nix/store/").ok_or_else(bad)?;
    if rest.len() < 34 || rest.len() > 32 + 1 + 211 {
        return Err(bad());
    }
    let (hash, name) = rest.split_at(32);
    if !hash.bytes().all(|b| NIX_BASE32.contains(&b)) {
        return Err(bad());
    }
    let name = name.strip_prefix('-').ok_or_else(bad)?;
    if name.is_empty()
        || name.starts_with('.')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-._?=".contains(&b))
    {
        return Err(bad());
    }
    Ok(s)
}

/// A token's subject (who it is for): `ci`, `laptop-2`, `github.actions`.
pub fn token_subject(s: &str) -> CtlResult<&str> {
    let ok = !s.is_empty()
        && s.len() <= 64
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if ok {
        Ok(s)
    } else {
        Err(CtlError::field(
            "subject",
            "Use 1 to 64 letters, digits, dots, dashes or underscores, starting with a letter or digit.",
        ))
    }
}

pub const MAX_TOKEN_DAYS: u32 = 3650;

pub fn validity_days(d: u32) -> CtlResult<u32> {
    if (1..=MAX_TOKEN_DAYS).contains(&d) {
        Ok(d)
    } else {
        Err(CtlError::field(
            "validity_days",
            format!("Choose between 1 and {MAX_TOKEN_DAYS} days."),
        ))
    }
}

/// The typed confirmation for destructive steps must be the cache name, exactly.
pub fn confirm(typed: &str, cache_name: &str) -> CtlResult<()> {
    if typed == cache_name {
        Ok(())
    } else {
        Err(CtlError::field(
            "confirm",
            format!("Type the cache name, {cache_name}, to confirm."),
        ))
    }
}

/// A session token as `pin.unlock` hands them out: 64 lowercase hex characters.
pub fn session_token(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A restore point: RFC 3339, to the second.
pub fn timestamp(s: &str) -> CtlResult<u64> {
    let ok_chars = s
        .bytes()
        .all(|b| b.is_ascii_digit() || b"-:TZ+.".contains(&b));
    match (ok_chars, crate::time::parse_rfc3339(s)) {
        (true, Some(t)) => Ok(t),
        _ => Err(CtlError::field(
            "timestamp",
            "Use a date and time like 2026-12-02T23:00:00Z.",
        )),
    }
}

/// A JSON Web Token as atticadm prints it: three base64url parts.
pub fn looks_like_jwt(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && s.len() < 16 * 1024
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str =
        "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-nixos-system-cakeos-attic-26.05";

    #[test]
    fn store_paths() {
        assert!(store_path(GOOD).is_ok());
        for bad in [
            "",
            "/nix/store/",
            "nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-x",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q-x",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51qe-x",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-.hidden",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-x/bin/sh",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-x y",
            "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-x\n",
            "/nix/store/../../etc/passwd-aaaaaaaaaaaaaaaaaaaaaaaa",
            "/nix/store/0P8B2LQK47FVXM9HC6C8MNLN5L8X51Q1-x",
        ] {
            assert!(store_path(bad).is_err(), "{bad:?}");
        }
        let long = format!("{}{}", &GOOD[..44], "a".repeat(212));
        assert!(store_path(&long).is_err());
    }

    #[test]
    fn subjects() {
        for ok in ["ci", "github.actions", "laptop-2", "a_b", &"a".repeat(64)] {
            assert!(token_subject(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "-x",
            ".x",
            "a b",
            "a/b",
            "a\"b",
            "ä",
            &"a".repeat(65),
            "--push",
        ] {
            assert!(token_subject(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn days_and_confirm_and_sessions() {
        assert!(validity_days(0).is_err());
        assert!(validity_days(1).is_ok());
        assert!(validity_days(3650).is_ok());
        assert!(validity_days(3651).is_err());
        assert!(confirm("cakeos", "cakeos").is_ok());
        assert!(confirm("cakeos ", "cakeos").is_err());
        assert!(confirm("CAKEOS", "cakeos").is_err());
        assert!(session_token(&"ab".repeat(32)));
        assert!(!session_token(&"AB".repeat(32)));
        assert!(!session_token("ab"));
    }

    #[test]
    fn timestamps() {
        assert!(timestamp("2026-12-02T23:00:00Z").is_ok());
        assert!(timestamp("2026-12-02T23:00:00+01:00").is_ok());
        assert!(timestamp("2026-12-02 23:00:00").is_err());
        assert!(timestamp("-config=/etc/shadow").is_err());
    }

    #[test]
    fn jwts() {
        assert!(looks_like_jwt("eyJh.eyJz.c2ln-_"));
        assert!(!looks_like_jwt("eyJh.eyJz"));
        assert!(!looks_like_jwt("eyJh..c2ln"));
        assert!(!looks_like_jwt("eyJh.eyJz.c2ln\nmore"));
    }
}
