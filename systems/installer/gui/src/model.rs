//! The steps, the answers and what the machine and the install report.

use std::collections::VecDeque;

use serde_json::json;

use crate::backend::{Desktop, Disk};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Welcome,
    Disk,
    Desktop,
    Account,
    Region,
    Software,
    System,
    Review,
    Install,
}

pub const STEPS: [Step; 9] = [
    Step::Welcome,
    Step::Disk,
    Step::Desktop,
    Step::Account,
    Step::Region,
    Step::Software,
    Step::System,
    Step::Review,
    Step::Install,
];

impl Step {
    pub fn id(self) -> &'static str {
        match self {
            Step::Welcome => "welcome",
            Step::Disk => "disk",
            Step::Desktop => "desktop",
            Step::Account => "account",
            Step::Region => "region",
            Step::Software => "software",
            Step::System => "system",
            Step::Review => "review",
            Step::Install => "install",
        }
    }
}

/// One of a few fixed choices, with the words the installer shows for it.
pub struct Choice {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

const fn choice(id: &'static str, name: &'static str, description: &'static str) -> Choice {
    Choice {
        id,
        name,
        description,
    }
}

pub const LAYOUTS: [&str; 25] = [
    "us", "hu", "de", "fr", "es", "it", "pl", "cz", "sk", "ro", "hr", "si", "rs", "gb", "dk", "no", "se",
    "fi", "nl", "pt", "tr", "ru", "ua", "jp", "kr",
];

pub const GROUPS: [Choice; 7] = [
    choice(
        "gaming",
        "gaming",
        "Steam, Proton, gamescope, Prism Launcher, mod managers",
    ),
    choice(
        "creative",
        "creative",
        "OBS Studio, Blockbench, draw.io, screen recording",
    ),
    choice(
        "development",
        "development",
        "VSCodium, Neovim, JetBrains IDEA, toolchains, language servers",
    ),
    choice(
        "office",
        "office",
        "OnlyOffice, Teams, Proton Pass, mail, Synology Drive",
    ),
    choice("communication", "communication", "Discord (Vesktop)"),
    choice("media", "media", "Spotify with Spicetify, Plexamp"),
    choice(
        "flatpak",
        "flatpak",
        "TeamSpeak, Tauon, HandBrake, Stremio, Karere",
    ),
];

pub const HARDWARE: [Choice; 3] = [
    choice("tablet", "drawing tablets", "OpenTabletDriver"),
    choice("airpods", "airpods", "LibrePods for AirPods controls"),
    choice("vpn", "vpn", "Mullvad VPN client"),
];

pub const KERNELS: [Choice; 3] = [
    choice("latest", "latest", "Newest mainline kernel"),
    choice(
        "cachyos",
        "cachyos",
        "Scheduler-patched, better desktop and game latency",
    ),
    choice("lts", "lts", "Long-term support, most conservative"),
];

pub const STAGES: [(&str, &str); 5] = [
    ("partition", "partition the disk"),
    ("copy", "copy CakeOS"),
    ("hardware", "detect hardware"),
    ("config", "write your configuration"),
    ("build", "build and install the system"),
];

/// `list` with `id` added at the end (`on`) or taken out.
pub fn toggled(list: &[String], id: &str, on: bool) -> Vec<String> {
    let mut rest: Vec<String> = list.iter().filter(|x| *x != id).cloned().collect();
    if on {
        rest.push(id.to_string());
    }
    rest
}

/// What the probe found.
#[derive(Debug)]
pub struct Machine {
    pub probing: bool,
    pub online: bool,
    pub has_wifi: bool,
    pub ram_gb: u32,
    pub disks: Vec<Disk>,
    pub desktops: Vec<Desktop>,
    pub timezones: Vec<String>,
    pub mainframe_device: String,
    /// The kernel made for this PC (modules/cakeos/mainframe-pc.json), empty on any other.
    pub pc_kernel: String,
    /// Why the probe could not look at the machine, empty when it could.
    pub probe_error: String,
}

impl Machine {
    /// The kernels to choose from, each with its description. This PC's own comes first.
    pub fn kernels(&self) -> Vec<(String, &'static str)> {
        let own = Some((
            self.pc_kernel.clone(),
            "This looks like the Mainframe PC, and this kernel is made for it",
        ));
        own.filter(|k| !k.0.is_empty())
            .into_iter()
            .chain(
                KERNELS
                    .iter()
                    .filter(|k| k.id != self.pc_kernel)
                    .map(|k| (k.id.to_string(), k.description)),
            )
            .collect()
    }

    /// What the disk step says when it has no disk to offer. A probe that failed knows nothing
    /// about the disks, and must not say that none fits.
    pub fn no_disks(&self) -> String {
        if self.probe_error.is_empty() {
            "No disk fits. CakeOS needs a disk of at least 50 GB that is not a USB drive.".into()
        } else {
            format!(
                "Couldn't look at this machine's disks. Look again, or use the text installer \
                 from the first step. The error: {}",
                self.probe_error
            )
        }
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            probing: true,
            online: false,
            has_wifi: false,
            ram_gb: 0,
            disks: Vec::new(),
            desktops: Vec::new(),
            timezones: Vec::new(),
            mainframe_device: String::new(),
            pc_kernel: String::new(),
            probe_error: String::new(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Wifi {
    pub networks: Vec<String>,
    pub scanning: bool,
    pub connecting: bool,
    pub error: String,
    pub ssid: String,
    pub password: String,
}

/// Every answer.
#[derive(Debug)]
pub struct Answers {
    pub disk: String,
    pub desktop: String,
    pub hostname: String,
    pub username: String,
    pub user_password: String,
    pub user_password_again: String,
    pub root_password: String,
    pub root_password_again: String,
    pub auto_login: bool,
    pub mainframe: bool,
    pub mainframe_ssh: bool,
    pub time_zone: String,
    pub layouts: Vec<String>,
    pub hu_qwerty: bool,
    pub groups: Vec<String>,
    pub hardware: Vec<String>,
    pub kernel: String,
    /// The kernel was picked on the page, so recognising the PC no longer changes it.
    pub kernel_by_hand: bool,
    pub swap_size: String,
    pub tmpfs_tmp: bool,
    pub tmpfs_etc: bool,
}

impl Default for Answers {
    fn default() -> Self {
        Self {
            disk: String::new(),
            desktop: String::new(),
            hostname: "cakeos".into(),
            username: "cakeos".into(),
            user_password: String::new(),
            user_password_again: String::new(),
            root_password: String::new(),
            root_password_again: String::new(),
            auto_login: false,
            mainframe: false,
            mainframe_ssh: false,
            time_zone: "Europe/Budapest".into(),
            layouts: vec!["us".into()],
            hu_qwerty: true,
            groups: Vec::new(),
            hardware: Vec::new(),
            kernel: "latest".into(),
            kernel_by_hand: false,
            swap_size: String::new(),
            tmpfs_tmp: false,
            tmpfs_etc: false,
        }
    }
}

/// `^[a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$`, as NixOS has it.
pub fn hostname_valid(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.len() <= 63
        && !s.ends_with('-')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// System accounts and Nix keywords: `TAKEN_NAMES` in backend.sh.
fn username_taken(s: &str) -> bool {
    const TAKEN: &[&str] = &[
        "root",
        "nobody",
        "messagebus",
        "sshd",
        "daemon",
        "avahi",
        "colord",
        "cups",
        "flatpak",
        "fwupd-refresh",
        "gdm",
        "gdm-greeter",
        "geoclue",
        "gnome-remote-desktop",
        "greeter",
        "nm-iodine",
        "nm-openvpn",
        "nscd",
        "polkituser",
        "rpc",
        "rtkit",
        "sddm",
        "wpa_supplicant",
        "nixbld",
        "if",
        "then",
        "else",
        "assert",
        "with",
        "let",
        "in",
        "rec",
        "inherit",
    ];
    let numbered = |prefix: &str| {
        s.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    TAKEN.contains(&s) || s.starts_with("systemd-") || numbered("nixbld") || numbered("gdm-greeter-")
}

/// `^[a-z_][a-z0-9_-]{0,31}$`, and not taken.
pub fn username_valid(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && s.len() <= 32
        && !username_taken(s)
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

impl Answers {
    /// This PC's own kernel was `before` and is `now` (empty: not this PC). It is picked unless
    /// another was, and dropped with the PC, since nothing lists it then.
    pub fn recognised(&mut self, before: &str, now: &str) {
        let listed = KERNELS.iter().any(|k| k.id == self.kernel);
        if now.is_empty() && self.kernel == before && (!listed || !self.kernel_by_hand) {
            self.kernel = KERNELS[0].id.into();
            self.kernel_by_hand = false;
        } else if !now.is_empty() && !self.kernel_by_hand {
            self.kernel = now.into();
        }
    }

    pub fn account_valid(&self) -> bool {
        hostname_valid(&self.hostname)
            && username_valid(&self.username)
            && !self.user_password.is_empty()
            && self.user_password == self.user_password_again
            && !self.root_password.is_empty()
            && self.root_password == self.root_password_again
    }

    /// `^[0-9]+[GM]$`
    pub fn swap_valid(&self) -> bool {
        let s = &self.swap_size;
        s.len() >= 2
            && (s.ends_with('G') || s.ends_with('M'))
            && s[..s.len() - 1].chars().all(|c| c.is_ascii_digit())
    }

    pub fn swap_number(&self) -> Option<u32> {
        let digits: String = self.swap_size.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok().filter(|n| *n > 0)
    }

    pub fn keyboard_layouts(&self) -> Vec<String> {
        self.layouts
            .iter()
            .map(|l| {
                if l == "hu" && self.hu_qwerty {
                    "hu+qwerty".to_string()
                } else {
                    l.clone()
                }
            })
            .collect()
    }

    /// The answers file the backend's `install` reads.
    pub fn json(&self, ram_gb: u32) -> serde_json::Value {
        let label = std::env::var("MAINFRAME_LABEL")
            .ok()
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| "Large".into());
        json!({
            "disk": self.disk,
            "desktop": self.desktop,
            "hostname": self.hostname,
            "username": self.username,
            "userPassword": self.user_password,
            "rootPassword": self.root_password,
            "autoLogin": self.auto_login,
            "mainframe": {
                "enable": self.mainframe,
                "device": if self.mainframe { format!("/dev/disk/by-label/{label}") } else { String::new() },
                "linkSsh": self.mainframe && self.mainframe_ssh,
            },
            "timeZone": self.time_zone,
            "keyboardLayouts": self.keyboard_layouts(),
            "groups": self.groups,
            "hardware": self.hardware,
            "kernel": self.kernel,
            "swapSize": self.swap_size,
            "tmpfs": {
                "tmp": ram_gb > 16 && self.tmpfs_tmp,
                "etc": ram_gb > 16 && self.tmpfs_etc,
            },
        })
    }

    /// What the backend will write into gen/cakeos.nix, passwords left out.
    pub fn nix(&self, disk: Option<&Disk>, ram_gb: u32) -> Vec<String> {
        let s = |v: &str| format!("\"{v}\"");
        let list = |xs: &[String]| {
            let inner: Vec<String> = xs.iter().map(|x| s(x)).collect();
            if inner.is_empty() {
                "[ ]".to_string()
            } else {
                format!("[ {} ]", inner.join(" "))
            }
        };
        let mut head = format!("# disko: {}", self.disk);
        if let Some(d) = disk {
            if !d.model.is_empty() {
                head += &format!(", {}", d.model);
            }
            if !d.size.is_empty() {
                head += &format!(", {}", d.size);
            }
        }
        head += &format!(", swap {}", self.swap_size);
        let mut lines = vec![
            head,
            format!("networking.hostName = {};", s(&self.hostname)),
            format!("users.users.{}.isNormalUser = true;", self.username),
            "cakeos = {".into(),
            format!("  desktop = {};", s(&self.desktop)),
            format!("  primaryUser = {};", s(&self.username)),
            format!("  autoLogin = {};", self.auto_login),
            "  personal.enable = false;".into(),
        ];
        if self.mainframe {
            lines.push("  mainframe.enable = true;".into());
            lines.push(format!("  mainframe.linkSsh = {};", self.mainframe_ssh));
        }
        lines.extend([
            format!("  kernel = {};", s(&self.kernel)),
            format!("  timeZone = {};", s(&self.time_zone)),
            format!("  keyboardLayouts = {};", list(&self.keyboard_layouts())),
            format!("  groups = {};", list(&self.groups)),
            format!("  hardware = {};", list(&self.hardware)),
            "};".into(),
        ]);
        if ram_gb > 16 && self.tmpfs_tmp {
            lines.push("fileSystems.\"/tmp\".fsType = \"tmpfs\";".into());
            lines.push("fileSystems.\"/var/cache\".fsType = \"tmpfs\";".into());
        }
        if ram_gb > 16 && self.tmpfs_etc {
            lines.push("fileSystems.\"/etc\".fsType = \"tmpfs\";".into());
        }
        lines
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Running,
    Done,
    Failed,
}

/// The install as the backend reports it.
#[derive(Debug, Default)]
pub struct Install {
    pub phase: Phase,
    pub stage: String,
    pub stages_done: Vec<String>,
    pub status: String,
    pub log: VecDeque<String>,
    pub crash_report: String,
    pub error: String,
    pub show_log: bool,
}

impl Install {
    /// One line of the backend's output: `::stage <id> <words>`, `::crash <path>`,
    /// `::error <words>`, or plain output (a `[12:00:00] ...` line becomes the status).
    pub fn consume(&mut self, line: String) {
        if let Some(rest) = line.strip_prefix("::stage ") {
            let (id, words) = rest.split_once(' ').unwrap_or((rest, ""));
            if !self.stage.is_empty() {
                let done = std::mem::take(&mut self.stage);
                self.stages_done.push(done);
            }
            self.stage = id.to_string();
            self.status = words.to_string();
            return;
        }
        if let Some(rest) = line.strip_prefix("::crash ") {
            self.crash_report = rest.to_string();
            return;
        }
        if let Some(rest) = line.strip_prefix("::error ") {
            self.error = rest.to_string();
            return;
        }
        if line.starts_with('[') && line[1..].starts_with(|c: char| c.is_ascii_digit()) {
            self.status = line.clone();
        }
        self.log.push_back(line);
        while self.log.len() > 400 {
            self.log.pop_front();
        }
    }

    pub fn finished(&self) -> usize {
        if self.phase == Phase::Done {
            STAGES.len()
        } else {
            self.stages_done.len()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_probe_is_not_an_empty_machine() {
        let mut machine = Machine::default();
        assert!(machine.no_disks().starts_with("No disk fits"));
        machine.probe_error = "probe failed: boom".into();
        assert!(!machine.no_disks().contains("No disk fits"));
        assert!(machine.no_disks().contains("boom"));
    }

    #[test]
    fn names() {
        assert!(hostname_valid("cakeos"));
        assert!(hostname_valid("9-lives"));
        assert!(!hostname_valid("-x"));
        assert!(!hostname_valid(""));
        assert!(!hostname_valid(&"a".repeat(64)));
        assert!(!hostname_valid("box-"));
        assert!(username_valid("_majo-2"));
        assert!(username_valid("rooty"));
        for taken in ["root", "nobody", "if", "messagebus", "nixbld1", "systemd-oom"] {
            assert!(!username_valid(taken), "{taken}");
        }
        assert!(!username_valid("Majo"));
        assert!(!username_valid("2x"));
        assert!(!username_valid(&"a".repeat(33)));
    }

    #[test]
    fn swap() {
        let mut a = Answers::default();
        for (s, ok) in [
            ("16G", true),
            ("512M", true),
            ("G", false),
            ("16", false),
            ("1.5G", false),
        ] {
            a.swap_size = s.into();
            assert_eq!(a.swap_valid(), ok, "{s}");
        }
    }

    #[test]
    fn a_new_install_has_no_personal_settings() {
        let lines = Answers::default().nix(None, 8);
        assert!(lines.contains(&"  personal.enable = false;".to_string()));
    }

    #[test]
    fn stages_and_status() {
        let mut i = Install::default();
        i.consume("::stage partition wiping /dev/vda".into());
        i.consume("[12:00:01] disko".into());
        i.consume("::stage copy copying".into());
        i.consume("::error boom".into());
        assert_eq!(i.stage, "copy");
        assert_eq!(i.stages_done, vec!["partition"]);
        assert_eq!(i.status, "copying");
        assert_eq!(i.error, "boom");
        assert_eq!(i.log.len(), 1);
    }

    #[test]
    fn answers_hide_tmpfs_on_small_machines() {
        let a = Answers {
            tmpfs_tmp: true,
            layouts: vec!["hu".into(), "us".into()],
            ..Answers::default()
        };
        let j = a.json(8);
        assert_eq!(j["tmpfs"]["tmp"], false);
        assert_eq!(j["keyboardLayouts"], json!(["hu+qwerty", "us"]));
        assert_eq!(a.json(32)["tmpfs"]["tmp"], true);
    }
}
