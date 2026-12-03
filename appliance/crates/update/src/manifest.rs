//! `appliance.json`, the file CI publishes with every appliance build.
//!
//! ```json
//! {
//!   "schema": 1,
//!   "rev": "<40 hex: the cakeos commit>",
//!   "store_path": "/nix/store/<hash>-nixos-system-cakeos-attic-26.05.<...>",
//!   "date": "2026-12-02T23:09:30Z",
//!   "kernel_changed": false,
//!   "commit_url": "https://github.com/Kex1016/cakeos/commit/<rev>",
//!   "changed_packages": [ { "name": "atticd", "old": "0.1", "new": "0.2" } ]
//! }
//! ```
//!
//! The manifest is untrusted input to a root process: every field that ends up in a command
//! line (the store path) or a message (names, URLs) is checked here, and the nix signature
//! check on the realised path is the real gate on what runs.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const SCHEMA: u32 = 1;
/// A manifest bigger than this is not one of ours.
pub const MAX_BYTES: usize = 512 * 1024;
const MAX_PACKAGES: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub rev: String,
    pub store_path: String,
    #[serde(default)]
    pub date: String,
    /// The new system needs a reboot (a different kernel).
    #[serde(default)]
    pub kernel_changed: bool,
    #[serde(default)]
    pub commit_url: Option<String>,
    #[serde(default)]
    pub changed_packages: Vec<PackageChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageChange {
    pub name: String,
    /// `None` = newly installed.
    #[serde(default)]
    pub old: Option<String>,
    /// `None` = removed.
    #[serde(default)]
    pub new: Option<String>,
}

impl PackageChange {
    /// `atticd 0.1 → 0.2`, `foo (new) 1.0`, `bar (removed)`.
    pub fn describe(&self) -> String {
        match (&self.old, &self.new) {
            (Some(o), Some(n)) => format!("{} {o} → {n}", self.name),
            (None, Some(n)) => format!("{} {n} (new)", self.name),
            (Some(_), None) => format!("{} (removed)", self.name),
            (None, None) => self.name.clone(),
        }
    }
}

impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Manifest> {
        if bytes.len() > MAX_BYTES {
            return Err(Error::Manifest(format!(
                "it is {} bytes, more than the {MAX_BYTES} allowed",
                bytes.len()
            )));
        }
        let m: Manifest =
            serde_json::from_slice(bytes).map_err(|e| Error::Manifest(e.to_string()))?;
        m.validate()?;
        Ok(m)
    }

    pub fn validate(&self) -> Result<()> {
        let bad = |m: String| Err(Error::Manifest(m));
        if self.schema != SCHEMA {
            return bad(format!(
                "schema {} is not one this updater reads (it reads {SCHEMA})",
                self.schema
            ));
        }
        if self.rev.len() != 40 || !self.rev.bytes().all(|b| b.is_ascii_hexdigit()) {
            return bad("`rev` is not a 40-character commit hash".into());
        }
        if !is_system_store_path(&self.store_path) {
            return bad(format!(
                "`store_path` {:?} is not a system closure in /nix/store",
                truncate(&self.store_path, 80)
            ));
        }
        if let Some(url) = &self.commit_url
            && !url.starts_with("https://github.com/")
        {
            return bad("`commit_url` is not a https://github.com/ link".into());
        }
        if self.changed_packages.len() > MAX_PACKAGES {
            return bad("`changed_packages` is implausibly long".into());
        }
        for p in &self.changed_packages {
            for s in [Some(&p.name), p.old.as_ref(), p.new.as_ref()]
                .into_iter()
                .flatten()
            {
                if s.is_empty() || s.len() > 200 || s.chars().any(char::is_control) {
                    return bad("`changed_packages` has an empty, long or control-character name or version".into());
                }
            }
        }
        Ok(())
    }

    /// First seven characters of the commit.
    pub fn short_rev(&self) -> &str {
        &self.rev[..7]
    }
}

/// `/nix/store/<32 chars of nix base32>-<name>`, the name being `[A-Za-z0-9+._?=-]`
/// (nix's own rule) and a NixOS system closure. Nothing that could be read as an option
/// or a second path.
pub fn is_system_store_path(p: &str) -> bool {
    let Some(rest) = p.strip_prefix("/nix/store/") else {
        return false;
    };
    let Some((hash, name)) = rest.split_once('-') else {
        return false;
    };
    const B32: &str = "0123456789abcdfghijklmnpqrsvwxyz";
    hash.len() == 32
        && hash.chars().all(|c| B32.contains(c))
        && name.starts_with("nixos-system-")
        && name.len() <= 211
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-._?=".contains(&b))
}

pub(crate) fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const PATH_A: &str =
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-nixos-system-cakeos-attic-26.05.1";
    pub const PATH_B: &str =
        "/nix/store/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-nixos-system-cakeos-attic-26.05.2";

    pub fn sample(path: &str) -> Manifest {
        Manifest {
            schema: SCHEMA,
            rev: "0123456789abcdef0123456789abcdef01234567".into(),
            store_path: path.into(),
            date: "2026-12-02T23:09:30Z".into(),
            kernel_changed: false,
            commit_url: Some("https://github.com/Kex1016/cakeos/commit/0123456".into()),
            changed_packages: vec![PackageChange {
                name: "atticd".into(),
                old: Some("0.1".into()),
                new: Some("0.2".into()),
            }],
        }
    }

    #[test]
    fn round_trip() {
        let m = sample(PATH_A);
        let json = serde_json::to_vec(&m).unwrap();
        assert_eq!(Manifest::parse(&json).unwrap(), m);
        assert_eq!(m.short_rev(), "0123456");
    }

    #[test]
    fn minimal_manifest_is_enough() {
        let json = format!(
            r#"{{"schema":1,"rev":"{}","store_path":"{PATH_A}"}}"#,
            "a".repeat(40)
        );
        let m = Manifest::parse(json.as_bytes()).unwrap();
        assert!(m.changed_packages.is_empty() && !m.kernel_changed);
    }

    #[test]
    fn store_paths() {
        assert!(is_system_store_path(PATH_A));
        for bad in [
            "",
            "/nix/store/",
            "/tmp/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-nixos-system-x",
            "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-hello-1.0",
            "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-nixos-system-x/bin",
            "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-nixos-system-x y",
            "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-nixos-system-x;rm",
            "/nix/store/-nixos-system-x",
            "/nix/store/eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee-nixos-system-x", // `e` is not base32
            "-/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-nixos-system-x",
        ] {
            assert!(!is_system_store_path(bad), "{bad:?}");
        }
    }

    #[test]
    fn rejects_bad_manifests() {
        let mut m = sample(PATH_A);
        m.schema = 2;
        assert!(m.validate().is_err());
        let mut m = sample(PATH_A);
        m.rev = "xyz".into();
        assert!(m.validate().is_err());
        let mut m = sample(PATH_A);
        m.commit_url = Some("http://evil.example/".into());
        assert!(m.validate().is_err());
        let mut m = sample(PATH_A);
        m.changed_packages[0].name = "a\nb".into();
        assert!(m.validate().is_err());
        assert!(Manifest::parse(b"{").is_err());
        assert!(Manifest::parse(&vec![b' '; MAX_BYTES + 1]).is_err());
    }

    #[test]
    fn describes_changes() {
        let c = |o: Option<&str>, n: Option<&str>| PackageChange {
            name: "x".into(),
            old: o.map(Into::into),
            new: n.map(Into::into),
        };
        assert_eq!(c(Some("1"), Some("2")).describe(), "x 1 → 2");
        assert_eq!(c(None, Some("2")).describe(), "x 2 (new)");
        assert_eq!(c(Some("1"), None).describe(), "x (removed)");
    }
}
