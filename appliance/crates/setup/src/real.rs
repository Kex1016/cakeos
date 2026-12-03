//! The installer ISO: real disks, the live network, the bucket, and the install itself.
//!
//! What the ISO provides (A8's `systems/attic-installer/`): `cakeos-attic-partition <disk>`
//! (or the command in `$CAKEOS_ATTIC_PARTITION`), which erases the disk, makes the
//! `ATTIC-ESP` and `attic-root` partitions and mounts them at `/mnt` and `/mnt/boot`; and on
//! `PATH`: `nixos-install`, `lsblk`, `ip`, `resolvectl`, `openssl`, `curl`, `litestream`,
//! `atticd` and `atticadm`.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use cakeos_attic_ctl::{
    Config, apply, backup, cache,
    curl::{self, Outcome as Http, Request},
    exec::{self, Cmd},
    protocol::{TokenAccess, TokenMake},
    storage, tokens,
};
use cakeos_attic_settings::{
    Network, NetworkMode, Secrets, Settings, fsio, paths, pin, render, secrets,
};

use crate::host::{Backup, Disk, Host, Iface, Live, Outcome, Plan, Stage, Tested};

/// Where setup keeps its scratch files (the backup probe's config, atticd's config while the
/// cache is made). On the ISO's tmpfs, so nothing survives a reboot.
const SCRATCH: &str = "/run/cakeos-attic-setup";
/// The partitioning command, unless `$CAKEOS_ATTIC_PARTITION` names another.
pub const PARTITION_CMD: &str = "cakeos-attic-partition";

pub struct Real {
    system: Option<String>,
}

impl Real {
    pub fn new(system: Option<String>) -> Self {
        Self { system }
    }
}

/// ctl's runner, with this process's PATH (on the ISO, root's).
fn cfg() -> Config {
    Config {
        path_env: std::env::var_os("PATH").unwrap_or_else(|| "/run/current-system/sw/bin".into()),
        ..Config::default()
    }
}

fn run_text(cmd: Cmd) -> Result<String, String> {
    exec::run_ok(&cfg(), &cmd)
        .map(|o| o.stdout_str())
        .map_err(|e| e.message)
}

/// A private scratch directory, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Result<Self, String> {
        let base = PathBuf::from(SCRATCH);
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&base)
            .map_err(|e| format!("{SCRATCH}: {e}"))?;
        let dir = base.join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Render the settings for one use (a probe, the cache) into `run`, with the database under
/// `state`. Fields the person has not reached yet get stand-ins: only storage and backup
/// matter for what is rendered here.
fn render_for(settings: &Settings, state: &Path, run: &Path) -> Result<(), String> {
    let mut s = settings.clone();
    if s.attic.allowed_proxy.trim().is_empty() {
        s.attic.allowed_proxy = "127.0.0.1".into();
    }
    let parsed = s.parse().map_err(|e| {
        e.iter()
            .find(|f| f.field.starts_with("storage.") || f.field.starts_with("backup."))
            .or_else(|| e.iter().next())
            .map(|f| f.message.clone())
            .unwrap_or_default()
    })?;
    let opts = cakeos_attic_settings::RenderOptions {
        state_dir: state.to_path_buf(),
    };
    render::render_parsed(&parsed, &opts)
        .map_err(|e| e.to_string())?
        .write_to(run)
        .map_err(|e| e.to_string())
}

fn s3_env(cmd: &mut Command, s: &Secrets) {
    if let Some(k) = &s.s3_access_key_id {
        cmd.env(secrets::ENV_S3_ACCESS_KEY_ID, k);
    }
    if let Some(k) = &s.s3_secret_access_key {
        cmd.env(secrets::ENV_S3_SECRET_ACCESS_KEY, k);
    }
}

/// Run a command, passing each line it prints (stdout and stderr) to `log`. A failure
/// carries the last lines.
fn stream(mut cmd: Command, what: &str, log: &mut dyn FnMut(String)) -> Result<(), String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start {what}: {e}"))?;
    let (tx, rx) = mpsc::channel::<String>();
    let readers: Vec<_> = [
        child
            .stdout
            .take()
            .map(|r| Box::new(r) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|r| Box::new(r) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .map(|r| {
        let tx = tx.clone();
        thread::spawn(move || {
            for line in BufReader::new(r).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        })
    })
    .collect();
    drop(tx);
    let mut last: Vec<String> = Vec::new();
    for line in rx {
        let line = strip_ansi(&line);
        if line.trim().is_empty() {
            continue;
        }
        if last.len() == 4 {
            last.remove(0);
        }
        last.push(line.clone());
        log(line);
    }
    for r in readers {
        let _ = r.join();
    }
    let status = child.wait().map_err(|e| format!("{what}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        let code = status
            .code()
            .map_or("a signal".to_string(), |c| format!("status {c}"));
        Err(format!("{what} stopped with {code}: {}", last.join(" / ")))
    }
}

/// Progress bars and colours do not belong in the log view.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if c == '\r' {
            out.clear();
        } else if !c.is_control() || c == '\t' {
            out.push(c);
        }
    }
    out
}

/// lsblk's disks, minus the one the ISO booted from and anything read-only.
pub fn parse_lsblk(text: &str) -> Result<Vec<Disk>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("lsblk: {e}"))?;
    let devices = v
        .get("blockdevices")
        .and_then(Value::as_array)
        .ok_or("lsblk printed no devices")?;
    fn mounts(d: &Value, out: &mut Vec<String>) {
        if let Some(m) = d.get("mountpoints").and_then(Value::as_array) {
            out.extend(m.iter().filter_map(Value::as_str).map(str::to_string));
        }
        if let Some(c) = d.get("children").and_then(Value::as_array) {
            for c in c {
                mounts(c, out);
            }
        }
    }
    let flag = |d: &Value, k: &str| match d.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "1",
        Some(Value::Number(n)) => n.as_u64() == Some(1),
        _ => false,
    };
    let mut disks = Vec::new();
    for d in devices {
        if d.get("type").and_then(Value::as_str) != Some("disk") || flag(d, "ro") {
            continue;
        }
        let mut m = Vec::new();
        mounts(d, &mut m);
        if m.iter()
            .any(|p| p == "/iso" || p.starts_with("/nix/.ro-store") || p == "/")
        {
            continue;
        }
        let path = d.get("path").and_then(Value::as_str).unwrap_or_default();
        if path.is_empty() || path.starts_with("/dev/zram") || path.starts_with("/dev/loop") {
            continue;
        }
        let size = match d.get("size") {
            Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
            Some(Value::String(s)) => s.parse().unwrap_or(0),
            _ => 0,
        };
        let text = |k: &str| {
            d.get(k)
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let partitions = d.get("children").and_then(Value::as_array).map_or(0, |c| {
            c.iter()
                .filter(|c| c.get("type").and_then(Value::as_str) == Some("part"))
                .count()
        });
        disks.push(Disk {
            path: path.to_string(),
            size,
            model: text("model")
                .or_else(|| text("tran").map(|t| format!("{t} disk")))
                .unwrap_or_else(|| "disk".into()),
            partitions,
        });
    }
    Ok(disks)
}

/// `ip -j addr` for one interface: its addresses with prefix, link-local ones left out.
pub fn parse_addrs(text: &str) -> Vec<String> {
    let Ok(Value::Array(links)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for l in links {
        for a in l
            .get("addr_info")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if a.get("scope").and_then(Value::as_str) != Some("global") {
                continue;
            }
            if let (Some(ip), Some(p)) = (
                a.get("local").and_then(Value::as_str),
                a.get("prefixlen").and_then(Value::as_u64),
            ) {
                out.push(format!("{ip}/{p}"));
            }
        }
    }
    out
}

fn read_trim(p: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// Ethernet interfaces of real devices (not bridges, Wi-Fi, or virtual links).
fn ethernet() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir("/sys/class/net")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let p = e.path();
            let ether = read_trim(p.join("type")).as_deref() == Some("1");
            let real = p.join("device").exists();
            let wifi = p.join("wireless").exists() || p.join("phy80211").exists();
            (ether && real && !wifi && name != "lo").then_some(name)
        })
        .collect();
    v.sort();
    v
}

/// Kills atticd when the cache stage ends, however it ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Real {
    fn partition(&self, plan: &Plan, log: &mut dyn FnMut(String)) -> Result<(), String> {
        // A second try after a failure: let go of whatever the first one mounted.
        let _ = Command::new("umount")
            .args(["-R", &plan.root])
            .stderr(Stdio::null())
            .status();
        let program = std::env::var("CAKEOS_ATTIC_PARTITION")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| PARTITION_CMD.into());
        let mut cmd = Command::new(&program);
        cmd.arg(&plan.disk);
        stream(cmd, "partitioning", log)?;
        let root = Path::new(&plan.root);
        if !root.join("boot").is_dir() {
            return Err(format!(
                "{program} finished, but {} has no boot directory: is the disk mounted?",
                root.display()
            ));
        }
        Ok(())
    }

    fn write_state(&self, plan: &Plan, log: &mut dyn FnMut(String)) -> Result<(), String> {
        let state = target_state(plan);
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(&state)
            .map_err(|e| format!("{}: {e}", state.display()))?;
        let atticd = state.join("atticd");
        fs::DirBuilder::new()
            .mode(0o750)
            .create(&atticd)
            .or_else(|e| if atticd.is_dir() { Ok(()) } else { Err(e) })
            .map_err(|e| format!("{}: {e}", atticd.display()))?;
        let err = |e: cakeos_attic_settings::Error| e.to_string();
        plan.settings
            .save(&state.join(paths::SETTINGS))
            .map_err(err)?;
        log(format!("wrote {}", state.join(paths::SETTINGS).display()));
        plan.secrets
            .save(&state.join(paths::SECRETS))
            .map_err(err)?;
        log(format!("wrote {}", state.join(paths::SECRETS).display()));
        let target = target_cfg(plan, None);
        log("making the token signing key (openssl genrsa 4096)".into());
        tokens::ensure_signing_key(&target).map_err(|e| e.message)?;
        pin::set(&state.join(paths::PIN_HASH), &plan.pin).map_err(err)?;
        log(format!("wrote {}", state.join(paths::PIN_HASH).display()));
        Ok(())
    }

    fn restore(&self, plan: &Plan, log: &mut dyn FnMut(String)) -> Result<(), String> {
        let scratch = Scratch::new("restore")?;
        let state = target_state(plan);
        render_for(&plan.settings, &state, &scratch.0)?;
        let db = target_cfg(plan, None).database_path();
        let mut cmd = Command::new("litestream");
        cmd.arg("restore")
            .arg("-config")
            .arg(scratch.0.join(render::LITESTREAM_YML))
            .arg("-o")
            .arg(&db)
            .args(["-integrity-check", "quick"]);
        if let Some(t) = &plan.restore_timestamp {
            cmd.arg("-timestamp").arg(t);
        }
        cmd.arg(&db);
        s3_env(&mut cmd, &plan.secrets);
        stream(cmd, "litestream restore", log)?;
        if !db.is_file() {
            return Err("Litestream finished but wrote no database.".into());
        }
        Ok(())
    }

    fn nixos_install(&self, plan: &Plan, log: &mut dyn FnMut(String)) -> Result<(), String> {
        // Nix's scratch on the target disk, not in the ISO's RAM-backed tmpfs.
        let tmp = Path::new(&plan.root).join("tmp");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o1777)
            .create(&tmp)
            .and_then(|()| fs::set_permissions(&tmp, fs::Permissions::from_mode(0o1777)))
            .map_err(|e| format!("{}: {e}", tmp.display()))?;
        let mut cmd = Command::new("nixos-install");
        cmd.args(["--system", &plan.system, "--root", &plan.root])
            .args(["--no-root-passwd", "--no-channel-copy"])
            .env("TMPDIR", &tmp);
        stream(cmd, "nixos-install", log)
    }

    /// atticd from the ISO against the target's database, long enough to make the cache,
    /// read its public key and make the CI token. The appliance's first boot would make the
    /// cache too (it is idempotent), but the Done screen should show the key and the token.
    fn cache(
        &self,
        plan: &Plan,
        outcome: &mut Outcome,
        log: &mut dyn FnMut(String),
    ) -> Result<(), String> {
        let scratch = Scratch::new("cache")?;
        let run = scratch.0.join("run");
        let bin = scratch.0.join("bin");
        for d in [&run, &bin] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(d)
                .map_err(|e| format!("{}: {e}", d.display()))?;
        }
        let target = target_cfg(plan, Some(&scratch.0));
        let mut settings = Settings::load(&target.settings_path()).map_err(|e| e.to_string())?;
        let parsed = settings.parse().map_err(|e| e.to_string())?;
        apply::write_rendered(&target, &parsed).map_err(|e| e.message)?;
        let secrets = Secrets::load(&target.secrets_path()).map_err(|e| e.to_string())?;
        // On the installer atticd only has to answer setup itself: loopback, IPv4 (the
        // rendered `[::]` fails where IPv6 is off).
        let config = run.join(render::ATTICD_TOML);
        let text = fs::read_to_string(&config).map_err(|e| format!("{}: {e}", config.display()))?;
        let text = loopback_only(&text, parsed.listen_port);
        fsio::atomic_write(&config, text.as_bytes(), 0o600).map_err(|e| e.to_string())?;

        // atticadm reads the signing key from its environment; the wrapper ctl calls
        // (`atticd-atticadm`) loads it from a file only root can read.
        let env_file = scratch.0.join("env");
        fsio::atomic_write(&env_file, secrets.to_env().as_bytes(), 0o600)
            .map_err(|e| e.to_string())?;
        let shim = bin.join(tokens::ATTICADM);
        let script = format!(
            "#!/bin/sh\nset -a\n. {}\nset +a\nexec atticadm -f {} \"$@\"\n",
            shell_quote(&env_file.to_string_lossy()),
            shell_quote(&config.to_string_lossy())
        );
        fsio::atomic_write(&shim, script.as_bytes(), 0o700).map_err(|e| e.to_string())?;

        log(format!(
            "starting atticd on port {} for a moment",
            parsed.listen_port
        ));
        let atticd_log = fs::File::create(scratch.0.join("atticd.log"))
            .map_err(|e| format!("atticd log: {e}"))?;
        let mut cmd = Command::new("atticd");
        cmd.arg("-f")
            .arg(&config)
            .args(["--mode", "monolithic"])
            .stdin(Stdio::null())
            .stdout(atticd_log.try_clone().map_err(|e| e.to_string())?)
            .stderr(atticd_log);
        for line in secrets.to_env().lines() {
            if let Some((k, v)) = line.split_once('=') {
                cmd.env(k, v);
            }
        }
        let mut atticd = Running(
            cmd.spawn()
                .map_err(|e| format!("Could not start atticd: {e}"))?,
        );
        let tail = || {
            let log = fs::read_to_string(scratch.0.join("atticd.log")).unwrap_or_default();
            // The error line, not the backtrace under it.
            let lines: Vec<&str> = log
                .lines()
                .take_while(|l| !l.contains("Stack backtrace"))
                .filter(|l| !l.trim().is_empty())
                .collect();
            lines[lines.len().saturating_sub(2)..].join(" / ")
        };
        wait_for_port(&mut atticd.0, parsed.listen_port, Duration::from_secs(90))
            .map_err(|e| format!("{e}: {}", tail()))?;

        log(format!("making the cache {}", parsed.cache_name));
        let (key, created) = cache::fetch_public_key(&target, &parsed, true)
            .map_err(|e| format!("{} (atticd: {})", e.message, tail()))?;
        log(format!(
            "{} the cache {}: {key}",
            if created { "made" } else { "found" },
            parsed.cache_name
        ));
        settings.attic.public_key = key.clone();
        settings
            .save(&target.settings_path())
            .map_err(|e| e.to_string())?;
        outcome.public_key = Some(key);

        if plan.ci_token_days > 0 {
            log("making a push token for CI".into());
            let made = tokens::make(
                &target,
                &settings,
                &TokenMake {
                    subject: "ci".into(),
                    access: TokenAccess::Push,
                    validity_days: plan.ci_token_days,
                },
            )
            .map_err(|e| e.message)?;
            outcome.ci_token = Some(made.token);
            outcome.ci_token_expires = Some(made.expires_at);
        }
        drop(atticd);
        log("stopped atticd".into());
        Ok(())
    }
}

/// Wait until something listens on the loopback port, or the child exits.
fn wait_for_port(child: &mut Child, port: u16, limit: Duration) -> Result<(), String> {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let start = std::time::Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("atticd stopped ({status})"));
        }
        if std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok() {
            return Ok(());
        }
        if start.elapsed() > limit {
            return Err(format!("atticd did not open port {port} in time"));
        }
        thread::sleep(Duration::from_millis(250));
    }
}

/// Setup writes atticd's database as root (the restore, the cache stage), but the appliance
/// runs atticd and Litestream as `atticd`, which needs the directory and its files. The
/// user exists once `nixos-install` has activated the system, so its ids come from the
/// target's `/etc/passwd`. Best effort: without it the appliance's tmpfiles still own the
/// directory itself, so a failure here is logged, not fatal.
fn give_to_atticd(plan: &Plan, log: &mut dyn FnMut(String)) {
    let root = Path::new(&plan.root);
    let dir = target_state(plan).join("atticd");
    let passwd = fs::read_to_string(root.join("etc/passwd")).unwrap_or_default();
    let Some((uid, gid)) = user_ids(&passwd, "atticd") else {
        log("no atticd user in the installed system yet; first boot sets the owner".into());
        return;
    };
    let mut failed = None;
    let mut walk = vec![dir.clone()];
    while let Some(path) = walk.pop() {
        if let Err(e) = std::os::unix::fs::lchown(&path, Some(uid), Some(gid)) {
            failed.get_or_insert(format!("{}: {e}", path.display()));
        }
        if path.is_dir()
            && !path.is_symlink()
            && let Ok(entries) = fs::read_dir(&path)
        {
            walk.extend(entries.flatten().map(|e| e.path()));
        }
    }
    match failed {
        None => log(format!("{} belongs to atticd", dir.display())),
        Some(e) => log(format!("could not hand {} to atticd: {e}", dir.display())),
    }
}

/// A user's uid and gid from `/etc/passwd` text.
fn user_ids(passwd: &str, user: &str) -> Option<(u32, u32)> {
    passwd.lines().find_map(|line| {
        let mut f = line.split(':');
        (f.next()? == user).then_some(())?;
        let _password = f.next()?;
        Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?))
    })
}

/// The rendered atticd config with its `listen` line on IPv4 loopback.
fn loopback_only(config: &str, port: u16) -> String {
    let mut out: String = config
        .lines()
        .map(|l| {
            let t = l.trim_start();
            if t.starts_with("listen ") || t.starts_with("listen=") {
                format!("listen = \"127.0.0.1:{port}\"")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    out.push('\n');
    out
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// `/mnt/var/lib/cakeos-attic`.
fn target_state(plan: &Plan) -> PathBuf {
    Path::new(&plan.root).join(cakeos_attic_settings::STATE_DIR.trim_start_matches('/'))
}

/// ctl's view of the target: its state under `/mnt`, a scratch run dir, and a PATH that
/// finds the scratch `atticd-atticadm` first.
fn target_cfg(plan: &Plan, scratch: Option<&Path>) -> Config {
    let mut c = cfg();
    c.state_dir = target_state(plan);
    if let Some(s) = scratch {
        c.run_dir = s.join("run");
        let mut path = s.join("bin").into_os_string();
        path.push(":");
        path.push(&c.path_env);
        c.path_env = path;
    }
    c
}

impl Host for Real {
    fn disks(&self) -> Result<Vec<Disk>, String> {
        let text = run_text(Cmd::new("lsblk").args([
            "--json",
            "--bytes",
            "--output",
            "PATH,SIZE,MODEL,TYPE,RO,TRAN,MOUNTPOINTS",
        ]))?;
        parse_lsblk(&text)
    }

    fn live(&self) -> Live {
        let ifaces = ethernet()
            .into_iter()
            .map(|name| Iface {
                mac: read_trim(format!("/sys/class/net/{name}/address")).unwrap_or_default(),
                addresses: run_text(Cmd::new("ip").args(["-j", "addr", "show", "dev", &name]))
                    .map(|t| parse_addrs(&t))
                    .unwrap_or_default(),
                name,
            })
            .collect();
        let route = |v: &str| {
            run_text(Cmd::new("ip").args(["-j", v, "route", "show", "default"]))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|v| v.as_array().map(|a| !a.is_empty()))
                .unwrap_or(false)
        };
        Live {
            ifaces,
            default_route: route("-4") || route("-6"),
        }
    }

    fn system(&self) -> Option<String> {
        self.system.clone()
    }

    fn apply_static(&self, network: &Network) -> Result<String, String> {
        if network.mode != NetworkMode::Static {
            return Ok(String::new());
        }
        if self.live().default_route {
            return Ok(
                "The installer already reaches the network; its address is unchanged.".into(),
            );
        }
        let iface = if network.interface.is_empty() {
            ethernet()
                .into_iter()
                .next()
                .ok_or("There is no Ethernet interface.")?
        } else {
            network.interface.clone()
        };
        let prefix = network.prefix.ok_or("The prefix length is missing.")?;
        let addr = format!("{}/{prefix}", network.address);
        let ip = |args: &[&str]| run_text(Cmd::new("ip").args(args)).map(|_| ());
        ip(&["link", "set", &iface, "up"])?;
        ip(&["addr", "replace", &addr, "dev", &iface])?;
        if !network.gateway.is_empty() {
            ip(&[
                "route",
                "replace",
                "default",
                "via",
                &network.gateway,
                "dev",
                &iface,
            ])?;
        }
        if !network.dns.is_empty() {
            // Best effort: without resolved, names will not resolve until reboot.
            let _ = run_text(
                Cmd::new("resolvectl")
                    .arg("dns")
                    .arg(&iface)
                    .args(&network.dns),
            );
        }
        Ok(format!("The installer now uses {addr} on {iface} as well."))
    }

    fn test_storage(&self, settings: &Settings, secrets: &Secrets) -> Tested {
        match storage::test_with(&cfg(), settings, secrets) {
            Ok(t) => Tested {
                ok: t.ok,
                message: t.message,
            },
            Err(e) => Tested {
                ok: false,
                message: e
                    .fields
                    .first()
                    .map(|f| f.message.clone())
                    .unwrap_or(e.message),
            },
        }
    }

    fn find_backup(&self, settings: &Settings, secrets: &Secrets) -> Result<Backup, String> {
        if !settings.backup.litestream {
            return Ok(Backup::None);
        }
        let scratch = Scratch::new("probe")?;
        let state = scratch.0.join("state");
        render_for(settings, &state, &scratch.0)?;
        let db = state.join("atticd").join("server.db");
        let mut cmd = Cmd::new("litestream")
            .arg("ltx")
            .arg("-config")
            .arg(scratch.0.join(render::LITESTREAM_YML))
            .args(["-json", "-level", "all"])
            .arg(&db)
            .timeout(Duration::from_secs(60));
        for (k, v) in [
            (secrets::ENV_S3_ACCESS_KEY_ID, &secrets.s3_access_key_id),
            (
                secrets::ENV_S3_SECRET_ACCESS_KEY,
                &secrets.s3_secret_access_key,
            ),
        ] {
            if let Some(v) = v {
                cmd = cmd.env(k, v.as_str());
            }
        }
        let out = exec::run(&cfg(), &cmd).map_err(|e| e.to_string())?;
        if !out.success() {
            let err = out.stderr_tail();
            // An empty prefix is not an error: there is simply nothing to restore.
            if err.contains("no snapshots") || err.contains("not found") || err.contains("no ltx") {
                return Ok(Backup::None);
            }
            return Err(format!("Litestream could not read the bucket: {err}"));
        }
        let text = out.stdout_str();
        if text.trim().is_empty() || text.trim() == "null" {
            return Ok(Backup::None);
        }
        match backup::parse_ltx(&text)? {
            (None, None) => Ok(Backup::None),
            (txid, latest) => Ok(Backup::Found {
                latest: latest.map(cakeos_attic_ctl::time::rfc3339),
                txid,
            }),
        }
    }

    fn test_discord(&self, url: &str) -> Tested {
        if let Err(m) = secrets::check_discord_webhook(url) {
            return Tested {
                ok: false,
                message: m,
            };
        }
        let body = serde_json::json!({
            "username": "cakeos attic",
            "content": "Setup test: this channel will hear about appliance updates.",
        });
        match curl::send(
            &cfg(),
            &Request {
                method: "POST",
                url: url.to_string(),
                json_body: Some(body.to_string()),
                timeout_secs: 15,
                ..Request::default()
            },
        ) {
            Http::Http {
                status: 200 | 204, ..
            } => Tested {
                ok: true,
                message: "Sent. Look for the test message in the channel.".into(),
            },
            Http::Http { status: 404, .. } => Tested {
                ok: false,
                message:
                    "Discord does not know this webhook: it was deleted, or the URL is incomplete."
                        .into(),
            },
            Http::Http { status, .. } => Tested {
                ok: false,
                message: format!("Discord answered with HTTP {status}."),
            },
            Http::Transport { code, message } => Tested {
                ok: false,
                message: curl::transport_message(code, &message),
            },
        }
    }

    fn run(
        &self,
        stage: Stage,
        plan: &Plan,
        outcome: &mut Outcome,
        log: &mut dyn FnMut(String),
    ) -> Result<(), String> {
        match stage {
            Stage::Partition => self.partition(plan, log),
            Stage::Settings => self.write_state(plan, log),
            Stage::Restore => self.restore(plan, log),
            Stage::System => {
                self.nixos_install(plan, log)?;
                give_to_atticd(plan, log);
                Ok(())
            }
            Stage::Cache => {
                let made = self.cache(plan, outcome, log);
                give_to_atticd(plan, log);
                made
            }
        }
    }

    fn reboot(&self) -> Result<(), String> {
        let _ = Command::new("sync").status();
        let _ = Command::new("umount").args(["-R", "/mnt"]).status();
        run_text(Cmd::new("systemctl").arg("reboot")).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsblk_skips_the_iso_and_counts_partitions() {
        let text = r#"{"blockdevices":[
          {"path":"/dev/sr0","size":1073741824,"model":"QEMU DVD-ROM","type":"rom","ro":true,"tran":"sata","mountpoints":["/iso"]},
          {"path":"/dev/sda","size":21474836480,"model":"QEMU HARDDISK   ","type":"disk","ro":false,"tran":"sata","mountpoints":[null],
           "children":[{"path":"/dev/sda1","size":1,"type":"part","ro":false,"mountpoints":[null]}]},
          {"path":"/dev/sdb","size":4000000000,"model":"Stick","type":"disk","ro":false,"tran":"usb","mountpoints":[null],
           "children":[{"path":"/dev/sdb1","size":1,"type":"part","ro":false,"mountpoints":["/iso"]}]},
          {"path":"/dev/vda","size":"21474836480","model":null,"type":"disk","ro":"0","tran":"virtio","mountpoints":[null]},
          {"path":"/dev/zram0","size":1,"model":null,"type":"disk","ro":false,"mountpoints":["[SWAP]"]}
        ]}"#;
        let d = parse_lsblk(text).unwrap();
        assert_eq!(d.len(), 2, "{d:?}");
        assert_eq!(d[0].path, "/dev/sda");
        assert_eq!(d[0].model, "QEMU HARDDISK");
        assert_eq!(d[0].partitions, 1);
        assert_eq!(d[1].model, "virtio disk");
        assert_eq!(d[1].size, 21474836480);
    }

    #[test]
    fn addresses_are_global_only() {
        let text = r#"[{"ifname":"ens18","addr_info":[
            {"family":"inet","local":"10.0.0.5","prefixlen":24,"scope":"global"},
            {"family":"inet6","local":"fe80::1","prefixlen":64,"scope":"link"}]}]"#;
        assert_eq!(parse_addrs(text), ["10.0.0.5/24"]);
        assert!(parse_addrs("garbage").is_empty());
    }

    #[test]
    fn ansi_and_carriage_returns_are_dropped() {
        assert_eq!(strip_ansi("\u{1b}[1mcopying\u{1b}[0m path"), "copying path");
        assert_eq!(strip_ansi("10%\r20%\r30% done"), "30% done");
    }

    #[test]
    fn stream_reports_the_last_lines() {
        let mut lines = Vec::new();
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo one; echo two >&2; exit 3"]);
        let e = stream(cmd, "test", &mut |l| lines.push(l)).unwrap_err();
        assert_eq!(lines.len(), 2);
        assert!(e.contains("status 3"), "{e}");
    }

    #[test]
    fn user_ids_come_from_passwd() {
        let passwd = "root:x:0:0::/root:/bin/sh\natticd:x:998:996::/var/empty:/run/current-system/sw/bin/nologin\n";
        assert_eq!(user_ids(passwd, "atticd"), Some((998, 996)));
        assert_eq!(user_ids(passwd, "attic"), None);
        assert_eq!(user_ids("atticd:x:bad:1::/:/bin/sh", "atticd"), None);
    }

    #[test]
    fn atticd_listens_on_loopback_only() {
        let c = loopback_only(
            "# x\nlisten = \"[::]:8080\"\napi-endpoint = \"https://a/\"\n",
            8080,
        );
        assert_eq!(
            c,
            "# x\nlisten = \"127.0.0.1:8080\"\napi-endpoint = \"https://a/\"\n"
        );
    }

    #[test]
    fn quoting() {
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }
}
