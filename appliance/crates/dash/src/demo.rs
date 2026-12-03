//! A pretend appliance, so the dashboard can be looked at without one: screenshots, the
//! screenshot milestones, trying a change on a desktop. `cakeos-attic-dash --demo`.
//!
//! It answers every call ctl knows with plausible data, keeps what is changed (settings,
//! tokens, the PIN) in memory, and walks long calls through their progress lines. The PIN is
//! `246810`. Nothing touches the machine it runs on.

use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

use cakeos_attic_ctl::{
    error::{CtlError, ErrorCode, Field},
    protocol::*,
};
use cakeos_attic_settings::{HetznerRegion, Settings, Storage};
use cakeos_attic_update::{
    Manifest,
    manifest::PackageChange,
    state::{LastAction, State as UpdateState},
};
use serde_json::json;

use crate::backend::{Answer, Backend, CallError};
use crate::fmt;

pub const PIN: &str = "246810";
const SESSION: &str = "5e55105e55105e55105e55105e55105e55105e55105e55105e55105e55105e55";
const HOST: &str = "cakeos-attic";
const RUNNING: &str =
    "/nix/store/2b3kq6l0c3a9d1z0x6y1hsv5r8fw0qmc-nixos-system-cakeos-attic-26.05.20261128.9c1e2d4";
const READY: &str =
    "/nix/store/7vx0p2m1n4c8a5w6k3j9h2g1f0d8s7qa-nixos-system-cakeos-attic-26.05.20261202.e713fda";
const PUBLIC_KEY: &str = "cakeos:3Jm9v0Y4b6pQf2s8L1kXcW7zR5nT0aHq9uE2dF4gB6M=";

/// How the pretend appliance starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// A newer appliance build is published (the default).
    UpdateReady,
    /// Running the newest build.
    Current,
}

struct Inner {
    settings: Settings,
    webhook: bool,
    tokens: Vec<TokenRecord>,
    misses: u32,
    update: UpdateState,
    running: String,
    previous: Option<String>,
}

pub struct Demo {
    inner: Mutex<Inner>,
    /// Pause in long calls, so their progress can be seen. Off for screenshots.
    pace: Duration,
}

impl Demo {
    pub fn new(scenario: Scenario, pace: Duration) -> Self {
        let mut settings = Settings {
            hostname: HOST.into(),
            storage: Storage::hetzner(HetznerRegion::Fsn1, "haiiro-attic"),
            ..Settings::default()
        };
        settings.attic.allowed_proxy = "203.0.113.7".into();
        settings.attic.public_key = PUBLIC_KEY.into();
        settings.ssh.authorized_keys = vec![
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIK2v7ZQb1c8m3yYkUj0dXy4oW8x9QpLrS5t6uVwZaBcD david@universe".into(),
        ];
        let now = fmt::now();
        let manifest = Manifest {
            schema: 1,
            rev: "e713fda5ec9fad59317d86214b1ee646a11896ea".into(),
            store_path: READY.into(),
            date: "2026-12-02T23:09:30Z".into(),
            kernel_changed: false,
            commit_url: Some(
                "https://github.com/Kex1016/cakeos/commit/e713fda5ec9fad59317d86214b1ee646a11896ea"
                    .into(),
            ),
            changed_packages: vec![
                change(
                    "attic-server",
                    "0.1.0-unstable-2026-11-14",
                    "0.1.0-unstable-2026-11-30",
                ),
                change("litestream", "0.5.17", "0.5.18"),
                change("openssl", "3.6.1", "3.6.2"),
                change("mesa", "26.3.0", "26.3.1"),
                change("cakeos-attic-dash", "0.1.0", "0.1.1"),
                PackageChange {
                    name: "sqlite-utils".into(),
                    old: None,
                    new: Some("3.39".into()),
                },
            ],
        };
        let update = UpdateState {
            last_check_at: now - 47 * 60,
            available: (scenario == Scenario::UpdateReady).then_some(manifest),
            notified_path: (scenario == Scenario::UpdateReady).then(|| READY.to_string()),
            notified_at: now - 3 * 3600,
            last_action: Some(LastAction {
                kind: "apply".into(),
                at: now - 5 * 86_400,
                store_path: RUNNING.into(),
                reboot_pending: false,
                warning: None,
                error: None,
            }),
            ..UpdateState::default()
        };
        let iso = |ago: u64| rfc3339(now - ago);
        Demo {
            inner: Mutex::new(Inner {
                settings,
                webhook: true,
                tokens: vec![
                    token("ci", TokenAccess::Push, iso(41 * 86_400), 365, false),
                    token("universe", TokenAccess::Pull, iso(20 * 86_400), 90, false),
                    token("tarot", TokenAccess::Pull, iso(200 * 86_400), 90, false),
                    token("old-ci", TokenAccess::Push, iso(400 * 86_400), 365, true),
                ],
                misses: 0,
                update,
                running: RUNNING.into(),
                previous: Some(
                    "/nix/store/m1q8z0c4x7v2b5n3l9k6j1h0g8f2d4s6-nixos-system-cakeos-attic-26.05.20261114.41b07c2"
                        .into(),
                ),
            }),
            pace,
        }
    }

    fn pause(&self, times: u32) {
        if !self.pace.is_zero() {
            sleep(self.pace * times);
        }
    }

    fn answer(
        &self,
        session: Option<String>,
        call: Call,
        progress: &mut dyn FnMut(Progress),
    ) -> Answer {
        let unlocked = session.as_deref() == Some(SESSION);
        if !call.is_public() && !unlocked {
            return Err(err(ErrorCode::Locked, "The dashboard is locked."));
        }
        let mut inner = self.inner.lock().expect("demo state");
        let now = fmt::now();
        let value = match call {
            Call::Hello => to(Hello {
                protocol: PROTOCOL_VERSION,
                version: "0.1.0".into(),
                pin_set: true,
                configured: true,
                unlocked,
                root: false,
                retry_after_secs: 0,
                idle_lock_minutes: inner.settings.ui.idle_lock_minutes,
            }),
            Call::PinUnlock(PinUnlock { pin }) => {
                drop(inner);
                self.pause(1);
                let mut inner = self.inner.lock().expect("demo state");
                if pin != PIN {
                    inner.misses += 1;
                    let retry = (inner.misses >= 3).then(|| 5u64 << (inner.misses - 3).min(6));
                    let mut e = CtlError::new(ErrorCode::PinWrong, "That PIN is not right.");
                    e.retry_after_secs = retry;
                    return Err(CallError::Ctl(e));
                }
                inner.misses = 0;
                to(Unlocked {
                    session: SESSION.into(),
                    idle_lock_minutes: inner.settings.ui.idle_lock_minutes,
                })
            }
            Call::SessionLock | Call::SessionTouch => to(Done {}),
            Call::PinChange(PinChange { current, new }) => {
                if current != PIN {
                    return Err(CallError::Ctl(CtlError::field(
                        "pin",
                        "The current PIN is not right.",
                    )));
                }
                if let Err(why) = cakeos_attic_settings::pin::check_format(&new) {
                    return Err(CallError::Ctl(CtlError::field("new", why)));
                }
                to(Done {})
            }
            Call::PinReset(_) => return Err(err(ErrorCode::Forbidden, "Only root may do that.")),
            Call::Status => to(status(&inner, now)),
            Call::SettingsGet => to(SettingsView {
                settings: inner.settings.clone(),
                secrets: SecretsPresence {
                    s3_access_key_id: true,
                    s3_secret_access_key: true,
                    token_signing_key: true,
                    discord_webhook_url: inner.webhook,
                },
                errors: Vec::new(),
            }),
            Call::SettingsApply(args) => {
                let SettingsApply {
                    settings,
                    secrets,
                    dry_run,
                } = *args;
                let mut fields = Vec::new();
                if let Err(errors) = settings.validate() {
                    fields.extend(errors.0.iter().map(|f| Field {
                        field: f.field.clone(),
                        message: f.message.clone(),
                    }));
                }
                if let Some(url) = secrets
                    .discord_webhook_url
                    .as_deref()
                    .filter(|u| !u.is_empty())
                    && let Err(why) = cakeos_attic_settings::secrets::check_discord_webhook(url)
                {
                    fields.push(Field {
                        field: "secrets.discord_webhook_url".into(),
                        message: why,
                    });
                }
                if !fields.is_empty() {
                    let mut e = CtlError::new(ErrorCode::Validation, "Some settings need fixing.");
                    e.fields = fields;
                    return Err(CallError::Ctl(e));
                }
                let mut applied = Applied {
                    dry_run,
                    ..Applied::default()
                };
                let old = &inner.settings;
                if old.storage != settings.storage || old.attic != settings.attic {
                    applied.changed.push("atticd.toml".into());
                    applied.restarted.push("atticd.service".into());
                }
                if old.network != settings.network || old.hostname != settings.hostname {
                    applied.changed.push("10-cakeos-attic.network".into());
                    applied.restarted.push("systemd-networkd.service".into());
                }
                if old.backup != settings.backup {
                    applied.changed.push("litestream.yml".into());
                    applied.restarted.push("litestream.service".into());
                }
                if *old != settings || !secrets.is_empty() {
                    applied.changed.insert(0, "settings.toml".into());
                }
                if !secrets.is_empty() {
                    applied.changed.push("secrets.env".into());
                }
                if !dry_run {
                    let key = inner.settings.attic.public_key.clone();
                    inner.settings = settings;
                    inner.settings.attic.public_key = key;
                    if let Some(url) = secrets.discord_webhook_url {
                        inner.webhook = !url.is_empty();
                    }
                }
                to(applied)
            }
            Call::StorageTest(_) => {
                drop(inner);
                self.pause(2);
                to(StorageTest {
                    ok: true,
                    message: "The bucket answered and the key may list it.".into(),
                    http_status: Some(200),
                })
            }
            Call::TokenMake(TokenMake {
                subject,
                access,
                validity_days,
            }) => {
                let record = token(&subject, access, rfc3339(now), validity_days, false);
                let made = TokenMade {
                    token: "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJkZW1vIiwiaHR0cHM6Ly9qd3QuYXR0aWMucnMvdjEiOnsiY2FjaGVzIjp7ImNha2VvcyI6eyJyIjoxfX19fQ.c2lnbmF0dXJlLWZvci10aGUtZGVtby1vbmx5LW5vdC1hLXJlYWwtdG9rZW4".into(),
                    subject,
                    access,
                    cache: inner.settings.attic.cache_name.clone(),
                    expires_at: record.expires_at.clone(),
                };
                inner.tokens.insert(0, record);
                to(made)
            }
            Call::TokenList => to(TokenList {
                tokens: inner.tokens.clone(),
                key_created_at: Some(rfc3339(now - 300 * 86_400)),
            }),
            Call::TokenRotateKey(Confirm { confirm }) => {
                if confirm != inner.settings.attic.cache_name {
                    return Err(CallError::Ctl(CtlError::field(
                        "confirm",
                        "Type the cache name exactly.",
                    )));
                }
                let mut revoked = 0;
                for t in inner.tokens.iter_mut().filter(|t| !t.revoked) {
                    t.revoked = true;
                    revoked += 1;
                }
                to(KeyRotated { revoked })
            }
            Call::CacheBootstrap(_) => to(Bootstrapped {
                cache: inner.settings.attic.cache_name.clone(),
                public_key: PUBLIC_KEY.into(),
                substituter: substituter(&inner.settings),
                created: false,
                ci_token: None,
            }),
            Call::BackupStatus => {
                let enabled = inner.settings.backup.litestream;
                drop(inner);
                self.pause(2);
                to(BackupStatus {
                    enabled,
                    unit: enabled
                        .then(|| unit("litestream.service", "active", "running", now - 5 * 86_400)),
                    local_status: Some("ok".into()),
                    local_txid: Some("00000000000a41f3".into()),
                    remote_txid: Some("00000000000a41f3".into()),
                    remote_latest: Some(rfc3339(now - 94)),
                    lag_secs: Some(94),
                    remote_error: None,
                })
            }
            Call::BackupRestore(BackupRestore { confirm, .. }) => {
                if confirm != inner.settings.attic.cache_name {
                    return Err(CallError::Ctl(CtlError::field(
                        "confirm",
                        "Type the cache name exactly.",
                    )));
                }
                drop(inner);
                for (step, message) in [
                    ("stop", "Stopping atticd and Litestream"),
                    ("download", "Downloading the backup from the bucket"),
                    ("swap", "Putting the restored database in place"),
                    ("start", "Starting atticd and Litestream again"),
                ] {
                    progress(Progress {
                        step: step.into(),
                        message: message.into(),
                    });
                    self.pause(3);
                }
                to(Restored {
                    previous_saved_to: Some(format!(
                        "/var/lib/cakeos-attic/atticd/pre-restore-{}",
                        fmt::date_time(now).replace([' ', ':'], "-")
                    )),
                    public_key: Some(PUBLIC_KEY.into()),
                    public_key_changed: false,
                })
            }
            Call::SystemGenerations => {
                let mut generations = Vec::new();
                if let Some(prev) = &inner.previous {
                    generations.push(Generation {
                        number: 11,
                        store_path: prev.clone(),
                        current: false,
                        booted: false,
                        default: false,
                    });
                }
                generations.push(Generation {
                    number: 12,
                    store_path: inner.running.clone(),
                    current: true,
                    booted: true,
                    default: true,
                });
                generations.reverse();
                to(Generations { generations })
            }
            Call::UpdateStatus => serde_json::to_value(&inner.update).unwrap_or_default(),
            Call::UpdateCheck => {
                drop(inner);
                self.pause(2);
                let mut inner = self.inner.lock().expect("demo state");
                inner.update.last_check_at = fmt::now();
                serde_json::to_value(&inner.update).unwrap_or_default()
            }
            Call::UpdateApply(UpdateMode { mode }) => {
                let Some(manifest) = inner.update.available.clone() else {
                    return Err(err(ErrorCode::NotFound, "There is no update to apply."));
                };
                drop(inner);
                let steps = [
                    ("verify", "Checking the signature against the cache's key"),
                    ("download", "Fetching the new system from the cache"),
                    ("profile", "Making it the next generation"),
                    (
                        "activate",
                        if mode == Mode::Boot {
                            "Setting it up for the next boot"
                        } else {
                            "Switching to it"
                        },
                    ),
                ];
                for (step, message) in steps {
                    progress(Progress {
                        step: step.into(),
                        message: message.into(),
                    });
                    self.pause(3);
                }
                let mut inner = self.inner.lock().expect("demo state");
                let before = std::mem::replace(&mut inner.running, manifest.store_path.clone());
                inner.previous = Some(before);
                inner.update.available = None;
                inner.update.last_action = Some(LastAction {
                    kind: "apply".into(),
                    at: fmt::now(),
                    store_path: manifest.store_path,
                    reboot_pending: mode == Mode::Boot,
                    warning: None,
                    error: None,
                });
                to(UpdateRan {
                    output: "applied: switched to the new system".into(),
                })
            }
            Call::UpdateRollback(UpdateMode { mode }) => {
                let Some(prev) = inner.previous.take() else {
                    return Err(err(ErrorCode::NotFound, "There is no older generation."));
                };
                let now_running = std::mem::replace(&mut inner.running, prev.clone());
                inner.previous = None;
                inner.update.last_action = Some(LastAction {
                    kind: "rollback".into(),
                    at: now,
                    store_path: prev,
                    reboot_pending: mode == Mode::Boot,
                    warning: None,
                    error: None,
                });
                let _ = now_running;
                drop(inner);
                progress(Progress {
                    step: "activate".into(),
                    message: "Switching to the previous generation".into(),
                });
                self.pause(3);
                to(UpdateRan {
                    output: "rolled back".into(),
                })
            }
            Call::UpdateTestDiscord => {
                if !inner.webhook {
                    return Err(err(ErrorCode::Failed, "No Discord webhook is saved."));
                }
                drop(inner);
                self.pause(1);
                to(Done {})
            }
            Call::PowerReboot | Call::PowerOff => to(Done {}),
        };
        Ok(value)
    }
}

impl Backend for Demo {
    fn call(
        &self,
        session: Option<String>,
        call: Call,
        progress: &mut dyn FnMut(Progress),
    ) -> Answer {
        self.answer(session, call, progress)
    }

    fn update_state(&self) -> UpdateState {
        self.inner.lock().expect("demo state").update.clone()
    }

    fn is_demo(&self) -> bool {
        true
    }
}

fn to<T: serde::Serialize>(value: T) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or(json!({}))
}

fn err(code: ErrorCode, message: &str) -> CallError {
    CallError::Ctl(CtlError::new(code, message))
}

fn change(name: &str, old: &str, new: &str) -> PackageChange {
    PackageChange {
        name: name.into(),
        old: Some(old.into()),
        new: Some(new.into()),
    }
}

fn rfc3339(t: u64) -> String {
    let dt = fmt::date_time(t);
    format!("{}T{}:{:02}Z", &dt[..10], &dt[11..], t % 60)
}

fn token(
    subject: &str,
    access: TokenAccess,
    issued: String,
    days: u32,
    revoked: bool,
) -> TokenRecord {
    let issued_at = fmt::parse_rfc3339(&issued).unwrap_or(0);
    let expires = issued_at + u64::from(days) * 86_400;
    TokenRecord {
        subject: subject.into(),
        access,
        cache: "cakeos".into(),
        issued_at: issued,
        expires_at: rfc3339(expires),
        revoked,
        expired: expires < fmt::now(),
    }
}

fn unit(name: &str, active: &str, sub: &str, since: u64) -> UnitState {
    UnitState {
        unit: name.into(),
        active: active.into(),
        sub: sub.into(),
        since: Some(rfc3339(since)),
    }
}

fn substituter(settings: &Settings) -> String {
    format!(
        "{}/{}",
        settings.attic.public_url.trim_end_matches('/'),
        settings.attic.cache_name
    )
}

fn status(inner: &Inner, now: u64) -> Status {
    let boot = now - 5 * 86_400 - 4 * 3600;
    Status {
        hostname: inner.settings.hostname.clone(),
        uptime_secs: now - boot,
        units: vec![
            unit("atticd.service", "active", "running", boot + 40),
            unit("litestream.service", "active", "running", boot + 42),
            unit("cakeos-attic-render.service", "active", "exited", boot + 12),
            unit(
                "cakeos-attic-firewall.service",
                "active",
                "exited",
                boot + 14,
            ),
            unit("nix-daemon.service", "active", "running", boot + 20),
        ],
        disks: vec![
            DiskUsage {
                path: "/".into(),
                total_bytes: 20 * 1024 * 1024 * 1024,
                free_bytes: 14_602_000_000,
            },
            DiskUsage {
                path: "/var/lib/cakeos-attic".into(),
                total_bytes: 20 * 1024 * 1024 * 1024,
                free_bytes: 14_602_000_000,
            },
        ],
        current_system: Some(inner.running.clone()),
        booted_system: Some(inner.running.clone()),
        reboot_needed: false,
        configured: true,
        cache_name: inner.settings.attic.cache_name.clone(),
        public_key: Some(inner.settings.attic.public_key.clone()),
        substituter: substituter(&inner.settings),
        cache: Some(CacheStats {
            objects: 18_204,
            nar_bytes: 131_940_000_000,
            stored_bytes: 44_882_408_243,
            last_push: Some(rfc3339(now - 38 * 60)),
        }),
        problems: Vec::new(),
    }
}
