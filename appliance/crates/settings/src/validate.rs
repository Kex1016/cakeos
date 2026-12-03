//! Validation. [`Settings::parse`] checks every field and, when all are fine, returns the
//! typed values the renderers use, so there is exactly one place that decides what is valid.

use std::net::IpAddr;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::error::ValidationErrors;
use crate::net::{Cidr, HttpUrl, valid_label};
use crate::schema::{NetworkMode, Settings};

/// A settings file that passed validation, in typed form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub hostname: String,
    pub network: ParsedNetwork,
    /// Normalised `authorized_keys` lines (`type base64 [comment]`).
    pub ssh_keys: Vec<String>,
    /// `scheme://host[:port]`, no trailing slash.
    pub s3_endpoint: String,
    pub s3_region: String,
    pub s3_bucket: String,
    /// atticd's `api-endpoint`, with its trailing slash.
    pub api_endpoint: String,
    pub cache_name: String,
    pub retention_days: u32,
    pub listen_port: u16,
    pub allowed_proxy: Cidr,
    pub public_key: Option<String>,
    pub backup_litestream: bool,
    /// No leading or trailing slash.
    pub backup_prefix: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedNetwork {
    Dhcp {
        interface: Option<String>,
    },
    Static {
        interface: Option<String>,
        address: IpAddr,
        prefix: u8,
        gateway: Option<IpAddr>,
        dns: Vec<IpAddr>,
    },
}

impl Parsed {
    /// The URL a Nix client uses as substituter: `<api-endpoint><cache-name>`.
    pub fn substituter_url(&self) -> String {
        format!("{}{}", self.api_endpoint, self.cache_name)
    }
}

const KEY_TYPES: &[&str] = &[
    "ssh-ed25519",
    "ssh-rsa",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
    "sk-ssh-ed25519@openssh.com",
    "sk-ecdsa-sha2-nistp256@openssh.com",
];

pub const MAX_SSH_KEYS: usize = 32;

impl Settings {
    /// Check every field; every problem is reported, not just the first.
    pub fn validate(&self) -> Result<(), ValidationErrors> {
        self.parse().map(|_| ())
    }

    /// Check every field and return the typed values.
    pub fn parse(&self) -> Result<Parsed, ValidationErrors> {
        let mut errs = ValidationErrors::default();

        check_hostname(&self.hostname, &mut errs);
        let network = parse_network(self, &mut errs);
        let ssh_keys = parse_ssh_keys(&self.ssh.authorized_keys, &mut errs);

        let s3_endpoint = parse_s3_endpoint(&self.storage.endpoint, &mut errs);
        let s3_region = parse_region(&self.storage.region, &mut errs);
        let s3_bucket = parse_bucket(&self.storage.bucket, &mut errs);

        let api_endpoint = parse_public_url(&self.attic.public_url, &mut errs);
        let cache_name = parse_cache_name(&self.attic.cache_name, &mut errs);
        if self.attic.retention_days > 3650 {
            errs.push(
                "attic.retention_days",
                "Use 3650 days (ten years) or fewer, or 0 to keep everything.",
            );
        }
        if self.attic.listen_port < 1024 {
            errs.push(
                "attic.listen_port",
                "Use a port from 1024 to 65535; atticd does not run as root.",
            );
        }
        let allowed_proxy = parse_allowed_proxy(&self.attic.allowed_proxy, &mut errs);
        let public_key = parse_public_key(&self.attic.public_key, &mut errs);

        let backup_prefix = parse_prefix(&self.backup.prefix, self.backup.litestream, &mut errs);

        check_manifest_url(&self.updates.manifest_url, &mut errs);
        if !(1..=168).contains(&self.updates.check_interval_hours) {
            errs.push(
                "updates.check_interval_hours",
                "Check every 1 to 168 hours.",
            );
        }
        if self.updates.reminder_after_days > 365 {
            errs.push(
                "updates.reminder_after_days",
                "Use 365 days or fewer, or 0 for no reminder.",
            );
        }
        if !(1..=240).contains(&self.ui.idle_lock_minutes) {
            errs.push("ui.idle_lock_minutes", "Lock after 1 to 240 idle minutes.");
        }

        errs.into_result()?;

        // Every `Option` below is Some when no error was recorded for its field.
        match (
            network,
            s3_endpoint,
            s3_region,
            s3_bucket,
            api_endpoint,
            cache_name,
            allowed_proxy,
        ) {
            (
                Some(network),
                Some(s3_endpoint),
                Some(s3_region),
                Some(s3_bucket),
                Some(api_endpoint),
                Some(cache_name),
                Some(allowed_proxy),
            ) => Ok(Parsed {
                hostname: self.hostname.clone(),
                network,
                ssh_keys,
                s3_endpoint,
                s3_region,
                s3_bucket,
                api_endpoint,
                cache_name,
                retention_days: self.attic.retention_days,
                listen_port: self.attic.listen_port,
                allowed_proxy,
                public_key,
                backup_litestream: self.backup.litestream,
                backup_prefix,
            }),
            _ => unreachable!("a field failed to parse without recording an error"),
        }
    }
}

fn check_hostname(h: &str, errs: &mut ValidationErrors) {
    if h.is_empty() {
        errs.push("hostname", "Enter a host name.");
    } else if h != h.to_ascii_lowercase() || !valid_label(h) {
        errs.push(
            "hostname",
            "Use lowercase letters, digits and hyphens only, up to 63 characters, not starting or ending with a hyphen.",
        );
    }
}

fn parse_ip(s: &str, field: &str, errs: &mut ValidationErrors) -> Option<IpAddr> {
    match s.trim().parse::<IpAddr>() {
        Ok(ip) => Some(ip),
        Err(_) => {
            errs.push(field, "Enter an IPv4 or IPv6 address.");
            None
        }
    }
}

fn parse_network(s: &Settings, errs: &mut ValidationErrors) -> Option<ParsedNetwork> {
    let n = &s.network;
    let interface = if n.interface.trim().is_empty() {
        None
    } else {
        let i = n.interface.trim();
        // Linux interface names: up to 15 bytes, no slash or whitespace.
        let ok = i.len() <= 15
            && i.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b));
        if !ok {
            errs.push(
                "network.interface",
                "Use an interface name such as ens18 (up to 15 letters, digits, - _ . :), or leave it empty.",
            );
        }
        Some(i.to_string())
    };

    match n.mode {
        NetworkMode::Dhcp => Some(ParsedNetwork::Dhcp { interface }),
        NetworkMode::Static => {
            let address = if n.address.trim().is_empty() {
                errs.push("network.address", "Enter the machine's address.");
                None
            } else {
                parse_ip(&n.address, "network.address", errs)
            };
            let prefix = match (n.prefix, address) {
                (None, _) => {
                    errs.push("network.prefix", "Enter the prefix length, such as 24.");
                    None
                }
                (Some(p), Some(a)) => {
                    let max = Cidr::max_prefix(&a);
                    if p == 0 || p > max {
                        errs.push(
                            "network.prefix",
                            format!("The prefix length must be from 1 to {max}."),
                        );
                        None
                    } else {
                        Some(p)
                    }
                }
                (Some(p), None) => Some(p),
            };
            let gateway = if n.gateway.trim().is_empty() {
                None
            } else {
                let g = parse_ip(&n.gateway, "network.gateway", errs);
                if let (Some(g), Some(a)) = (g, address) {
                    if g.is_ipv4() != a.is_ipv4() {
                        errs.push(
                            "network.gateway",
                            "The gateway must be the same kind of address (IPv4 or IPv6) as the machine's.",
                        );
                    }
                }
                g
            };
            if n.dns.is_empty() {
                errs.push("network.dns", "Enter at least one DNS server.");
            }
            let mut dns = Vec::new();
            for (i, d) in n.dns.iter().enumerate() {
                if let Some(ip) = parse_ip(d, &format!("network.dns[{i}]"), errs) {
                    dns.push(ip);
                }
            }
            match (address, prefix) {
                (Some(address), Some(prefix)) => Some(ParsedNetwork::Static {
                    interface,
                    address,
                    prefix,
                    gateway: gateway.filter(|g| g.is_ipv4() == address.is_ipv4()),
                    dns,
                }),
                _ => None,
            }
        }
    }
}

fn parse_ssh_keys(keys: &[String], errs: &mut ValidationErrors) -> Vec<String> {
    if keys.len() > MAX_SSH_KEYS {
        errs.push(
            "ssh.authorized_keys",
            format!("At most {MAX_SSH_KEYS} keys are supported."),
        );
    }
    let mut out = Vec::new();
    for (i, line) in keys.iter().enumerate() {
        let field = format!("ssh.authorized_keys[{i}]");
        match parse_ssh_key(line) {
            Ok(k) => {
                if out.contains(&k) {
                    errs.push(&field, "This key is already in the list.");
                }
                out.push(k);
            }
            Err(m) => errs.push(&field, m),
        }
    }
    out
}

fn parse_ssh_key(line: &str) -> Result<String, String> {
    let line = line.trim();
    if line.is_empty() {
        return Err("Paste a public key, or remove this line.".into());
    }
    if line.chars().any(|c| c.is_control() && c != '\t') {
        return Err("A key must be one line without control characters.".into());
    }
    let mut parts = line.split_whitespace();
    let (Some(kind), Some(blob)) = (parts.next(), parts.next()) else {
        return Err("A public key looks like: ssh-ed25519 AAAA… comment".into());
    };
    if !KEY_TYPES.contains(&kind) {
        return Err(format!(
            "Unsupported key type {kind:?}. Paste the key itself (it starts with ssh-ed25519, ssh-rsa or ecdsa-sha2-), without options."
        ));
    }
    let raw = STANDARD
        .decode(blob)
        .map_err(|_| "The key's base64 part is damaged; copy the whole line again.".to_string())?;
    // The blob starts with its own length-prefixed type string, which must agree.
    let declared = raw
        .get(..4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .and_then(|n| raw.get(4..4 + n));
    if declared != Some(kind.as_bytes()) {
        return Err("The key type does not match the key; copy the whole line again.".into());
    }
    let comment: Vec<&str> = parts.collect();
    let mut out = format!("{kind} {blob}");
    if !comment.is_empty() {
        out.push(' ');
        out.push_str(&comment.join(" "));
    }
    Ok(out)
}

fn parse_s3_endpoint(s: &str, errs: &mut ValidationErrors) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        errs.push(
            "storage.endpoint",
            "Enter the storage endpoint, such as https://fsn1.your-objectstorage.com.",
        );
        return None;
    }
    match HttpUrl::parse(s, false) {
        Ok(u) => Some(u.origin()),
        Err(m) => {
            errs.push("storage.endpoint", m);
            None
        }
    }
}

fn parse_region(s: &str, errs: &mut ValidationErrors) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        errs.push("storage.region", "Enter the region, such as fsn1.");
        None
    } else if s.len() > 63
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        errs.push(
            "storage.region",
            "Use lowercase letters, digits and hyphens only.",
        );
        None
    } else {
        Some(s.to_string())
    }
}

fn parse_bucket(s: &str, errs: &mut ValidationErrors) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        errs.push("storage.bucket", "Enter the bucket name.");
        return None;
    }
    let edge_ok = |c: Option<char>| c.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let ok = (3..=63).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        && edge_ok(s.chars().next())
        && edge_ok(s.chars().last())
        && !s.contains("..");
    if ok {
        Some(s.to_string())
    } else {
        errs.push(
            "storage.bucket",
            "A bucket name is 3 to 63 characters: lowercase letters, digits, hyphens and dots, starting and ending with a letter or digit.",
        );
        None
    }
}

fn parse_public_url(s: &str, errs: &mut ValidationErrors) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        errs.push("attic.public_url", "Enter the public address of the cache.");
        return None;
    }
    match HttpUrl::parse(s, true) {
        Ok(u) => Some(u.with_trailing_slash()),
        Err(m) => {
            errs.push("attic.public_url", m);
            None
        }
    }
}

fn parse_cache_name(s: &str, errs: &mut ValidationErrors) -> Option<String> {
    // The same rule as attic's CACHE_NAME_REGEX: ^[A-Za-z0-9][A-Za-z0-9-_+]{0,49}$
    let ok = !s.is_empty()
        && s.len() <= 50
        && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_+".contains(&b));
    if ok {
        Some(s.to_string())
    } else {
        errs.push(
            "attic.cache_name",
            "Use up to 50 letters, digits, - _ or +, starting with a letter or digit.",
        );
        None
    }
}

fn parse_allowed_proxy(s: &str, errs: &mut ValidationErrors) -> Option<Cidr> {
    let s = s.trim();
    if s.is_empty() {
        errs.push(
            "attic.allowed_proxy",
            "Enter the reverse proxy's address; nothing else may reach the cache.",
        );
        return None;
    }
    match Cidr::parse(s) {
        Ok(c) if c.prefix < 8 => {
            errs.push(
                "attic.allowed_proxy",
                "That network is too wide (shorter than /8): name the proxy's address or its LAN.",
            );
            Some(c)
        }
        Ok(c) => Some(c),
        Err(m) => {
            errs.push("attic.allowed_proxy", m);
            None
        }
    }
}

fn parse_public_key(s: &str, errs: &mut ValidationErrors) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    // Nix's format: <name>:<base64 of the 32-byte ed25519 public key>
    let ok = s.split_once(':').is_some_and(|(name, key)| {
        !name.is_empty()
            && !name.contains(char::is_whitespace)
            && STANDARD.decode(key).is_ok_and(|k| k.len() == 32)
    });
    if ok {
        Some(s.to_string())
    } else {
        errs.push(
            "attic.public_key",
            "A cache public key looks like cakeos:AbC…= (a name, a colon, then 44 characters).",
        );
        None
    }
}

fn parse_prefix(s: &str, enabled: bool, errs: &mut ValidationErrors) -> String {
    let trimmed = s.trim().trim_matches('/');
    let ok = !trimmed.is_empty()
        && trimmed.len() <= 200
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
        && !trimmed.contains("//")
        && trimmed
            .split('/')
            .all(|seg| seg != "." && seg != ".." && !seg.is_empty());
    if !ok && enabled {
        errs.push(
            "backup.prefix",
            "Use a folder path inside the bucket, such as litestream/atticd (letters, digits and - _ . /).",
        );
    }
    trimmed.to_string()
}

fn check_manifest_url(s: &str, errs: &mut ValidationErrors) {
    let s = s.trim();
    if s.is_empty() {
        errs.push(
            "updates.manifest_url",
            "Enter the address of appliance.json.",
        );
    } else if let Err(m) = HttpUrl::parse(s, true) {
        errs.push("updates.manifest_url", m);
    } else if let Ok(u) = HttpUrl::parse(s, true)
        && !u.https
        && !u
            .host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| match ip {
                std::net::IpAddr::V4(v4) => v4.is_private() || v4.is_loopback(),
                std::net::IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local(),
            })
    {
        // The manifest picks what root activates: plain HTTP only inside the LAN.
        errs.push(
            "updates.manifest_url",
            "Use https:// (plain http:// only for a private address on your network).",
        );
    } else if !s.ends_with(".json") {
        errs.push("updates.manifest_url", "The address should end in .json.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid Ed25519 public key (the one from OpenSSH's own documentation examples).
    const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMvvypUkBrS9RCyV//p+UFCLg8yKNtTu/ew/cV6XXAAP test@cake";

    fn valid() -> Settings {
        let mut s = Settings {
            storage: crate::schema::Storage::hetzner(
                crate::schema::HetznerRegion::Fsn1,
                "cakeos-cache",
            ),
            ..Settings::default()
        };
        s.attic.allowed_proxy = "203.0.113.7".into();
        s
    }

    fn err_fields(s: &Settings) -> Vec<String> {
        match s.validate() {
            Ok(()) => vec![],
            Err(e) => e.iter().map(|f| f.field.clone()).collect(),
        }
    }

    #[test]
    fn defaults_alone_are_not_valid_but_say_exactly_what_is_missing() {
        let fields = err_fields(&Settings::default());
        assert_eq!(
            fields,
            vec![
                "storage.endpoint",
                "storage.region",
                "storage.bucket",
                "attic.allowed_proxy"
            ]
        );
    }

    #[test]
    fn a_filled_in_form_is_valid() {
        let p = valid().parse().unwrap();
        assert_eq!(p.s3_endpoint, "https://fsn1.your-objectstorage.com");
        assert_eq!(p.api_endpoint, "https://attic.haiiro.moe/");
        assert_eq!(p.substituter_url(), "https://attic.haiiro.moe/cakeos");
        assert_eq!(p.allowed_proxy.to_string(), "203.0.113.7/32");
        assert_eq!(p.backup_prefix, "litestream/atticd");
    }

    #[test]
    fn hostname_rules() {
        for ok in ["cakeos-attic", "a", "x1"] {
            let mut s = valid();
            s.hostname = ok.into();
            assert!(s.validate().is_ok(), "{ok}");
        }
        for bad in ["", "-a", "a-", "A", "a b", "a.b", "a_b", &"x".repeat(64)] {
            let mut s = valid();
            s.hostname = bad.into();
            assert_eq!(err_fields(&s), ["hostname"], "{bad:?}");
        }
    }

    #[test]
    fn static_network_needs_its_fields_and_reports_each_one() {
        let mut s = valid();
        s.network.mode = NetworkMode::Static;
        assert_eq!(
            err_fields(&s),
            ["network.address", "network.prefix", "network.dns"]
        );

        s.network.address = "192.0.2.10".into();
        s.network.prefix = Some(24);
        s.network.gateway = "192.0.2.1".into();
        s.network.dns = vec!["1.1.1.1".into(), "nope".into()];
        assert_eq!(err_fields(&s), ["network.dns[1]"]);
        s.network.dns = vec!["1.1.1.1".into()];
        assert!(s.validate().is_ok());

        s.network.prefix = Some(33);
        assert_eq!(err_fields(&s), ["network.prefix"]);
        s.network.prefix = Some(0);
        assert_eq!(err_fields(&s), ["network.prefix"]);
        s.network.prefix = Some(24);

        s.network.gateway = "2001:db8::1".into();
        assert_eq!(err_fields(&s), ["network.gateway"]);
        s.network.gateway = "garbage".into();
        assert_eq!(err_fields(&s), ["network.gateway"]);
    }

    #[test]
    fn dhcp_mode_ignores_leftover_static_fields() {
        let mut s = valid();
        s.network.address = "not an address".into();
        s.network.dns = vec!["???".into()];
        assert!(s.validate().is_ok());
    }

    #[test]
    fn ipv6_static_prefix_may_exceed_32() {
        let mut s = valid();
        s.network.mode = NetworkMode::Static;
        s.network.address = "2001:db8::10".into();
        s.network.prefix = Some(64);
        s.network.dns = vec!["2606:4700:4700::1111".into()];
        assert!(s.validate().is_ok());
    }

    #[test]
    fn interface_names() {
        let mut s = valid();
        s.network.interface = "ens18".into();
        assert!(s.validate().is_ok());
        s.network.interface = "bad name".into();
        assert_eq!(err_fields(&s), ["network.interface"]);
        s.network.interface = "x".repeat(16);
        assert_eq!(err_fields(&s), ["network.interface"]);
    }

    #[test]
    fn ssh_keys() {
        let mut s = valid();
        s.ssh.authorized_keys = vec![KEY.into()];
        assert!(s.validate().is_ok());

        s.ssh.authorized_keys = vec![
            KEY.into(),
            "".into(),
            "ssh-ed25519".into(),
            "ssh-ed25519 !!!!".into(),
            "ssh-rsa AAAAC3NzaC1lZDI1NTE5AAAAIMvvypUkBrS9RCyV//p+UFCLg8yKNtTu/ew/cV6XXAAP".into(),
            "command=\"rm -rf /\" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMvvypUkBrS9RCyV//p+UFCLg8yKNtTu/ew/cV6XXAAP".into(),
            KEY.into(),
        ];
        assert_eq!(
            err_fields(&s),
            [
                "ssh.authorized_keys[1]",
                "ssh.authorized_keys[2]",
                "ssh.authorized_keys[3]",
                "ssh.authorized_keys[4]",
                "ssh.authorized_keys[5]",
                "ssh.authorized_keys[6]",
            ]
        );
    }

    #[test]
    fn ssh_key_whitespace_is_normalised() {
        let p = {
            let mut s = valid();
            s.ssh.authorized_keys = vec![format!(
                "  {}  \t more  words ",
                KEY.replace(" test@cake", "")
            )];
            s.parse().unwrap()
        };
        assert!(
            p.ssh_keys[0].ends_with("AAP more words"),
            "{:?}",
            p.ssh_keys
        );
    }

    #[test]
    fn storage_fields() {
        let mut s = valid();
        s.storage.endpoint = "fsn1.your-objectstorage.com".into();
        s.storage.region = "FSN 1".into();
        s.storage.bucket = "Bad_Bucket".into();
        assert_eq!(
            err_fields(&s),
            ["storage.endpoint", "storage.region", "storage.bucket"]
        );
        s.storage.endpoint = "http://127.0.0.1:9000".into();
        s.storage.region = "us-east-1".into();
        s.storage.bucket = "a.b-c".into();
        assert!(s.validate().is_ok());
        s.storage.bucket = "ab".into();
        assert_eq!(err_fields(&s), ["storage.bucket"]);
        s.storage.bucket = "-abc".into();
        assert_eq!(err_fields(&s), ["storage.bucket"]);
        s.storage.bucket = "abc..d".into();
        assert_eq!(err_fields(&s), ["storage.bucket"]);
    }

    #[test]
    fn endpoint_must_be_an_origin() {
        let mut s = valid();
        s.storage.endpoint = "https://fsn1.your-objectstorage.com/bucket".into();
        assert_eq!(err_fields(&s), ["storage.endpoint"]);
        s.storage.endpoint = "https://fsn1.your-objectstorage.com/".into();
        assert_eq!(
            s.parse().unwrap().s3_endpoint,
            "https://fsn1.your-objectstorage.com"
        );
    }

    #[test]
    fn attic_fields() {
        let mut s = valid();
        s.attic.cache_name = "has space".into();
        s.attic.public_url = "attic.haiiro.moe".into();
        s.attic.listen_port = 80;
        s.attic.retention_days = 99999;
        s.attic.allowed_proxy = "not-an-ip".into();
        s.attic.public_key = "cakeos:short".into();
        assert_eq!(
            err_fields(&s),
            [
                "attic.public_url",
                "attic.cache_name",
                "attic.retention_days",
                "attic.listen_port",
                "attic.allowed_proxy",
                "attic.public_key",
            ]
        );
    }

    #[test]
    fn cache_name_follows_attics_regex() {
        for ok in ["cakeos", "a", "A-b_c+d", &"x".repeat(50)] {
            let mut s = valid();
            s.attic.cache_name = ok.into();
            assert!(s.validate().is_ok(), "{ok}");
        }
        for bad in ["", "-a", "_a", "a b", "a/b", "ä", &"x".repeat(51)] {
            let mut s = valid();
            s.attic.cache_name = bad.into();
            assert_eq!(err_fields(&s), ["attic.cache_name"], "{bad:?}");
        }
    }

    #[test]
    fn public_key_format() {
        let mut s = valid();
        // 32 zero bytes in base64.
        s.attic.public_key = "cakeos:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into();
        assert!(s.validate().is_ok());
        s.attic.public_key = "cakeos".into();
        assert_eq!(err_fields(&s), ["attic.public_key"]);
        s.attic.public_key = ":AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into();
        assert_eq!(err_fields(&s), ["attic.public_key"]);
    }

    #[test]
    fn public_url_gets_its_trailing_slash() {
        let mut s = valid();
        s.attic.public_url = "https://example.org/attic".into();
        assert_eq!(
            s.parse().unwrap().api_endpoint,
            "https://example.org/attic/"
        );
    }

    #[test]
    fn backup_prefix() {
        let mut s = valid();
        s.backup.prefix = "/litestream/atticd/".into();
        assert_eq!(s.parse().unwrap().backup_prefix, "litestream/atticd");
        s.backup.prefix = "a/../b".into();
        assert_eq!(err_fields(&s), ["backup.prefix"]);
        s.backup.prefix = "".into();
        assert_eq!(err_fields(&s), ["backup.prefix"]);
        // Not checked while backups are off.
        s.backup.litestream = false;
        assert!(s.validate().is_ok());
    }

    #[test]
    fn updates_and_ui_ranges() {
        let mut s = valid();
        s.updates.manifest_url = "https://example.org/x".into();
        s.updates.check_interval_hours = 0;
        s.updates.reminder_after_days = 400;
        s.ui.idle_lock_minutes = 0;
        assert_eq!(
            err_fields(&s),
            [
                "updates.manifest_url",
                "updates.check_interval_hours",
                "updates.reminder_after_days",
                "ui.idle_lock_minutes"
            ]
        );
        s.updates.manifest_url = "http://example.org/x.json".into();
        assert!(
            err_fields(&s).contains(&"updates.manifest_url".to_string()),
            "plain http to a public host"
        );
        s.updates.manifest_url = "http://10.0.2.100:8000/x.json".into();
        assert!(
            !err_fields(&s).contains(&"updates.manifest_url".to_string()),
            "plain http inside the LAN is allowed"
        );
        s.updates.manifest_url = "https://example.org/x.json".into();
        s.updates.check_interval_hours = 168;
        s.updates.reminder_after_days = 0;
        s.ui.idle_lock_minutes = 240;
        assert!(s.validate().is_ok());
    }

    #[test]
    fn errors_can_be_looked_up_by_field() {
        let e = Settings::default().validate().unwrap_err();
        assert!(e.for_field("storage.bucket").is_some());
        assert!(e.for_field("hostname").is_none());
    }
}
