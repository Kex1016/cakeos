//! `cakeos-attic-setup`: first-time setup of the CakeOS Attic appliance.
//!
//! On the installer ISO it runs fullscreen in cage as root and walks through the disk, the
//! network, the bucket, an optional restore from backup, the cache, update alerts and
//! access, then installs the appliance system the ISO carries. `--answers` does the same
//! with no window.
//!
//! ```text
//! cakeos-attic-setup                               the window
//! cakeos-attic-setup --answers answers.toml        headless (see headless.rs for the file)
//! cakeos-attic-setup --demo [--step storage]       a pretend machine, for screenshots
//! ```
//!
//! Exit status of the window: 0 after a reboot was asked for, 10 when the person wants a
//! shell, 11 after writing the Done screen's values to /run/cakeos-attic-setup/done.txt.

mod demo;
mod headless;
mod host;
mod model;
mod real;
mod ui;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;

use crate::host::{Host, Stage};
use crate::model::Step;

#[derive(Parser, Debug)]
#[command(version, about = "First-time setup of the CakeOS Attic appliance")]
struct Args {
    /// Install from this answers file with no window.
    #[arg(long, value_name = "FILE")]
    answers: Option<PathBuf>,
    /// With --answers: print the result as JSON.
    #[arg(long, requires = "answers")]
    json: bool,
    /// The appliance system to install (a store path the ISO carries).
    #[arg(long, env = "CAKEOS_ATTIC_SYSTEM", value_name = "PATH")]
    system: Option<String>,
    /// Where the target disk is mounted while installing.
    #[arg(long, default_value = "/mnt", value_name = "DIR")]
    root: String,
    /// A pretend machine: nothing is read or written (screenshots, tests).
    #[arg(long)]
    demo: bool,
    /// Start on this step (with --demo the steps before it are filled in).
    #[arg(long, value_name = "NAME", value_parser = parse_step)]
    step: Option<Step>,
    /// With --demo: make this install stage fail.
    #[arg(long, requires = "demo", value_name = "STAGE", value_parser = parse_stage)]
    demo_fail: Option<Stage>,
    /// With --demo: hold the install at this stage (for a still picture of it running).
    #[arg(long, requires = "demo", value_name = "STAGE", value_parser = parse_stage)]
    demo_hold: Option<Stage>,
    /// Print the step names and exit.
    #[arg(long)]
    list_steps: bool,
}

fn parse_step(s: &str) -> Result<Step, String> {
    Step::from_name(s).ok_or_else(|| {
        format!(
            "no step called {s:?}; steps: {}",
            Step::ALL.map(Step::name).join(", ")
        )
    })
}

fn parse_stage(s: &str) -> Result<Stage, String> {
    match s {
        "partition" => Ok(Stage::Partition),
        "settings" => Ok(Stage::Settings),
        "restore" => Ok(Stage::Restore),
        "system" => Ok(Stage::System),
        "cache" => Ok(Stage::Cache),
        _ => Err("stages: partition, settings, restore, system, cache".into()),
    }
}

fn main() {
    let args = Args::parse();
    if args.list_steps {
        println!("{}", Step::ALL.map(Step::name).join("\n"));
        return;
    }
    let host: Arc<dyn Host> = if args.demo {
        Arc::new(demo::Demo {
            fail_at: args.demo_fail,
            hold_at: args.demo_hold,
            pace: Duration::from_millis(if args.demo_hold.is_some() { 150 } else { 700 }),
        })
    } else {
        Arc::new(real::Real::new(args.system.clone()))
    };
    if let Some(answers) = &args.answers {
        std::process::exit(headless::run(
            host.as_ref(),
            answers,
            args.system.clone(),
            &args.root,
            args.json,
        ));
    }
    let start = ui::Start {
        host,
        root: args.root,
        step: args.step.unwrap_or(Step::Welcome),
        example: args.demo,
    };
    haiiro_gpui::run(move |cx| ui::open(start, cx));
}
