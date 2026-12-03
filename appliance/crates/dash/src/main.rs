//! cakeos-attic-dash: the CakeOS Attic appliance's dashboard, fullscreen in cage on tty1.
//!
//! ```text
//! cakeos-attic-dash                         the appliance: talk to cakeos-attic-ctl
//! cakeos-attic-dash --demo [--page NAME]    a pretend appliance (PIN 246810)
//! cakeos-attic-dash --demo=current          … running the newest build
//! cakeos-attic-dash --list-pages
//! ```
//!
//! Options for testing against a ctl somewhere else: `--socket PATH`, `--state-dir DIR` (where
//! `update-state.json` is). `--page lock` shows the lock screen; any other page starts there,
//! and in the demo it also skips the lock, for screenshots. `--section NAME` opens Settings
//! on a section; `--then WHAT` (demo only) opens a confirmation or runs a job once unlocked.

mod app;
mod backend;
mod demo;
mod fmt;
mod form;
mod lock;
mod modal;
mod pages;
mod side;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use haiiro_gpui::gpui::{App, AppContext as _};

use crate::app::{Dash, Options, Page};
use crate::backend::{Backend, Ctl};
use crate::demo::{Demo, Scenario};

const USAGE: &str = "usage: cakeos-attic-dash [--demo[=current]] [--page lock|status|settings|tokens|backups|updates|power] [--socket PATH] [--state-dir DIR] [--list-pages]";

fn main() {
    let mut args = std::env::args().skip(1);
    let mut demo = None;
    let mut page = None;
    let mut socket = PathBuf::from(cakeos_attic_ctl::config::SOCKET);
    let mut state_dir = PathBuf::from(cakeos_attic_settings::schema::STATE_DIR);
    let mut section = 0;
    let mut then = None;
    let fail = |why: String| -> ! {
        eprintln!("{why}\n{USAGE}");
        std::process::exit(2)
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => demo = Some(Scenario::UpdateReady),
            "--demo=current" => demo = Some(Scenario::Current),
            "--list-pages" => {
                println!("lock");
                for p in Page::ALL {
                    println!("{}", p.name());
                }
                return;
            }
            "--page" => {
                let name = args.next().unwrap_or_default();
                page = Some(name);
            }
            "--socket" => {
                socket = args
                    .next()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| fail("--socket needs a path".into()))
            }
            "--state-dir" => {
                state_dir = args
                    .next()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| fail("--state-dir needs a directory".into()))
            }
            "--section" => {
                let name = args.next().unwrap_or_default();
                section = crate::form::SECTIONS
                    .iter()
                    .position(|(n, _)| *n == name)
                    .unwrap_or_else(|| fail(format!("no settings section called {name:?}")));
            }
            "--then" => then = args.next(),
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            other => fail(format!("unknown argument {other:?}")),
        }
    }
    let (start, unlocked) = match page.as_deref() {
        None | Some("lock") => (Page::Status, false),
        Some(name) => match Page::from_name(name) {
            Some(p) => (p, true),
            None => fail(format!("no page called {name:?}")),
        },
    };
    let backend: Arc<dyn Backend> = match demo {
        Some(scenario) => {
            let pace = if std::env::var_os("CAKEOS_ATTIC_DASH_FAST").is_some() {
                Duration::ZERO
            } else {
                Duration::from_millis(400)
            };
            Arc::new(Demo::new(scenario, pace))
        }
        None => Arc::new(Ctl {
            socket,
            update_state: state_dir.join(cakeos_attic_update::STATE_FILE),
        }),
    };
    haiiro_gpui::run(move |cx: &mut App| {
        let options = haiiro_gpui::window_options("cakeos-attic-dash", cx);
        cx.open_window(options, |window, cx| {
            cx.new(|cx| {
                Dash::new(
                    backend,
                    Options {
                        page: start,
                        unlocked,
                        section,
                        then,
                    },
                    window,
                    cx,
                )
            })
        })
        .expect("the dashboard window opens");
    });
}
