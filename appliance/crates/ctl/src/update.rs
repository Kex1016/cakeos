//! Updates go through `cakeos-attic-update` (the updater's CLI, run as root by ctl), so
//! the updater owns the manifest, Discord and its state file. ctl adds one gate of its
//! own before an apply: the store path the updater will activate must be signed by this
//! cache's key and be an appliance system (see [`verify_system`]).
//!
//! No call takes a store path from the client: apply uses the one the last check stored
//! in `update-state.json`.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use cakeos_attic_settings::Settings;

use crate::check;
use crate::config::Config;
use crate::error::{CtlError, CtlResult};
use crate::exec::{self, Cmd};
use crate::nixsig::{self, PublicKey};
use crate::protocol::{Mode, Progress, UpdateRan};
use crate::system;

pub const UPDATER: &str = "cakeos-attic-update";
pub const STATE_FILE: &str = "update-state.json";
/// Present in every appliance system (`environment.etc."cakeos-attic-appliance"`), so a
/// CakeOS desktop system signed by the same cache cannot be switched to.
pub const APPLIANCE_MARKER: &str = "etc/cakeos-attic-appliance";

fn updater(cfg: &Config) -> Cmd {
    Cmd::new(UPDATER)
        .arg("--state-dir")
        .arg(&cfg.state_dir)
        .arg("--settings")
        .arg(cfg.settings_path())
        .arg("--secrets")
        .arg(cfg.secrets_path())
}

fn json_output(cfg: &Config, cmd: Cmd) -> CtlResult<Value> {
    let out = exec::run(cfg, &cmd)?;
    match serde_json::from_slice::<Value>(&out.stdout) {
        Ok(v) if out.success() || v.is_object() => Ok(v),
        _ => Err(CtlError::failed(format!(
            "{UPDATER} failed: {}",
            out.stderr_tail()
        ))),
    }
}

pub fn status(cfg: &Config) -> CtlResult<Value> {
    json_output(cfg, updater(cfg).args(["status", "--json"]))
}

pub fn check_now(cfg: &Config) -> CtlResult<Value> {
    json_output(
        cfg,
        updater(cfg)
            .args(["check", "--notify", "--force", "--json"])
            .timeout(Duration::from_secs(300)),
    )
}

pub fn test_discord(cfg: &Config) -> CtlResult<()> {
    exec::run_ok(
        cfg,
        &updater(cfg)
            .arg("test-discord")
            .timeout(Duration::from_secs(60)),
    )
    .map(|_| ())
}

/// The store path the last check found, from the updater's state file.
pub fn available_path(cfg: &Config) -> CtlResult<String> {
    let path = cfg.state_dir.join(STATE_FILE);
    let v: Value = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let p = v
        .get("available")
        .and_then(|a| a.get("store_path"))
        .and_then(Value::as_str)
        .ok_or_else(|| CtlError::not_found("No update is waiting. Check for updates first."))?;
    check::store_path(p).map(str::to_string)
}

/// Fetch `path` from the substituters. It is never built: a store path that is not a
/// derivation can only be substituted.
pub fn realise(cfg: &Config, path: &str) -> CtlResult<()> {
    check::store_path(path)?;
    exec::run_ok(
        cfg,
        &Cmd::new("nix-store")
            .args(["--realise", path])
            .timeout(Duration::from_secs(3600)),
    )
    .map(|_| ())
}

/// Check a store path (already in the store) before anything activates it: signed by
/// `key` over its contents and references, input-addressed, a NixOS system, and an
/// appliance system.
pub fn verify_system(cfg: &Config, path: &str, key: &PublicKey) -> CtlResult<()> {
    check::store_path(path)?;
    let out = exec::run_ok(
        cfg,
        &Cmd::new("nix").args([
            "--extra-experimental-features",
            "nix-command",
            "path-info",
            "--json",
            "--sigs",
            path,
        ]),
    )?;
    let info = nixsig::parse_path_info(&out.stdout_str(), path).map_err(CtlError::failed)?;
    nixsig::check_signed_by(&info, key).map_err(CtlError::failed)?;
    let p = Path::new(path);
    if !p.join("bin/switch-to-configuration").is_file() {
        return Err(CtlError::failed(format!("{path} is not a NixOS system.")));
    }
    if !p.join(APPLIANCE_MARKER).exists() {
        return Err(CtlError::failed(format!(
            "{path} is not a CakeOS Attic appliance system."
        )));
    }
    Ok(())
}

/// Run the updater's apply or rollback in a transient unit, so a switch that restarts
/// services (ctl's included, if it ever is) cannot kill it half-way.
fn run_detached(
    cfg: &Config,
    verb: &str,
    mode: Mode,
    store_path: Option<&str>,
) -> CtlResult<UpdateRan> {
    let exe = system::which(cfg, UPDATER)
        .ok_or_else(|| CtlError::failed(format!("{UPDATER} is not installed")))?;
    let mut cmd = Cmd::new("systemd-run")
        .args([
            "--unit",
            &format!("cakeos-attic-update-{verb}"),
            "--wait",
            "--collect",
            "--pipe",
            "--quiet",
            "--service-type=exec",
        ])
        .arg(format!("--setenv=PATH={}", cfg.path_env.to_string_lossy()))
        .arg("--")
        .arg(exe);
    cmd.args.extend(updater(cfg).args);
    let mut cmd = cmd.args([verb, "--mode", mode.as_str(), "--yes"]);
    if let Some(p) = store_path {
        // The updater refuses anything but the path verified here (the hourly check
        // could have replaced the waiting update since).
        cmd = cmd.arg("--store-path").arg(p);
    }
    let cmd = cmd.timeout(Duration::from_secs(3 * 3600));
    let out = exec::run_ok(cfg, &cmd)?;
    let text = out.stdout_str();
    let tail: Vec<&str> = text.lines().rev().take(20).collect();
    Ok(UpdateRan {
        output: tail.into_iter().rev().collect::<Vec<_>>().join("\n"),
    })
}

pub fn apply(cfg: &Config, mode: Mode, progress: &mut dyn FnMut(Progress)) -> CtlResult<UpdateRan> {
    let settings = Settings::load(&cfg.settings_path())?;
    let key = PublicKey::parse(&settings.attic.public_key).ok_or_else(|| {
        CtlError::failed(
            "The cache's public key is not known yet, so an update cannot be checked. Run the cache setup first.",
        )
    })?;
    let path = available_path(cfg)?;
    progress(Progress {
        step: "download".into(),
        message: "Downloading the update".into(),
    });
    realise(cfg, &path)?;
    progress(Progress {
        step: "verify".into(),
        message: "Checking the update's signature".into(),
    });
    verify_system(cfg, &path, &key)?;
    progress(Progress {
        step: "activate".into(),
        message: match mode {
            Mode::Boot => "Installing the update for the next boot".into(),
            _ => "Switching to the update".into(),
        },
    });
    run_detached(cfg, "apply", mode, Some(&path))
}

pub fn rollback(
    cfg: &Config,
    mode: Mode,
    progress: &mut dyn FnMut(Progress),
) -> CtlResult<UpdateRan> {
    progress(Progress {
        step: "activate".into(),
        message: "Going back to the previous system".into(),
    });
    run_detached(cfg, "rollback", mode, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_path_comes_from_the_state_file_and_is_checked() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config {
            state_dir: dir.path().to_path_buf(),
            ..Config::default()
        };
        assert_eq!(
            available_path(&cfg).unwrap_err().code,
            crate::ErrorCode::NotFound
        );
        let good = "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-nixos-system-attic";
        std::fs::write(
            dir.path().join(STATE_FILE),
            format!(r#"{{"available":{{"store_path":"{good}"}}}}"#),
        )
        .unwrap();
        assert_eq!(available_path(&cfg).unwrap(), good);
        std::fs::write(
            dir.path().join(STATE_FILE),
            r#"{"available":{"store_path":"/nix/store/x; rm -rf /"}}"#,
        )
        .unwrap();
        assert_eq!(
            available_path(&cfg).unwrap_err().code,
            crate::ErrorCode::BadRequest
        );
    }
}
