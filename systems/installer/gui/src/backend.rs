//! The backend (`cake-install-backend.sh`) that probes the machine and runs the install. The text
//! installer drives the same script; this side only asks the questions.

use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::process::Stdio;

use haiiro_iced::iced::futures::{SinkExt as _, Stream, channel::mpsc};
use haiiro_iced::iced::stream;
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt as _, AsyncRead, AsyncWriteExt as _, BufReader};
use tokio::process::Command;

/// Where the script is and where the answers and the hand-over go.
#[derive(Clone, Debug)]
pub struct Paths {
    pub backend: String,
    pub run_dir: String,
}

impl Paths {
    pub fn from_env() -> Self {
        let var = |name: &str, default: &str| {
            std::env::var(name)
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| default.to_string())
        };
        Self {
            backend: var("CAKEOS_INSTALLER_BACKEND", "/etc/cake-install-backend.sh"),
            run_dir: var("CAKEOS_INSTALLER_RUN", "/run/cakeos-installer"),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Disk {
    pub path: String,
    pub size: String,
    pub model: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Desktop {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// What `probe` found.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub online: bool,
    pub wifi: bool,
    pub ram_gb: u32,
    pub swap_default: String,
    pub disks: Vec<Disk>,
    pub desktops: Vec<Desktop>,
}

async fn output(paths: &Paths, args: &[&str]) -> Result<String, String> {
    let out = Command::new(&paths.backend)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .await
        .map_err(|e| format!("{}: {e}", paths.backend))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

pub async fn probe(paths: Paths) -> Result<Probe, String> {
    let text = output(&paths, &["probe"]).await?;
    serde_json::from_str(&text).map_err(|e| format!("probe failed: {e}: {text}"))
}

pub async fn timezones(paths: Paths) -> Vec<String> {
    output(&paths, &["timezones"])
        .await
        .map(|t| lines(&t))
        .unwrap_or_default()
}

/// The data disk to offer, and the kernel made for this PC. Each is empty when there is none.
pub async fn mainframe(paths: Paths, user: String, disk: String) -> (String, String) {
    let ask = async |what| {
        output(&paths, &[what, &user, &disk])
            .await
            .map(|t| t.trim().to_string())
            .unwrap_or_default()
    };
    (ask("mainframe").await, ask("kernel").await)
}

pub async fn wifi_scan(paths: Paths) -> Vec<String> {
    output(&paths, &["wifi-scan"])
        .await
        .map(|t| lines(&t))
        .unwrap_or_default()
}

/// Joins `ssid`; the password goes in on stdin, never on the command line.
pub async fn wifi_connect(paths: Paths, ssid: String, password: String) -> Result<(), String> {
    let mut child = Command::new(&paths.backend)
        .args(["wifi-connect", &ssid])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{password}\n").as_bytes()).await;
    }
    let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if why.is_empty() {
            "Could not connect.".into()
        } else {
            why
        })
    }
}

/// Writes the answers where only root can read them. The backend deletes the file as soon as it
/// has read it, since it carries the passwords in plain text.
pub fn write_answers(paths: &Paths, answers: &serde_json::Value) -> Result<String, String> {
    let _ = std::fs::create_dir_all(&paths.run_dir);
    let file = format!("{}/answers.json", paths.run_dir);
    let _ = std::fs::remove_file(&file);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
        .and_then(|mut f| f.write_all(answers.to_string().as_bytes()))
        .map_err(|e| format!("Could not write {file}: {e}"))?;
    Ok(file)
}

/// What the install reports.
#[derive(Clone, Debug)]
pub enum Event {
    Line(String),
    Exited(i32),
}

async fn pump(reader: impl AsyncRead + Unpin, mut tx: mpsc::Sender<Event>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if tx.send(Event::Line(line)).await.is_err() {
            break;
        }
    }
}

/// Runs `install <answers>` and streams its stdout and stderr lines, then its exit status.
pub fn install(paths: Paths, answers: String) -> impl Stream<Item = Event> {
    stream::channel(256, async move |mut tx: mpsc::Sender<Event>| {
        let child = Command::new(&paths.backend)
            .args(["install", &answers])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                let _ = tx
                    .send(Event::Line(format!("::error {}: {e}", paths.backend)))
                    .await;
                let _ = tx.send(Event::Exited(127)).await;
                return;
            }
        };
        let out = child.stdout.take().map(|o| tokio::spawn(pump(o, tx.clone())));
        let err = child.stderr.take().map(|e| tokio::spawn(pump(e, tx.clone())));
        let status = child.wait().await.ok().and_then(|s| s.code()).unwrap_or(1);
        for task in [out, err].into_iter().flatten() {
            let _ = task.await;
        }
        let _ = tx.send(Event::Exited(status)).await;
    })
}

/// Tells the launcher what to do once the window is gone: `tui` starts the text installer,
/// `shell` leaves a root prompt.
pub fn leave(paths: &Paths, next: &str) {
    let _ = std::fs::create_dir_all(&paths.run_dir);
    let _ = std::fs::write(format!("{}/next", paths.run_dir), next);
}

pub fn reboot() {
    let _ = std::process::Command::new("systemctl")
        .arg("reboot")
        .stdin(Stdio::null())
        .spawn();
}
