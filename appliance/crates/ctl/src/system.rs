//! systemd units and the system profile's generations.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::config::Config;
use crate::error::{CtlError, CtlResult};
use crate::exec::{self, Cmd};
use crate::protocol::{Generation, Generations, UnitState};

/// `systemctl <verb> <units…>`.
pub fn systemctl(cfg: &Config, verb: &str, units: &[&str]) -> CtlResult<()> {
    exec::run_ok(
        cfg,
        &Cmd::new("systemctl")
            .arg(verb)
            .args(units)
            .timeout(Duration::from_secs(180)),
    )
    .map(|_| ())
}

/// Ask for a reboot or power-off without waiting, so the answer still reaches the client.
pub fn power(cfg: &Config, verb: &str) -> CtlResult<()> {
    exec::run_ok(cfg, &Cmd::new("systemctl").args(["--no-block", verb])).map(|_| ())
}

pub fn unit_states(cfg: &Config, units: &[&str]) -> CtlResult<Vec<UnitState>> {
    let out = exec::run_ok(
        cfg,
        &Cmd::new("systemctl")
            .args([
                "show",
                "--timestamp=unix",
                "--property=Id,ActiveState,SubState,ActiveEnterTimestamp",
            ])
            .args(units),
    )?;
    Ok(parse_show(&out.stdout_str(), units))
}

/// Parse `systemctl show` blocks (one per unit, blank-line separated, in argument order).
pub fn parse_show(text: &str, units: &[&str]) -> Vec<UnitState> {
    let blocks: Vec<&str> = text
        .split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .collect();
    units
        .iter()
        .enumerate()
        .map(|(i, unit)| {
            let mut s = UnitState {
                unit: unit.to_string(),
                active: "unknown".into(),
                sub: "unknown".into(),
                since: None,
            };
            if let Some(block) = blocks.get(i) {
                for line in block.lines() {
                    match line.split_once('=') {
                        Some(("ActiveState", v)) => s.active = v.to_string(),
                        Some(("SubState", v)) => s.sub = v.to_string(),
                        Some(("ActiveEnterTimestamp", v)) => {
                            s.since = v
                                .strip_prefix('@')
                                .and_then(|n| n.parse::<u64>().ok())
                                .filter(|&n| n > 0)
                                .map(crate::time::rfc3339);
                        }
                        _ => {}
                    }
                }
            }
            s
        })
        .collect()
}

/// Resolve a symlink chain to its store path (or whatever it ends in).
pub fn resolve(p: &Path) -> Option<String> {
    std::fs::canonicalize(p)
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

/// The kernel, initrd or modules of the running system differ from the booted one, or the
/// running system carries a different ctl or dashboard than the processes running now
/// (neither is restarted by a switch: ctl reports on the switch, the kiosk must not drop
/// the screen mid-update), so a fix to either only takes effect after a reboot.
pub fn reboot_needed(current: &Path, booted: &Path) -> bool {
    ["kernel", "initrd", "kernel-modules"]
        .iter()
        .any(|f| resolve(&current.join(f)) != resolve(&booted.join(f)))
        || ["sw/bin/cakeos-attic-ctl", "sw/bin/cakeos-attic-dash"]
            .iter()
            .any(|f| resolve(&current.join(f)) != resolve(&booted.join(f)))
}

pub fn generations(cfg: &Config) -> CtlResult<Generations> {
    let profile = &cfg.system_profile;
    let dir = profile
        .parent()
        .ok_or_else(|| CtlError::failed("the system profile has no directory"))?;
    let name = profile
        .file_name()
        .ok_or_else(|| CtlError::failed("the system profile has no name"))?
        .to_string_lossy()
        .into_owned();
    let default_link = std::fs::read_link(profile).ok();
    let current = resolve(&cfg.current_system);
    let booted = resolve(&cfg.booted_system);
    let entries =
        std::fs::read_dir(dir).map_err(|e| CtlError::failed(format!("{}: {e}", dir.display())))?;
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(n) = file
            .strip_prefix(&format!("{name}-"))
            .and_then(|r| r.strip_suffix("-link"))
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let link = dir.join(&file);
        let Some(store_path) = resolve(&link) else {
            continue;
        };
        list.push(Generation {
            number: n,
            current: current.as_deref() == Some(store_path.as_str()),
            booted: booted.as_deref() == Some(store_path.as_str()),
            default: default_link.as_deref() == Some(Path::new(&file))
                || default_link.as_deref() == Some(link.as_path()),
            store_path,
        });
    }
    list.sort_by_key(|g| g.number);
    Ok(Generations { generations: list })
}

/// Find `name` in the configured `PATH` (for `systemd-run`, which wants an absolute path).
pub fn which(cfg: &Config, name: &str) -> Option<PathBuf> {
    std::env::split_paths(&cfg.path_env)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn show_output() {
        let text = "Id=atticd.service\nActiveState=active\nSubState=running\nActiveEnterTimestamp=@1764716967\n\nId=litestream.service\nActiveState=inactive\nSubState=dead\nActiveEnterTimestamp=\n";
        let s = parse_show(text, &["atticd.service", "litestream.service", "x.service"]);
        assert_eq!(s[0].active, "active");
        assert_eq!(s[0].sub, "running");
        assert_eq!(s[0].since.as_deref(), Some("2025-12-02T23:09:27Z"));
        assert_eq!(s[1].active, "inactive");
        assert_eq!(s[1].since, None);
        assert_eq!(s[2].active, "unknown");
    }

    #[test]
    fn generations_from_links() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("store");
        for g in ["a", "b", "c"] {
            std::fs::create_dir_all(store.join(g)).unwrap();
        }
        let profiles = dir.path().join("profiles");
        std::fs::create_dir(&profiles).unwrap();
        symlink(store.join("a"), profiles.join("system-1-link")).unwrap();
        symlink(store.join("b"), profiles.join("system-2-link")).unwrap();
        symlink(store.join("c"), profiles.join("system-10-link")).unwrap();
        symlink("system-2-link", profiles.join("system")).unwrap();
        std::fs::write(profiles.join("system-x-link"), "").unwrap();
        let cfg = Config {
            system_profile: profiles.join("system"),
            current_system: store.join("b"),
            booted_system: store.join("a"),
            ..Config::default()
        };
        let g = generations(&cfg).unwrap().generations;
        assert_eq!(g.iter().map(|g| g.number).collect::<Vec<_>>(), [1, 2, 10]);
        assert!(g[0].booted && !g[0].current && !g[0].default);
        assert!(g[1].current && g[1].default && !g[1].booted);
        assert!(!g[2].current && !g[2].default);
    }
}
