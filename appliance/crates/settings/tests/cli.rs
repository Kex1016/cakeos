//! The command-line tool, run as A3's boot unit will run it.

mod common;

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use cakeos_attic_settings::{Secrets, Settings};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cakeos-attic-settings"))
}

fn run(cmd: &mut Command) -> Output {
    cmd.output().expect("the binary runs")
}

fn stage(dir: &Path, settings: &Settings) {
    settings.save(&dir.join("settings.toml")).unwrap();
    common::full_secrets()
        .save(&dir.join("secrets.env"))
        .unwrap();
}

#[test]
fn render_writes_the_files() {
    let dir = tempfile::tempdir().unwrap();
    stage(dir.path(), &common::hetzner_dhcp());
    let out = dir.path().join("run");
    let o = run(bin()
        .args(["render", "--settings"])
        .arg(dir.path().join("settings.toml"))
        .arg("--secrets")
        .arg(dir.path().join("secrets.env"))
        .arg("--out")
        .arg(&out)
        .arg("--state-dir")
        .arg(dir.path()));
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let atticd = fs::read_to_string(out.join("atticd.toml")).unwrap();
    assert!(atticd.contains(&format!(
        "sqlite://{}/atticd/server.db",
        dir.path().display()
    )));
    assert!(out.join("litestream.yml").is_file());
}

#[test]
fn render_reports_field_errors_with_exit_code_3() {
    let dir = tempfile::tempdir().unwrap();
    stage(dir.path(), &Settings::default());
    let o = run(bin()
        .args(["render", "--json", "--settings"])
        .arg(dir.path().join("settings.toml"))
        .arg("--out")
        .arg(dir.path().join("run")));
    assert_eq!(o.status.code(), Some(3));
    let errs: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let fields: Vec<&str> = errs
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["field"].as_str().unwrap())
        .collect();
    assert!(fields.contains(&"storage.bucket"), "{fields:?}");
    assert!(
        !dir.path().join("run").exists(),
        "nothing is written when validation fails"
    );
}

#[test]
fn render_refuses_incomplete_or_loose_secrets() {
    let dir = tempfile::tempdir().unwrap();
    stage(dir.path(), &common::hetzner_dhcp());
    let secrets = dir.path().join("secrets.env");
    let args = |o: &mut Command| {
        o.args(["render", "--settings"])
            .arg(dir.path().join("settings.toml"))
            .arg("--secrets")
            .arg(&secrets)
            .arg("--out")
            .arg(dir.path().join("run"));
    };

    Secrets::default().save(&secrets).unwrap();
    let mut c = bin();
    args(&mut c);
    let o = run(&mut c);
    assert_eq!(o.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&o.stderr).contains("secrets.s3_secret_access_key"));

    common::full_secrets().save(&secrets).unwrap();
    fs::set_permissions(&secrets, fs::Permissions::from_mode(0o644)).unwrap();
    let mut c = bin();
    args(&mut c);
    let o = run(&mut c);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("readable by other users"));
}

#[test]
fn defaults_round_trips_and_does_not_validate_until_filled_in() {
    let o = run(bin().arg("defaults"));
    assert!(o.status.success());
    let text = String::from_utf8(o.stdout).unwrap();
    let s = Settings::from_toml(&text, Path::new("defaults")).unwrap();
    assert_eq!(s, Settings::default());
    assert!(s.validate().is_err());
}

#[test]
fn pin_set_and_verify_over_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pin.hash");
    let with_stdin = |args: &[&str], input: &str| {
        let mut c = bin()
            .args(args)
            .arg("--file")
            .arg(&file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        c.wait_with_output().unwrap()
    };
    assert_eq!(with_stdin(&["pin", "set"], "12\n").status.code(), Some(3));
    assert!(!file.exists());
    assert!(with_stdin(&["pin", "set"], "482913\n").status.success());
    assert!(with_stdin(&["pin", "verify"], "482913\n").status.success());
    assert_eq!(
        with_stdin(&["pin", "verify"], "000000\n").status.code(),
        Some(1)
    );
}
