//! Where everything lives. The defaults are the appliance's real paths; tests point them
//! into a temporary directory.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use cakeos_attic_settings::{RUN_DIR, STATE_DIR, paths};

/// The socket the daemon listens on (systemd's `cakeos-attic-ctl.socket` creates it).
pub const SOCKET: &str = "/run/cakeos-attic-ctl/ctl.sock";
/// Members of this group may talk to the daemon.
pub const GROUP: &str = "cakeos-attic";

/// The systemd units ctl starts, stops and restarts.
#[derive(Debug, Clone)]
pub struct Units {
    /// Oneshot that renders `/run/cakeos-attic`, links the network file and sets the host name.
    pub render: String,
    /// Oneshot that loads `nftables.nft`.
    pub firewall: String,
    pub atticd: String,
    pub litestream: String,
    pub nix_daemon: String,
}

impl Default for Units {
    fn default() -> Self {
        Self {
            render: "cakeos-attic-render.service".into(),
            firewall: "cakeos-attic-firewall.service".into(),
            atticd: "atticd.service".into(),
            litestream: "litestream.service".into(),
            nix_daemon: "nix-daemon.service".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    /// `/var/lib/cakeos-attic`: settings.toml, secrets.env, pin.hash, atticd/.
    pub state_dir: PathBuf,
    /// `/run/cakeos-attic`: the rendered configs.
    pub run_dir: PathBuf,
    pub socket: PathBuf,
    pub group: String,
    /// `/etc/group` and `/etc/passwd`, read to check a peer is in [`Config::group`].
    pub group_file: PathBuf,
    pub passwd_file: PathBuf,
    /// `/nix/var/nix/profiles/system`.
    pub system_profile: PathBuf,
    pub current_system: PathBuf,
    pub booted_system: PathBuf,
    /// `PATH` for every command ctl runs (the rest of the environment is cleared).
    pub path_env: OsString,
    pub units: Units,
    /// A root peer needs no PIN session (an admin over SSH). Tests turn this off to
    /// exercise the session checks while running as root.
    pub root_bypass: bool,
    /// The cache's local address, for the cache API (atticd listens on all addresses,
    /// the firewall lets loopback through).
    pub atticd_host: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            state_dir: PathBuf::from(STATE_DIR),
            run_dir: PathBuf::from(RUN_DIR),
            socket: PathBuf::from(SOCKET),
            group: GROUP.into(),
            group_file: PathBuf::from("/etc/group"),
            passwd_file: PathBuf::from("/etc/passwd"),
            system_profile: PathBuf::from("/nix/var/nix/profiles/system"),
            current_system: PathBuf::from("/run/current-system"),
            booted_system: PathBuf::from("/run/booted-system"),
            path_env: std::env::var_os("PATH")
                .unwrap_or_else(|| "/run/current-system/sw/bin".into()),
            units: Units::default(),
            root_bypass: true,
            atticd_host: "127.0.0.1".into(),
        }
    }
}

impl Config {
    pub fn settings_path(&self) -> PathBuf {
        self.state_dir.join(paths::SETTINGS)
    }

    pub fn secrets_path(&self) -> PathBuf {
        self.state_dir.join(paths::SECRETS)
    }

    pub fn pin_path(&self) -> PathBuf {
        self.state_dir.join(paths::PIN_HASH)
    }

    /// ctl's own state (PIN attempt counter, token registry): 0700 root.
    pub fn ctl_dir(&self) -> PathBuf {
        self.state_dir.join("ctl")
    }

    pub fn atticd_dir(&self) -> PathBuf {
        self.state_dir.join("atticd")
    }

    pub fn database_path(&self) -> PathBuf {
        self.atticd_dir().join("server.db")
    }

    pub fn run_file(&self, name: &str) -> PathBuf {
        self.run_dir.join(name)
    }

    pub fn render_options(&self) -> cakeos_attic_settings::RenderOptions {
        cakeos_attic_settings::RenderOptions {
            state_dir: self.state_dir.clone(),
        }
    }

    /// Create [`Config::ctl_dir`] (0700) if needed.
    pub fn ensure_ctl_dir(&self) -> std::io::Result<PathBuf> {
        let dir = self.ctl_dir();
        ensure_private_dir(&dir)?;
        Ok(dir)
    }
}

pub(crate) fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    match std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
    {
        Ok(()) => {}
        Err(e) => return Err(e),
    }
    let perms = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(dir, perms)
}
