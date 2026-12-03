//! `cakeos-attic-ctl`: the one privileged process of the CakeOS Attic appliance.
//!
//! It runs as root and listens on a Unix socket that only the `cakeos-attic` group can
//! reach. The dashboard (and the setup app, the updater, and an admin over SSH) send it
//! one JSON request per line; it answers with zero or more progress lines and one final
//! line. See [`protocol`] for the wire format and every call.
//!
//! Everything that crosses the socket is untrusted: [`check`] validates every argument
//! before it reaches a file or a command line, commands run with a cleared environment
//! ([`exec`]), secrets go to child processes on stdin or in their environment, never in
//! argv, and a system update is only activated when it carries a signature from this
//! cache's own key ([`nixsig`]).
//!
//! The modules are usable as a library, so the setup app can run the same steps without
//! the daemon (on the installer ISO there is no daemon).

pub mod apply;
pub mod auth;
pub mod backup;
pub mod cache;
pub mod check;
pub mod client;
pub mod config;
pub mod curl;
pub mod error;
pub mod exec;
pub mod nixsig;
pub mod protocol;
pub mod server;
pub mod status;
pub mod storage;
pub mod system;
pub mod time;
pub mod tokens;
pub mod update;

pub use client::Client;
pub use config::Config;
pub use error::{CtlError, ErrorCode};
