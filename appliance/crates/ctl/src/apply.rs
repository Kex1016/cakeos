//! "Apply" in the dashboard: validate the form, save settings and secrets, re-render
//! `/run/cakeos-attic`, and restart only the units whose input changed.
//!
//! | What changed | Unit |
//! | --- | --- |
//! | `hostname`, `10-cakeos-attic.network` | restart the render unit (it sets the host name and reloads networkd) |
//! | `nftables.nft` | restart the firewall unit |
//! | `atticd.toml`, S3 keys, token signing key | restart atticd |
//! | `litestream.yml`, S3 keys | restart Litestream; stop it when backups were turned off |
//! | `nix.conf` | try-restart nix-daemon |
//! | `authorized_keys` | nothing (sshd reads it at each login) |

use std::path::Path;

use cakeos_attic_settings::{
    Error as SettingsError, Rendered, SCHEMA_VERSION, Secrets, Settings, ValidationErrors, render,
    validate::Parsed,
};

use crate::config::Config;
use crate::error::{CtlError, CtlResult};
use crate::protocol::{Applied, Progress, SecretsPatch, SettingsApply};
use crate::{system, tokens};

/// The field name `validate_for_attic` uses for a missing token signing key.
const RS256_FIELD: &str = "secrets.attic_rs256_secret_base64";

/// Apply a patch to saved secrets. `""` clears a value.
pub fn patch_secrets(mut s: Secrets, p: &SecretsPatch) -> Secrets {
    let set = |slot: &mut Option<String>, v: &Option<String>| {
        if let Some(v) = v {
            *slot = if v.is_empty() { None } else { Some(v.clone()) };
        }
    };
    set(&mut s.s3_access_key_id, &p.s3_access_key_id);
    set(&mut s.s3_secret_access_key, &p.s3_secret_access_key);
    set(&mut s.discord_webhook_url, &p.discord_webhook_url);
    s
}

/// Render the validated settings into the run directory.
pub fn write_rendered(cfg: &Config, parsed: &Parsed) -> CtlResult<Rendered> {
    let r = render::render_parsed(parsed, &cfg.render_options())?;
    r.write_to(&cfg.run_dir)?;
    Ok(r)
}

/// The rendered files whose contents differ from what is in `dir`, plus the ones that
/// must go and still exist (a removed `litestream.yml` as [`LITESTREAM_REMOVED`]).
pub fn changed_files(r: &Rendered, dir: &Path) -> Vec<&'static str> {
    let mut changed: Vec<&'static str> = r
        .files
        .iter()
        .filter(|f| std::fs::read_to_string(dir.join(f.name)).ok().as_deref() != Some(&f.contents))
        .map(|f| f.name)
        .collect();
    for name in r.absent.iter().copied().filter(|n| dir.join(n).exists()) {
        changed.push(if name == render::LITESTREAM_YML {
            LITESTREAM_REMOVED
        } else {
            name
        });
    }
    changed
}

/// What to do to the units, given what changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub restart: Vec<String>,
    pub try_restart: Vec<String>,
    pub stop: Vec<String>,
}

/// What changed for one apply.
#[derive(Debug, Default, Clone, Copy)]
pub struct Changes<'a> {
    /// Rendered files whose contents changed, or that must go and still exist.
    pub files: &'a [&'a str],
    pub s3_keys: bool,
    pub signing_key: bool,
}

pub fn plan(cfg: &Config, c: Changes<'_>) -> Plan {
    let files = c.files;
    let has = |n: &str| files.contains(&n);
    let u = &cfg.units;
    let mut p = Plan::default();
    if has(render::HOSTNAME_FILE) || has(render::NETWORK_FILE) {
        p.restart.push(u.render.clone());
    }
    if has(render::NFTABLES_NFT) {
        p.restart.push(u.firewall.clone());
    }
    if has(render::ATTICD_TOML) || c.s3_keys || c.signing_key {
        p.restart.push(u.atticd.clone());
    }
    // `files` lists litestream.yml both when it changed and when it has to go.
    if has(LITESTREAM_REMOVED) {
        p.stop.push(u.litestream.clone());
    } else if has(render::LITESTREAM_YML) || c.s3_keys {
        p.restart.push(u.litestream.clone());
    }
    if has(render::NIX_CONF) {
        p.try_restart.push(u.nix_daemon.clone());
    }
    p
}

/// How [`changed_files`] reports a `litestream.yml` that must be deleted (backups off).
pub const LITESTREAM_REMOVED: &str = "litestream.yml (removed)";

pub fn apply(
    cfg: &Config,
    args: SettingsApply,
    progress: &mut dyn FnMut(Progress),
) -> CtlResult<Applied> {
    let settings_path = cfg.settings_path();
    let secrets_path = cfg.secrets_path();
    let current = match Settings::load_or_default(&settings_path) {
        Ok(s) => s,
        Err(e @ SettingsError::NewerSchema { .. }) => return Err(CtlError::failed(e.to_string())),
        // A damaged file is replaced by the form; the defaults stand in for the diff.
        Err(_) => Settings::default(),
    };
    let mut new = args.settings;
    new.schema_version = SCHEMA_VERSION;
    new.attic.public_key = current.attic.public_key.clone();

    let old_secrets = Secrets::load_or_default(&secrets_path)?;
    let mut new_secrets = patch_secrets(old_secrets.clone(), &args.secrets);
    let need_key = new_secrets
        .attic_rs256_secret_base64
        .as_deref()
        .is_none_or(str::is_empty);

    // Every problem at once, settings and secrets together.
    let mut errors = ValidationErrors::default();
    if let Err(e) = new.validate() {
        errors.0.extend(e);
    }
    // Renaming the cache would point nix.conf at an empty cache with the old key, and CI
    // keeps pushing to the old name: once the cache exists, its name is setup's.
    if !current.attic.public_key.is_empty() && new.attic.cache_name != current.attic.cache_name {
        errors.0.push(cakeos_attic_settings::FieldError::new(
            "attic.cache_name",
            "The cache's name is fixed once it exists: CI pushes to it and clients trust its key. Re-run setup to start a new cache.",
        ));
    }
    if let Err(e) = new_secrets.validate_for_attic() {
        // A missing signing key is not the person's problem: ctl makes one.
        errors
            .0
            .extend(e.into_iter().filter(|f| f.field != RS256_FIELD));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }
    let rendered = render::render(&new, &cfg.render_options())?;

    let files = changed_files(&rendered, &cfg.run_dir);
    let s3_changed = new_secrets.s3_access_key_id != old_secrets.s3_access_key_id
        || new_secrets.s3_secret_access_key != old_secrets.s3_secret_access_key;
    let p = plan(
        cfg,
        Changes {
            files: &files,
            s3_keys: s3_changed,
            signing_key: need_key,
        },
    );

    let settings_changed = std::fs::read_to_string(&settings_path).ok() != Some(new.to_toml());
    let mut changed: Vec<String> = files
        .iter()
        .map(|f| {
            if *f == LITESTREAM_REMOVED {
                render::LITESTREAM_YML.to_string()
            } else {
                f.to_string()
            }
        })
        .collect();
    if settings_changed {
        changed.push(cakeos_attic_settings::paths::SETTINGS.into());
    }
    if s3_changed || need_key || new_secrets.discord_webhook_url != old_secrets.discord_webhook_url
    {
        changed.push(cakeos_attic_settings::paths::SECRETS.into());
    }

    let mut result = Applied {
        dry_run: args.dry_run,
        changed,
        restarted: p.restart.iter().chain(&p.try_restart).cloned().collect(),
        stopped: p.stop.clone(),
    };
    if args.dry_run {
        return Ok(result);
    }

    progress(Progress {
        step: "save".into(),
        message: "Saving the settings".into(),
    });
    if need_key {
        progress(Progress {
            step: "key".into(),
            message: "Making the token signing key".into(),
        });
        new_secrets.attic_rs256_secret_base64 = Some(tokens::generate_signing_key(cfg)?);
    }
    if new_secrets != old_secrets {
        new_secrets.save(&secrets_path)?;
    }
    if settings_changed {
        new.save(&settings_path)?;
    }
    rendered.write_to(&cfg.run_dir)?;

    let mut failures = Vec::new();
    for (verb, units) in [
        ("stop", &p.stop),
        ("restart", &p.restart),
        ("try-restart", &p.try_restart),
    ] {
        for unit in units {
            progress(Progress {
                step: "restart".into(),
                message: format!("{verb} {unit}"),
            });
            if let Err(e) = system::systemctl(cfg, verb, &[unit.as_str()]) {
                failures.push(format!("{unit}: {}", e.message));
            }
        }
    }
    if !failures.is_empty() {
        // The settings are saved; say so, and what did not come back.
        result
            .restarted
            .retain(|u| !failures.iter().any(|f| f.starts_with(u.as_str())));
        return Err(CtlError::failed(format!(
            "The settings were saved, but some services did not restart: {}",
            failures.join("; ")
        )));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans() {
        let cfg = Config::default();
        let files = |f: &'static [&'static str]| Changes {
            files: f,
            ..Changes::default()
        };
        let p = plan(&cfg, files(&[render::AUTHORIZED_KEYS]));
        assert_eq!(p, Plan::default());

        let p = plan(&cfg, files(&[render::HOSTNAME_FILE, render::NFTABLES_NFT]));
        assert_eq!(
            p.restart,
            [
                "cakeos-attic-render.service",
                "cakeos-attic-firewall.service"
            ]
        );

        let p = plan(
            &cfg,
            Changes {
                s3_keys: true,
                ..Changes::default()
            },
        );
        assert_eq!(p.restart, ["atticd.service", "litestream.service"]);

        let p = plan(
            &cfg,
            Changes {
                signing_key: true,
                ..Changes::default()
            },
        );
        assert_eq!(p.restart, ["atticd.service"]);

        let p = plan(&cfg, files(&[render::LITESTREAM_YML]));
        assert_eq!(p.restart, ["litestream.service"]);

        let p = plan(&cfg, files(&[LITESTREAM_REMOVED, render::NIX_CONF]));
        assert_eq!(p.stop, ["litestream.service"]);
        assert!(p.restart.is_empty());
        assert_eq!(p.try_restart, ["nix-daemon.service"]);
    }

    #[test]
    fn patches() {
        let s = Secrets {
            s3_access_key_id: Some("a".into()),
            discord_webhook_url: Some("w".into()),
            ..Secrets::default()
        };
        let p = SecretsPatch {
            s3_access_key_id: Some("b".into()),
            discord_webhook_url: Some(String::new()),
            ..SecretsPatch::default()
        };
        let n = patch_secrets(s, &p);
        assert_eq!(n.s3_access_key_id.as_deref(), Some("b"));
        assert_eq!(n.discord_webhook_url, None);
        assert_eq!(n.s3_secret_access_key, None);
    }
}
