//! Running the appliance's tools: a cleared environment, a fixed `PATH`, an optional stdin
//! (how secrets reach a child: never in argv, which every user can read in /proc), a
//! timeout, and capped output.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::error::CtlError;

/// Output beyond this is read and thrown away, so a chatty tool cannot fill memory.
pub const MAX_OUTPUT: usize = 8 << 20;

/// Variables passed through from ctl's own environment (set by its systemd unit).
const PASS_THROUGH: &[&str] = &["HOME", "LOCALE_ARCHIVE", "TZDIR", "NIX_REMOTE"];

#[derive(Debug, Clone)]
pub struct Cmd {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub env: Vec<(String, String)>,
    pub stdin: Option<Vec<u8>>,
    pub timeout: Duration,
}

impl Cmd {
    pub fn new(program: impl AsRef<OsStr>) -> Self {
        Self {
            program: program.as_ref().to_owned(),
            args: Vec::new(),
            env: Vec::new(),
            stdin: None,
            timeout: Duration::from_secs(60),
        }
    }

    pub fn arg(mut self, a: impl AsRef<OsStr>) -> Self {
        self.args.push(a.as_ref().to_owned());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args
            .extend(args.into_iter().map(|a| a.as_ref().to_owned()));
        self
    }

    pub fn env(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.env.push((k.into(), v.into()));
        self
    }

    pub fn stdin(mut self, data: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(data.into());
        self
    }

    pub fn timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }

    /// How the command reads in an error message (program and arguments, never stdin or env).
    pub fn display(&self) -> String {
        let mut s = self.program.to_string_lossy().into_owned();
        for a in &self.args {
            s.push(' ');
            s.push_str(&a.to_string_lossy());
        }
        s
    }
}

#[derive(Debug, Clone)]
pub struct Output {
    /// `None` when killed by a signal.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl Output {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    pub fn stdout_str(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    /// The last few lines of stderr, for an error message.
    pub fn stderr_tail(&self) -> String {
        tail(&String::from_utf8_lossy(&self.stderr), 6, 600)
    }
}

fn tail(s: &str, lines: usize, max: usize) -> String {
    let all: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = all.len().saturating_sub(lines);
    let mut out = all[start..].join("\n");
    if out.len() > max {
        let cut = out.len() - max;
        let cut = (cut..out.len())
            .find(|i| out.is_char_boundary(*i))
            .unwrap_or(out.len());
        out = format!("…{}", &out[cut..]);
    }
    out
}

#[derive(Debug, thiserror::Error)]
pub enum ExecError {
    #[error("could not start {program}: {source}")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{program} did not finish within {secs} s and was stopped")]
    Timeout { program: String, secs: u64 },
}

impl From<ExecError> for CtlError {
    fn from(e: ExecError) -> Self {
        CtlError::failed(e.to_string())
    }
}

/// Run `cmd`, wait for it (up to its timeout), and return what it printed.
pub fn run(cfg: &Config, cmd: &Cmd) -> Result<Output, ExecError> {
    let mut c = Command::new(&cmd.program);
    c.args(&cmd.args)
        .env_clear()
        .env("PATH", &cfg.path_env)
        .env("LC_ALL", "C.UTF-8")
        .stdin(if cmd.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for k in PASS_THROUGH {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    for (k, v) in &cmd.env {
        c.env(k, v);
    }
    let program = cmd.program.to_string_lossy().into_owned();
    let mut child = c.spawn().map_err(|source| ExecError::Spawn {
        program: program.clone(),
        source,
    })?;

    let writer = match (child.stdin.take(), cmd.stdin.clone()) {
        (Some(mut w), Some(data)) => Some(thread::spawn(move || {
            let _ = w.write_all(&data);
        })),
        _ => None,
    };
    let out = child.stdout.take().map(|r| thread::spawn(move || drain(r)));
    let err = child.stderr.take().map(|r| thread::spawn(move || drain(r)));

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() >= cmd.timeout => {
                let _ = child.kill();
                let _ = child.wait();
                // What the command started may still hold the pipes (a grandchild, or a unit
                // started by `systemd-run --pipe`): that keeps the reader threads, not the
                // caller.
                return Err(ExecError::Timeout {
                    program,
                    secs: cmd.timeout.as_secs(),
                });
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => break child.wait().ok(),
        }
    };
    if let Some(w) = writer {
        let _ = w.join();
    }
    let stdout = out.and_then(|t| t.join().ok()).unwrap_or_default();
    let stderr = err.and_then(|t| t.join().ok()).unwrap_or_default();
    match status {
        None => Err(ExecError::Timeout {
            program,
            secs: cmd.timeout.as_secs(),
        }),
        Some(s) => Ok(Output {
            code: s.code(),
            stdout,
            stderr,
        }),
    }
}

/// Run `cmd`; a non-zero exit is an error carrying the end of its stderr.
pub fn run_ok(cfg: &Config, cmd: &Cmd) -> Result<Output, CtlError> {
    let out = run(cfg, cmd)?;
    if out.success() {
        Ok(out)
    } else {
        let tail = out.stderr_tail();
        let program = cmd.program.to_string_lossy();
        let how = match out.code {
            Some(c) => format!("exited with status {c}"),
            None => "was killed".to_string(),
        };
        Err(CtlError::failed(if tail.is_empty() {
            format!("{program} {how}.")
        } else {
            format!("{program} {how}: {tail}")
        }))
    }
}

fn drain(mut r: impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match r.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let room = MAX_OUTPUT.saturating_sub(buf.len());
                buf.extend_from_slice(&chunk[..n.min(room)]);
            }
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        Config {
            path_env: std::env::var_os("PATH").unwrap(),
            ..Config::default()
        }
    }

    #[test]
    fn environment_is_cleared_and_stdin_is_fed() {
        // SAFETY of the test: only reads the variable it sets for the child.
        let out = run(
            &cfg(),
            &Cmd::new("sh")
                .args(["-c", "cat; printf '[%s]' \"$SECRET_IN_PARENT\" \"$X\""])
                .env("X", "y")
                .stdin("hello"),
        )
        .unwrap();
        assert!(out.success());
        assert_eq!(out.stdout_str(), "hello[][y]");
    }

    #[test]
    fn timeouts_kill() {
        let e = run(
            &cfg(),
            &Cmd::new("sleep")
                .arg("5")
                .timeout(Duration::from_millis(200)),
        )
        .unwrap_err();
        assert!(matches!(e, ExecError::Timeout { .. }));
    }

    #[test]
    fn a_timeout_does_not_wait_for_what_the_command_left_behind() {
        let start = Instant::now();
        let e = run(
            &cfg(),
            &Cmd::new("sh")
                .args(["-c", "sleep 6 & sleep 60"])
                .timeout(Duration::from_millis(300)),
        )
        .unwrap_err();
        assert!(matches!(e, ExecError::Timeout { .. }));
        let took = start.elapsed();
        assert!(took < Duration::from_secs(3), "{took:?}");
    }

    #[test]
    fn failures_carry_stderr() {
        let e = run_ok(
            &cfg(),
            &Cmd::new("sh").args(["-c", "echo first >&2; echo boom >&2; exit 3"]),
        )
        .unwrap_err();
        assert!(e.message.contains("status 3"), "{}", e.message);
        assert!(e.message.contains("boom"), "{}", e.message);
    }

    #[test]
    fn tail_keeps_the_end() {
        assert_eq!(tail("a\nb\n\nc\n", 2, 100), "b\nc");
        assert!(tail(&"x".repeat(1000), 1, 10).starts_with('…'));
    }
}
