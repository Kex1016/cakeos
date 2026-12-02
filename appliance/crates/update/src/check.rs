//! The periodic check: fetch the manifest, compare with the running system, alert on
//! Discord once per new update and again as a reminder, and record it all in the state file.
//! Nothing is applied here.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cakeos_attic_settings::{Secrets, Settings};

use crate::discord;
use crate::error::{Error, Result};
use crate::http::Http;
use crate::manifest::{self, Manifest};
use crate::state::State;

const DAY: u64 = 86_400;
/// A timer that fires a little early must not skip the run it is for.
const DUE_SLACK: u64 = 120;

/// What `check` needs, taken from `settings.toml` and `secrets.env`.
#[derive(Debug, Clone)]
pub struct Config {
    pub manifest_url: String,
    pub interval_hours: u32,
    pub reminder_after_days: u32,
    pub webhook: Option<String>,
    pub state_path: PathBuf,
}

impl Config {
    pub fn load(settings: &Path, secrets: &Path, state_dir: &Path) -> Result<Config> {
        let s = Settings::load_or_default(settings)?;
        let webhook = match Secrets::load_or_default(secrets) {
            Ok(sec) => sec.discord_webhook_url,
            // A secrets file we may not read (not root) only means no alerts from this run.
            Err(cakeos_attic_settings::Error::InsecurePermissions { .. }) => None,
            Err(e) => return Err(e.into()),
        };
        Ok(Config {
            manifest_url: s.updates.manifest_url,
            interval_hours: s.updates.check_interval_hours,
            reminder_after_days: s.updates.reminder_after_days,
            webhook: webhook.filter(|w| !w.is_empty()),
            state_path: state_dir.join(crate::STATE_FILE),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    None,
    Announced,
    Reminded,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The check did not run because the interval has not passed (`--if-due`).
    pub skipped: bool,
    /// A manifest that differs from the running system.
    pub update: Option<Manifest>,
    pub alert: Alert,
    /// Discord could not be reached; the alert will be retried next run.
    pub notify_error: Option<String>,
}

/// Is a run due? `last` and `now` are Unix seconds.
pub fn is_due(last: u64, now: u64, interval_hours: u32) -> bool {
    last == 0 || last > now || now - last + DUE_SLACK >= u64::from(interval_hours) * 3_600
}

/// What to alert about, given what was announced before. Pure.
pub fn decide(m: &Manifest, current: &str, st: &State, reminder_days: u32, now: u64) -> Alert {
    if m.store_path == current {
        return Alert::None;
    }
    if st.notified_path.as_deref() != Some(m.store_path.as_str()) {
        return Alert::Announced;
    }
    if reminder_days > 0 {
        let since = st.notified_at.max(st.reminded_at);
        if now.saturating_sub(since) >= u64::from(reminder_days) * DAY {
            return Alert::Reminded;
        }
    }
    Alert::None
}

/// Run one check. `current` is the running system's store path. `force` ignores the
/// interval. Returns `Err` only when the manifest could not be fetched or read (also
/// recorded in the state file); a Discord failure is in the outcome.
pub fn run(
    http: &dyn Http,
    cfg: &Config,
    current: &str,
    now: u64,
    force: bool,
    sleep: &dyn Fn(Duration),
) -> Result<Outcome> {
    let mut st = State::load(&cfg.state_path);
    if !force && !is_due(st.last_check_at, now, cfg.interval_hours) {
        return Ok(Outcome {
            skipped: true,
            update: st.available.clone(),
            alert: Alert::None,
            notify_error: None,
        });
    }
    st.last_check_at = now;

    let fetched = http
        .get(&cfg.manifest_url, manifest::MAX_BYTES)
        .and_then(|b| Manifest::parse(&b));
    let m = match fetched {
        Ok(m) => m,
        Err(e) => {
            st.last_error = Some(e.to_string());
            st.save(&cfg.state_path)?;
            return Err(e);
        }
    };
    st.last_error = None;

    let alert = decide(&m, current, &st, cfg.reminder_after_days, now);
    let mut notify_error = None;
    let mut sent = Alert::None;
    if alert != Alert::None
        && let Some(url) = &cfg.webhook
    {
        let msg = match alert {
            Alert::Reminded => discord::reminder(&m, now.saturating_sub(st.notified_at) / DAY),
            _ => discord::update_available(&m),
        };
        match discord::send(http, url, &msg, sleep) {
            Ok(()) => {
                sent = alert;
                if alert == Alert::Announced {
                    st.notified_path = Some(m.store_path.clone());
                    st.notified_at = now;
                    st.reminded_at = 0;
                } else {
                    st.reminded_at = now;
                }
            }
            Err(e) => notify_error = Some(e.to_string()),
        }
    }

    if m.store_path == current {
        st.available = None;
    } else {
        st.available = Some(m.clone());
    }
    st.save(&cfg.state_path)?;
    Ok(Outcome {
        skipped: false,
        update: st.available,
        alert: sent,
        notify_error,
    })
}

/// Post the test message ("Send test" in setup and the dashboard).
pub fn send_test(http: &dyn Http, url: &str, sleep: &dyn Fn(Duration)) -> Result<()> {
    cakeos_attic_settings::secrets::check_discord_webhook(url).map_err(Error::Discord)?;
    discord::send(http, url, &discord::test_message(), sleep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::tests::Fake;
    use crate::http::Posted;
    use crate::manifest::tests::{PATH_A, PATH_B, sample};

    const HOOK: &str = "https://discord.com/api/webhooks/123/token";
    const T0: u64 = 1_800_000_000;

    fn cfg(dir: &Path) -> Config {
        Config {
            manifest_url: "https://example.invalid/appliance.json".into(),
            interval_hours: 6,
            reminder_after_days: 7,
            webhook: Some(HOOK.into()),
            state_path: dir.join("update-state.json"),
        }
    }

    fn fake_with(m: &Manifest) -> Fake {
        let f = Fake::new();
        *f.get_body.borrow_mut() = Ok(serde_json::to_vec(m).unwrap());
        f
    }

    fn run_at(f: &Fake, c: &Config, current: &str, now: u64) -> Outcome {
        run(f, c, current, now, false, &|_| {}).unwrap()
    }

    #[test]
    fn decide_cases() {
        let m = sample(PATH_B);
        let mut st = State::default();
        assert_eq!(decide(&m, PATH_B, &st, 7, T0), Alert::None);
        assert_eq!(decide(&m, PATH_A, &st, 7, T0), Alert::Announced);
        st.notified_path = Some(PATH_B.into());
        st.notified_at = T0;
        assert_eq!(decide(&m, PATH_A, &st, 7, T0 + 7 * DAY - 1), Alert::None);
        assert_eq!(decide(&m, PATH_A, &st, 7, T0 + 7 * DAY), Alert::Reminded);
        assert_eq!(decide(&m, PATH_A, &st, 0, T0 + 99 * DAY), Alert::None);
        st.reminded_at = T0 + 7 * DAY;
        assert_eq!(decide(&m, PATH_A, &st, 7, T0 + 13 * DAY), Alert::None);
        assert_eq!(decide(&m, PATH_A, &st, 7, T0 + 14 * DAY), Alert::Reminded);
        // A different update than the one announced is announced.
        st.notified_path =
            Some("/nix/store/cccccccccccccccccccccccccccccccc-nixos-system-x".into());
        assert_eq!(decide(&m, PATH_A, &st, 7, T0), Alert::Announced);
    }

    #[test]
    fn interval() {
        assert!(is_due(0, T0, 6));
        assert!(!is_due(T0, T0 + 3_600, 6));
        assert!(is_due(T0, T0 + 6 * 3_600 - 100, 6)); // timer a bit early
        assert!(is_due(T0 + 50, T0, 6)); // clock went backwards
    }

    #[test]
    fn announces_once_then_reminds() {
        let dir = tempfile::tempdir().unwrap();
        let c = cfg(dir.path());
        let m = sample(PATH_B);
        let f = fake_with(&m);

        let o = run_at(&f, &c, PATH_A, T0);
        assert_eq!(o.alert, Alert::Announced);
        assert_eq!(o.update.as_ref(), Some(&m));
        assert_eq!(f.posts.borrow().len(), 1);
        assert_eq!(f.posts.borrow()[0].0, HOOK);

        // Same update, a later run: quiet, but the dashboard still sees it.
        let o = run_at(&f, &c, PATH_A, T0 + 6 * 3_600);
        assert_eq!(o.alert, Alert::None);
        assert!(o.update.is_some());
        assert_eq!(f.posts.borrow().len(), 1);

        // Seven days on: one reminder, then quiet again.
        let o = run_at(&f, &c, PATH_A, T0 + 7 * DAY);
        assert_eq!(o.alert, Alert::Reminded);
        assert_eq!(run_at(&f, &c, PATH_A, T0 + 8 * DAY).alert, Alert::None);
        assert_eq!(f.posts.borrow().len(), 2);

        // Applied: nothing available any more, no alert.
        let o = run_at(&f, &c, PATH_B, T0 + 9 * DAY);
        assert_eq!((o.alert, o.update), (Alert::None, None));
        assert_eq!(State::load(&c.state_path).available, None);
    }

    #[test]
    fn interval_skips_unless_forced() {
        let dir = tempfile::tempdir().unwrap();
        let c = cfg(dir.path());
        let f = fake_with(&sample(PATH_B));
        run_at(&f, &c, PATH_A, T0);
        let o = run_at(&f, &c, PATH_A, T0 + 60);
        assert!(o.skipped && o.update.is_some());
        assert!(!run(&f, &c, PATH_A, T0 + 60, true, &|_| {}).unwrap().skipped);
    }

    #[test]
    fn failed_discord_is_retried_next_run() {
        let dir = tempfile::tempdir().unwrap();
        let c = cfg(dir.path());
        let f = fake_with(&sample(PATH_B));
        *f.replies.borrow_mut() = vec![Posted {
            status: 500,
            retry_after: None,
        }];
        let o = run_at(&f, &c, PATH_A, T0);
        assert_eq!(o.alert, Alert::None);
        assert!(o.notify_error.unwrap().contains("500"));
        assert!(o.update.is_some());
        let o = run_at(&f, &c, PATH_A, T0 + 6 * 3_600);
        assert_eq!(o.alert, Alert::Announced);
    }

    #[test]
    fn no_webhook_means_no_posts_and_no_announcement_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = cfg(dir.path());
        c.webhook = None;
        let f = fake_with(&sample(PATH_B));
        let o = run_at(&f, &c, PATH_A, T0);
        assert_eq!(o.alert, Alert::None);
        assert!(f.posts.borrow().is_empty());
        assert!(o.update.is_some());
        // Adding a webhook later still gets the alert for the pending update.
        c.webhook = Some(HOOK.into());
        assert_eq!(
            run_at(&f, &c, PATH_A, T0 + 6 * 3_600).alert,
            Alert::Announced
        );
    }

    #[test]
    fn fetch_failure_is_recorded_and_returned() {
        let dir = tempfile::tempdir().unwrap();
        let c = cfg(dir.path());
        let f = Fake::new(); // get fails
        assert!(run(&f, &c, PATH_A, T0, false, &|_| {}).is_err());
        let st = State::load(&c.state_path);
        assert_eq!(st.last_error.as_deref(), Some("no manifest"));
        assert_eq!(st.last_check_at, T0);
        // A bad manifest is a failure too, not an update.
        *f.get_body.borrow_mut() = Ok(b"{}".to_vec());
        assert!(run(&f, &c, PATH_A, T0 + 3 * 3_600 + 1, true, &|_| {}).is_err());
    }

    #[test]
    fn test_message_checks_the_url_shape() {
        let f = Fake::new();
        assert!(send_test(&f, "http://example.com/x", &|_| {}).is_err());
        assert!(f.posts.borrow().is_empty());
        send_test(&f, HOOK, &|_| {}).unwrap();
        assert_eq!(f.posts.borrow().len(), 1);
    }
}
