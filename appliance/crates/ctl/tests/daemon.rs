//! The daemon end to end over a real socket, with the system tools replaced by scripts
//! that log what they were asked to do.

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine;
use serde_json::{Value, json};

use cakeos_attic_ctl::client::{Client, ClientError};
use cakeos_attic_ctl::config::Config;
use cakeos_attic_ctl::error::ErrorCode;
use cakeos_attic_ctl::protocol::*;
use cakeos_attic_ctl::server::Daemon;
use cakeos_attic_settings::{Secrets, Settings, pin};

const PIN: &str = "482913";

struct Env {
    _dir: tempfile::TempDir,
    root: PathBuf,
    socket: PathBuf,
}

impl Env {
    fn log(&self, tool: &str) -> String {
        std::fs::read_to_string(self.root.join(format!("{tool}.log"))).unwrap_or_default()
    }

    fn clear_logs(&self) {
        for t in ["systemctl", "atticadm"] {
            let _ = std::fs::remove_file(self.root.join(format!("{t}.log")));
        }
    }

    fn client(&self) -> Client {
        Client::connect(&self.socket).unwrap()
    }

    fn state(&self) -> PathBuf {
        self.root.join("state")
    }
}

fn script(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn settings() -> Settings {
    let mut s = Settings::default();
    s.storage.endpoint = "https://fsn1.your-objectstorage.com".into();
    s.storage.region = "fsn1".into();
    s.storage.bucket = "cakeos-attic".into();
    s.attic.allowed_proxy = "10.8.0.1".into();
    s
}

fn start() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let bin = root.join("bin");
    let state = root.join("state");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(state.join("atticd")).unwrap();

    let log = |t: &str| root.join(format!("{t}.log")).display().to_string();
    script(
        &bin,
        "systemctl",
        &format!(
            r#"echo "$*" >> {log}
if [ "$1" = show ]; then
  for u in "$@"; do case "$u" in *.service) printf 'Id=%s\nActiveState=active\nSubState=running\nActiveEnterTimestamp=@1764716967\n\n' "$u";; esac; done
fi"#,
            log = log("systemctl")
        ),
    );
    script(
        &bin,
        "atticd-atticadm",
        &format!(
            r#"echo "$*" >> {log}
echo eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJjaSJ9.c2lnbmF0dXJl"#,
            log = log("atticadm")
        ),
    );
    script(
        &bin,
        "sqlite3",
        r#"echo '[{"objects":3,"last_push":"2026-12-02 23:09:27 UTC","stored_bytes":10,"nar_bytes":30}]'"#,
    );

    let pem = "-----BEGIN RSA PRIVATE KEY-----\nMIIB\n-----END RSA PRIVATE KEY-----\n";
    Secrets {
        s3_access_key_id: Some("AKIA".into()),
        s3_secret_access_key: Some("secret".into()),
        attic_rs256_secret_base64: Some(base64::engine::general_purpose::STANDARD.encode(pem)),
        ..Secrets::default()
    }
    .save(&state.join("secrets.env"))
    .unwrap();
    settings().save(&state.join("settings.toml")).unwrap();
    pin::set(&state.join("pin.hash"), PIN).unwrap();

    // The test runs as whoever runs cargo test: put that user's group in the group file.
    let gid = rustix::process::getgid().as_raw();
    std::fs::write(root.join("group"), format!("cakeos-attic:x:{gid}:\n")).unwrap();
    std::fs::write(root.join("passwd"), "").unwrap();

    let cfg = Config {
        state_dir: state.clone(),
        run_dir: root.join("run"),
        socket: root.join("ctl.sock"),
        group_file: root.join("group"),
        passwd_file: root.join("passwd"),
        system_profile: root.join("profiles/system"),
        current_system: root.join("current"),
        booted_system: root.join("booted"),
        path_env: format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()).into(),
        root_bypass: false,
        ..Config::default()
    };
    let listener = UnixListener::bind(&cfg.socket).unwrap();
    let socket = cfg.socket.clone();
    let daemon = Daemon::new(cfg);
    std::thread::spawn(move || Arc::clone(&daemon).run(listener));
    Env {
        _dir: dir,
        root,
        socket,
    }
}

fn ctl_err(r: Result<Value, ClientError>) -> cakeos_attic_ctl::CtlError {
    match r {
        Err(ClientError::Ctl(e)) => e,
        other => panic!("expected an error from ctl, got {other:?}"),
    }
}

fn unlock(c: &mut Client) {
    let u: Unlocked = c
        .call(Call::PinUnlock(PinUnlock { pin: PIN.into() }), |_| {})
        .unwrap();
    assert_eq!(u.session.len(), 64);
    assert_eq!(u.idle_lock_minutes, 5);
    c.set_session(Some(u.session));
}

#[test]
fn locked_until_the_pin_is_given() {
    let env = start();
    let mut c = env.client();
    let h: Hello = c.call(Call::Hello, |_| {}).unwrap();
    assert!(h.pin_set && h.configured && !h.unlocked);
    assert_eq!(h.protocol, PROTOCOL_VERSION);

    for call in [
        Call::Status,
        Call::SettingsGet,
        Call::TokenList,
        Call::PowerReboot,
    ] {
        assert_eq!(ctl_err(c.call_raw(call, |_| {})).code, ErrorCode::Locked);
    }
    // A made-up session is no better.
    c.set_session(Some("ab".repeat(32)));
    assert_eq!(
        ctl_err(c.call_raw(Call::Status, |_| {})).code,
        ErrorCode::Locked
    );

    let e = ctl_err(c.call_raw(
        Call::PinUnlock(PinUnlock {
            pin: "000000".into(),
        }),
        |_| {},
    ));
    assert_eq!(e.code, ErrorCode::PinWrong);
    unlock(&mut c);
    let h: Hello = c.call(Call::Hello, |_| {}).unwrap();
    assert!(h.unlocked);

    let s: Status = c.call(Call::Status, |_| {}).unwrap();
    assert_eq!(s.units.len(), 4);
    assert_eq!(s.units[0].active, "active");
    assert_eq!(s.cache.as_ref().unwrap().objects, 0); // no database file yet
    assert!(s.configured);

    // The session belongs to this connection's user, not to the connection.
    let mut other = env.client();
    other.set_session(c.session().map(str::to_string));
    let _: Status = other.call(Call::Status, |_| {}).unwrap();

    let _: Done = c.call(Call::SessionLock, |_| {}).unwrap();
    assert_eq!(
        ctl_err(c.call_raw(Call::Status, |_| {})).code,
        ErrorCode::Locked
    );
    assert_eq!(
        ctl_err(other.call_raw(Call::Status, |_| {})).code,
        ErrorCode::Locked
    );
}

#[test]
fn root_only_and_malformed_requests() {
    let env = start();
    let mut c = env.client();
    unlock(&mut c);
    if !rustix::process::geteuid().is_root() {
        let e = ctl_err(c.call_raw(
            Call::PinReset(PinReset {
                pin: "111111".into(),
            }),
            |_| {},
        ));
        assert_eq!(e.code, ErrorCode::Forbidden);
    }

    // Raw lines: junk gets an answer with the id when it can be read, and the
    // connection stays usable.
    use std::io::{BufRead, BufReader, Write};
    let mut s = std::os::unix::net::UnixStream::connect(&env.socket).unwrap();
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut ask = |line: &str| -> Value {
        s.write_all(line.as_bytes()).unwrap();
        s.write_all(b"\n").unwrap();
        let mut out = String::new();
        r.read_line(&mut out).unwrap();
        serde_json::from_str(&out).unwrap()
    };
    let v = ask(r#"{"id":5,"call":{"op":"rm -rf /"}}"#);
    assert_eq!(v["id"], 5);
    assert_eq!(v["error"]["code"], "bad_request");
    let v = ask("not json");
    assert_eq!(v["id"], 0);
    let v = ask(r#"{"id":6,"call":{"op":"hello"}}"#);
    assert_eq!(v["ok"], true);
}

#[test]
fn apply_saves_renders_and_restarts_what_changed() {
    let env = start();
    let mut c = env.client();
    unlock(&mut c);

    let view: SettingsView = c.call(Call::SettingsGet, |_| {}).unwrap();
    assert!(view.errors.is_empty(), "{:?}", view.errors);
    assert!(view.secrets.s3_access_key_id && view.secrets.token_signing_key);
    assert!(!view.secrets.discord_webhook_url);

    // First apply: /run is empty, so everything is new.
    let a: Applied = c
        .call(
            Call::SettingsApply(Box::new(SettingsApply {
                settings: view.settings.clone(),
                secrets: SecretsPatch::default(),
                dry_run: false,
            })),
            |_| {},
        )
        .unwrap();
    assert!(a.changed.contains(&"atticd.toml".to_string()), "{a:?}");
    assert!(env.root.join("run/atticd.toml").is_file());
    env.clear_logs();

    // Only the host name and the webhook change.
    let mut s = view.settings.clone();
    s.hostname = "attic-two".into();
    s.attic.public_key = "evil:AAAA".into(); // ignored: ctl owns it
    let hook = "https://discord.com/api/webhooks/123456/abcdef";
    let mut progress = Vec::new();
    let a: Applied = c
        .call(
            Call::SettingsApply(Box::new(SettingsApply {
                settings: s,
                secrets: SecretsPatch {
                    discord_webhook_url: Some(hook.into()),
                    ..SecretsPatch::default()
                },
                dry_run: false,
            })),
            |p| progress.push(p.step.clone()),
        )
        .unwrap();
    assert_eq!(a.changed, ["hostname", "settings.toml", "secrets.env"]);
    assert_eq!(a.restarted, ["cakeos-attic-render.service"]);
    assert!(progress.contains(&"save".to_string()));
    assert_eq!(
        env.log("systemctl"),
        "restart cakeos-attic-render.service\n"
    );
    let saved = Settings::load(&env.state().join("settings.toml")).unwrap();
    assert_eq!(saved.hostname, "attic-two");
    assert_eq!(saved.attic.public_key, "");
    let secrets = Secrets::load(&env.state().join("secrets.env")).unwrap();
    assert_eq!(secrets.discord_webhook_url.as_deref(), Some(hook));
    assert_eq!(secrets.s3_access_key_id.as_deref(), Some("AKIA"));

    // Turning backups off stops Litestream and removes its config.
    env.clear_logs();
    let mut s = saved.clone();
    s.backup.litestream = false;
    let a: Applied = c
        .call(
            Call::SettingsApply(Box::new(SettingsApply {
                settings: s,
                secrets: SecretsPatch::default(),
                dry_run: false,
            })),
            |_| {},
        )
        .unwrap();
    assert_eq!(a.stopped, ["litestream.service"]);
    assert!(!env.root.join("run/litestream.yml").exists());
    assert_eq!(env.log("systemctl"), "stop litestream.service\n");

    // Invalid input: every field reported, nothing written, nothing restarted.
    env.clear_logs();
    let before = std::fs::read_to_string(env.state().join("settings.toml")).unwrap();
    let mut bad = saved.clone();
    bad.storage.bucket = "No".into();
    bad.hostname = "-bad-".into();
    let e = ctl_err(c.call_raw(
        Call::SettingsApply(Box::new(SettingsApply {
            settings: bad,
            secrets: SecretsPatch {
                s3_secret_access_key: Some(String::new()),
                ..SecretsPatch::default()
            },
            dry_run: false,
        })),
        |_| {},
    ));
    assert_eq!(e.code, ErrorCode::Validation);
    let fields: Vec<&str> = e.fields.iter().map(|f| f.field.as_str()).collect();
    assert!(fields.contains(&"storage.bucket"), "{fields:?}");
    assert!(fields.contains(&"hostname"), "{fields:?}");
    assert!(
        fields.contains(&"secrets.s3_secret_access_key"),
        "{fields:?}"
    );
    assert_eq!(
        std::fs::read_to_string(env.state().join("settings.toml")).unwrap(),
        before
    );
    assert_eq!(env.log("systemctl"), "");

    // A dry run says what would happen and does nothing.
    let mut s = saved;
    s.attic.listen_port = 9090;
    let a: Applied = c
        .call(
            Call::SettingsApply(Box::new(SettingsApply {
                settings: s,
                secrets: SecretsPatch::default(),
                dry_run: true,
            })),
            |_| {},
        )
        .unwrap();
    assert!(a.dry_run);
    assert!(a.restarted.contains(&"atticd.service".to_string()), "{a:?}");
    assert!(
        a.restarted
            .contains(&"cakeos-attic-firewall.service".to_string()),
        "{a:?}"
    );
    assert_eq!(env.log("systemctl"), "");
}

#[test]
fn tokens_are_made_listed_and_revoked() {
    let env = start();
    let mut c = env.client();
    unlock(&mut c);

    for bad in ["", "--push", "a b", "x;rm"] {
        let e = ctl_err(c.call_raw(
            Call::TokenMake(TokenMake {
                subject: bad.into(),
                access: TokenAccess::Pull,
                validity_days: 30,
            }),
            |_| {},
        ));
        assert_eq!(e.code, ErrorCode::Validation, "{bad:?}");
    }
    assert_eq!(env.log("atticadm"), "");

    // A push token can publish updates, so only root makes one.
    let push = c.call_raw(
        Call::TokenMake(TokenMake {
            subject: "ci".into(),
            access: TokenAccess::Push,
            validity_days: 30,
        }),
        |_| {},
    );
    let root = rustix::process::geteuid().is_root();
    if root {
        assert!(push.is_ok());
    } else {
        assert_eq!(ctl_err(push).code, ErrorCode::Forbidden);
        assert_eq!(env.log("atticadm"), "");
    }
    let t: TokenMade = c
        .call(
            Call::TokenMake(TokenMake {
                subject: "desk".into(),
                access: TokenAccess::Pull,
                validity_days: 30,
            }),
            |_| {},
        )
        .unwrap();
    assert_eq!(t.cache, "cakeos");
    assert_eq!(t.token.split('.').count(), 3);
    assert!(
        env.log("atticadm")
            .ends_with("make-token --sub desk --validity 30d --pull cakeos\n")
    );

    let l: TokenList = c.call(Call::TokenList, |_| {}).unwrap();
    assert_eq!(l.tokens.len(), if root { 2 } else { 1 });
    assert!(l.tokens.iter().all(|t| !t.revoked && !t.expired));
    let reg = std::fs::read_to_string(env.state().join("ctl/tokens.json")).unwrap();
    assert!(!reg.contains(&t.token), "the register must not keep tokens");

    let e = ctl_err(c.call_raw(
        Call::TokenRotateKey(Confirm {
            confirm: "wrong".into(),
        }),
        |_| {},
    ));
    assert_eq!(e.code, ErrorCode::Validation);

    // Rotating needs openssl; a stand-in prints a PKCS#1 header.
    script(
        &env.root.join("bin"),
        "openssl",
        "printf -- '-----BEGIN RSA PRIVATE KEY-----\\nMIIE\\n-----END RSA PRIVATE KEY-----\\n'",
    );
    let before = Secrets::load(&env.state().join("secrets.env")).unwrap();
    let r: KeyRotated = c
        .call(
            Call::TokenRotateKey(Confirm {
                confirm: "cakeos".into(),
            }),
            |_| {},
        )
        .unwrap();
    assert_eq!(r.revoked, if root { 2 } else { 1 });
    let after = Secrets::load(&env.state().join("secrets.env")).unwrap();
    assert_ne!(
        before.attic_rs256_secret_base64,
        after.attic_rs256_secret_base64
    );
    assert!(env.log("systemctl").contains("try-restart atticd.service"));
    let l: TokenList = c.call(Call::TokenList, |_| {}).unwrap();
    assert!(l.tokens.iter().all(|t| t.revoked));
}

#[test]
fn updates_never_take_a_path_from_the_caller() {
    let env = start();
    let mut c = env.client();
    unlock(&mut c);
    // A store path smuggled into the args is refused by the parser.
    let raw = json!({"id": 1, "session": c.session(), "call": {"op": "update.apply", "args": {"mode": "switch", "store_path": "/nix/store/x"}}});
    use std::io::{BufRead, BufReader, Write};
    let mut s = std::os::unix::net::UnixStream::connect(&env.socket).unwrap();
    s.write_all(format!("{raw}\n").as_bytes()).unwrap();
    let mut out = String::new();
    BufReader::new(s).read_line(&mut out).unwrap();
    assert!(out.contains("bad_request"), "{out}");

    // With no public key recorded yet, nothing is applied.
    let e = ctl_err(c.call_raw(Call::UpdateApply(UpdateMode { mode: Mode::Auto }), |_| {}));
    assert_eq!(e.code, ErrorCode::Failed);
    assert!(e.message.contains("public key"), "{}", e.message);
}
