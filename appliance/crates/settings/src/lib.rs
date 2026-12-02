//! Settings schema, secrets handling and config renderers for the CakeOS Attic appliance.
//!
//! * [`Settings`] is `/var/lib/cakeos-attic/settings.toml` (nothing secret). `Settings::validate`
//!   / `Settings::parse` report every problem as a [`FieldError`] the UI can show beside the
//!   field.
//! * [`Secrets`] is `secrets.env` (0600, written atomically). [`pin`] hashes and checks the
//!   dashboard PIN (`pin.hash`, argon2id, 0600).
//! * [`render`] turns validated settings into the files the services read from
//!   `/run/cakeos-attic`: atticd, Litestream, systemd-networkd, nix.conf, sshd authorized
//!   keys, an nftables ruleset, the host name.
//!
//! The `cakeos-attic-settings` binary wraps the same functions for boot-time use.

pub mod error;
pub mod fsio;
pub mod net;
pub mod pin;
pub mod render;
pub mod schema;
pub mod secrets;
pub mod validate;

pub use error::{Error, FieldError, Result, ValidationErrors};
pub use render::{RenderOptions, Rendered};
pub use schema::{
    HetznerRegion, Network, NetworkMode, RUN_DIR, SCHEMA_VERSION, STATE_DIR, Settings, Storage,
};
pub use secrets::Secrets;
pub use validate::{Parsed, ParsedNetwork};

/// File names inside [`STATE_DIR`].
pub mod paths {
    pub const SETTINGS: &str = "settings.toml";
    pub const SECRETS: &str = "secrets.env";
    pub const PIN_HASH: &str = "pin.hash";
}
