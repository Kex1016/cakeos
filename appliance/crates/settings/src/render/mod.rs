//! Renderers: turn validated settings into the config files the appliance's services read
//! from `/run/cakeos-attic`. Every renderer is a pure function from [`Parsed`] to text, so
//! the output is tested against golden files without touching the disk.
//!
//! None of the rendered files holds a secret. atticd and Litestream take their keys from
//! the environment (`secrets.env` is their `EnvironmentFile=`), so the whole directory can
//! be world-readable and is rebuilt from scratch on every boot or "Apply".

mod atticd;
mod litestream;
mod networkd;
mod nftables;
mod nix_conf;
mod ssh;

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result, ValidationErrors};
use crate::fsio;
use crate::schema::{STATE_DIR, Settings};
use crate::validate::Parsed;

/// atticd's `server.toml` (`atticd --config … --mode monolithic`).
pub const ATTICD_TOML: &str = "atticd.toml";
/// Litestream's config. Absent when `backup.litestream` is off: start the unit only if
/// this file exists (`ConditionPathExists=`).
pub const LITESTREAM_YML: &str = "litestream.yml";
/// For `/run/systemd/network` (link or copy it there, then `networkctl reload`).
pub const NETWORK_FILE: &str = "10-cakeos-attic.network";
/// Included by the system's nix.conf: `!include /run/cakeos-attic/nix.conf`.
pub const NIX_CONF: &str = "nix.conf";
/// sshd's `AuthorizedKeysFile` for the login user.
pub const AUTHORIZED_KEYS: &str = "authorized_keys";
/// A self-contained nftables ruleset: `nft -f /run/cakeos-attic/nftables.nft`.
pub const NFTABLES_NFT: &str = "nftables.nft";
/// One line: the host name.
pub const HOSTNAME_FILE: &str = "hostname";

/// Every file name a render can produce, so a re-render can remove stale ones.
pub const ALL_FILES: [&str; 7] = [
    ATTICD_TOML,
    LITESTREAM_YML,
    NETWORK_FILE,
    NIX_CONF,
    AUTHORIZED_KEYS,
    NFTABLES_NFT,
    HOSTNAME_FILE,
];

#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// Where the appliance keeps its state; atticd's database lives in `<state_dir>/atticd`.
    pub state_dir: PathBuf,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            state_dir: PathBuf::from(STATE_DIR),
        }
    }
}

impl RenderOptions {
    /// The SQLite file atticd and Litestream share.
    pub fn database_path(&self) -> PathBuf {
        self.state_dir.join("atticd").join("server.db")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedFile {
    pub name: &'static str,
    pub contents: String,
}

/// The result of one render: the files to write, and the managed files that must not exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub files: Vec<RenderedFile>,
    pub absent: Vec<&'static str>,
}

impl Rendered {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.contents.as_str())
    }

    /// Write every file into `dir` (created if needed), each atomically with mode 0644,
    /// and delete the ones that no longer apply. Leaves files it does not manage alone.
    pub fn write_to(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        for f in &self.files {
            let path = dir.join(f.name);
            fsio::atomic_write(&path, f.contents.as_bytes(), 0o644)
                .map_err(|e| Error::io(&path, e))?;
        }
        for name in &self.absent {
            let path = dir.join(name);
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(&path, e)),
            }
        }
        Ok(())
    }
}

/// Validate `settings` and render everything.
pub fn render(
    settings: &Settings,
    opts: &RenderOptions,
) -> std::result::Result<Rendered, ValidationErrors> {
    let parsed = settings.parse()?;
    render_parsed(&parsed, opts)
}

/// Render from an already validated settings file.
pub fn render_parsed(
    parsed: &Parsed,
    opts: &RenderOptions,
) -> std::result::Result<Rendered, ValidationErrors> {
    let state = opts.state_dir.to_string_lossy();
    if !opts.state_dir.is_absolute()
        || state
            .chars()
            .any(|c| c.is_control() || c == '"' || c == '\\')
    {
        let mut e = ValidationErrors::default();
        e.push(
            "state_dir",
            "The state directory must be an absolute path without quotes or backslashes.",
        );
        return Err(e);
    }

    let mut files = vec![
        RenderedFile {
            name: HOSTNAME_FILE,
            contents: format!("{}\n", parsed.hostname),
        },
        RenderedFile {
            name: NETWORK_FILE,
            contents: networkd::render(parsed),
        },
        RenderedFile {
            name: AUTHORIZED_KEYS,
            contents: ssh::render(parsed),
        },
        RenderedFile {
            name: NIX_CONF,
            contents: nix_conf::render(parsed),
        },
        RenderedFile {
            name: NFTABLES_NFT,
            contents: nftables::render(parsed),
        },
        RenderedFile {
            name: ATTICD_TOML,
            contents: atticd::render(parsed, opts),
        },
    ];
    let mut absent = Vec::new();
    if parsed.backup_litestream {
        files.push(RenderedFile {
            name: LITESTREAM_YML,
            contents: litestream::render(parsed, opts),
        });
    } else {
        absent.push(LITESTREAM_YML);
    }
    Ok(Rendered { files, absent })
}

pub(crate) const BANNER: &str = "Generated by cakeos-attic-settings from /var/lib/cakeos-attic/settings.toml. Do not edit: it is rebuilt at every boot and on Apply.";

/// A TOML basic string (also valid as a YAML double-quoted scalar).
pub(crate) fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
