//! The dashboard's Status page: everything here is local and quick (no network).

use std::path::Path;

use cakeos_attic_settings::{Secrets, Settings};

use crate::config::Config;
use crate::protocol::{DiskUsage, Status};
use crate::{cache, system};

pub fn status(cfg: &Config) -> Status {
    let mut problems = Vec::new();
    let settings = match Settings::load_or_default(&cfg.settings_path()) {
        Ok(s) => s,
        Err(e) => {
            problems.push(format!("The settings cannot be read: {e}"));
            Settings::default()
        }
    };
    let u = &cfg.units;
    let unit_names = [
        u.atticd.as_str(),
        u.litestream.as_str(),
        u.render.as_str(),
        u.firewall.as_str(),
    ];
    let units = system::unit_states(cfg, &unit_names).unwrap_or_else(|e| {
        problems.push(format!("The services cannot be read: {}", e.message));
        Vec::new()
    });

    let mut disks: Vec<DiskUsage> = Vec::new();
    let mut seen = Vec::new();
    for p in [cfg.state_dir.as_path(), Path::new("/nix/store")] {
        if let Ok(v) = rustix::fs::statvfs(p) {
            if seen.contains(&v.f_fsid) {
                continue;
            }
            seen.push(v.f_fsid);
            disks.push(DiskUsage {
                path: p.to_string_lossy().into_owned(),
                total_bytes: v.f_blocks.saturating_mul(v.f_frsize),
                free_bytes: v.f_bavail.saturating_mul(v.f_frsize),
            });
        }
    }

    let stats = match cache::stats(cfg) {
        Ok(s) => Some(s),
        Err(e) => {
            problems.push(format!("The cache database cannot be read: {}", e.message));
            None
        }
    };

    Status {
        hostname: read_trimmed("/proc/sys/kernel/hostname").unwrap_or_default(),
        uptime_secs: read_trimmed("/proc/uptime")
            .and_then(|s| s.split('.').next().and_then(|n| n.parse().ok()))
            .unwrap_or(0),
        units,
        disks,
        current_system: system::resolve(&cfg.current_system),
        booted_system: system::resolve(&cfg.booted_system),
        reboot_needed: system::reboot_needed(&cfg.current_system, &cfg.booted_system),
        configured: configured(cfg, &settings),
        cache_name: settings.attic.cache_name.clone(),
        public_key: Some(settings.attic.public_key.clone()).filter(|k| !k.is_empty()),
        substituter: format!(
            "{}{}",
            ensure_slash(&settings.attic.public_url),
            settings.attic.cache_name
        ),
        cache: stats,
        problems,
    }
}

fn ensure_slash(url: &str) -> String {
    if url.ends_with('/') {
        url.to_string()
    } else {
        format!("{url}/")
    }
}

/// Settings valid and the secrets atticd needs present.
pub fn configured(cfg: &Config, settings: &Settings) -> bool {
    settings.validate().is_ok()
        && Secrets::load(&cfg.secrets_path()).is_ok_and(|s| s.validate_for_attic().is_ok())
}

fn read_trimmed(p: &str) -> Option<String> {
    std::fs::read_to_string(p)
        .ok()
        .map(|s| s.trim().to_string())
}
