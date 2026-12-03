//! `cakeos-attic-ctl`: the daemon (`serve`) and a command line for an admin over SSH.
//!
//! ```text
//! cakeos-attic-ctl serve                      # the daemon (systemd runs it)
//! cakeos-attic-ctl pin reset                  # set a new dashboard PIN (root)
//! cakeos-attic-ctl status | settings | generations
//! cakeos-attic-ctl apply                      # re-apply settings.toml after editing it by hand
//! cakeos-attic-ctl bootstrap [--ci-token-days N]
//! cakeos-attic-ctl token make --subject ci --push --days 365 | token list | token rotate-key --confirm NAME
//! cakeos-attic-ctl storage test | backup status | backup restore --confirm NAME [--timestamp T]
//! cakeos-attic-ctl update status|check|apply|rollback [--mode auto|switch|boot] | update test-discord
//! cakeos-attic-ctl reboot | poweroff
//! cakeos-attic-ctl call '{"op":"status"}'     # any call, as JSON
//! ```
//!
//! Everything but `serve` talks to the daemon over its socket and prints the result as
//! JSON (progress goes to stderr). Exit status: 0 ok, 1 failed, 3 validation errors.

use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

use cakeos_attic_ctl::client::{Client, ClientError};
use cakeos_attic_ctl::config::{Config, SOCKET};
use cakeos_attic_ctl::error::ErrorCode;
use cakeos_attic_ctl::protocol::{
    BackupRestore, CacheBootstrap, Call, Confirm, Mode, PinReset, SettingsApply, SettingsView,
    StorageTestArgs, TokenAccess, TokenMake, UpdateMode,
};
use cakeos_attic_ctl::server;
use cakeos_attic_settings::{RUN_DIR, STATE_DIR};

#[derive(Parser)]
#[command(version, about = "The control daemon of the CakeOS Attic appliance")]
struct Cli {
    /// The daemon's socket.
    #[arg(long, global = true, default_value = SOCKET)]
    socket: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the daemon (as root).
    Serve {
        /// settings.toml, secrets.env, pin.hash, atticd/ and ctl's own state.
        #[arg(long, default_value = STATE_DIR)]
        state_dir: PathBuf,
        /// Where the configs are rendered.
        #[arg(long, default_value = RUN_DIR)]
        run_dir: PathBuf,
    },
    /// The dashboard PIN.
    Pin {
        #[command(subcommand)]
        cmd: PinCmd,
    },
    /// Services, disk, systems and cache size.
    Status,
    /// The saved settings and which secrets are set.
    Settings,
    /// Validate settings.toml and secrets.env as they are on disk, re-render, restart what changed.
    Apply {
        #[arg(long)]
        dry_run: bool,
    },
    /// Create the cache if needed and record its public key.
    Bootstrap {
        /// Also make a push token for CI, valid this many days.
        #[arg(long)]
        ci_token_days: Option<u32>,
    },
    Token {
        #[command(subcommand)]
        cmd: TokenCmd,
    },
    Storage {
        #[command(subcommand)]
        cmd: StorageCmd,
    },
    Backup {
        #[command(subcommand)]
        cmd: BackupCmd,
    },
    /// The system generations.
    Generations,
    Update {
        #[command(subcommand)]
        cmd: UpdateCmd,
    },
    Reboot,
    Poweroff,
    /// Send any call as JSON, e.g. '{"op":"token.list"}'.
    Call {
        json: String,
    },
}

#[derive(Subcommand)]
enum PinCmd {
    /// Set a new PIN without the old one (root only). Reads it twice from the terminal,
    /// or once from stdin.
    Reset,
}

#[derive(Subcommand)]
enum TokenCmd {
    Make(MakeArgs),
    List,
    /// Replace the signing key: every token stops working.
    RotateKey {
        #[arg(long)]
        confirm: String,
    },
}

#[derive(Args)]
struct MakeArgs {
    #[arg(long)]
    subject: String,
    /// Allow uploads (otherwise pull only).
    #[arg(long)]
    push: bool,
    #[arg(long, default_value_t = 365)]
    days: u32,
}

#[derive(Subcommand)]
enum StorageCmd {
    /// List the bucket with the saved settings.
    Test,
}

#[derive(Subcommand)]
enum BackupCmd {
    Status,
    Restore {
        #[arg(long)]
        confirm: String,
        #[arg(long)]
        timestamp: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Auto,
    Switch,
    Boot,
}

impl From<ModeArg> for Mode {
    fn from(m: ModeArg) -> Mode {
        match m {
            ModeArg::Auto => Mode::Auto,
            ModeArg::Switch => Mode::Switch,
            ModeArg::Boot => Mode::Boot,
        }
    }
}

#[derive(Subcommand)]
enum UpdateCmd {
    Status,
    Check,
    Apply {
        #[arg(long, value_enum, default_value = "auto")]
        mode: ModeArg,
    },
    Rollback {
        #[arg(long, value_enum, default_value = "auto")]
        mode: ModeArg,
    },
    TestDiscord,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("cakeos-attic-ctl: {e}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    let call = match cli.command {
        Cmd::Serve { state_dir, run_dir } => {
            let cfg = Config {
                socket: cli.socket.clone(),
                state_dir,
                run_dir,
                ..Config::default()
            };
            if !rustix::process::geteuid().is_root() {
                return Err("the daemon must run as root".into());
            }
            let (listener, from_systemd) =
                server::listener(&cfg).map_err(|e| format!("cannot listen: {e}"))?;
            eprintln!(
                "cakeos-attic-ctl: listening on {}",
                if from_systemd {
                    "the socket systemd passed".to_string()
                } else {
                    cli.socket.display().to_string()
                }
            );
            let result = server::Daemon::new(cfg).run(listener);
            if !from_systemd {
                server::cleanup(&cli.socket);
            }
            result.map_err(|e| e.to_string())?;
            return Ok(ExitCode::SUCCESS);
        }
        Cmd::Pin { cmd: PinCmd::Reset } => Call::PinReset(PinReset {
            pin: read_new_pin()?,
        }),
        Cmd::Status => Call::Status,
        Cmd::Settings => Call::SettingsGet,
        Cmd::Apply { dry_run } => {
            // Re-apply what is on disk: read it through the daemon, send it back.
            let mut c = connect(&cli.socket)?;
            let view: SettingsView = c.call(Call::SettingsGet, |_| {}).map_err(err)?;
            Call::SettingsApply(Box::new(SettingsApply {
                settings: view.settings,
                secrets: Default::default(),
                dry_run,
            }))
        }
        Cmd::Bootstrap { ci_token_days } => Call::CacheBootstrap(CacheBootstrap { ci_token_days }),
        Cmd::Token { cmd } => match cmd {
            TokenCmd::Make(a) => Call::TokenMake(TokenMake {
                subject: a.subject,
                access: if a.push {
                    TokenAccess::Push
                } else {
                    TokenAccess::Pull
                },
                validity_days: a.days,
            }),
            TokenCmd::List => Call::TokenList,
            TokenCmd::RotateKey { confirm } => Call::TokenRotateKey(Confirm { confirm }),
        },
        Cmd::Storage {
            cmd: StorageCmd::Test,
        } => Call::StorageTest(StorageTestArgs::default()),
        Cmd::Backup { cmd } => match cmd {
            BackupCmd::Status => Call::BackupStatus,
            BackupCmd::Restore { confirm, timestamp } => {
                Call::BackupRestore(BackupRestore { confirm, timestamp })
            }
        },
        Cmd::Generations => Call::SystemGenerations,
        Cmd::Update { cmd } => match cmd {
            UpdateCmd::Status => Call::UpdateStatus,
            UpdateCmd::Check => Call::UpdateCheck,
            UpdateCmd::Apply { mode } => Call::UpdateApply(UpdateMode { mode: mode.into() }),
            UpdateCmd::Rollback { mode } => Call::UpdateRollback(UpdateMode { mode: mode.into() }),
            UpdateCmd::TestDiscord => Call::UpdateTestDiscord,
        },
        Cmd::Reboot => Call::PowerReboot,
        Cmd::Poweroff => Call::PowerOff,
        Cmd::Call { json } => {
            serde_json::from_str(&json).map_err(|e| format!("not a call: {e}"))?
        }
    };

    let mut c = connect(&cli.socket)?;
    match c.call_raw(call, |p| eprintln!("… {}", p.message)) {
        Ok(v) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&v).unwrap_or_else(|_| v.to_string())
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(ClientError::Ctl(e)) => {
            eprintln!("cakeos-attic-ctl: {}", e.message);
            for f in &e.fields {
                eprintln!("  {}: {}", f.field, f.message);
            }
            Ok(ExitCode::from(if e.code == ErrorCode::Validation {
                3
            } else {
                1
            }))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn connect(socket: &PathBuf) -> Result<Client, String> {
    Client::connect(socket).map_err(err)
}

fn err(e: ClientError) -> String {
    e.to_string()
}

fn read_new_pin() -> Result<String, String> {
    let stdin = std::io::stdin();
    if !stdin.is_terminal() {
        let mut line = String::new();
        stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        return Ok(line.trim_end_matches(['\n', '\r']).to_string());
    }
    let first = prompt_hidden("New PIN (6 or more digits): ")?;
    let second = prompt_hidden("Again: ")?;
    if first != second {
        return Err("the two PINs differ".into());
    }
    Ok(first)
}

/// Read a line from the terminal with echo off.
fn prompt_hidden(prompt: &str) -> Result<String, String> {
    use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};
    let stdin = std::io::stdin();
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let old = tcgetattr(&stdin).map_err(|e| e.to_string())?;
    let mut quiet = old.clone();
    quiet.local_modes.remove(LocalModes::ECHO);
    tcsetattr(&stdin, OptionalActions::Now, &quiet).map_err(|e| e.to_string())?;
    let mut line = String::new();
    let read = stdin.lock().read_line(&mut line);
    let _ = tcsetattr(&stdin, OptionalActions::Now, &old);
    eprintln!();
    read.map_err(|e| e.to_string())?;
    Ok(line.trim_end_matches(['\n', '\r']).to_string())
}
