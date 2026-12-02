//! The PIN gate and the sessions it opens.
//!
//! * [`PinGuard`] checks a PIN against `pin.hash` and slows down guessing: after
//!   [`FREE_TRIES`] wrong PINs in a row every further miss locks checking for a delay that
//!   doubles each time (5 s, 10 s, 20 s, … up to [`MAX_DELAY_SECS`]). The counter is kept
//!   on disk (`ctl/pin-guard.json`, 0600), so rebooting the VM does not reset it. While
//!   locked, a try is refused without being checked.
//! * [`Sessions`] are what a correct PIN buys: a random 256-bit token, tied to the Unix
//!   user that unlocked it, that ends after `ui.idle_lock_minutes` without use.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use cakeos_attic_settings::{Error as SettingsError, fsio, pin};

use crate::error::{CtlError, ErrorCode};

pub const FREE_TRIES: u32 = 3;
pub const FIRST_DELAY_SECS: u64 = 5;
pub const MAX_DELAY_SECS: u64 = 15 * 60;
/// More sessions than this and the least recently used one is dropped.
pub const MAX_SESSIONS: usize = 8;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct GuardState {
    /// Wrong PINs since the last right one.
    failures: u32,
    /// Unix seconds before which no PIN is checked.
    locked_until: u64,
}

pub struct PinGuard {
    pin_path: PathBuf,
    state_path: PathBuf,
    state: GuardState,
}

/// The delay after the `failures`-th wrong PIN in a row.
pub fn delay_after(failures: u32) -> u64 {
    if failures < FREE_TRIES {
        return 0;
    }
    let doublings = (failures - FREE_TRIES).min(20);
    (FIRST_DELAY_SECS << doublings).min(MAX_DELAY_SECS)
}

impl PinGuard {
    /// `state_path` is ctl's counter file. A missing file is a clean slate; a damaged
    /// one counts as [`FREE_TRIES`] misses, so tampering with it cannot buy free guesses.
    pub fn load(pin_path: &Path, state_path: &Path) -> PinGuard {
        let state = match std::fs::read(state_path) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or(GuardState {
                failures: FREE_TRIES,
                locked_until: 0,
            }),
            Err(_) => GuardState::default(),
        };
        PinGuard {
            pin_path: pin_path.to_path_buf(),
            state_path: state_path.to_path_buf(),
            state,
        }
    }

    pub fn is_set(&self) -> bool {
        pin::is_set(&self.pin_path)
    }

    /// Seconds until the next try is checked (0 = now).
    pub fn retry_after(&self, now: u64) -> u64 {
        self.state.locked_until.saturating_sub(now)
    }

    pub fn failures(&self) -> u32 {
        self.state.failures
    }

    /// Check `attempt`. Every outcome other than `Ok` is a [`CtlError`] the client can
    /// show: `pin_wrong` (with the new delay), `pin_throttled`, `pin_not_set`, or `failed`.
    pub fn check(&mut self, attempt: &str, now: u64) -> Result<(), CtlError> {
        let wait = self.retry_after(now);
        if wait > 0 {
            let mut e = CtlError::new(
                ErrorCode::PinThrottled,
                format!("Too many wrong PINs. Try again in {}.", human_secs(wait)),
            );
            e.retry_after_secs = Some(wait);
            return Err(e);
        }
        // A malformed attempt is a miss like any other, without spending a hash on it.
        let right = if pin::check_format(attempt).is_ok() {
            match pin::verify(&self.pin_path, attempt) {
                Ok(v) => v,
                Err(SettingsError::PinNotSet(p)) => return Err(SettingsError::PinNotSet(p).into()),
                Err(e) => {
                    return Err(CtlError::failed(format!("The PIN cannot be checked: {e}")));
                }
            }
        } else {
            false
        };
        if right {
            if self.state != GuardState::default() {
                self.state = GuardState::default();
                self.save();
            }
            return Ok(());
        }
        self.state.failures = self.state.failures.saturating_add(1);
        let delay = delay_after(self.state.failures);
        self.state.locked_until = now + delay;
        self.save();
        let mut e = CtlError::new(
            ErrorCode::PinWrong,
            if delay > 0 {
                format!("Wrong PIN. Try again in {}.", human_secs(delay))
            } else {
                "Wrong PIN.".to_string()
            },
        );
        if delay > 0 {
            e.retry_after_secs = Some(delay);
        }
        Err(e)
    }

    /// Forget the misses (after `pin reset`).
    pub fn clear(&mut self) {
        self.state = GuardState::default();
        self.save();
    }

    fn save(&self) {
        if let Some(dir) = self.state_path.parent() {
            let _ = crate::config::ensure_private_dir(dir);
        }
        if let Ok(text) = serde_json::to_vec(&self.state) {
            // If this fails the counter lives on in memory; the next save retries.
            let _ = fsio::atomic_write(&self.state_path, &text, 0o600);
        }
    }
}

pub fn human_secs(s: u64) -> String {
    match s {
        0..=1 => "a second".to_string(),
        2..=59 => format!("{s} seconds"),
        60..=119 => "a minute".to_string(),
        _ => format!("{} minutes", s.div_ceil(60)),
    }
}

struct Session {
    uid: u32,
    last_used: Instant,
}

pub struct Sessions {
    map: HashMap<String, Session>,
}

impl Default for Sessions {
    fn default() -> Self {
        Self::new()
    }
}

impl Sessions {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    /// Open a session for `uid`. Returns its token (64 hex characters).
    pub fn open(&mut self, uid: u32, now: Instant) -> Result<String, CtlError> {
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw)
            .map_err(|e| CtlError::failed(format!("no randomness for a session: {e}")))?;
        let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        if self.map.len() >= MAX_SESSIONS {
            if let Some(oldest) = self
                .map
                .iter()
                .min_by_key(|(_, s)| s.last_used)
                .map(|(k, _)| k.clone())
            {
                self.map.remove(&oldest);
            }
        }
        self.map.insert(
            token.clone(),
            Session {
                uid,
                last_used: now,
            },
        );
        Ok(token)
    }

    /// Whether `token` is a live session of `uid`; a valid use counts as activity.
    pub fn check(&mut self, token: &str, uid: u32, idle: Duration, now: Instant) -> bool {
        let Some(s) = self.map.get_mut(token) else {
            return false;
        };
        if now.saturating_duration_since(s.last_used) > idle {
            self.map.remove(token);
            return false;
        }
        if s.uid != uid {
            return false;
        }
        s.last_used = now;
        true
    }

    pub fn close(&mut self, token: &str, uid: u32) {
        if self
            .map
            .get(token)
            .is_some_and(|s| s.uid == uid || uid == 0)
        {
            self.map.remove(token);
        }
    }

    /// Close every session except `keep`.
    pub fn close_all_but(&mut self, keep: Option<&str>) {
        self.map.retain(|k, _| Some(k.as_str()) == keep);
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(dir: &Path) -> PinGuard {
        PinGuard::load(&dir.join("pin.hash"), &dir.join("ctl/pin-guard.json"))
    }

    #[test]
    fn delays_grow_and_cap() {
        assert_eq!(delay_after(1), 0);
        assert_eq!(delay_after(2), 0);
        assert_eq!(delay_after(3), 5);
        assert_eq!(delay_after(4), 10);
        assert_eq!(delay_after(5), 20);
        assert_eq!(delay_after(12), MAX_DELAY_SECS);
        assert_eq!(delay_after(u32::MAX), MAX_DELAY_SECS);
    }

    #[test]
    fn wrong_pins_are_throttled_and_remembered() {
        let dir = tempfile::tempdir().unwrap();
        pin::set(&dir.path().join("pin.hash"), "482913").unwrap();
        let mut g = guard(dir.path());
        let t = 1_000_000;
        assert!(g.check("482913", t).is_ok());

        for _ in 0..2 {
            let e = g.check("000000", t).unwrap_err();
            assert_eq!(e.code, ErrorCode::PinWrong);
            assert_eq!(e.retry_after_secs, None);
        }
        let e = g.check("12", t).unwrap_err(); // malformed counts too
        assert_eq!(e.code, ErrorCode::PinWrong);
        assert_eq!(e.retry_after_secs, Some(5));

        // Even the right PIN is not checked while locked.
        let e = g.check("482913", t + 4).unwrap_err();
        assert_eq!(e.code, ErrorCode::PinThrottled);
        assert_eq!(e.retry_after_secs, Some(1));

        // The counter survives a restart (a reboot of the VM).
        let mut g = guard(dir.path());
        assert_eq!(g.failures(), 3);
        let e = g.check("000000", t + 5).unwrap_err();
        assert_eq!(e.retry_after_secs, Some(10));
        let state = dir.path().join("ctl/pin-guard.json");
        use std::os::unix::fs::MetadataExt;
        assert_eq!(std::fs::metadata(&state).unwrap().mode() & 0o777, 0o600);
        assert_eq!(
            std::fs::metadata(state.parent().unwrap()).unwrap().mode() & 0o777,
            0o700
        );

        assert!(g.check("482913", t + 15).is_ok());
        assert_eq!(g.failures(), 0);
        assert_eq!(guard(dir.path()).failures(), 0);
    }

    #[test]
    fn a_damaged_counter_is_not_a_clean_slate() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("ctl")).unwrap();
        std::fs::write(dir.path().join("ctl/pin-guard.json"), "{").unwrap();
        assert_eq!(guard(dir.path()).failures(), FREE_TRIES);
    }

    #[test]
    fn no_pin_set() {
        let dir = tempfile::tempdir().unwrap();
        let mut g = guard(dir.path());
        assert!(!g.is_set());
        assert_eq!(g.check("123456", 1).unwrap_err().code, ErrorCode::PinNotSet);
    }

    #[test]
    fn sessions_expire_and_belong_to_one_user() {
        let mut s = Sessions::new();
        let t0 = Instant::now();
        let idle = Duration::from_secs(300);
        let a = s.open(1000, t0).unwrap();
        assert_eq!(a.len(), 64);
        assert!(s.check(&a, 1000, idle, t0 + Duration::from_secs(200)));
        // Activity moved the deadline.
        assert!(s.check(&a, 1000, idle, t0 + Duration::from_secs(450)));
        assert!(!s.check(&a, 1001, idle, t0 + Duration::from_secs(451)));
        assert!(!s.check(&a, 1000, idle, t0 + Duration::from_secs(800)));
        assert!(!s.check(&a, 1000, idle, t0 + Duration::from_secs(801)));
        assert!(s.is_empty());

        let b = s.open(1000, t0).unwrap();
        s.close(&b, 1001);
        assert_eq!(s.len(), 1);
        s.close(&b, 1000);
        assert!(s.is_empty());

        let keep = s.open(1, t0).unwrap();
        for _ in 0..MAX_SESSIONS + 3 {
            s.open(2, t0 + Duration::from_secs(1)).unwrap();
        }
        assert_eq!(s.len(), MAX_SESSIONS);
        assert!(!s.check(&keep, 1, idle, t0 + Duration::from_secs(2)));
        s.close_all_but(None);
        assert!(s.is_empty());
    }
}
