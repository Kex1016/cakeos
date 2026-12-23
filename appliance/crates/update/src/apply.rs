//! Apply an update, or roll back. Always started by a person, never by a timer.
//!
//! Apply is: realise the store path from the substituters (nix checks the signatures against
//! the trusted keys, and `require-sigs` is passed explicitly so a loosened nix.conf cannot
//! turn that off), point the system profile at it, run `switch-to-configuration`. When the
//! kernel changed only `boot` is run and a reboot is left to the person. The store path comes
//! from the validated manifest in the state file, never from the caller, so whoever can ask
//! ctl for an apply cannot choose what runs as root.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::discord;
use crate::error::{Error, Result};
use crate::http::Http;
use crate::manifest::{self, Manifest};
use crate::state::{LastAction, State};
use crate::time;

pub const PROFILE: &str = "/nix/var/nix/profiles/system";
pub const CURRENT_SYSTEM: &str = "/run/current-system";
pub const BOOTED_SYSTEM: &str = "/run/booted-system";
/// Files that tell a different kernel from the same one.
const KERNEL_LINKS: [&str; 3] = ["kernel", "initrd", "kernel-modules"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `switch` unless the kernel changed, then `boot`.
    Auto,
    /// Switch now even if the kernel changed (the running kernel stays until reboot).
    Switch,
    /// Only make it the next boot's system ("Apply at next reboot").
    Boot,
}

/// The commands and files the apply touches; faked in tests.
pub trait System {
    /// Run `program args…`; Ok(stdout) on exit status 0, else the failure text.
    fn run(&self, program: &str, args: &[&str]) -> std::result::Result<String, String>;
    /// A small text file, or `None` when it cannot be read.
    fn read(&self, path: &str) -> Option<String>;
    /// `readlink -f`, or `None` when it does not exist.
    fn canonical(&self, path: &str) -> Option<String>;
}

pub struct Real;

impl System for Real {
    fn run(&self, program: &str, args: &[&str]) -> std::result::Result<String, String> {
        let out = Command::new(program)
            .args(args)
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = err.lines().rev().take(12).collect();
            let tail: Vec<&str> = tail.into_iter().rev().collect();
            Err(format!(
                "{program} {}: {}\n{}",
                args.join(" "),
                out.status,
                tail.join("\n")
            ))
        }
    }

    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn canonical(&self, path: &str) -> Option<String> {
        std::fs::canonicalize(path)
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub kind: &'static str,
    /// The system now active, or booted next when `reboot_pending`.
    pub store_path: String,
    pub reboot_pending: bool,
    /// The switch happened but `switch-to-configuration` reported a problem (exit 4: some
    /// units or a user activation failed). The new system is running and stays.
    pub warning: Option<String>,
}

/// Present in every appliance system (`environment.etc."cakeos-attic-appliance"`).
pub const APPLIANCE_MARKER: &str = "etc/cakeos-attic-appliance";

/// The release and nixpkgs date in a system's `nixos-version` file
/// (`26.05.20261216.23bf328`). Both are part of the signed closure, unlike the manifest.
fn nixpkgs_age(sys: &dyn System, system: &str) -> Option<(u32, u32, u32)> {
    let text = sys.read(&format!("{system}/nixos-version"))?;
    let mut parts = text.trim().split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let date = parts.next()?;
    (date.len() == 8).then_some((major, minor, date.parse().ok()?))
}

/// The booted kernel differs from the one in `new`.
pub fn kernel_differs(sys: &dyn System, new: &str) -> bool {
    KERNEL_LINKS.iter().any(|f| {
        sys.canonical(&format!("{BOOTED_SYSTEM}/{f}")) != sys.canonical(&format!("{new}/{f}"))
    })
}

fn action_for(sys: &dyn System, path: &str, mode: Mode) -> &'static str {
    match mode {
        Mode::Boot => "boot",
        Mode::Switch => "switch",
        Mode::Auto if kernel_differs(sys, path) => "boot",
        Mode::Auto => "switch",
    }
}

fn stc(sys: &dyn System, path: &str, action: &str) -> std::result::Result<String, String> {
    sys.run(&format!("{path}/bin/switch-to-configuration"), &[action])
}

/// Activate the system the profile now points at (`path`). A `switch` that fails after the
/// new system became `/run/current-system` is kept, with the failure as a warning: going
/// back half-way would leave the running system, the profile and the boot entry disagreeing,
/// which is worse than a unit that did not start.
fn activate(
    sys: &dyn System,
    path: &str,
    mode: Mode,
) -> std::result::Result<(bool, Option<String>), String> {
    let action = action_for(sys, path, mode);
    match stc(sys, path, action) {
        Ok(_) => Ok((action == "boot", None)),
        Err(e) if action == "switch" && sys.canonical(CURRENT_SYSTEM).as_deref() == Some(path) => {
            Ok((false, Some(e)))
        }
        Err(e) => Err(e),
    }
}

/// Put the profile back on `previous` and make that the boot default again.
fn undo(sys: &dyn System, previous: Option<&str>, e: String) -> Error {
    let mut msg = e;
    match sys.run("nix-env", &["-p", PROFILE, "--rollback"]) {
        Ok(_) => msg.push_str("\nThe profile was put back to the previous generation."),
        Err(u) => {
            msg.push_str(&format!(
                "\nAnd putting the previous generation back failed: {u}"
            ));
            return Error::Apply(msg);
        }
    }
    if let Some(prev) = previous {
        match stc(sys, prev, "boot") {
            Ok(_) => msg.push_str(" It is the boot default again."),
            Err(b) => msg.push_str(&format!("\nRestoring its boot entry failed: {b}")),
        }
    }
    Error::Apply(msg)
}

/// Apply `m`, which must be `expected` (the store path the caller checked). A system built
/// from an older nixpkgs than the running one is refused unless `allow_older`, so a replayed
/// old manifest cannot downgrade the appliance. On failure before the new system runs, the profile and the boot entry go back to the previous
/// system so the next boot does not land in a half-applied one.
pub fn apply(
    sys: &dyn System,
    m: &Manifest,
    expected: Option<&str>,
    mode: Mode,
    allow_older: bool,
) -> Result<Report> {
    m.validate()?;
    let path = m.store_path.as_str();
    if let Some(want) = expected
        && want != path
    {
        return Err(Error::Apply(format!(
            "the update changed since it was checked ({want} was checked, {path} is waiting); check again"
        )));
    }
    if sys.canonical(CURRENT_SYSTEM).as_deref() == Some(path) {
        return Err(Error::Apply("this update is already running".into()));
    }
    sys.run(
        "nix-store",
        &["--option", "require-sigs", "true", "--realise", path],
    )
    .map_err(|e| Error::Apply(format!("could not fetch the update: {e}")))?;
    if sys
        .canonical(&format!("{path}/bin/switch-to-configuration"))
        .is_none()
    {
        return Err(Error::Apply(format!("{path} is not a NixOS system")));
    }
    if sys
        .canonical(&format!("{path}/{APPLIANCE_MARKER}"))
        .is_none()
    {
        return Err(Error::Apply(format!(
            "{path} is not a CakeOS Attic appliance system"
        )));
    }

    if !allow_older
        && let (Some(new), Some(running)) =
            (nixpkgs_age(sys, path), nixpkgs_age(sys, CURRENT_SYSTEM))
        && new < running
    {
        return Err(Error::Apply(format!(
            "{path} is older than the running system; to install it anyway, run \
             `cakeos-attic-update apply --allow-downgrade`"
        )));
    }

    let previous = sys.canonical(PROFILE);
    sys.run("nix-env", &["-p", PROFILE, "--set", path])
        .map_err(Error::Apply)?;
    match activate(sys, path, mode) {
        Ok((reboot_pending, warning)) => Ok(Report {
            kind: "apply",
            store_path: path.to_string(),
            reboot_pending,
            warning,
        }),
        Err(e) => Err(undo(sys, previous.as_deref(), e)),
    }
}

/// Go back to the previous generation of the system profile.
pub fn rollback(sys: &dyn System, mode: Mode) -> Result<Report> {
    let before = sys.canonical(PROFILE);
    sys.run("nix-env", &["-p", PROFILE, "--rollback"])
        .map_err(|e| Error::Apply(format!("no previous generation to go back to: {e}")))?;
    let Some(path) = sys.canonical(PROFILE) else {
        return Err(Error::Apply("the system profile has no target".into()));
    };
    if Some(&path) == before.as_ref() {
        return Err(Error::Apply("there is no previous generation".into()));
    }
    if !manifest::is_system_store_path(&path) {
        return Err(Error::Apply(format!("{path} is not a system closure")));
    }
    match activate(sys, &path, mode) {
        Ok((reboot_pending, warning)) => Ok(Report {
            kind: "rollback",
            store_path: path,
            reboot_pending,
            warning,
        }),
        Err(e) => Err(undo_rollback(sys, before.as_deref(), e)),
    }
}

/// A rollback whose activation failed before the old system ran: point the profile at the
/// system it came from again (a new generation) and make that the boot default.
fn undo_rollback(sys: &dyn System, before: Option<&str>, e: String) -> Error {
    let Some(before) = before else {
        return Error::Apply(e);
    };
    let mut msg = e;
    match sys.run("nix-env", &["-p", PROFILE, "--set", before]) {
        Ok(_) => match stc(sys, before, "boot") {
            Ok(_) => msg.push_str("\nThe system it came from stays the running and boot default."),
            Err(b) => msg.push_str(&format!("\nRestoring the boot entry failed: {b}")),
        },
        Err(u) => msg.push_str(&format!("\nAnd pointing the profile back failed: {u}")),
    }
    Error::Apply(msg)
}

/// Record a finished action in the state and post the result to Discord (best effort:
/// a failed message is returned as text, never as a failed apply).
#[allow(clippy::too_many_arguments)]
pub fn record_and_notify(
    http: &dyn Http,
    state_path: &Path,
    webhook: Option<&str>,
    manifest: Option<&Manifest>,
    result: &Result<Report>,
    kind: &str,
    sleep: &dyn Fn(std::time::Duration),
) -> Option<String> {
    let mut st = State::load(state_path);
    let msg = match result {
        Ok(r) => {
            st.last_action = Some(LastAction {
                kind: r.kind.into(),
                at: time::now(),
                store_path: r.store_path.clone(),
                reboot_pending: r.reboot_pending,
                warning: r.warning.clone(),
                error: None,
            });
            if st
                .available
                .as_ref()
                .is_some_and(|a| a.store_path == r.store_path)
            {
                st.available = None;
            }
            match &r.warning {
                Some(w) => discord::applied_with_warning(r.kind, manifest, w),
                None => discord::applied(r.kind, manifest, r.reboot_pending),
            }
        }
        Err(e) => {
            st.last_action = Some(LastAction {
                kind: kind.into(),
                at: time::now(),
                store_path: manifest.map(|m| m.store_path.clone()).unwrap_or_default(),
                reboot_pending: false,
                warning: None,
                error: Some(e.to_string()),
            });
            discord::failed(kind, &e.to_string())
        }
    };
    let saved = st.save(state_path).err().map(|e| e.to_string());
    let sent = webhook
        .and_then(|url| discord::send(http, url, &msg, sleep).err())
        .map(|e| e.to_string());
    saved.or(sent)
}

/// One apply at a time: a lock file in /run holding our pid. A leftover from a crashed run
/// is recognised by its pid being gone.
pub struct Lock(PathBuf);

impl Lock {
    pub fn acquire(path: &Path) -> Result<Lock> {
        use std::io::Write;
        for _ in 0..2 {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(mut f) => {
                    let _ = write!(f, "{}", std::process::id());
                    return Ok(Lock(path.to_path_buf()));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let pid: u32 = std::fs::read_to_string(path)
                        .ok()
                        .and_then(|s| s.trim().parse().ok())
                        .unwrap_or(0);
                    if pid != 0 && Path::new(&format!("/proc/{pid}")).exists() {
                        return Err(Error::Busy(pid));
                    }
                    let _ = std::fs::remove_file(path);
                }
                Err(e) => return Err(Error::io(path, e)),
            }
        }
        Err(Error::Busy(0))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::tests::{PATH_A, PATH_B, sample};
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct FakeSys {
        calls: RefCell<Vec<String>>,
        links: RefCell<HashMap<String, String>>,
        fail: RefCell<Option<&'static str>>,
        /// What the profile points to after `nix-env --rollback`.
        rollback_to: RefCell<Option<String>>,
        files: RefCell<HashMap<String, String>>,
        /// `switch-to-configuration switch` makes the system current even when it fails.
        switches_anyway: RefCell<bool>,
    }

    impl FakeSys {
        fn new() -> FakeSys {
            let s = FakeSys::default();
            s.link(CURRENT_SYSTEM, PATH_A);
            s.link(PROFILE, PATH_A);
            for base in [BOOTED_SYSTEM, PATH_A, PATH_B] {
                for f in KERNEL_LINKS {
                    s.link(&format!("{base}/{f}"), &format!("/nix/store/k-{f}"));
                }
            }
            s.link(&format!("{PATH_B}/bin/switch-to-configuration"), "/x/stc");
            s.link(&format!("{PATH_A}/bin/switch-to-configuration"), "/x/stc");
            s.link(&format!("{PATH_B}/{APPLIANCE_MARKER}"), "/x/marker");
            s
        }
        fn link(&self, from: &str, to: &str) {
            self.links.borrow_mut().insert(from.into(), to.into());
        }
        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl System for FakeSys {
        fn run(&self, program: &str, args: &[&str]) -> std::result::Result<String, String> {
            let line = format!("{program} {}", args.join(" "));
            self.calls.borrow_mut().push(line.clone());
            if line.ends_with("switch-to-configuration switch")
                && (*self.switches_anyway.borrow()
                    || !self.fail.borrow().is_some_and(|f| line.contains(f)))
            {
                self.link(
                    CURRENT_SYSTEM,
                    program.trim_end_matches("/bin/switch-to-configuration"),
                );
            }
            if self.fail.borrow().is_some_and(|f| line.contains(f)) {
                return Err(format!("{line}: exit 1"));
            }
            if line.contains("--rollback")
                && let Some(to) = self.rollback_to.borrow().clone()
            {
                self.link(PROFILE, &to);
            }
            if line.contains("--set") {
                self.link(PROFILE, args[3]);
            }
            Ok(String::new())
        }
        fn read(&self, path: &str) -> Option<String> {
            self.files.borrow().get(path).cloned()
        }
        fn canonical(&self, path: &str) -> Option<String> {
            self.links.borrow().get(path).cloned()
        }
    }

    #[test]
    fn apply_switches_in_the_right_order() {
        let s = FakeSys::new();
        let r = apply(&s, &sample(PATH_B), None, Mode::Auto, false).unwrap();
        assert_eq!(
            r,
            Report {
                kind: "apply",
                store_path: PATH_B.into(),
                reboot_pending: false,
                warning: None,
            }
        );
        let c = s.calls();
        assert_eq!(c.len(), 3);
        assert!(c[0].starts_with("nix-store --option require-sigs true --realise /nix/store/bbb"));
        assert_eq!(c[1], format!("nix-env -p {PROFILE} --set {PATH_B}"));
        assert_eq!(c[2], format!("{PATH_B}/bin/switch-to-configuration switch"));
    }

    #[test]
    fn kernel_change_uses_boot_and_leaves_the_reboot_to_the_person() {
        let s = FakeSys::new();
        s.link(&format!("{PATH_B}/kernel"), "/nix/store/other-kernel");
        let r = apply(&s, &sample(PATH_B), None, Mode::Auto, false).unwrap();
        assert!(r.reboot_pending);
        assert!(
            s.calls()
                .last()
                .unwrap()
                .ends_with("switch-to-configuration boot")
        );
        // Switching anyway is possible when asked; the reboot is still pending.
        let s = FakeSys::new();
        s.link(&format!("{PATH_B}/kernel"), "/nix/store/other-kernel");
        let r = apply(&s, &sample(PATH_B), None, Mode::Switch, false).unwrap();
        assert!(
            s.calls()
                .last()
                .unwrap()
                .ends_with("switch-to-configuration switch")
        );
        assert!(
            !r.reboot_pending,
            "a switch does not leave a pending boot system"
        );
    }

    #[test]
    fn at_next_reboot_only_boots() {
        let s = FakeSys::new();
        let r = apply(&s, &sample(PATH_B), None, Mode::Boot, false).unwrap();
        assert!(r.reboot_pending);
        assert!(
            s.calls()
                .last()
                .unwrap()
                .ends_with("switch-to-configuration boot")
        );
    }

    #[test]
    fn refuses_what_it_should() {
        let s = FakeSys::new();
        // Already running.
        assert!(apply(&s, &sample(PATH_A), None, Mode::Auto, false).is_err());
        assert!(s.calls().is_empty());
        // A manifest that does not validate never reaches a command.
        let mut m = sample(PATH_B);
        m.store_path = "/nix/store/x; reboot".into();
        assert!(apply(&s, &m, None, Mode::Auto, false).is_err());
        assert!(s.calls().is_empty());
    }

    #[test]
    fn refuses_an_older_system_unless_asked() {
        let s = FakeSys::new();
        let version = |system: &str, v: &str| {
            s.files
                .borrow_mut()
                .insert(format!("{system}/nixos-version"), v.into());
        };
        version(CURRENT_SYSTEM, "26.05.20261216.23bf328\n");
        version(PATH_B, "26.05.20261101.0000000");
        let e = apply(&s, &sample(PATH_B), None, Mode::Auto, false).unwrap_err();
        assert!(e.to_string().contains("older"), "{e}");
        assert!(!s.calls().iter().any(|c| c.starts_with("nix-env")));
        assert!(apply(&s, &sample(PATH_B), None, Mode::Auto, true).is_ok());

        // The same nixpkgs date (a commit that leaves the lock alone) is not a downgrade.
        let s = FakeSys::new();
        for system in [CURRENT_SYSTEM, PATH_B] {
            s.files.borrow_mut().insert(
                format!("{system}/nixos-version"),
                "26.05.20261216.23bf328".into(),
            );
        }
        assert!(apply(&s, &sample(PATH_B), None, Mode::Auto, false).is_ok());
    }

    #[test]
    fn failed_fetch_changes_nothing() {
        let s = FakeSys::new();
        *s.fail.borrow_mut() = Some("--realise");
        let e = apply(&s, &sample(PATH_B), None, Mode::Auto, false)
            .unwrap_err()
            .to_string();
        assert!(e.contains("could not fetch"), "{e}");
        assert_eq!(s.calls().len(), 1);
    }

    #[test]
    fn failed_switch_puts_the_profile_and_boot_entry_back() {
        let s = FakeSys::new();
        *s.fail.borrow_mut() = Some("switch-to-configuration switch");
        *s.rollback_to.borrow_mut() = Some(PATH_A.into());
        let e = apply(&s, &sample(PATH_B), None, Mode::Auto, false)
            .unwrap_err()
            .to_string();
        assert!(e.contains("put back"), "{e}");
        assert!(e.contains("boot default again"), "{e}");
        let c = s.calls();
        assert_eq!(c[c.len() - 2], format!("nix-env -p {PROFILE} --rollback"));
        assert_eq!(
            c[c.len() - 1],
            format!("{PATH_A}/bin/switch-to-configuration boot")
        );
        assert_eq!(s.canonical(PROFILE).as_deref(), Some(PATH_A));
    }

    #[test]
    fn a_switch_that_ran_but_reported_failure_is_kept_with_a_warning() {
        // switch-to-configuration exit 4: the new system is running, a unit failed.
        let s = FakeSys::new();
        *s.fail.borrow_mut() = Some("switch-to-configuration switch");
        *s.switches_anyway.borrow_mut() = true;
        let r = apply(&s, &sample(PATH_B), None, Mode::Auto, false).unwrap();
        assert_eq!(r.store_path, PATH_B);
        assert!(r.warning.is_some());
        assert_eq!(s.canonical(PROFILE).as_deref(), Some(PATH_B));
        assert!(!s.calls().iter().any(|c| c.contains("--rollback")));
    }

    #[test]
    fn refuses_a_path_other_than_the_checked_one_or_a_non_appliance() {
        let s = FakeSys::new();
        let e = apply(&s, &sample(PATH_B), Some(PATH_A), Mode::Auto, false).unwrap_err();
        assert!(e.to_string().contains("changed since"), "{e}");
        assert!(s.calls().is_empty());
        s.links
            .borrow_mut()
            .remove(&format!("{PATH_B}/{APPLIANCE_MARKER}"));
        let e = apply(&s, &sample(PATH_B), Some(PATH_B), Mode::Auto, false).unwrap_err();
        assert!(e.to_string().contains("not a CakeOS Attic"), "{e}");
        assert!(!s.calls().iter().any(|c| c.contains("nix-env")));
    }

    #[test]
    fn rollback_switches_to_the_previous_generation() {
        let s = FakeSys::new();
        s.link(PROFILE, PATH_B);
        *s.rollback_to.borrow_mut() = Some(PATH_A.into());
        let r = rollback(&s, Mode::Auto).unwrap();
        assert_eq!(r.store_path, PATH_A);
        assert_eq!(r.kind, "rollback");
        assert!(s.calls().last().unwrap().starts_with(PATH_A));
    }

    #[test]
    fn rollback_with_nothing_to_go_back_to() {
        let s = FakeSys::new();
        *s.fail.borrow_mut() = Some("--rollback");
        assert!(rollback(&s, Mode::Auto).is_err());
        // The profile did not move: also an error.
        let s = FakeSys::new();
        *s.rollback_to.borrow_mut() = Some(PATH_A.into());
        let e = rollback(&s, Mode::Auto).unwrap_err().to_string();
        assert!(e.contains("no previous"), "{e}");
    }

    #[test]
    fn record_and_notify_updates_state_and_posts() {
        use crate::discord::tests::Fake;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("s.json");
        let m = sample(PATH_B);
        State {
            available: Some(m.clone()),
            ..State::default()
        }
        .save(&p)
        .unwrap();
        let http = Fake::new();
        let r = Ok(Report {
            kind: "apply",
            store_path: PATH_B.into(),
            reboot_pending: false,
            warning: None,
        });
        let err = record_and_notify(
            &http,
            &p,
            Some("https://discord.com/api/webhooks/1/t"),
            Some(&m),
            &r,
            "apply",
            &|_| {},
        );
        assert_eq!(err, None);
        let st = State::load(&p);
        assert_eq!(st.available, None);
        assert_eq!(st.last_action.unwrap().store_path, PATH_B);
        assert_eq!(http.posts.borrow().len(), 1);

        let failed: Result<Report> = Err(Error::Apply("boom".into()));
        record_and_notify(
            &http,
            &p,
            Some("https://discord.com/api/webhooks/1/t"),
            Some(&m),
            &failed,
            "apply",
            &|_| {},
        );
        assert!(
            http.posts.borrow()[1].1["embeds"][0]["title"]
                .as_str()
                .unwrap()
                .contains("failed")
        );
    }

    #[test]
    fn lock_is_exclusive_and_recovers_from_a_dead_pid() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("lock");
        let a = Lock::acquire(&p).unwrap();
        assert!(matches!(Lock::acquire(&p), Err(Error::Busy(_))));
        drop(a);
        assert!(!p.exists());
        std::fs::write(&p, "4294967000").unwrap(); // no such process
        let _b = Lock::acquire(&p).unwrap();
    }
}
