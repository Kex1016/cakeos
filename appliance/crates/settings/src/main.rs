//! `cakeos-attic-settings`: the command-line face of the settings crate.
//!
//! ```text
//! cakeos-attic-settings render   --settings S --secrets E --out DIR   # at boot, and on Apply
//! cakeos-attic-settings validate --settings S [--secrets E] [--json]
//! cakeos-attic-settings defaults                                      # a starter settings.toml
//! cakeos-attic-settings pin set    --file pin.hash                    # PIN on stdin
//! cakeos-attic-settings pin verify --file pin.hash                    # PIN on stdin; exit 0/1
//! ```
//!
//! Exit status: 0 success, 1 failure (I/O, parse, wrong PIN), 3 validation errors (one
//! `field: message` line each, or a JSON array with `--json`).

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use cakeos_attic_settings::{
    Error, RUN_DIR, RenderOptions, STATE_DIR, Secrets, Settings, ValidationErrors, pin, render,
};

#[derive(Parser)]
#[command(
    version,
    about = "Settings, secrets and config rendering for the CakeOS Attic appliance"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Validate the settings and write the service configs into a directory.
    Render {
        #[arg(long, default_value_t = default_settings())]
        settings: String,
        /// Check this secrets file is complete (and mode 0600) before rendering. The
        /// rendered files never contain secrets.
        #[arg(long)]
        secrets: Option<PathBuf>,
        #[arg(long, default_value = RUN_DIR)]
        out: PathBuf,
        /// Where atticd's database lives (`<state-dir>/atticd/server.db`).
        #[arg(long, default_value = STATE_DIR)]
        state_dir: PathBuf,
        /// Print field errors as a JSON array on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Validate settings (and secrets) without writing anything.
    Validate {
        #[arg(long, default_value_t = default_settings())]
        settings: String,
        #[arg(long)]
        secrets: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Print a settings.toml holding every default.
    Defaults,
    /// Set or check the dashboard PIN (read from stdin).
    Pin {
        #[command(subcommand)]
        action: PinCmd,
    },
}

#[derive(Subcommand)]
enum PinCmd {
    Set {
        #[arg(long, default_value_t = default_pin())]
        file: String,
    },
    Verify {
        #[arg(long, default_value_t = default_pin())]
        file: String,
    },
}

fn default_settings() -> String {
    format!("{STATE_DIR}/{}", cakeos_attic_settings::paths::SETTINGS)
}

fn default_pin() -> String {
    format!("{STATE_DIR}/{}", cakeos_attic_settings::paths::PIN_HASH)
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("cakeos-attic-settings: {e}");
            ExitCode::from(1)
        }
    }
}

fn report(errs: &ValidationErrors, json: bool) -> ExitCode {
    if json {
        println!(
            "{}",
            serde_json::to_string(errs).unwrap_or_else(|_| "[]".into())
        );
    } else {
        for e in errs.iter() {
            eprintln!("{e}");
        }
    }
    ExitCode::from(3)
}

fn read_stdin_line() -> Result<String, Error> {
    let mut s = String::new();
    std::io::stdin()
        .take(1024)
        .read_to_string(&mut s)
        .map_err(|e| Error::Io {
            path: "<stdin>".into(),
            source: e,
        })?;
    Ok(s.trim_end_matches(['\n', '\r']).to_string())
}

fn run(cli: Cli) -> Result<ExitCode, Error> {
    match cli.command {
        Cmd::Render {
            settings,
            secrets,
            out,
            state_dir,
            json,
        } => {
            let settings = Settings::load(&PathBuf::from(settings))?;
            let mut errs = ValidationErrors::default();
            if let Err(e) = settings.validate() {
                errs.0.extend(e.0);
            }
            if let Some(path) = secrets {
                if let Err(e) = Secrets::load(&path)?.validate_for_attic() {
                    errs.0.extend(e.0);
                }
            }
            if !errs.is_empty() {
                return Ok(report(&errs, json));
            }
            match render::render(&settings, &RenderOptions { state_dir }) {
                Ok(r) => r.write_to(&out)?,
                Err(e) => return Ok(report(&e, json)),
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Validate {
            settings,
            secrets,
            json,
        } => {
            let settings = Settings::load(&PathBuf::from(settings))?;
            let mut errs = ValidationErrors::default();
            if let Err(e) = settings.validate() {
                errs.0.extend(e.0);
            }
            if let Some(path) = secrets {
                if let Err(e) = Secrets::load(&path)?.validate_for_attic() {
                    errs.0.extend(e.0);
                }
            }
            if errs.is_empty() {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(report(&errs, json))
            }
        }
        Cmd::Defaults => {
            print!("{}", Settings::default().to_toml());
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Pin { action } => match action {
            PinCmd::Set { file } => {
                let value = read_stdin_line()?;
                match pin::set(&PathBuf::from(file), &value) {
                    Ok(()) => Ok(ExitCode::SUCCESS),
                    Err(Error::Validation(e)) => Ok(report(&e, false)),
                    Err(e) => Err(e),
                }
            }
            PinCmd::Verify { file } => {
                let value = read_stdin_line()?;
                Ok(if pin::verify(&PathBuf::from(file), &value)? {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                })
            }
        },
    }
}
