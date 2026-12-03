//! A pretend machine for screenshots and tests (`--demo`): one 20 GiB disk, one interface
//! on DHCP, a bucket that answers, a backup in it, and an install that takes a few seconds.
//! Nothing is touched.

use std::thread;
use std::time::Duration;

use cakeos_attic_settings::{Network, Secrets, Settings};

use crate::host::{Backup, Disk, Host, Iface, Live, Outcome, Plan, Stage, Tested};

pub const DEMO_SYSTEM: &str =
    "/nix/store/5x1q8v0m3kzc0gl7d0q8b8hk4y8m2v4r-nixos-system-cakeos-attic-26.05";
pub const DEMO_KEY: &str = "cakeos:J8tXwH3nqk3lQ2u5o1m4yVf6pAcR0eZ9sKdT7bLgWhE=";
pub const DEMO_TOKEN: &str = "eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJjaSIsImV4cCI6MTgyNzI4MDAwMCwiaHR0cHM6Ly9qd3QuYXR0aWMucnMvdjEiOnsiY2FjaGVzIjp7ImNha2VvcyI6eyJyIjoxLCJ3IjoxfX19fQ.Zm9yIHRoZSBzY3JlZW5zaG90cyBvbmx5";

#[derive(Default)]
pub struct Demo {
    /// This stage fails (to show the failed install).
    pub fail_at: Option<Stage>,
    /// This stage never ends (to hold the install screen still for a screenshot).
    pub hold_at: Option<Stage>,
    /// How long each stage takes.
    pub pace: Duration,
}

/// Lines a stage prints, so the log under the stages has something real-looking in it.
fn lines(stage: Stage) -> &'static [&'static str] {
    match stage {
        Stage::Partition => &[
            "+ sgdisk --zap-all /dev/sda",
            "+ disko: creating partition ATTIC-ESP (512M, EF00)",
            "+ disko: creating partition attic-root (rest, 8300)",
            "+ mkfs.vfat -n ATTIC-ESP /dev/sda1",
            "+ mkfs.ext4 -L attic-root /dev/sda2",
            "mounted /dev/sda2 on /mnt, /dev/sda1 on /mnt/boot",
        ],
        Stage::Settings => &[
            "wrote /mnt/var/lib/cakeos-attic/settings.toml",
            "wrote /mnt/var/lib/cakeos-attic/secrets.env",
            "making the token signing key (openssl genrsa 4096)",
            "wrote /mnt/var/lib/cakeos-attic/pin.hash",
        ],
        Stage::Restore => &[
            "restoring snapshot 0000000000000a3f from s3://attic-cache/litestream/atticd",
            "applied 214 ltx files",
            "integrity check: ok",
        ],
        Stage::System => &[
            "copying channel... skipped (--no-channel-copy)",
            "copying path '/nix/store/0b8l5f6c…-glibc-2.42-47' to 'local'...",
            "copying path '/nix/store/7n1m2z0q…-attic-server-0-unstable-2026-07-06' to 'local'...",
            "copying path '/nix/store/p3k9d2w1…-litestream-0.5.18' to 'local'...",
            "copying path '/nix/store/kq8r4v7s…-mesa-26.1.2' to 'local'...",
            "copying path '/nix/store/x2c6j0a9…-cakeos-attic-dash-0.1.0' to 'local'...",
        ],
        Stage::Cache => &[
            "starting atticd on port 8080 for a moment",
            "making the cache cakeos",
            "made the cache cakeos",
            "making a push token for CI",
            "stopped atticd",
        ],
    }
}

impl Host for Demo {
    fn disks(&self) -> Result<Vec<Disk>, String> {
        Ok(vec![Disk {
            path: "/dev/sda".into(),
            size: 20 * 1024 * 1024 * 1024,
            model: "QEMU HARDDISK".into(),
            partitions: 0,
        }])
    }

    fn live(&self) -> Live {
        Live {
            ifaces: vec![Iface {
                name: "ens18".into(),
                mac: "bc:24:11:5e:0a:41".into(),
                addresses: vec!["10.20.0.41/24".into()],
            }],
            default_route: true,
        }
    }

    fn system(&self) -> Option<String> {
        Some(DEMO_SYSTEM.into())
    }

    fn apply_static(&self, _: &Network) -> Result<String, String> {
        Ok(String::new())
    }

    fn test_storage(&self, settings: &Settings, _: &Secrets) -> Tested {
        thread::sleep(self.pace);
        Tested {
            ok: true,
            message: format!(
                "Connected: {} is reachable and the keys can list it.",
                settings.storage.bucket
            ),
        }
    }

    fn find_backup(&self, settings: &Settings, _: &Secrets) -> Result<Backup, String> {
        thread::sleep(self.pace);
        if !settings.backup.litestream {
            return Ok(Backup::None);
        }
        Ok(Backup::Found {
            latest: Some("2026-12-02T04:00:12Z".into()),
            txid: Some("0000000000000a3f".into()),
        })
    }

    fn test_discord(&self, _: &str) -> Tested {
        thread::sleep(self.pace);
        Tested {
            ok: true,
            message: "Sent. Look for the test message in the channel.".into(),
        }
    }

    fn run(
        &self,
        stage: Stage,
        _plan: &Plan,
        outcome: &mut Outcome,
        log: &mut dyn FnMut(String),
    ) -> Result<(), String> {
        let all = lines(stage);
        let shown = if self.hold_at == Some(stage) || self.fail_at == Some(stage) {
            &all[..all.len().min(4)]
        } else {
            all
        };
        for line in shown {
            thread::sleep(self.pace / all.len().max(1) as u32);
            log((*line).to_string());
        }
        if self.fail_at == Some(stage) {
            return Err(
                "nixos-install stopped with status 1: error: writing to file: No space left on device"
                    .into(),
            );
        }
        if self.hold_at == Some(stage) {
            loop {
                thread::park();
            }
        }
        if stage == Stage::Cache {
            outcome.public_key = Some(DEMO_KEY.into());
            outcome.ci_token = Some(DEMO_TOKEN.into());
            outcome.ci_token_expires = Some("2027-12-03T00:41:07Z".into());
        }
        Ok(())
    }

    fn reboot(&self) -> Result<(), String> {
        Err("This is the demo: nothing to reboot.".into())
    }
}

/// What the demo's install ends with, for the Done screen on its own.
pub fn outcome() -> Outcome {
    Outcome {
        substituter: "https://attic.haiiro.moe/cakeos".into(),
        cache: "cakeos".into(),
        public_key: Some(DEMO_KEY.into()),
        ci_token: Some(DEMO_TOKEN.into()),
        ci_token_expires: Some("2027-12-03T00:41:07Z".into()),
        cache_note: None,
        restored: true,
    }
}
