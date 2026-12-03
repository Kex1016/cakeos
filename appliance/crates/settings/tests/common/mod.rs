//! Settings shared by the integration tests.
#![allow(dead_code)]

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use cakeos_attic_settings::{HetznerRegion, NetworkMode, Secrets, Settings, Storage};

pub const KEY_A: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMvvypUkBrS9RCyV//p+UFCLg8yKNtTu/ew/cV6XXAAP cake@desktop";
pub const KEY_B: &str =
    "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl admin@laptop";

/// 32 zero bytes: a well-formed (if useless) cache public key.
pub const PUBLIC_KEY: &str = "cakeos:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

/// The defaults plus the Hetzner bucket and the proxy: what the setup flow leaves behind
/// when the user only picks a region and types a bucket.
pub fn hetzner_dhcp() -> Settings {
    let mut s = Settings {
        storage: Storage::hetzner(HetznerRegion::Fsn1, "haiiro-cakeos-cache"),
        ..Settings::default()
    };
    s.attic.allowed_proxy = "203.0.113.7".into();
    s.attic.public_key = PUBLIC_KEY.into();
    s.ssh.authorized_keys = vec![KEY_A.into(), KEY_B.into()];
    s
}

/// A static IPv4 address with a gateway outside its subnet, backups off, a proxy network
/// given with host bits set, another port, and no expiry.
pub fn static_v4_no_backup() -> Settings {
    let mut s = Settings {
        hostname: "attic-lab".into(),
        storage: Storage::hetzner(HetznerRegion::Hel1, "lab-cache"),
        ..Settings::default()
    };
    s.network.mode = NetworkMode::Static;
    s.network.interface = "ens18".into();
    s.network.address = "198.51.100.20".into();
    s.network.prefix = Some(32);
    s.network.gateway = "198.51.100.1".into();
    s.network.dns = vec!["9.9.9.9".into(), "149.112.112.112".into()];
    s.attic.listen_port = 9090;
    s.attic.retention_days = 0;
    s.attic.allowed_proxy = "10.8.0.5/24".into();
    s.attic.cache_name = "lab+cache_1".into();
    s.backup.litestream = false;
    s
}

/// IPv6 all the way, with a link-local gateway and a local MinIO.
pub fn static_v6_minio() -> Settings {
    let mut s = Settings {
        hostname: "attic-test".into(),
        ..Settings::default()
    };
    s.storage = Storage {
        endpoint: "http://127.0.0.1:9000".into(),
        region: "us-east-1".into(),
        bucket: "attic-test".into(),
    };
    s.network.mode = NetworkMode::Static;
    s.network.address = "2001:db8:1::10".into();
    s.network.prefix = Some(64);
    s.network.gateway = "fe80::1".into();
    s.network.dns = vec!["2606:4700:4700::1111".into()];
    s.attic.public_url = "http://attic.test:8080/".into();
    s.attic.allowed_proxy = "2001:db8:ffff::5".into();
    s.backup.prefix = "/backups/attic/".into();
    s
}

pub fn fake_rsa_b64() -> String {
    STANDARD.encode(
        "-----BEGIN RSA PRIVATE KEY-----\nMIIBOgIBAAJBAKj34GkxFhD90vcNLYLInFEX6Ppy1tPf9Cnzj4p4WGeKLs1Pt8Qu\n-----END RSA PRIVATE KEY-----\n",
    )
}

pub fn full_secrets() -> Secrets {
    Secrets {
        s3_access_key_id: Some("AKIAEXAMPLE".into()),
        s3_secret_access_key: Some("s3cr3t/with+chars==".into()),
        attic_rs256_secret_base64: Some(fake_rsa_b64()),
        discord_webhook_url: Some("https://discord.com/api/webhooks/123456789/abc_DEF-123".into()),
        ..Secrets::default()
    }
}
