//! Litestream: how far the backup in the bucket is behind, and restoring from it.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use cakeos_attic_settings::{Secrets, Settings, render::LITESTREAM_YML, secrets};

use crate::config::Config;
use crate::error::{CtlError, CtlResult};
use crate::exec::{self, Cmd};
use crate::protocol::{BackupRestore, BackupStatus, Progress, Restored};
use crate::{cache, check, system, time};

fn s3_env(cmd: Cmd, s: &Secrets) -> Cmd {
    let mut cmd = cmd;
    if let Some(k) = &s.s3_access_key_id {
        cmd = cmd.env(secrets::ENV_S3_ACCESS_KEY_ID, k.as_str());
    }
    if let Some(k) = &s.s3_secret_access_key {
        cmd = cmd.env(secrets::ENV_S3_SECRET_ACCESS_KEY, k.as_str());
    }
    cmd
}

fn litestream(cfg: &Config, sub: &str) -> Cmd {
    Cmd::new("litestream")
        .arg(sub)
        .arg("-config")
        .arg(cfg.run_file(LITESTREAM_YML))
}

pub fn status(cfg: &Config) -> CtlResult<BackupStatus> {
    let settings = Settings::load_or_default(&cfg.settings_path())?;
    let mut st = BackupStatus {
        enabled: settings.backup.litestream && cfg.run_file(LITESTREAM_YML).exists(),
        ..BackupStatus::default()
    };
    st.unit = system::unit_states(cfg, &[cfg.units.litestream.as_str()])
        .ok()
        .and_then(|mut v| v.pop());
    if !st.enabled {
        return Ok(st);
    }
    let db = cfg.database_path();

    if let Ok(out) = exec::run_ok(cfg, &litestream(cfg, "status").arg("-json").arg(&db)) {
        if let Ok(Value::Array(rows)) = serde_json::from_slice::<Value>(&out.stdout) {
            if let Some(row) = rows.first() {
                let s = |k: &str| row.get(k).and_then(Value::as_str).map(str::to_string);
                st.local_status = s("status");
                st.local_txid = s("local_txid").filter(|t| t != "-");
            }
        }
    }

    let secrets = Secrets::load_or_default(&cfg.secrets_path())?;
    let cmd = s3_env(
        litestream(cfg, "ltx")
            .args(["-json", "-level", "all"])
            .arg(&db)
            .timeout(Duration::from_secs(60)),
        &secrets,
    );
    match exec::run_ok(cfg, &cmd) {
        Ok(out) => match parse_ltx(&out.stdout_str()) {
            Ok((txid, latest)) => {
                st.remote_txid = txid;
                st.lag_secs = latest.map(|t| time::now().saturating_sub(t));
                st.remote_latest = latest.map(time::rfc3339);
            }
            Err(e) => st.remote_error = Some(e),
        },
        Err(e) => st.remote_error = Some(e.message),
    }
    Ok(st)
}

/// From `litestream ltx -json`: the highest TXID and the newest file's time.
pub fn parse_ltx(text: &str) -> Result<(Option<String>, Option<u64>), String> {
    let rows: Vec<Value> = serde_json::from_str(text)
        .map_err(|e| format!("litestream printed something unexpected: {e}"))?;
    let mut best: Option<(u64, String)> = None;
    let mut latest: Option<u64> = None;
    for r in &rows {
        if let Some(t) = r.get("max_txid").and_then(Value::as_str) {
            if let Ok(n) = u64::from_str_radix(t, 16) {
                if best.as_ref().is_none_or(|(b, _)| n > *b) {
                    best = Some((n, t.to_string()));
                }
            }
        }
        if let Some(ts) = r
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(time::parse_rfc3339)
        {
            latest = Some(latest.map_or(ts, |l| l.max(ts)));
        }
    }
    Ok((best.map(|(_, t)| t), latest))
}

/// The files that make up the database, including Litestream's local state.
fn database_files(db: &Path) -> Vec<PathBuf> {
    let name = db.file_name().unwrap_or_default().to_string_lossy();
    let dir = db.parent().unwrap_or(Path::new("/"));
    vec![
        db.to_path_buf(),
        dir.join(format!("{name}-wal")),
        dir.join(format!("{name}-shm")),
        dir.join(format!(".{name}-litestream")),
    ]
}

fn io(path: &Path, e: std::io::Error) -> CtlError {
    CtlError::failed(format!("{}: {e}", path.display()))
}

/// Replace atticd's database with the latest backup (or the one at `timestamp`). The old
/// database is moved to `atticd/pre-restore-<time>/`, never deleted.
pub fn restore(
    cfg: &Config,
    args: &BackupRestore,
    progress: &mut dyn FnMut(Progress),
) -> CtlResult<Restored> {
    let settings = Settings::load(&cfg.settings_path())?;
    let parsed = settings.parse()?;
    check::confirm(&args.confirm, &parsed.cache_name)?;
    let timestamp = args
        .timestamp
        .as_deref()
        .map(check::timestamp)
        .transpose()?;
    if !parsed.backup_litestream || !cfg.run_file(LITESTREAM_YML).exists() {
        return Err(CtlError::failed(
            "Backups are turned off, so there is nothing to restore from. Turn them on in Settings first.",
        ));
    }
    let secrets = Secrets::load(&cfg.secrets_path())?;
    let db = cfg.database_path();
    let dir = cfg.atticd_dir();
    let owner = std::fs::metadata(&dir).map_err(|e| io(&dir, e))?;

    progress(Progress {
        step: "download".into(),
        message: "Downloading the backup".into(),
    });
    // Download into a fresh directory only root can enter, never into atticd's: a
    // compromised atticd could otherwise plant symlinks where root writes and chowns.
    cfg.ensure_ctl_dir().map_err(|e| io(&cfg.ctl_dir(), e))?;
    let stamp = time::rfc3339(time::now()).replace(':', "");
    let work = cfg.ctl_dir().join(format!("restore-{stamp}"));
    std::fs::create_dir(&work).map_err(|e| io(&work, e))?;
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| io(&work, e))?;
    let tmp = work.join("restore.db");
    let cleanup = |work: &Path| {
        let _ = std::fs::remove_dir_all(work);
    };
    let mut cmd = litestream(cfg, "restore")
        .arg("-o")
        .arg(&tmp)
        .args(["-integrity-check", "quick"]);
    if let Some(t) = timestamp {
        cmd = cmd.arg("-timestamp").arg(time::rfc3339(t));
    }
    let cmd = s3_env(cmd.arg(&db).timeout(Duration::from_secs(3600)), &secrets);
    if let Err(e) = exec::run_ok(cfg, &cmd) {
        cleanup(&work);
        return Err(CtlError::failed(format!(
            "The backup could not be restored: {}",
            e.message
        )));
    }
    if !tmp
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_file())
    {
        cleanup(&work);
        return Err(CtlError::failed(
            "Litestream finished but wrote no database.",
        ));
    }
    // Owner and mode while the file is still in root's directory (nothing can swap it).
    std::os::unix::fs::chown(&tmp, Some(owner.uid()), Some(owner.gid()))
        .map_err(|e| io(&tmp, e))?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o640))
        .map_err(|e| io(&tmp, e))?;

    progress(Progress {
        step: "stop".into(),
        message: "Stopping atticd and Litestream".into(),
    });
    system::systemctl(
        cfg,
        "stop",
        &[cfg.units.litestream.as_str(), cfg.units.atticd.as_str()],
    )?;

    // atticd is stopped from here on. create_dir (not _all) refuses anything already there,
    // a planted symlink included.
    let aside = dir.join(format!("pre-restore-{stamp}"));
    let mut moved = false;
    for f in database_files(&db) {
        if f.symlink_metadata().is_ok() {
            if !moved {
                std::fs::create_dir(&aside).map_err(|e| io(&aside, e))?;
                std::fs::set_permissions(&aside, std::fs::Permissions::from_mode(0o700))
                    .map_err(|e| io(&aside, e))?;
                moved = true;
            }
            let to = aside.join(f.file_name().unwrap_or_default());
            std::fs::rename(&f, &to).map_err(|e| io(&f, e))?;
        }
    }
    // rename replaces the directory entry itself; it never follows a link at `db`.
    std::fs::rename(&tmp, &db).map_err(|e| io(&tmp, e))?;
    cleanup(&work);

    progress(Progress {
        step: "start".into(),
        message: "Starting atticd and Litestream".into(),
    });
    system::systemctl(cfg, "start", &[cfg.units.atticd.as_str()])?;
    system::systemctl(cfg, "restart", &[cfg.units.litestream.as_str()])?;

    // The cache's signing key lives in the database: read it back.
    progress(Progress {
        step: "key".into(),
        message: "Reading the restored cache's public key".into(),
    });
    let before = parsed.public_key.clone();
    let public_key = match cache::fetch_public_key(cfg, &parsed, false) {
        Ok((k, _)) => {
            cache::record_public_key(cfg, &k)?;
            Some(k)
        }
        Err(_) => None,
    };
    Ok(Restored {
        previous_saved_to: moved.then(|| aside.to_string_lossy().into_owned()),
        public_key_changed: public_key.is_some() && public_key != before,
        public_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ltx_listing() {
        let (txid, latest) = parse_ltx(
            r#"[{"level":0,"min_txid":"0000000000000001","max_txid":"0000000000000009","size":10,"timestamp":"2026-12-02T23:00:00Z"},
                {"level":9,"min_txid":"0000000000000001","max_txid":"000000000000000a","size":10,"timestamp":"2026-12-02T22:00:00Z"}]"#,
        )
        .unwrap();
        assert_eq!(txid.as_deref(), Some("000000000000000a"));
        assert_eq!(
            latest.map(time::rfc3339).as_deref(),
            Some("2026-12-02T23:00:00Z")
        );
        assert_eq!(parse_ltx("[]").unwrap(), (None, None));
        assert!(parse_ltx("level min").is_err());
    }

    #[test]
    fn database_file_set() {
        let f = database_files(Path::new("/var/lib/cakeos-attic/atticd/server.db"));
        assert_eq!(
            f[1],
            Path::new("/var/lib/cakeos-attic/atticd/server.db-wal")
        );
        assert_eq!(
            f[3],
            Path::new("/var/lib/cakeos-attic/atticd/.server.db-litestream")
        );
    }
}
