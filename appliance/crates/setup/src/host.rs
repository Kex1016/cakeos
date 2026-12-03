//! What setup asks of the machine it runs on. [`crate::real::Real`] is the installer ISO;
//! [`crate::demo::Demo`] stands in for it in screenshots and tests, with a disk, a network
//! and a bucket that do not exist.

use cakeos_attic_settings::{Network, Secrets, Settings};

/// A disk that can be installed to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    /// `/dev/sda`.
    pub path: String,
    pub size: u64,
    /// `QEMU HARDDISK`, or the bus when the disk has no model.
    pub model: String,
    /// The disk already holds partitions (shown, so nobody erases the wrong one by accident).
    pub partitions: usize,
}

/// An Ethernet interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iface {
    pub name: String,
    pub mac: String,
    /// IPv4 and IPv6 addresses it has right now, with prefix (`10.0.0.5/24`).
    pub addresses: Vec<String>,
}

/// What the installer's own network looks like right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live {
    pub ifaces: Vec<Iface>,
    pub default_route: bool,
}

impl Live {
    /// `10.0.0.5/24 on ens18`, or `no address yet`.
    pub fn summary(&self) -> String {
        self.ifaces
            .iter()
            .find_map(|i| i.addresses.first().map(|a| format!("{a} on {}", i.name)))
            .unwrap_or_else(|| "no address yet".into())
    }
}

/// What the bucket holds under the backup prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Backup {
    /// A Litestream replica: its newest file's time and transaction id.
    Found {
        latest: Option<String>,
        txid: Option<String>,
    },
    None,
}

/// The answer to "test the connection".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tested {
    pub ok: bool,
    pub message: String,
}

/// One install run's inputs.
#[derive(Clone, Debug)]
pub struct Plan {
    pub disk: String,
    /// The appliance system to install (a store path).
    pub system: String,
    /// Where the target is mounted (`/mnt`).
    pub root: String,
    pub settings: Settings,
    pub secrets: Secrets,
    pub pin: String,
    pub restore: bool,
    pub restore_timestamp: Option<String>,
    pub ci_token_days: u32,
}

/// What the install made, for the Done screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// `https://attic.haiiro.moe/cakeos`.
    pub substituter: String,
    pub cache: String,
    /// `cakeos:base64…`; None when the cache could not be set up from the installer (first
    /// boot does it then, and the dashboard shows the key).
    pub public_key: Option<String>,
    /// The CI push token, shown once.
    pub ci_token: Option<String>,
    pub ci_token_expires: Option<String>,
    /// Why the cache was not set up here, when it was not.
    pub cache_note: Option<String>,
    /// The database came from the backup.
    pub restored: bool,
}

/// The install's stages, in order. Some are skipped (restore when starting fresh).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Partition,
    Settings,
    Restore,
    System,
    Cache,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Stage::Partition => "erase and partition the disk",
            Stage::Settings => "write the settings and keys",
            Stage::Restore => "restore the database",
            Stage::System => "copy the system",
            Stage::Cache => "set up the cache",
        }
    }

    pub fn for_plan(restore: bool) -> Vec<Stage> {
        let mut v = vec![Stage::Partition, Stage::Settings];
        if restore {
            v.push(Stage::Restore);
        }
        v.extend([Stage::System, Stage::Cache]);
        v
    }
}

/// What the install reports while it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Started(Stage),
    Finished(Stage),
    /// A line of output (nixos-install's, partitioning's), for the log under the stages.
    Log(String),
}

/// The machine setup runs on.
pub trait Host: Send + Sync {
    fn disks(&self) -> Result<Vec<Disk>, String>;
    fn live(&self) -> Live;
    /// The appliance system the ISO carries, if known.
    fn system(&self) -> Option<String>;
    /// Give the installer itself the static address (when it has no route, so the bucket
    /// can be reached before reboot). Returns what was done, in words.
    fn apply_static(&self, network: &Network) -> Result<String, String>;
    fn test_storage(&self, settings: &Settings, secrets: &Secrets) -> Tested;
    fn find_backup(&self, settings: &Settings, secrets: &Secrets) -> Result<Backup, String>;
    fn test_discord(&self, url: &str) -> Tested;
    /// Run one stage of the install.
    fn run(
        &self,
        stage: Stage,
        plan: &Plan,
        outcome: &mut Outcome,
        log: &mut dyn FnMut(String),
    ) -> Result<(), String>;
    fn reboot(&self) -> Result<(), String>;
}

/// The install, stage by stage. Stops at the first stage that fails, except the cache:
/// the system is installed by then, and first boot sets the cache up itself.
pub fn install(
    host: &dyn Host,
    plan: &Plan,
    events: &mut dyn FnMut(Event),
) -> Result<Outcome, (Stage, String)> {
    let mut outcome = Outcome {
        cache: plan.settings.attic.cache_name.clone(),
        substituter: format!(
            "{}{}",
            with_slash(&plan.settings.attic.public_url),
            plan.settings.attic.cache_name
        ),
        restored: plan.restore,
        ..Outcome::default()
    };
    for stage in Stage::for_plan(plan.restore) {
        events(Event::Started(stage));
        let mut log = |line: String| events(Event::Log(line));
        match host.run(stage, plan, &mut outcome, &mut log) {
            Ok(()) => events(Event::Finished(stage)),
            Err(e) if stage == Stage::Cache => {
                outcome.cache_note = Some(e);
                events(Event::Finished(stage));
            }
            Err(e) => return Err((stage, e)),
        }
    }
    Ok(outcome)
}

pub fn with_slash(url: &str) -> String {
    if url.ends_with('/') {
        url.to_string()
    } else {
        format!("{url}/")
    }
}
