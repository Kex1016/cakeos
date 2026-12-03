//! The daemon: accept connections on the socket, check who is calling, run the call.
//!
//! * The listening socket comes from systemd (`cakeos-attic-ctl.socket`, fd 3) or, when
//!   started by hand, is bound at [`Config::socket`] with mode 0660 and group
//!   [`Config::group`].
//! * Every connection's peer is read with `SO_PEERCRED`. A peer that is neither root nor
//!   in the group is refused even if the socket's mode were wrong.
//! * One thread per connection (at most [`MAX_CONNECTIONS`]). Calls that change the
//!   machine take one lock, so they never overlap; a second one gets `busy` at once.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use cakeos_attic_settings::{Secrets, Settings, pin};

use crate::auth::{PinGuard, Sessions};
use crate::config::Config;
use crate::error::{CtlError, CtlResult, ErrorCode, Field};
use crate::protocol::{
    Call, Done, Hello, MAX_LINE, PROTOCOL_VERSION, Progress, Request, Response, SecretsPresence,
    SettingsView, TokenAccess, Unlocked,
};
use crate::{apply, backup, cache, check, status, storage, system, time, tokens, update};

pub const MAX_CONNECTIONS: usize = 16;
/// A connection with no request for this long is closed.
const IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

/// Who is on the other end of a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    pub uid: u32,
    pub gid: u32,
    pub pid: i32,
}

struct Shared {
    guard: PinGuard,
    sessions: Sessions,
}

pub struct Daemon {
    cfg: Config,
    shared: Mutex<Shared>,
    exclusive: Mutex<()>,
    connections: AtomicUsize,
}

/// Take the socket systemd passed (`true`: ours to keep), or bind our own (`false`).
pub fn listener(cfg: &Config) -> std::io::Result<(UnixListener, bool)> {
    let mut fds = listenfd::ListenFd::from_env();
    if let Ok(Some(l)) = fds.take_unix_listener(0) {
        return Ok((l, true));
    }
    bind(cfg).map(|l| (l, false))
}

fn bind(cfg: &Config) -> std::io::Result<UnixListener> {
    let path = &cfg.socket;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Remove a stale socket from an earlier run, but never anything else.
    if let Ok(m) = std::fs::symlink_metadata(path) {
        if m.file_type().is_socket() {
            std::fs::remove_file(path)?;
        } else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("{} exists and is not a socket", path.display()),
            ));
        }
    }
    let l = UnixListener::bind(path)?;
    match group_gid(cfg) {
        Some(gid) => {
            std::os::unix::fs::chown(path, Some(0), Some(gid))?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o660))?;
        }
        None => {
            eprintln!(
                "cakeos-attic-ctl: group {} does not exist; the socket is root only",
                cfg.group
            );
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        }
    }
    Ok(l)
}

/// The gid of [`Config::group`] from the group file.
pub fn group_gid(cfg: &Config) -> Option<u32> {
    group_entry(&std::fs::read_to_string(&cfg.group_file).ok()?, &cfg.group).map(|(g, _)| g)
}

fn group_entry(text: &str, name: &str) -> Option<(u32, Vec<String>)> {
    text.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() >= 4 && f[0] == name).then(|| {
            let gid = f[2].parse().ok()?;
            let members = f[3]
                .split(',')
                .filter(|m| !m.is_empty())
                .map(str::to_string)
                .collect();
            Some((gid, members))
        })?
    })
}

/// Root, or a member of the group (primary or supplementary).
pub fn peer_allowed(cfg: &Config, peer: Peer) -> bool {
    if peer.uid == 0 {
        return true;
    }
    let Some((gid, members)) = std::fs::read_to_string(&cfg.group_file)
        .ok()
        .and_then(|t| group_entry(&t, &cfg.group))
    else {
        return false;
    };
    if peer.gid == gid {
        return true;
    }
    let Ok(passwd) = std::fs::read_to_string(&cfg.passwd_file) else {
        return false;
    };
    passwd.lines().any(|l| {
        let f: Vec<&str> = l.split(':').collect();
        f.len() >= 4
            && f[2].parse::<u32>().ok() == Some(peer.uid)
            && (members.iter().any(|m| m == f[0]) || f[3].parse::<u32>().ok() == Some(gid))
    })
}

fn to_value<T: Serialize>(v: T) -> CtlResult<Value> {
    serde_json::to_value(v).map_err(|e| CtlError::failed(e.to_string()))
}

impl Daemon {
    pub fn new(cfg: Config) -> Arc<Daemon> {
        let guard = PinGuard::load(&cfg.pin_path(), &cfg.ctl_dir().join("pin-guard.json"));
        Arc::new(Daemon {
            cfg,
            shared: Mutex::new(Shared {
                guard,
                sessions: Sessions::new(),
            }),
            exclusive: Mutex::new(()),
            connections: AtomicUsize::new(0),
        })
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    fn shared(&self) -> MutexGuard<'_, Shared> {
        // A panic in another connection must not lock everyone out.
        self.shared.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Accept connections until the listener fails.
    pub fn run(self: Arc<Self>, listener: UnixListener) -> std::io::Result<()> {
        for conn in listener.incoming() {
            let stream = match conn {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("cakeos-attic-ctl: accept: {e}");
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
            };
            if self.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                self.connections.fetch_sub(1, Ordering::SeqCst);
                let mut s = stream;
                let _ = write_line(
                    &mut s,
                    &Response::done(
                        0,
                        Err(CtlError::new(ErrorCode::Busy, "Too many connections.")),
                    ),
                );
                continue;
            }
            let me = Arc::clone(&self);
            std::thread::spawn(move || {
                me.connection(stream);
                me.connections.fetch_sub(1, Ordering::SeqCst);
            });
        }
        Ok(())
    }

    fn connection(&self, stream: UnixStream) {
        let peer = match rustix::net::sockopt::socket_peercred(&stream) {
            Ok(c) => Peer {
                uid: c.uid.as_raw(),
                gid: c.gid.as_raw(),
                pid: c.pid.as_raw_nonzero().get(),
            },
            Err(_) => return,
        };
        let mut writer = stream;
        if !peer_allowed(&self.cfg, peer) {
            eprintln!(
                "cakeos-attic-ctl: refused uid {} (pid {}): not in group {}",
                peer.uid, peer.pid, self.cfg.group
            );
            let _ = write_line(
                &mut writer,
                &Response::done(
                    0,
                    Err(CtlError::new(
                        ErrorCode::Forbidden,
                        format!("Only root and the {} group may use this.", self.cfg.group),
                    )),
                ),
            );
            return;
        }
        let _ = writer.set_read_timeout(Some(IDLE_TIMEOUT));
        let _ = writer.set_write_timeout(Some(WRITE_TIMEOUT));
        let Ok(read_half) = writer.try_clone() else {
            return;
        };
        let mut reader = BufReader::new(read_half);
        loop {
            let mut buf = Vec::new();
            let n = match (&mut reader)
                .take(MAX_LINE as u64 + 1)
                .read_until(b'\n', &mut buf)
            {
                Ok(n) => n,
                Err(_) => return,
            };
            if n == 0 {
                return;
            }
            if buf.last() != Some(&b'\n') {
                let _ = write_line(
                    &mut writer,
                    &Response::done(0, Err(CtlError::bad_request("The request is too long."))),
                );
                return;
            }
            let req: Request = match serde_json::from_slice(&buf) {
                Ok(r) => r,
                Err(e) => {
                    let id = serde_json::from_slice::<Value>(&buf)
                        .ok()
                        .and_then(|v| v.get("id").and_then(Value::as_u64))
                        .unwrap_or(0);
                    let r = Response::done(
                        id,
                        Err(CtlError::bad_request(format!("Malformed request: {e}"))),
                    );
                    if write_line(&mut writer, &r).is_err() {
                        return;
                    }
                    continue;
                }
            };
            let id = req.id;
            let mut broken = false;
            let result = self.handle(peer, req, &mut |p| {
                if !broken && write_line(&mut writer, &Response::progress(id, p)).is_err() {
                    broken = true;
                }
            });
            if broken || write_line(&mut writer, &Response::done(id, result)).is_err() {
                return;
            }
        }
    }

    fn idle(&self) -> Duration {
        let minutes = Settings::load_or_default(&self.cfg.settings_path())
            .map(|s| s.ui.idle_lock_minutes)
            .unwrap_or(cakeos_attic_settings::schema::DEFAULT_IDLE_LOCK_MINUTES)
            .clamp(1, 240);
        Duration::from_secs(u64::from(minutes) * 60)
    }

    fn session_ok(&self, peer: Peer, session: Option<&str>) -> bool {
        let Some(token) = session.filter(|t| check::session_token(t)) else {
            return false;
        };
        let idle = self.idle();
        self.shared()
            .sessions
            .check(token, peer.uid, idle, Instant::now())
    }

    /// Authorise and run one request. `progress` receives progress lines.
    pub fn handle(
        &self,
        peer: Peer,
        req: Request,
        progress: &mut dyn FnMut(Progress),
    ) -> CtlResult<Value> {
        let op = req.call.name();
        let root = peer.uid == 0;
        let result = self.authorise_and_run(peer, root, req, progress);
        match &result {
            Ok(_) => eprintln!("cakeos-attic-ctl: {op} by uid {}: ok", peer.uid),
            Err(e) => eprintln!("cakeos-attic-ctl: {op} by uid {}: {:?}", peer.uid, e.code),
        }
        result
    }

    fn authorise_and_run(
        &self,
        peer: Peer,
        root: bool,
        req: Request,
        progress: &mut dyn FnMut(Progress),
    ) -> CtlResult<Value> {
        if req.call.is_root_only() && !root {
            return Err(CtlError::new(
                ErrorCode::Forbidden,
                "Only root may do this.",
            ));
        }
        let bypass = root && self.cfg.root_bypass;
        if !req.call.is_public() && !bypass && !self.session_ok(peer, req.session.as_deref()) {
            return Err(CtlError::new(
                ErrorCode::Locked,
                "The dashboard is locked. Enter the PIN.",
            ));
        }
        let _exclusive = if req.call.is_exclusive() {
            match self.exclusive.try_lock() {
                Ok(g) => Some(g),
                Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
                Err(TryLockError::WouldBlock) => {
                    return Err(CtlError::new(
                        ErrorCode::Busy,
                        "Another change is still running. Try again when it has finished.",
                    ));
                }
            }
        } else {
            None
        };
        self.run_call(peer, bypass, req, progress)
    }

    fn run_call(
        &self,
        peer: Peer,
        bypass: bool,
        req: Request,
        progress: &mut dyn FnMut(Progress),
    ) -> CtlResult<Value> {
        let cfg = &self.cfg;
        match req.call {
            Call::Hello => {
                let unlocked = bypass || self.session_ok(peer, req.session.as_deref());
                let settings = Settings::load_or_default(&cfg.settings_path()).unwrap_or_default();
                let sh = self.shared();
                to_value(Hello {
                    protocol: PROTOCOL_VERSION,
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    pin_set: sh.guard.is_set(),
                    configured: status::configured(cfg, &settings),
                    unlocked,
                    root: peer.uid == 0,
                    retry_after_secs: sh.guard.retry_after(time::now()),
                    idle_lock_minutes: settings.ui.idle_lock_minutes,
                })
            }
            Call::PinUnlock(a) => {
                let idle = self.idle();
                let mut sh = self.shared();
                sh.guard.check(&a.pin, time::now())?;
                let session = sh.sessions.open(peer.uid, Instant::now())?;
                to_value(Unlocked {
                    session,
                    idle_lock_minutes: (idle.as_secs() / 60) as u32,
                })
            }
            Call::SessionLock => {
                if let Some(t) = req.session.as_deref() {
                    self.shared().sessions.close(t, peer.uid);
                }
                to_value(Done {})
            }
            Call::SessionTouch => to_value(Done {}),
            Call::PinChange(a) => {
                pin::check_format(&a.new).map_err(|m| CtlError::field("new", m))?;
                let mut sh = self.shared();
                sh.guard.check(&a.current, time::now())?;
                pin::set(&cfg.pin_path(), &a.new)?;
                sh.sessions.close_all_but(req.session.as_deref());
                to_value(Done {})
            }
            Call::PinReset(a) => {
                pin::check_format(&a.pin).map_err(|m| CtlError::field("pin", m))?;
                let mut sh = self.shared();
                pin::set(&cfg.pin_path(), &a.pin)?;
                sh.guard.clear();
                sh.sessions.close_all_but(None);
                to_value(Done {})
            }
            Call::Status => to_value(status::status(cfg)),
            Call::SettingsGet => to_value(settings_view(cfg)),
            Call::SettingsApply(a) => to_value(apply::apply(cfg, *a, progress)?),
            Call::StorageTest(a) => to_value(storage::test(cfg, &a)?),
            Call::TokenMake(a) => {
                // Updates are trusted because the cache signed them, and the cache signs
                // whatever a push token uploads: a push token is root on this appliance.
                // Only root (SSH, or setup's CI token) makes them, never the dashboard.
                if a.access == TokenAccess::Push && peer.uid != 0 {
                    return Err(CtlError::new(
                        ErrorCode::Forbidden,
                        "Push tokens can only be made over SSH as root (cakeos-attic-ctl token make --push): a push token can publish updates this appliance installs.",
                    ));
                }
                check::token_subject(&a.subject)?;
                check::validity_days(a.validity_days)?;
                let s = Settings::load_or_default(&cfg.settings_path())?;
                to_value(tokens::make(cfg, &s, &a)?)
            }
            Call::TokenList => to_value(tokens::list(cfg)),
            Call::TokenRotateKey(a) => {
                let s = Settings::load_or_default(&cfg.settings_path())?;
                to_value(tokens::rotate_key(cfg, &s, &a.confirm)?)
            }
            Call::CacheBootstrap(a) => to_value(cache::bootstrap(cfg, &a, progress)?),
            Call::BackupStatus => to_value(backup::status(cfg)?),
            Call::BackupRestore(a) => to_value(backup::restore(cfg, &a, progress)?),
            Call::SystemGenerations => to_value(system::generations(cfg)?),
            Call::UpdateStatus => update::status(cfg),
            Call::UpdateCheck => update::check_now(cfg),
            Call::UpdateApply(a) => to_value(update::apply(cfg, a.mode, progress)?),
            Call::UpdateRollback(a) => to_value(update::rollback(cfg, a.mode, progress)?),
            Call::UpdateTestDiscord => {
                update::test_discord(cfg)?;
                to_value(Done {})
            }
            Call::PowerReboot => {
                self.shared().sessions.close_all_but(None);
                system::power(cfg, "reboot")?;
                to_value(Done {})
            }
            Call::PowerOff => {
                self.shared().sessions.close_all_but(None);
                system::power(cfg, "poweroff")?;
                to_value(Done {})
            }
        }
    }
}

fn settings_view(cfg: &Config) -> SettingsView {
    let mut errors = Vec::new();
    let settings = match Settings::load_or_default(&cfg.settings_path()) {
        Ok(s) => s,
        Err(e) => {
            errors.push(Field {
                field: "settings".into(),
                message: e.to_string(),
            });
            Settings::default()
        }
    };
    if let Err(e) = settings.validate() {
        errors.extend(e.into_iter().map(|f| Field {
            field: f.field,
            message: f.message,
        }));
    }
    let secrets = match Secrets::load_or_default(&cfg.secrets_path()) {
        Ok(s) => s,
        Err(e) => {
            errors.push(Field {
                field: "secrets".into(),
                message: e.to_string(),
            });
            Secrets::default()
        }
    };
    if let Err(e) = secrets.validate_for_attic() {
        errors.extend(e.into_iter().map(|f| Field {
            field: f.field,
            message: f.message,
        }));
    }
    let set = |o: &Option<String>| o.as_deref().is_some_and(|v| !v.is_empty());
    SettingsView {
        secrets: SecretsPresence {
            s3_access_key_id: set(&secrets.s3_access_key_id),
            s3_secret_access_key: set(&secrets.s3_secret_access_key),
            token_signing_key: set(&secrets.attic_rs256_secret_base64),
            discord_webhook_url: set(&secrets.discord_webhook_url),
        },
        settings,
        errors,
    }
}

fn write_line(w: &mut UnixStream, r: &Response) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(r).map_err(std::io::Error::other)?;
    line.push(b'\n');
    w.write_all(&line)
}

/// Remove the socket file on exit. Only for a socket ctl bound itself: systemd's must stay.
pub fn cleanup(path: &Path) {
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket()) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_lines() {
        let g = "root:x:0:\nwheel:x:1:alice\ncakeos-attic:x:990:attic-kiosk,bob\n";
        assert_eq!(
            group_entry(g, "cakeos-attic"),
            Some((990, vec!["attic-kiosk".to_string(), "bob".to_string()]))
        );
        assert_eq!(group_entry(g, "root"), Some((0, vec![])));
        assert_eq!(group_entry(g, "nope"), None);
        assert_eq!(
            group_entry("cakeos-attic:x:notanumber:\n", "cakeos-attic"),
            None
        );
    }

    #[test]
    fn peers() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("group"),
            "cakeos-attic:x:990:attic-kiosk\nusers:x:100:\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("passwd"),
            "attic-kiosk:x:1000:100::/:/bin/sh\nprimary:x:1001:990::/:/bin/sh\nstranger:x:1002:100::/:/bin/sh\n",
        )
        .unwrap();
        let cfg = Config {
            group_file: dir.path().join("group"),
            passwd_file: dir.path().join("passwd"),
            ..Config::default()
        };
        let p = |uid, gid| Peer { uid, gid, pid: 1 };
        assert!(peer_allowed(&cfg, p(0, 0)));
        assert!(peer_allowed(&cfg, p(1000, 100)));
        assert!(peer_allowed(&cfg, p(1001, 990)));
        assert!(peer_allowed(&cfg, p(1002, 990))); // running with the group as its gid
        assert!(!peer_allowed(&cfg, p(1002, 100)));
        assert!(!peer_allowed(&cfg, p(4242, 4242)));
    }
}
