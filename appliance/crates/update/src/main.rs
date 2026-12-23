//! `cakeos-attic-update`: the updater's CLI, for the timer and for SSH.
//!
//! ```text
//! cakeos-attic-update check [--notify] [--force] [--json]
//! cakeos-attic-update status [--json]
//! cakeos-attic-update test-discord [--url URL]     (URL, or the one in secrets.env)
//! cakeos-attic-update apply [--mode auto|switch|boot] [--yes] [--allow-downgrade]
//! cakeos-attic-update rollback [--mode auto|switch|boot] [--yes]
//! ```
//!
//! `check` alerts on Discord only with `--notify` (the timer passes it), skips itself when
//! the last check is younger than `updates.check_interval_hours` unless `--force`, and
//! never applies anything. `apply` and `rollback` need root and a confirmation.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use cakeos_attic_settings::{Secrets, paths, schema::STATE_DIR};
use cakeos_attic_update::apply::{self, Lock, Mode, Real, System};
use cakeos_attic_update::check::{self, Alert, Config};
use cakeos_attic_update::error::{Error, Result};
use cakeos_attic_update::http::Ureq;
use cakeos_attic_update::state::State;
use cakeos_attic_update::{Manifest, time};
use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "cakeos-attic-update",
    version,
    about = "Update alerts and manual updates for the CakeOS Attic appliance"
)]
struct Cli {
    /// settings.toml
    #[arg(long, global = true, default_value_os_t = PathBuf::from(STATE_DIR).join(paths::SETTINGS))]
    settings: PathBuf,
    /// secrets.env (holds the Discord webhook URL)
    #[arg(long, global = true, default_value_os_t = PathBuf::from(STATE_DIR).join(paths::SECRETS))]
    secrets: PathBuf,
    /// Where update-state.json lives
    #[arg(long, global = true, default_value = STATE_DIR)]
    state_dir: PathBuf,
    /// The running system (tests and the VM test point this elsewhere)
    #[arg(long, global = true, default_value = apply::CURRENT_SYSTEM)]
    current_system: PathBuf,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    /// Switch now, or only boot when the kernel changed
    Auto,
    Switch,
    /// Apply at the next reboot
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

#[derive(Args)]
struct Act {
    #[arg(long, value_enum, default_value = "auto")]
    mode: ModeArg,
    /// Do not ask for confirmation
    #[arg(long, short)]
    yes: bool,
    /// Apply only if the waiting update is this store path (ctl passes the path it checked)
    #[arg(long)]
    store_path: Option<String>,
    /// Apply even if the update is older than the running system
    #[arg(long)]
    allow_downgrade: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// Look for an update; optionally alert on Discord
    Check {
        /// Post the Discord alert (new update, or a reminder)
        #[arg(long)]
        notify: bool,
        /// Check even if the last check is younger than the interval
        #[arg(long)]
        force: bool,
        #[arg(long)]
        json: bool,
    },
    /// Show what the last check found
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Send the Discord test message
    TestDiscord {
        /// The webhook URL to try; default: the one in secrets.env
        #[arg(long)]
        url: Option<String>,
    },
    /// Apply the available update (root)
    Apply(Act),
    /// Go back to the previous system (root)
    Rollback(Act),
}

fn sleep(d: Duration) {
    std::thread::sleep(d);
}

fn current_system(link: &std::path::Path) -> Result<String> {
    Real.canonical(&link.to_string_lossy())
        .ok_or_else(|| Error::Apply(format!("{} does not exist", link.display())))
}

fn confirm(question: &str, yes: bool) -> bool {
    if yes {
        return true;
    }
    eprint!("{question} Type yes to continue: ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).is_ok() && line.trim() == "yes"
}

fn show(m: &Manifest) {
    println!("update available: {} ({})", m.short_rev(), m.date);
    println!("  system: {}", m.store_path);
    println!(
        "  reboot: {}",
        if m.kernel_changed {
            "needed (new kernel)"
        } else {
            "not needed"
        }
    );
    for p in m.changed_packages.iter().take(30) {
        println!("  {}", p.describe());
    }
    if m.changed_packages.len() > 30 {
        println!("  …and {} more", m.changed_packages.len() - 30);
    }
}

fn real_main() -> Result<ExitCode> {
    let cli = Cli::parse();
    let http = Ureq::default();
    let state_path = cli.state_dir.join(cakeos_attic_update::STATE_FILE);

    match &cli.cmd {
        Cmd::Check {
            notify,
            force,
            json,
        } => {
            let (notify, force, json) = (*notify, *force, *json);
            // The same lock as apply: an hourly check must not rewrite the waiting update
            // while an apply is between its checks and its switch.
            let _lock = Lock::acquire(&lock_path(&cli.state_dir))?;
            let mut cfg = Config::load(&cli.settings, &cli.secrets, &cli.state_dir)?;
            if !notify {
                cfg.webhook = None;
            }
            let o = check::run(
                &http,
                &cfg,
                &current_system(&cli.current_system)?,
                time::now(),
                force,
                &sleep,
            )?;
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "skipped": o.skipped,
                        "update": o.update,
                        "alert": match o.alert { Alert::None => "none", Alert::Announced => "announced", Alert::Reminded => "reminded" },
                        "notify_error": o.notify_error,
                    })
                );
            } else if o.skipped {
                println!(
                    "skipped: checked less than {} hours ago (use --force)",
                    cfg.interval_hours
                );
            } else {
                match &o.update {
                    Some(m) => show(m),
                    None => println!("up to date"),
                }
                match o.alert {
                    Alert::Announced => println!("Discord: alert sent"),
                    Alert::Reminded => println!("Discord: reminder sent"),
                    Alert::None => {}
                }
            }
            if let Some(e) = o.notify_error {
                eprintln!("Discord alert failed (will retry next run): {e}");
                return Ok(ExitCode::from(1));
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Status { json } => {
            let json = *json;
            let st = State::load(&state_path);
            if json {
                println!("{}", serde_json::to_string_pretty(&st).expect("serialises"));
            } else {
                match &st.available {
                    Some(m) => show(m),
                    None => println!("no update known"),
                }
                if st.last_check_at > 0 {
                    println!("last check: {}", time::iso8601(st.last_check_at));
                }
                if let Some(e) = &st.last_error {
                    println!("last check failed: {e}");
                }
                if let Some(a) = &st.last_action {
                    println!("last {}: {} {}", a.kind, time::iso8601(a.at), a.store_path);
                    if let Some(e) = &a.error {
                        println!("  failed: {e}");
                    }
                    if let Some(w) = &a.warning {
                        println!("  with warnings: {w}");
                    }
                    if a.reboot_pending {
                        println!("  reboot needed to finish");
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::TestDiscord { url } => {
            let url = match url.clone() {
                Some(u) => u,
                None => Secrets::load(&cli.secrets)?
                    .discord_webhook_url
                    .ok_or_else(|| Error::Discord("no Discord webhook is set".into()))?,
            };
            check::send_test(&http, &url, &sleep)?;
            println!("test message sent");
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Apply(act) => {
            let _lock = Lock::acquire(&lock_path(&cli.state_dir))?;
            let st = State::load(&state_path);
            let Some(m) = st.available else {
                return Err(Error::Apply(
                    "no update is known; run `cakeos-attic-update check --force` first".into(),
                ));
            };
            show(&m);
            if !confirm("Apply this update?", act.yes) {
                println!("cancelled");
                return Ok(ExitCode::from(2));
            }
            let result = apply::apply(
                &Real,
                &m,
                act.store_path.as_deref(),
                act.mode.into(),
                act.allow_downgrade,
            );
            finish(&http, &cli, &state_path, Some(&m), result, "apply")
        }
        Cmd::Rollback(act) => {
            if !confirm("Go back to the previous system?", act.yes) {
                println!("cancelled");
                return Ok(ExitCode::from(2));
            }
            let _lock = Lock::acquire(&lock_path(&cli.state_dir))?;
            let result = apply::rollback(&Real, act.mode.into());
            finish(&http, &cli, &state_path, None, result, "rollback")
        }
    }
}

/// In /run on the appliance; next to the state file when that is elsewhere (tests).
fn lock_path(state_dir: &std::path::Path) -> PathBuf {
    if state_dir == std::path::Path::new(STATE_DIR) {
        PathBuf::from("/run/cakeos-attic-update.lock")
    } else {
        state_dir.join(".update.lock")
    }
}

fn finish(
    http: &Ureq,
    cli: &Cli,
    state_path: &std::path::Path,
    m: Option<&Manifest>,
    result: Result<apply::Report>,
    kind: &str,
) -> Result<ExitCode> {
    let webhook = Secrets::load(&cli.secrets)
        .ok()
        .and_then(|s| s.discord_webhook_url);
    if let Some(e) = apply::record_and_notify(
        http,
        state_path,
        webhook.as_deref(),
        m,
        &result,
        kind,
        &sleep,
    ) {
        eprintln!("note: {e}");
    }
    match result {
        Ok(r) => {
            println!("{kind} done: {}", r.store_path);
            if let Some(w) = &r.warning {
                println!("Switching reported a problem (the new system is running):\n{w}");
            }
            if r.reboot_pending {
                println!("Reboot to start the new system.");
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(e) => Err(e),
    }
}

fn main() -> ExitCode {
    match real_main() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("cakeos-attic-update: {e}");
            ExitCode::from(1)
        }
    }
}
