//! Update check, Discord alerts and apply/rollback for the CakeOS Attic appliance.
//!
//! The appliance system is identical on every install, so an update is just a newer store
//! path that CI already built and pushed to the cache. CI publishes it as `appliance.json`
//! (see [`manifest::Manifest`]). This crate:
//!
//! * [`check`] fetches the manifest, compares its store path with the running system and
//!   posts a Discord embed once per new update (and again as a reminder when it stays
//!   unapplied), remembering what it announced in [`state::State`];
//! * [`apply`] realises the path (signatures are required), points the system profile at
//!   it and switches, or rolls back to the previous generation. It is only ever called
//!   by a person (the dashboard through `cakeos-attic-ctl`, or `cakeos-attic-update apply`
//!   over SSH); nothing here applies an update by itself;
//! * [`discord`] builds the messages and sends them.
//!
//! Everything that touches the outside world sits behind a small trait ([`http::Http`],
//! [`apply::System`]) so the logic is tested without a network, a nix store or root.

pub mod apply;
pub mod check;
pub mod discord;
pub mod error;
pub mod http;
pub mod manifest;
pub mod state;
pub mod time;

pub use error::{Error, Result};
pub use manifest::Manifest;
pub use state::State;

/// Where the updater keeps its memory of what it already announced.
pub const STATE_FILE: &str = "update-state.json";
