//! The schema of `/var/lib/cakeos-attic/settings.toml` (everything that is not a secret).
//!
//! Every section and every field has a default, so a partial file loads. Fields that
//! have no sensible default (`storage.*`, `attic.allowed_proxy`) default to empty and
//! fail validation until they are filled in. Unknown keys are ignored, so a rollback to
//! an older appliance can still read a file a newer one wrote.
//!
//! Addresses and numbers a person types are kept as they were typed (strings), so the
//! UI can hold half-finished input and validation can say what is wrong with it instead
//! of the whole file failing to parse.

use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::fsio;

/// Bumped when a change to the schema is not backwards compatible.
pub const SCHEMA_VERSION: u32 = 1;

/// Where the appliance keeps its per-machine state.
pub const STATE_DIR: &str = "/var/lib/cakeos-attic";
/// Where the renderers write at boot.
pub const RUN_DIR: &str = "/run/cakeos-attic";

pub const DEFAULT_HOSTNAME: &str = "cakeos-attic";
pub const DEFAULT_PUBLIC_URL: &str = "https://attic.haiiro.moe/";
pub const DEFAULT_CACHE_NAME: &str = "cakeos";
pub const DEFAULT_RETENTION_DAYS: u32 = 30;
pub const DEFAULT_LISTEN_PORT: u16 = 8080;
pub const DEFAULT_BACKUP_PREFIX: &str = "litestream/atticd";
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/Kex1016/cakeos/releases/download/attic-appliance/appliance.json";
pub const DEFAULT_CHECK_INTERVAL_HOURS: u32 = 6;
pub const DEFAULT_REMINDER_AFTER_DAYS: u32 = 7;
pub const DEFAULT_IDLE_LOCK_MINUTES: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    /// The machine's host name (one RFC 1123 label).
    pub hostname: String,
    pub network: Network,
    pub ssh: Ssh,
    pub storage: Storage,
    pub attic: Attic,
    pub backup: Backup,
    pub updates: Updates,
    pub ui: Ui,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            hostname: DEFAULT_HOSTNAME.into(),
            network: Network::default(),
            ssh: Ssh::default(),
            storage: Storage::default(),
            attic: Attic::default(),
            backup: Backup::default(),
            updates: Updates::default(),
            ui: Ui::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkMode {
    #[default]
    Dhcp,
    Static,
}

/// How the machine gets its address. With `mode = "dhcp"` the static fields are kept
/// (so switching back and forth in the UI loses nothing) but ignored.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Network {
    pub mode: NetworkMode,
    /// Match this interface by name (`ens18`). Empty: every Ethernet interface.
    pub interface: String,
    /// Static mode: the machine's address, `192.0.2.10` or `2001:db8::10`.
    pub address: String,
    /// Static mode: the prefix length, `24`.
    pub prefix: Option<u8>,
    /// Static mode: the default gateway. Same family as `address`. May be empty.
    pub gateway: String,
    /// Static mode: DNS servers, at least one.
    pub dns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ssh {
    /// Public keys allowed to log in, one `authorized_keys` line each
    /// (`ssh-ed25519 AAAA… comment`). No key options.
    pub authorized_keys: Vec<String>,
}

/// The S3 bucket that holds the cache's data. The keys are in `secrets.env`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Storage {
    /// `https://fsn1.your-objectstorage.com`: scheme, host, optional port, nothing else.
    pub endpoint: String,
    /// The S3 region name (Hetzner uses the location code, `fsn1`).
    pub region: String,
    pub bucket: String,
}

/// Hetzner Object Storage locations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HetznerRegion {
    Fsn1,
    Nbg1,
    Hel1,
}

impl HetznerRegion {
    pub const ALL: [HetznerRegion; 3] = [Self::Fsn1, Self::Nbg1, Self::Hel1];

    /// The location code, also the S3 region name.
    pub fn id(self) -> &'static str {
        match self {
            Self::Fsn1 => "fsn1",
            Self::Nbg1 => "nbg1",
            Self::Hel1 => "hel1",
        }
    }

    /// For the picker.
    pub fn label(self) -> &'static str {
        match self {
            Self::Fsn1 => "Falkenstein (fsn1)",
            Self::Nbg1 => "Nuremberg (nbg1)",
            Self::Hel1 => "Helsinki (hel1)",
        }
    }

    /// `https://<region>.your-objectstorage.com`
    pub fn endpoint(self) -> String {
        format!("https://{}.your-objectstorage.com", self.id())
    }
}

impl FromStr for HetznerRegion {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|r| r.id() == s)
            .ok_or_else(|| format!("unknown Hetzner region {s:?} (fsn1, nbg1 or hel1)"))
    }
}

impl fmt::Display for HetznerRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl Storage {
    /// What picking a Hetzner region in the UI fills in. The bucket is left as it was.
    pub fn apply_hetzner_preset(&mut self, region: HetznerRegion) {
        self.endpoint = region.endpoint();
        self.region = region.id().to_string();
    }

    /// A storage section for a Hetzner region.
    pub fn hetzner(region: HetznerRegion, bucket: impl Into<String>) -> Self {
        Self {
            endpoint: region.endpoint(),
            region: region.id().to_string(),
            bucket: bucket.into(),
        }
    }

    /// The preset the current endpoint and region match exactly, if any (so the UI can
    /// show the picker rather than the custom fields).
    pub fn hetzner_preset(&self) -> Option<HetznerRegion> {
        HetznerRegion::ALL
            .into_iter()
            .find(|r| self.region == r.id() && self.endpoint.trim_end_matches('/') == r.endpoint())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attic {
    /// The URL clients reach the cache at (atticd's `api-endpoint`). Behind the
    /// reverse proxy, so it is not this machine's address.
    pub public_url: String,
    /// The binary cache's name. Letters, digits, `-`, `_`, `+`; at most 50.
    pub cache_name: String,
    /// Delete store paths nobody has fetched for this many days. 0 keeps everything.
    pub retention_days: u32,
    /// The port atticd listens on, behind the proxy. 1024 or higher.
    pub listen_port: u16,
    /// The reverse proxy's address (`203.0.113.7`) or network (`203.0.113.0/24`), the
    /// only source allowed to reach `listen_port`.
    pub allowed_proxy: String,
    /// The cache's public signing key (`cakeos:AbC…=`), once it exists. Until it is
    /// set, the appliance's own nix.conf does not use the cache.
    pub public_key: String,
}

impl Default for Attic {
    fn default() -> Self {
        Self {
            public_url: DEFAULT_PUBLIC_URL.into(),
            cache_name: DEFAULT_CACHE_NAME.into(),
            retention_days: DEFAULT_RETENTION_DAYS,
            listen_port: DEFAULT_LISTEN_PORT,
            allowed_proxy: String::new(),
            public_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Backup {
    /// Replicate the SQLite database to the bucket with Litestream.
    pub litestream: bool,
    /// The replica's path inside the bucket, exactly (no extra segment is added).
    pub prefix: String,
}

impl Default for Backup {
    fn default() -> Self {
        Self {
            litestream: true,
            prefix: DEFAULT_BACKUP_PREFIX.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Where `appliance.json` is published.
    pub manifest_url: String,
    /// How often the update check runs, in hours (1 to 168).
    pub check_interval_hours: u32,
    /// Post the Discord alert again when an update is still unapplied after this many
    /// days. 0 turns the reminder off.
    pub reminder_after_days: u32,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            manifest_url: DEFAULT_MANIFEST_URL.into(),
            check_interval_hours: DEFAULT_CHECK_INTERVAL_HOURS,
            reminder_after_days: DEFAULT_REMINDER_AFTER_DAYS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ui {
    /// Freeze the haiiro blobs (the appliance renders on the CPU, so this is on by default).
    pub reduced_motion: bool,
    /// Lock the dashboard behind the PIN after this many idle minutes (1 to 240).
    pub idle_lock_minutes: u32,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            reduced_motion: true,
            idle_lock_minutes: DEFAULT_IDLE_LOCK_MINUTES,
        }
    }
}

impl Settings {
    /// Read a settings file. Parses only; call [`Settings::validate`] for the rules.
    ///
    /// A file written by a newer schema is an error, because quietly dropping fields
    /// the next save would then lose is worse than refusing.
    pub fn load(path: &Path) -> Result<Settings> {
        let text = std::fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
        Self::from_toml(&text, path)
    }

    /// Like [`Settings::load`], but a missing file gives the defaults (first boot).
    pub fn load_or_default(path: &Path) -> Result<Settings> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_toml(&text, path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(Error::io(path, e)),
        }
    }

    /// Parse TOML text. `origin` is only used in error messages.
    pub fn from_toml(text: &str, origin: &Path) -> Result<Settings> {
        let s: Settings = toml::from_str(text).map_err(|e| Error::Parse {
            path: PathBuf::from(origin),
            message: e.to_string(),
        })?;
        if s.schema_version > SCHEMA_VERSION {
            return Err(Error::NewerSchema {
                path: PathBuf::from(origin),
                found: s.schema_version,
                supported: SCHEMA_VERSION,
            });
        }
        Ok(s)
    }

    pub fn to_toml(&self) -> String {
        // Serialising these plain structs cannot fail.
        let mut out = String::from("# Managed by cakeos-attic. Edit it in the dashboard.\n");
        out.push_str(&toml::to_string_pretty(self).unwrap_or_default());
        out
    }

    /// Write the file atomically with mode 0644 (it holds nothing secret). Does not
    /// validate: a half-filled form can be saved.
    pub fn save(&self, path: &Path) -> Result<()> {
        fsio::atomic_write_creating(path, self.to_toml().as_bytes(), 0o644)
            .map_err(|e| Error::io(path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_plan() {
        let s = Settings::default();
        assert_eq!(s.attic.public_url, "https://attic.haiiro.moe/");
        assert_eq!(s.attic.cache_name, "cakeos");
        assert_eq!(s.attic.retention_days, 30);
        assert_eq!(s.attic.listen_port, 8080);
        assert_eq!(s.updates.check_interval_hours, 6);
        assert_eq!(s.updates.reminder_after_days, 7);
        assert_eq!(s.ui.idle_lock_minutes, 5);
        assert!(s.backup.litestream);
        assert_eq!(s.network.mode, NetworkMode::Dhcp);
    }

    #[test]
    fn hetzner_presets() {
        assert_eq!(
            HetznerRegion::Fsn1.endpoint(),
            "https://fsn1.your-objectstorage.com"
        );
        assert_eq!(
            HetznerRegion::Nbg1.endpoint(),
            "https://nbg1.your-objectstorage.com"
        );
        assert_eq!(
            HetznerRegion::Hel1.endpoint(),
            "https://hel1.your-objectstorage.com"
        );
        let mut st = Storage {
            bucket: "mine".into(),
            ..Storage::default()
        };
        assert_eq!(st.hetzner_preset(), None);
        st.apply_hetzner_preset(HetznerRegion::Hel1);
        assert_eq!(st.hetzner_preset(), Some(HetznerRegion::Hel1));
        assert_eq!(st.bucket, "mine");
        st.endpoint = "http://localhost:9000".into();
        assert_eq!(st.hetzner_preset(), None);
        assert!("xyz".parse::<HetznerRegion>().is_err());
    }

    #[test]
    fn partial_file_loads_with_defaults() {
        let s = Settings::from_toml(
            "hostname = \"vault\"\n[storage]\nbucket = \"b\"\n",
            Path::new("t"),
        )
        .unwrap();
        assert_eq!(s.hostname, "vault");
        assert_eq!(s.storage.bucket, "b");
        assert_eq!(s.attic.cache_name, "cakeos");
    }

    #[test]
    fn unknown_keys_are_ignored_but_newer_schema_is_refused() {
        assert!(
            Settings::from_toml("future_thing = 1\n[ui]\nsparkles = true\n", Path::new("t"))
                .is_ok()
        );
        assert!(matches!(
            Settings::from_toml("schema_version = 99\n", Path::new("t")),
            Err(Error::NewerSchema { found: 99, .. })
        ));
    }

    #[test]
    fn bad_toml_is_a_parse_error_naming_the_file() {
        let e = Settings::from_toml("hostname = [\n", Path::new("/x/settings.toml")).unwrap_err();
        assert!(e.to_string().starts_with("/x/settings.toml:"));
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub/settings.toml");
        let mut s = Settings {
            hostname: "round".into(),
            ..Settings::default()
        };
        s.network.mode = NetworkMode::Static;
        s.network.address = "192.0.2.10".into();
        s.network.prefix = Some(24);
        s.network.dns = vec!["1.1.1.1".into(), "9.9.9.9".into()];
        s.ssh.authorized_keys = vec!["ssh-ed25519 AAAA x".into()];
        s.storage = Storage::hetzner(HetznerRegion::Fsn1, "bkt");
        s.attic.allowed_proxy = "203.0.113.7".into();
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p).unwrap(), s);
        use std::os::unix::fs::MetadataExt;
        assert_eq!(std::fs::metadata(&p).unwrap().mode() & 0o7777, 0o644);
    }

    #[test]
    fn load_or_default_on_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load_or_default(&dir.path().join("nope.toml")).unwrap();
        assert_eq!(s, Settings::default());
    }
}
