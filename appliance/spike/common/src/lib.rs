//! What both spike builds share: the haiiro palette, the sample data and the timing log.
//!
//! Every timing line goes to stderr as `SPIKE <event> <unix µs>`, next to gpui's own
//! `frame duration: …` lines (printed when `ZED_MEASUREMENTS=1`). `harness/parse.py`
//! pairs them: an input's latency is (frame start − input) + that frame's duration.

use std::time::{SystemTime, UNIX_EPOCH};

pub mod haiiro {
    include!(concat!(env!("OUT_DIR"), "/haiiro.rs"));
}

/// Logging on (`RUST_LOG=info` shows which wgpu adapter gpui picked), then `SPIKE main`.
pub fn init() {
    env_logger::init();
    log("main");
}

pub fn now_us() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()
}

pub fn log(event: &str) {
    eprintln!("SPIKE {event} {}", now_us());
}

/// The 50 list rows: something shaped like the dashboard's cache list.
pub fn rows() -> Vec<(String, String, String)> {
    const NAMES: [&str; 10] = [
        "linux-cachyos", "mesa", "firefox", "steam-runtime", "llvm", "qtbase", "gcc", "rustc",
        "hecate", "nix",
    ];
    (0..50)
        .map(|i| {
            let name = format!("{}-{}", NAMES[i % NAMES.len()], 1 + i / NAMES.len());
            let size = format!("{:.1} MiB", 3.5 + (i * 37 % 400) as f32 * 1.7);
            let state = ["cached", "pushing", "cached", "queued", "cached"][i % 5].to_string();
            (name, size, state)
        })
        .collect()
}
