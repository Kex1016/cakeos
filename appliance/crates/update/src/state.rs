//! What the updater remembers between runs: `/var/lib/cakeos-attic/update-state.json`
//! (0644, nothing secret, so the dashboard can read it without asking ctl).

use std::path::Path;

use cakeos_attic_settings::fsio::atomic_write;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::manifest::Manifest;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Unix seconds of the last check that was attempted.
    pub last_check_at: u64,
    /// Why the last check failed; `None` when it worked.
    pub last_error: Option<String>,
    /// The newest manifest that differs from the running system; `None` when up to date.
    pub available: Option<Manifest>,
    /// The store path the Discord alert was last sent for, and when.
    pub notified_path: Option<String>,
    pub notified_at: u64,
    /// When the last reminder for that path went out (0 = none yet).
    pub reminded_at: u64,
    /// The last apply or rollback.
    pub last_action: Option<LastAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastAction {
    /// `"apply"` or `"rollback"`.
    pub kind: String,
    pub at: u64,
    /// The system now running (or booted next time, when `reboot_pending`).
    pub store_path: String,
    pub reboot_pending: bool,
    /// The switch happened but reported a problem (some unit failed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    /// The action failed; the system before it is still the running and boot default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl State {
    /// A missing or unreadable file is an empty state: the worst case is one repeated alert.
    pub fn load(path: &Path) -> State {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let mut text = serde_json::to_string_pretty(self).expect("state serialises");
        text.push('\n');
        atomic_write(path, text.as_bytes(), 0o644).map_err(|e| Error::io(path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::tests::{PATH_A, sample};

    #[test]
    fn round_trip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("s.json");
        assert_eq!(State::load(&p), State::default());
        let s = State {
            available: Some(sample(PATH_A)),
            notified_path: Some(PATH_A.into()),
            notified_at: 5,
            ..State::default()
        };
        s.save(&p).unwrap();
        assert_eq!(State::load(&p), s);
        std::fs::write(&p, "not json").unwrap();
        assert_eq!(State::load(&p), State::default());
    }
}
