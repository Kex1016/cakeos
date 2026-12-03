//! `secrets.env`: the four secrets, as a systemd `EnvironmentFile`.
//!
//! The variable names are the ones atticd and Litestream read themselves, so the same
//! file is the `EnvironmentFile=` of both units and no secret is ever rendered into a
//! config file:
//!
//! | Variable | Read by |
//! | --- | --- |
//! | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | atticd (S3 storage), Litestream |
//! | `ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64` | atticd (signs and checks tokens) |
//! | `DISCORD_WEBHOOK_URL` | the updater |
//!
//! The file is 0600, written atomically, and refused when read if its mode is looser.
//! Unknown variables are kept when the file is rewritten.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::error::{Error, Result, ValidationErrors};
use crate::fsio;

pub const ENV_S3_ACCESS_KEY_ID: &str = "AWS_ACCESS_KEY_ID";
pub const ENV_S3_SECRET_ACCESS_KEY: &str = "AWS_SECRET_ACCESS_KEY";
pub const ENV_ATTIC_RS256_SECRET: &str = "ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64";
pub const ENV_DISCORD_WEBHOOK_URL: &str = "DISCORD_WEBHOOK_URL";

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secrets {
    pub s3_access_key_id: Option<String>,
    pub s3_secret_access_key: Option<String>,
    /// Base64 of an RSA private key in PKCS#1 PEM (`-----BEGIN RSA PRIVATE KEY-----`),
    /// as atticd expects: `openssl genrsa -traditional 4096 | base64 -w0`.
    pub attic_rs256_secret_base64: Option<String>,
    pub discord_webhook_url: Option<String>,
    /// Variables this version does not know, preserved on rewrite.
    pub extra: BTreeMap<String, String>,
}

// Never print a secret by accident (logs, `{:?}` in a panic).
impl fmt::Debug for Secrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mark = |o: &Option<String>| if o.is_some() { "<set>" } else { "<unset>" };
        f.debug_struct("Secrets")
            .field("s3_access_key_id", &mark(&self.s3_access_key_id))
            .field("s3_secret_access_key", &mark(&self.s3_secret_access_key))
            .field(
                "attic_rs256_secret_base64",
                &mark(&self.attic_rs256_secret_base64),
            )
            .field("discord_webhook_url", &mark(&self.discord_webhook_url))
            .field("extra", &self.extra.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl Secrets {
    /// Read `path`, which must be mode 0600 (or stricter).
    pub fn load(path: &Path) -> Result<Secrets> {
        fsio::require_private(path)?;
        let text = std::fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
        Self::parse(&text).map_err(|message| Error::Parse {
            path: path.to_path_buf(),
            message,
        })
    }

    /// Like [`Secrets::load`], but a missing file is an empty set (first boot).
    pub fn load_or_default(path: &Path) -> Result<Secrets> {
        match path.try_exists() {
            Ok(false) => Ok(Secrets::default()),
            _ => Self::load(path),
        }
    }

    /// Parse `KEY=VALUE` lines. Blank lines and `#` comments are skipped; a value may be
    /// wrapped in matching single or double quotes.
    pub fn parse(text: &str) -> std::result::Result<Secrets, String> {
        let mut s = Secrets::default();
        for (n, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("line {}: expected KEY=VALUE", n + 1))?;
            let key = key.trim();
            if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err(format!(
                    "line {}: {key:?} is not a valid variable name",
                    n + 1
                ));
            }
            let value = unquote(value.trim()).to_string();
            match key {
                ENV_S3_ACCESS_KEY_ID => s.s3_access_key_id = Some(value),
                ENV_S3_SECRET_ACCESS_KEY => s.s3_secret_access_key = Some(value),
                ENV_ATTIC_RS256_SECRET => s.attic_rs256_secret_base64 = Some(value),
                ENV_DISCORD_WEBHOOK_URL => s.discord_webhook_url = Some(value),
                other => {
                    s.extra.insert(other.to_string(), value);
                }
            }
        }
        Ok(s)
    }

    /// The file's text. An empty value is written as nothing at all (the variable is unset).
    pub fn to_env(&self) -> String {
        let mut out =
            String::from("# Secrets of the CakeOS Attic appliance. Mode 0600, root only.\n");
        let known = [
            (ENV_S3_ACCESS_KEY_ID, &self.s3_access_key_id),
            (ENV_S3_SECRET_ACCESS_KEY, &self.s3_secret_access_key),
            (ENV_ATTIC_RS256_SECRET, &self.attic_rs256_secret_base64),
            (ENV_DISCORD_WEBHOOK_URL, &self.discord_webhook_url),
        ];
        for (k, v) in known {
            if let Some(v) = v.as_deref().filter(|v| !v.is_empty()) {
                out.push_str(&format!("{k}={v}\n"));
            }
        }
        for (k, v) in &self.extra {
            out.push_str(&format!("{k}={v}\n"));
        }
        out
    }

    /// Write the file atomically with mode 0600. Refuses values that could not survive
    /// being an `EnvironmentFile` line; it does not require the set to be complete.
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate_present()?;
        fsio::atomic_write_creating(path, self.to_env().as_bytes(), 0o600)
            .map_err(|e| Error::io(path, e))
    }

    /// Check every value that is set.
    pub fn validate_present(&self) -> std::result::Result<(), ValidationErrors> {
        let mut errs = ValidationErrors::default();
        check_plain(
            &self.s3_access_key_id,
            "secrets.s3_access_key_id",
            "access key",
            &mut errs,
        );
        check_plain(
            &self.s3_secret_access_key,
            "secrets.s3_secret_access_key",
            "secret key",
            &mut errs,
        );
        if let Some(v) = nonempty(&self.attic_rs256_secret_base64) {
            if !is_rsa_pkcs1_pem_base64(v) {
                errs.push(
                    "secrets.attic_rs256_secret_base64",
                    "This must be a base64-encoded RSA private key in PKCS#1 PEM form.",
                );
            }
        }
        if let Some(v) = nonempty(&self.discord_webhook_url) {
            if let Err(m) = check_discord_webhook(v) {
                errs.push("secrets.discord_webhook_url", m);
            }
        }
        for (k, v) in &self.extra {
            if let Some(m) = unsafe_env_value(v) {
                errs.push(format!("secrets.{k}"), m);
            }
        }
        errs.into_result()
    }

    /// What atticd and Litestream cannot start without: the S3 keys and the token secret.
    /// The Discord webhook is optional (alerts are off without it).
    pub fn validate_for_attic(&self) -> std::result::Result<(), ValidationErrors> {
        let mut errs = match self.validate_present() {
            Ok(()) => ValidationErrors::default(),
            Err(e) => e,
        };
        for (value, field, what) in [
            (
                &self.s3_access_key_id,
                "secrets.s3_access_key_id",
                "Enter the storage access key.",
            ),
            (
                &self.s3_secret_access_key,
                "secrets.s3_secret_access_key",
                "Enter the storage secret key.",
            ),
            (
                &self.attic_rs256_secret_base64,
                "secrets.attic_rs256_secret_base64",
                "The token signing key is missing.",
            ),
        ] {
            if nonempty(value).is_none() {
                errs.push(field, what);
            }
        }
        errs.into_result()
    }
}

fn nonempty(o: &Option<String>) -> Option<&str> {
    o.as_deref().filter(|v| !v.is_empty())
}

fn unquote(v: &str) -> &str {
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return inner;
        }
    }
    v
}

/// systemd's EnvironmentFile parser treats quotes, backslashes and whitespace specially.
fn unsafe_env_value(v: &str) -> Option<&'static str> {
    if v.chars().any(|c| c.is_whitespace() || c.is_control()) {
        Some("This value must not contain spaces or line breaks.")
    } else if v.contains(['"', '\'', '\\']) {
        Some("This value must not contain quotes or backslashes.")
    } else {
        None
    }
}

fn check_plain(v: &Option<String>, field: &str, what: &str, errs: &mut ValidationErrors) {
    if let Some(v) = nonempty(v) {
        if let Some(m) = unsafe_env_value(v) {
            errs.push(field, format!("The {what}: {}", m.to_lowercase()));
        }
    }
}

fn is_rsa_pkcs1_pem_base64(v: &str) -> bool {
    STANDARD
        .decode(v)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .is_some_and(|pem| {
            pem.trim_start()
                .starts_with("-----BEGIN RSA PRIVATE KEY-----")
                && pem.trim_end().ends_with("-----END RSA PRIVATE KEY-----")
        })
}

/// `https://discord.com/api/webhooks/<id>/<token>` (also discordapp.com, canary. and ptb.,
/// an optional `/vN` after `/api`, an optional `?thread_id=`).
pub fn check_discord_webhook(url: &str) -> std::result::Result<(), String> {
    let bad = || {
        Err("This is not a Discord webhook address. It looks like https://discord.com/api/webhooks/123456/abcdef".to_string())
    };
    let Some(rest) = url.strip_prefix("https://") else {
        return bad();
    };
    let Some((host, path_q)) = rest.split_once('/') else {
        return bad();
    };
    if ![
        "discord.com",
        "discordapp.com",
        "canary.discord.com",
        "ptb.discord.com",
    ]
    .contains(&host)
    {
        return bad();
    }
    let (path, query) = match path_q.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (path_q, None),
    };
    let segs: Vec<&str> = path.split('/').collect();
    let tail = match segs.as_slice() {
        ["api", "webhooks", id, token] => Some((*id, *token)),
        ["api", v, "webhooks", id, token]
            if v.strip_prefix('v')
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) =>
        {
            Some((*id, *token))
        }
        _ => None,
    };
    let Some((id, token)) = tail else {
        return bad();
    };
    let token_ok = !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let id_ok = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
    let query_ok = query.is_none_or(|q| {
        q.strip_prefix("thread_id=")
            .is_some_and(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
    });
    if id_ok && token_ok && query_ok {
        Ok(())
    } else {
        bad()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    pub(crate) fn fake_rsa_b64() -> String {
        STANDARD.encode("-----BEGIN RSA PRIVATE KEY-----\nMIIBOgIBAAJBAKj34GkxFhD90vcNLYLInFEX6Ppy1tPf9Cnzj4p4WGeKLs1Pt8Qu\n-----END RSA PRIVATE KEY-----\n")
    }

    fn full() -> Secrets {
        Secrets {
            s3_access_key_id: Some("AKIAEXAMPLE".into()),
            s3_secret_access_key: Some("s3cr3t/with+chars==".into()),
            attic_rs256_secret_base64: Some(fake_rsa_b64()),
            discord_webhook_url: Some(
                "https://discord.com/api/webhooks/123456789/abc_DEF-123".into(),
            ),
            extra: BTreeMap::new(),
        }
    }

    #[test]
    fn round_trips_through_a_0600_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("secrets.env");
        let s = full();
        s.save(&p).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().mode() & 0o7777, 0o600);
        assert_eq!(Secrets::load(&p).unwrap(), s);
        // Rewriting keeps the mode.
        s.save(&p).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().mode() & 0o7777, 0o600);
    }

    #[test]
    fn refuses_to_read_a_file_others_can_read() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("secrets.env");
        fsio::atomic_write(&p, full().to_env().as_bytes(), 0o644).unwrap();
        assert!(matches!(
            Secrets::load(&p),
            Err(Error::InsecurePermissions { mode: 0o644, .. })
        ));
    }

    #[test]
    fn env_text_is_what_systemd_expects() {
        let t = full().to_env();
        assert!(t.contains("AWS_ACCESS_KEY_ID=AKIAEXAMPLE\n"));
        assert!(t.contains("AWS_SECRET_ACCESS_KEY=s3cr3t/with+chars==\n"));
        assert!(t.contains("ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64="));
        assert!(t.contains(
            "DISCORD_WEBHOOK_URL=https://discord.com/api/webhooks/123456789/abc_DEF-123\n"
        ));
    }

    #[test]
    fn unknown_variables_survive_a_rewrite() {
        let mut s = Secrets::parse("FUTURE_SECRET=abc\nAWS_ACCESS_KEY_ID=k\n").unwrap();
        assert_eq!(s.extra["FUTURE_SECRET"], "abc");
        s.s3_secret_access_key = Some("z".into());
        let again = Secrets::parse(&s.to_env()).unwrap();
        assert_eq!(again, s);
    }

    #[test]
    fn parse_handles_comments_quotes_and_garbage() {
        let s = Secrets::parse(
            "# c\n\nAWS_ACCESS_KEY_ID=\"quoted\"\nAWS_SECRET_ACCESS_KEY = 'single'\n",
        )
        .unwrap();
        assert_eq!(s.s3_access_key_id.as_deref(), Some("quoted"));
        assert_eq!(s.s3_secret_access_key.as_deref(), Some("single"));
        assert!(Secrets::parse("no equals sign\n").is_err());
        assert!(Secrets::parse("bad key=1\n").is_err());
    }

    #[test]
    fn debug_never_shows_a_secret() {
        let shown = format!("{:?}", full());
        assert!(!shown.contains("AKIAEXAMPLE"));
        assert!(!shown.contains("s3cr3t"));
        assert!(!shown.contains("discord.com"));
        assert!(shown.contains("<set>"));
    }

    #[test]
    fn values_that_would_break_an_environment_file_are_refused() {
        for bad in [
            "has space",
            "has\"quote",
            "has\\slash",
            "line\nbreak",
            "it's",
        ] {
            let s = Secrets {
                s3_secret_access_key: Some(bad.into()),
                ..Secrets::default()
            };
            let e = s.validate_present().unwrap_err();
            assert_eq!(
                e.iter().next().unwrap().field,
                "secrets.s3_secret_access_key",
                "{bad:?}"
            );
        }
    }

    #[test]
    fn completeness_for_attic() {
        assert!(full().validate_for_attic().is_ok());
        let mut s = full();
        s.discord_webhook_url = None;
        assert!(s.validate_for_attic().is_ok(), "the webhook is optional");
        let e = Secrets::default().validate_for_attic().unwrap_err();
        let fields: Vec<_> = e.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(
            fields,
            [
                "secrets.s3_access_key_id",
                "secrets.s3_secret_access_key",
                "secrets.attic_rs256_secret_base64"
            ]
        );
    }

    #[test]
    fn rs256_secret_must_be_a_base64_pem() {
        let mut s = full();
        s.attic_rs256_secret_base64 = Some("not base64!".into());
        assert!(s.validate_present().is_err());
        s.attic_rs256_secret_base64 = Some(STANDARD.encode("hello"));
        assert!(s.validate_present().is_err());
        s.attic_rs256_secret_base64 =
            Some(STANDARD.encode("-----BEGIN PRIVATE KEY-----\nx\n-----END PRIVATE KEY-----\n"));
        assert!(
            s.validate_present().is_err(),
            "PKCS#8 is not what atticd reads"
        );
    }

    #[test]
    fn discord_webhooks() {
        for ok in [
            "https://discord.com/api/webhooks/1/a-B_c",
            "https://discordapp.com/api/webhooks/1/abc",
            "https://canary.discord.com/api/v10/webhooks/1/abc",
            "https://discord.com/api/webhooks/1/abc?thread_id=99",
        ] {
            assert!(check_discord_webhook(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "http://discord.com/api/webhooks/1/abc",
            "https://evil.example/api/webhooks/1/abc",
            "https://discord.com.evil.example/api/webhooks/1/abc",
            "https://discord.com/api/webhooks/x/abc",
            "https://discord.com/api/webhooks/1",
            "https://discord.com/api/webhooks/1/abc?x=1",
            "https://discord.com/api/webhooks/1/a bc",
        ] {
            assert!(check_discord_webhook(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn missing_file_is_an_empty_set() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Secrets::load_or_default(&dir.path().join("none")).unwrap(),
            Secrets::default()
        );
    }
}
