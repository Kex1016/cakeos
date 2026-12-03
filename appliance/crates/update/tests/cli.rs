//! The binary end to end against a local HTTP server standing in for GitHub and Discord.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

const OLD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-nixos-system-cakeos-attic-26.05.1";
const NEW: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb-nixos-system-cakeos-attic-26.05.2";

/// Read one request whole: the head, then the body the head announces. A client may send
/// them as separate segments, so a single `read` can stop after the head.
fn read_request(s: &mut impl Read) -> String {
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        let n = s.read(&mut chunk).unwrap();
        assert!(n > 0, "the client closed before the request head ended");
        data.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&data[..head_end]).to_lowercase();
    let length = head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .map(|v| v.trim().parse::<usize>().unwrap())
        .unwrap_or(0);
    let chunked = head.contains("transfer-encoding: chunked");
    while if chunked {
        !data[head_end..].ends_with(b"0\r\n\r\n")
    } else {
        data.len() < head_end + length
    } {
        let n = s.read(&mut chunk).unwrap();
        assert!(n > 0, "the client closed before the request body ended");
        data.extend_from_slice(&chunk[..n]);
    }
    String::from_utf8_lossy(&data).into_owned()
}

/// Answer `n` connections: the manifest to GETs, 204 to POSTs; return the POST bodies.
fn serve(n: usize, manifest: String) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let h = std::thread::spawn(move || {
        let mut posts = Vec::new();
        for _ in 0..n {
            let (mut s, _) = l.accept().unwrap();
            let req = read_request(&mut s);
            if req.starts_with("POST") {
                posts.push(req.split("\r\n\r\n").nth(1).unwrap_or("").to_string());
                s.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                    .unwrap();
            } else {
                let r = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{manifest}",
                    manifest.len()
                );
                s.write_all(r.as_bytes()).unwrap();
            }
        }
        posts
    });
    (addr, h)
}

fn run(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_cakeos-attic-update"))
        .args(["--settings", dir.join("settings.toml").to_str().unwrap()])
        .args(["--secrets", dir.join("secrets.env").to_str().unwrap()])
        .args(["--state-dir", dir.to_str().unwrap()])
        .args(["--current-system", dir.join("current").to_str().unwrap()])
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn check_notifies_once_and_status_reads_the_state() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    // The "store" lives under the temp dir, so the running system is a plain path; the
    // manifest names a different one.
    let old = d.join(OLD);
    std::fs::create_dir(&old).unwrap();
    symlink(&old, d.join("current")).unwrap();

    let manifest = format!(
        r#"{{"schema":1,"rev":"{}","store_path":"/nix/store/{NEW}","kernel_changed":true,
            "changed_packages":[{{"name":"atticd","old":"1","new":"2"}}]}}"#,
        "c".repeat(40)
    );
    // GET, POST (the alert), then a second GET only (deduped).
    let (addr, h) = serve(3, manifest);
    std::fs::write(
        d.join("settings.toml"),
        format!("[updates]\nmanifest_url = \"{addr}/appliance.json\"\ncheck_interval_hours = 1\n"),
    )
    .unwrap();
    // The URL is validated as a Discord one by the library only when sending a test, so a
    // local one works for alerts.
    std::fs::write(
        d.join("secrets.env"),
        format!("DISCORD_WEBHOOK_URL={addr}/hook\n"),
    )
    .unwrap();
    std::fs::set_permissions(
        d.join("secrets.env"),
        std::fs::Permissions::from_mode(0o600),
    )
    .unwrap();

    let o = run(d, &["check", "--notify", "--force"]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        o.status.success(),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        out.contains("update available: ccccccc") && out.contains("atticd 1 → 2"),
        "{out}"
    );
    assert!(out.contains("alert sent"), "{out}");

    let o = run(d, &["check", "--notify", "--force", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["alert"], "none");
    assert_eq!(v["update"]["store_path"], format!("/nix/store/{NEW}"));

    let o = run(d, &["check", "--notify"]); // inside the interval: no request at all
    assert!(String::from_utf8_lossy(&o.stdout).contains("skipped"));

    let o = run(d, &["status", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["notified_path"], format!("/nix/store/{NEW}"));

    let posts = h.join().unwrap();
    assert_eq!(posts.len(), 1);
    let post: serde_json::Value = serde_json::from_str(&posts[0]).unwrap();
    assert_eq!(post["embeds"][0]["title"], "Update available: ccccccc");
    assert_eq!(
        post["embeds"][0]["fields"][1]["value"],
        "needed (new kernel)"
    );
}

#[test]
fn apply_without_a_known_update_says_what_to_do() {
    let dir = tempfile::tempdir().unwrap();
    let o = run(dir.path(), &["apply", "--yes"]);
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("check --force"));
}
