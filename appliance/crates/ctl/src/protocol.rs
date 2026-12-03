//! The wire format of `/run/cakeos-attic-ctl/ctl.sock`.
//!
//! One JSON object per line, both ways (UTF-8, `\n`-terminated, at most [`MAX_LINE`]
//! bytes). A client sends a [`Request`]; the daemon answers with zero or more progress
//! lines and then exactly one final line, all carrying the request's `id`:
//!
//! ```text
//! → {"id":7,"session":"<64 hex>","call":{"op":"backup.restore","args":{"confirm":"cakeos"}}}
//! ← {"id":7,"progress":{"step":"download","message":"Downloading the backup"}}
//! ← {"id":7,"ok":true,"result":{...}}
//! ← {"id":7,"ok":false,"error":{"code":"validation","message":"...","fields":[...]}}
//! ```
//!
//! Requests on one connection are answered in order. Unknown fields are refused, so a
//! typo fails loudly instead of being ignored.
//!
//! Who may call what: `hello`, `pin.unlock` and `session.lock` need nothing. Everything
//! else needs the `session` from a successful `pin.unlock`, made by the same Unix user,
//! unless the caller is root (an admin over SSH). `pin.reset` is root only.

use serde::{Deserialize, Serialize};

use cakeos_attic_settings::Settings;

use crate::error::{CtlError, Field};

pub const PROTOCOL_VERSION: u32 = 1;
/// Longest accepted line, either way.
pub const MAX_LINE: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    pub call: Call,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", content = "args", deny_unknown_fields)]
pub enum Call {
    /// What the daemon is and whether the caller's session is unlocked. → [`Hello`]
    #[serde(rename = "hello")]
    Hello,
    /// Check the PIN and open a session. → [`Unlocked`]
    #[serde(rename = "pin.unlock")]
    PinUnlock(PinUnlock),
    /// End the caller's session (the dashboard locked itself). → [`Done`]
    #[serde(rename = "session.lock")]
    SessionLock,
    /// Keep the session open while the person is active. → [`Done`]
    #[serde(rename = "session.touch")]
    SessionTouch,
    /// Change the PIN; needs the current one too. Other sessions are closed. → [`Done`]
    #[serde(rename = "pin.change")]
    PinChange(PinChange),
    /// Root only: set a new PIN without the old one, clear the attempt counter, close
    /// every session. → [`Done`]
    #[serde(rename = "pin.reset")]
    PinReset(PinReset),
    /// Services, disk, systems, cache size. Local only, fast. → [`Status`]
    #[serde(rename = "status")]
    Status,
    /// The settings and which secrets are set (never their values). → [`SettingsView`]
    #[serde(rename = "settings.get")]
    SettingsGet,
    /// Validate, save, re-render, restart what changed. → [`Applied`]
    #[serde(rename = "settings.apply")]
    SettingsApply(Box<SettingsApply>),
    /// List the bucket with the given (or saved) storage settings. → [`StorageTest`]
    #[serde(rename = "storage.test")]
    StorageTest(StorageTestArgs),
    /// Make a pull or push token for this cache. → [`TokenMade`]
    #[serde(rename = "token.make")]
    TokenMake(TokenMake),
    /// The tokens ctl has made (metadata only). → [`TokenList`]
    #[serde(rename = "token.list")]
    TokenList,
    /// New token signing key: every existing token stops working. → [`KeyRotated`]
    #[serde(rename = "token.rotate_key")]
    TokenRotateKey(Confirm),
    /// Make sure the cache exists and its public key is in the settings. → [`Bootstrapped`]
    #[serde(rename = "cache.bootstrap")]
    CacheBootstrap(CacheBootstrap),
    /// Litestream: local and remote position, lag. Talks to the bucket. → [`BackupStatus`]
    #[serde(rename = "backup.status")]
    BackupStatus,
    /// Replace the database with the backup in the bucket. → [`Restored`]
    #[serde(rename = "backup.restore")]
    BackupRestore(BackupRestore),
    /// The system generations, which one runs and which one boots. → [`Generations`]
    #[serde(rename = "system.generations")]
    SystemGenerations,
    /// The updater's state file (`cakeos-attic-update status --json`). → JSON as the updater prints it
    #[serde(rename = "update.status")]
    UpdateStatus,
    /// Check for an update now, alerting Discord if it is new. → JSON as the updater prints it
    #[serde(rename = "update.check")]
    UpdateCheck,
    /// Apply the update the last check found (never a path from the caller). → [`UpdateRan`]
    #[serde(rename = "update.apply")]
    UpdateApply(UpdateMode),
    /// Go back to the previous system generation. → [`UpdateRan`]
    #[serde(rename = "update.rollback")]
    UpdateRollback(UpdateMode),
    /// Post the Discord test message with the saved webhook. → [`Done`]
    #[serde(rename = "update.test_discord")]
    UpdateTestDiscord,
    /// → [`Done`] (sent before the machine goes down)
    #[serde(rename = "power.reboot")]
    PowerReboot,
    #[serde(rename = "power.poweroff")]
    PowerOff,
}

impl Call {
    /// The op name, for logs.
    pub fn name(&self) -> &'static str {
        match self {
            Call::Hello => "hello",
            Call::PinUnlock(_) => "pin.unlock",
            Call::SessionLock => "session.lock",
            Call::SessionTouch => "session.touch",
            Call::PinChange(_) => "pin.change",
            Call::PinReset(_) => "pin.reset",
            Call::Status => "status",
            Call::SettingsGet => "settings.get",
            Call::SettingsApply(_) => "settings.apply",
            Call::StorageTest(_) => "storage.test",
            Call::TokenMake(_) => "token.make",
            Call::TokenList => "token.list",
            Call::TokenRotateKey(_) => "token.rotate_key",
            Call::CacheBootstrap(_) => "cache.bootstrap",
            Call::BackupStatus => "backup.status",
            Call::BackupRestore(_) => "backup.restore",
            Call::SystemGenerations => "system.generations",
            Call::UpdateStatus => "update.status",
            Call::UpdateCheck => "update.check",
            Call::UpdateApply(_) => "update.apply",
            Call::UpdateRollback(_) => "update.rollback",
            Call::UpdateTestDiscord => "update.test_discord",
            Call::PowerReboot => "power.reboot",
            Call::PowerOff => "power.poweroff",
        }
    }

    /// Calls anyone who can reach the socket may make.
    pub fn is_public(&self) -> bool {
        matches!(self, Call::Hello | Call::PinUnlock(_) | Call::SessionLock)
    }

    pub fn is_root_only(&self) -> bool {
        matches!(self, Call::PinReset(_))
    }

    /// Calls that change the machine. Only one runs at a time; another gets `busy`.
    pub fn is_exclusive(&self) -> bool {
        matches!(
            self,
            Call::PinChange(_)
                | Call::PinReset(_)
                | Call::SettingsApply(_)
                | Call::TokenMake(_)
                | Call::TokenRotateKey(_)
                | Call::CacheBootstrap(_)
                | Call::BackupRestore(_)
                | Call::UpdateCheck
                | Call::UpdateApply(_)
                | Call::UpdateRollback(_)
                | Call::PowerReboot
                | Call::PowerOff
        )
    }
}

// ---- arguments ------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinUnlock {
    pub pin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinChange {
    pub current: String,
    pub new: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinReset {
    pub pin: String,
}

/// Secrets to change. A missing field keeps the saved value; `""` clears it (only the
/// Discord webhook may be empty). The token signing key is never set from outside.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SecretsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s3_access_key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s3_secret_access_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discord_webhook_url: Option<String>,
}

impl SecretsPatch {
    pub fn is_empty(&self) -> bool {
        self.s3_access_key_id.is_none()
            && self.s3_secret_access_key.is_none()
            && self.discord_webhook_url.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsApply {
    /// The whole settings file as the form has it. `attic.public_key` and
    /// `schema_version` are ignored (ctl owns them).
    pub settings: Settings,
    #[serde(default)]
    pub secrets: SecretsPatch,
    /// Validate and report what would change, without writing or restarting anything.
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageTestArgs {
    /// Test these instead of the saved storage settings (a form not yet applied).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<cakeos_attic_settings::Storage>,
    pub secrets: SecretsPatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenAccess {
    /// Download from the cache.
    Pull,
    /// Download and upload (what CI needs).
    Push,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenMake {
    /// Who the token is for: 1 to 64 of `A-Z a-z 0-9 . _ -`.
    pub subject: String,
    pub access: TokenAccess,
    /// 1 to 3650.
    pub validity_days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirm {
    /// Must be the cache name, exactly.
    pub confirm: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CacheBootstrap {
    /// Also make a push token for CI (shown once, on the setup's Done screen).
    pub ci_token_days: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupRestore {
    /// Must be the cache name, exactly.
    pub confirm: String,
    /// Restore to this point in time (RFC 3339) instead of the latest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Switch now, unless the kernel changed: then at the next boot.
    #[default]
    Auto,
    Switch,
    /// At the next boot.
    Boot,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Switch => "switch",
            Mode::Boot => "boot",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UpdateMode {
    pub mode: Mode,
}

// ---- results --------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub version: String,
    /// A PIN exists (if not, the dashboard can only say how to set one over SSH).
    pub pin_set: bool,
    /// Settings and secrets are complete.
    pub configured: bool,
    /// The request's session is valid.
    pub unlocked: bool,
    /// The caller is root (needs no session).
    pub root: bool,
    /// Wrong PINs: no check is made for this many more seconds.
    pub retry_after_secs: u64,
    pub idle_lock_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unlocked {
    pub session: String,
    /// The session ends after this long without a request (`session.touch` counts).
    pub idle_lock_minutes: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretsPresence {
    pub s3_access_key_id: bool,
    pub s3_secret_access_key: bool,
    pub token_signing_key: bool,
    pub discord_webhook_url: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsView {
    pub settings: Settings,
    pub secrets: SecretsPresence,
    /// What is wrong with the saved settings and secrets (empty when complete).
    pub errors: Vec<Field>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    pub dry_run: bool,
    /// Rendered files that changed (`atticd.toml`, …), plus `settings.toml`/`secrets.env`.
    pub changed: Vec<String>,
    /// Units restarted (or that would be).
    pub restarted: Vec<String>,
    /// Units stopped (Litestream when backups are turned off).
    pub stopped: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageTest {
    pub ok: bool,
    /// A sentence for the person: what worked or what is wrong.
    pub message: String,
    /// The HTTP status the bucket answered with, if it answered.
    pub http_status: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenMade {
    /// Shown once; ctl does not keep it.
    pub token: String,
    pub subject: String,
    pub access: TokenAccess,
    pub cache: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenRecord {
    pub subject: String,
    pub access: TokenAccess,
    pub cache: String,
    pub issued_at: String,
    pub expires_at: String,
    /// Made with an older signing key, so it no longer works.
    pub revoked: bool,
    pub expired: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenList {
    pub tokens: Vec<TokenRecord>,
    /// When the current signing key was made, if ctl made it.
    pub key_created_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRotated {
    /// Tokens in the list that stopped working.
    pub revoked: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bootstrapped {
    pub cache: String,
    /// `cakeos:base64…`, for `trusted-public-keys`.
    pub public_key: String,
    /// `https://attic.haiiro.moe/cakeos`, for `substituters`.
    pub substituter: String,
    /// The cache was made just now.
    pub created: bool,
    pub ci_token: Option<TokenMade>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitState {
    pub unit: String,
    /// `active`, `inactive`, `failed`, `activating`, …
    pub active: String,
    pub sub: String,
    /// When it last entered the active state (RFC 3339), if it has.
    pub since: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskUsage {
    pub path: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheStats {
    pub objects: u64,
    /// Sum of NAR sizes (what clients download, uncompressed).
    pub nar_bytes: u64,
    /// What the chunks take in the bucket (compressed, deduplicated).
    pub stored_bytes: u64,
    /// The newest upload (RFC 3339).
    pub last_push: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub hostname: String,
    pub uptime_secs: u64,
    pub units: Vec<UnitState>,
    pub disks: Vec<DiskUsage>,
    pub current_system: Option<String>,
    pub booted_system: Option<String>,
    /// The running system's kernel differs from the booted one.
    pub reboot_needed: bool,
    pub configured: bool,
    pub cache_name: String,
    pub public_key: Option<String>,
    pub substituter: String,
    pub cache: Option<CacheStats>,
    /// Parts of the status that could not be read, as sentences.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupStatus {
    pub enabled: bool,
    pub unit: Option<UnitState>,
    /// `ok`, `not initialized`, `no database`, `error` (Litestream's words).
    pub local_status: Option<String>,
    pub local_txid: Option<String>,
    pub remote_txid: Option<String>,
    /// When the newest file in the bucket was written (RFC 3339).
    pub remote_latest: Option<String>,
    /// Seconds since then.
    pub lag_secs: Option<u64>,
    /// Why the bucket could not be read.
    pub remote_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Restored {
    /// Where the replaced database was moved (kept, never deleted).
    pub previous_saved_to: Option<String>,
    /// The cache's public key after the restore (it comes from the database).
    pub public_key: Option<String>,
    /// The restored public key differs from the one before: every CakeOS machine needs it.
    pub public_key_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Generation {
    pub number: u32,
    pub store_path: String,
    pub current: bool,
    pub booted: bool,
    /// The profile points at it (what the next boot starts).
    pub default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Generations {
    pub generations: Vec<Generation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRan {
    /// What `cakeos-attic-update` printed (its last lines).
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// A short machine-readable step name (`download`, `verify`, `activate`, …).
    pub step: String,
    /// A sentence for the person.
    pub message: String,
}

// ---- responses ------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<CtlError>,
}

impl Response {
    pub fn progress(id: u64, p: Progress) -> Self {
        Self {
            id,
            progress: Some(p),
            ok: None,
            result: None,
            error: None,
        }
    }

    pub fn done(id: u64, r: Result<serde_json::Value, CtlError>) -> Self {
        match r {
            Ok(v) => Self {
                id,
                progress: None,
                ok: Some(true),
                result: Some(v),
                error: None,
            },
            Err(e) => Self {
                id,
                progress: None,
                ok: Some(false),
                result: None,
                error: Some(e),
            },
        }
    }

    pub fn is_final(&self) -> bool {
        self.ok.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Request, serde_json::Error> {
        serde_json::from_str(s)
    }

    #[test]
    fn calls_parse() {
        let r = parse(r#"{"id":1,"call":{"op":"hello"}}"#).unwrap();
        assert_eq!(r.call, Call::Hello);
        let r = parse(r#"{"id":2,"call":{"op":"pin.unlock","args":{"pin":"123456"}}}"#).unwrap();
        assert_eq!(
            r.call,
            Call::PinUnlock(PinUnlock {
                pin: "123456".into()
            })
        );
        let r = parse(
            r#"{"id":3,"session":"x","call":{"op":"token.make","args":{"subject":"ci","access":"push","validity_days":365}}}"#,
        )
        .unwrap();
        assert_eq!(r.session.as_deref(), Some("x"));
        let r = parse(r#"{"id":4,"call":{"op":"update.apply","args":{}}}"#).unwrap();
        assert_eq!(r.call, Call::UpdateApply(UpdateMode { mode: Mode::Auto }));
        let r = parse(r#"{"id":5,"call":{"op":"settings.apply","args":{"settings":{}}}}"#).unwrap();
        assert!(matches!(r.call, Call::SettingsApply(ref a) if a.secrets.is_empty() && !a.dry_run));
    }

    #[test]
    fn junk_is_refused() {
        for bad in [
            r#"{"id":1,"call":{"op":"rm -rf"}}"#,
            r#"{"id":1,"call":{"op":"hello"},"extra":1}"#,
            r#"{"id":1,"call":{"op":"pin.unlock","args":{"pin":"1","admin":true}}}"#,
            r#"{"id":1,"call":{"op":"token.make","args":{"subject":"ci","access":"admin","validity_days":1}}}"#,
            r#"{"id":1,"call":{"op":"settings.apply","args":{"settings":{},"secrets":{"attic_rs256_secret_base64":"x"}}}}"#,
            r#"{"id":-1,"call":{"op":"hello"}}"#,
            r#"{"call":{"op":"hello"}}"#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn every_call_round_trips_and_has_a_name() {
        let calls = vec![
            Call::Hello,
            Call::PinUnlock(PinUnlock { pin: "1".into() }),
            Call::SessionLock,
            Call::SessionTouch,
            Call::PinChange(PinChange {
                current: "1".into(),
                new: "2".into(),
            }),
            Call::PinReset(PinReset { pin: "1".into() }),
            Call::Status,
            Call::SettingsGet,
            Call::SettingsApply(Box::new(SettingsApply {
                settings: Settings::default(),
                secrets: SecretsPatch::default(),
                dry_run: true,
            })),
            Call::StorageTest(StorageTestArgs::default()),
            Call::TokenMake(TokenMake {
                subject: "ci".into(),
                access: TokenAccess::Pull,
                validity_days: 1,
            }),
            Call::TokenList,
            Call::TokenRotateKey(Confirm {
                confirm: "c".into(),
            }),
            Call::CacheBootstrap(CacheBootstrap::default()),
            Call::BackupStatus,
            Call::BackupRestore(BackupRestore {
                confirm: "c".into(),
                timestamp: None,
            }),
            Call::SystemGenerations,
            Call::UpdateStatus,
            Call::UpdateCheck,
            Call::UpdateApply(UpdateMode::default()),
            Call::UpdateRollback(UpdateMode { mode: Mode::Boot }),
            Call::UpdateTestDiscord,
            Call::PowerReboot,
            Call::PowerOff,
        ];
        for c in calls {
            let req = Request {
                id: 9,
                session: None,
                call: c.clone(),
            };
            let text = serde_json::to_string(&req).unwrap();
            assert!(text.contains(&format!("\"op\":\"{}\"", c.name())), "{text}");
            assert_eq!(parse(&text).unwrap(), req);
        }
    }

    #[test]
    fn responses() {
        let ok = Response::done(1, Ok(serde_json::json!({"a":1})));
        assert_eq!(
            serde_json::to_string(&ok).unwrap(),
            r#"{"id":1,"ok":true,"result":{"a":1}}"#
        );
        let err = Response::done(2, Err(CtlError::bad_request("no")));
        assert_eq!(
            serde_json::to_string(&err).unwrap(),
            r#"{"id":2,"ok":false,"error":{"code":"bad_request","message":"no"}}"#
        );
        let p = Response::progress(
            3,
            Progress {
                step: "s".into(),
                message: "m".into(),
            },
        );
        assert!(!p.is_final());
    }
}
