//! Golden-file tests for the renderers. Regenerate with `UPDATE_GOLDEN=1 cargo test`
//! and read the diff: the files are what the services will be started with.

mod common;

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use cakeos_attic_settings::render::render as render_settings;
use cakeos_attic_settings::render::{self, ALL_FILES};
use cakeos_attic_settings::{RenderOptions, Settings};

fn golden_dir(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(case)
}

fn check_case(case: &str, settings: &Settings) {
    let rendered =
        render_settings(settings, &RenderOptions::default()).expect("settings are valid");
    let dir = golden_dir(case);
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    if update {
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
    }
    for f in &rendered.files {
        let path = dir.join(f.name);
        if update {
            fs::write(&path, &f.contents).unwrap();
        }
        let want = fs::read_to_string(&path).unwrap_or_else(|_| {
            panic!(
                "{} is missing; run UPDATE_GOLDEN=1 cargo test",
                path.display()
            )
        });
        assert_eq!(
            f.contents, want,
            "{case}/{} differs from its golden file",
            f.name
        );
    }
    // Nothing else may sit in the golden directory, and what is absent must be absent.
    for name in &rendered.absent {
        assert!(!dir.join(name).exists(), "{case}/{name} must not exist");
    }
    let mut on_disk: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    on_disk.sort();
    let mut expected: Vec<String> = rendered.files.iter().map(|f| f.name.to_string()).collect();
    expected.sort();
    assert_eq!(
        on_disk, expected,
        "{case}: golden directory has stray or missing files"
    );
}

#[test]
fn hetzner_dhcp() {
    check_case("hetzner-dhcp", &common::hetzner_dhcp());
}

#[test]
fn static_v4_no_backup() {
    check_case("static-v4-no-backup", &common::static_v4_no_backup());
}

#[test]
fn static_v6_minio() {
    check_case("static-v6-minio", &common::static_v6_minio());
}

#[test]
fn no_rendered_file_contains_a_secret() {
    let secrets = common::full_secrets();
    let r = render_settings(&common::hetzner_dhcp(), &RenderOptions::default()).unwrap();
    for f in &r.files {
        for secret in [
            secrets.s3_access_key_id.as_deref().unwrap(),
            secrets.s3_secret_access_key.as_deref().unwrap(),
            secrets.attic_rs256_secret_base64.as_deref().unwrap(),
            secrets.discord_webhook_url.as_deref().unwrap(),
        ] {
            assert!(!f.contents.contains(secret), "{} holds a secret", f.name);
        }
    }
}

#[test]
fn rendering_is_deterministic() {
    let s = common::hetzner_dhcp();
    let a = render_settings(&s, &RenderOptions::default()).unwrap();
    let b = render_settings(&s, &RenderOptions::default()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn invalid_settings_render_nothing() {
    let e = render_settings(&Settings::default(), &RenderOptions::default()).unwrap_err();
    assert!(e.for_field("storage.bucket").is_some());
}

#[test]
fn state_dir_flows_into_atticd_and_litestream() {
    let opts = RenderOptions {
        state_dir: "/srv/attic-state".into(),
    };
    let r = render_settings(&common::hetzner_dhcp(), &opts).unwrap();
    assert!(
        r.get(render::ATTICD_TOML)
            .unwrap()
            .contains("sqlite:///srv/attic-state/atticd/server.db?mode=rwc")
    );
    assert!(
        r.get(render::LITESTREAM_YML)
            .unwrap()
            .contains("/srv/attic-state/atticd/server.db")
    );
    let bad = RenderOptions {
        state_dir: "relative/path".into(),
    };
    assert!(render_settings(&common::hetzner_dhcp(), &bad).is_err());
}

#[test]
fn write_to_creates_files_replaces_and_removes_stale_ones() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("run/cakeos-attic");

    // First with backups on, then off: the Litestream config must disappear.
    let on = render_settings(&common::hetzner_dhcp(), &RenderOptions::default()).unwrap();
    on.write_to(&out).unwrap();
    assert!(out.join(render::LITESTREAM_YML).is_file());
    fs::write(out.join("unrelated"), "keep me").unwrap();

    let mut s = common::hetzner_dhcp();
    s.backup.litestream = false;
    let off = render_settings(&s, &RenderOptions::default()).unwrap();
    off.write_to(&out).unwrap();
    assert!(!out.join(render::LITESTREAM_YML).exists());
    assert_eq!(
        fs::read_to_string(out.join("unrelated")).unwrap(),
        "keep me"
    );

    for f in &off.files {
        let meta = fs::metadata(out.join(f.name)).unwrap();
        assert_eq!(meta.mode() & 0o7777, 0o644, "{}", f.name);
        assert_eq!(fs::read_to_string(out.join(f.name)).unwrap(), f.contents);
    }
    // No temporaries left behind.
    let names: Vec<String> = fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names
            .iter()
            .all(|n| ALL_FILES.contains(&n.as_str()) || n == "unrelated"),
        "{names:?}"
    );
}
