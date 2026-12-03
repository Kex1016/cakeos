//! Checking that a store path was signed by this cache's own key.
//!
//! `nix-store --realise` with `require-sigs` accepts a path signed by *any* trusted key
//! (cache.nixos.org included) and treats every content-addressed path as signed, which an
//! unprivileged user can create with `nix store add`. Before ctl activates a system it
//! checks itself: the path is input-addressed, and one of its signatures is a valid
//! Ed25519 signature by the cache's public key (`attic.public_key`) over Nix's fingerprint
//! `1;<path>;sha256:<nix-base32 nar hash>;<nar size>;<comma-separated references>`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde_json::Value;

use crate::check::NIX_BASE32;

/// Nix's base-32 encoding (as in `sha256:1b8m03r63zqhnjf7l5wnldhh7c134ap5vpj0850ymkq1iyzicy5s`).
pub fn base32_encode(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let len = (bytes.len() * 8 - 1) / 5 + 1;
    let mut out = String::with_capacity(len);
    for n in (0..len).rev() {
        let b = n * 5;
        let i = b / 8;
        let j = b % 8;
        let lo = (bytes[i] as u16) >> j;
        let hi = if i + 1 < bytes.len() {
            (bytes[i + 1] as u16) << (8 - j)
        } else {
            0
        };
        out.push(NIX_BASE32[((lo | hi) & 0x1f) as usize] as char);
    }
    out
}

pub fn base32_decode(s: &str, size: usize) -> Option<Vec<u8>> {
    if s.len() != (size * 8 - 1) / 5 + 1 {
        return None;
    }
    let mut out = vec![0u8; size];
    for (n, c) in s.bytes().rev().enumerate() {
        let digit = NIX_BASE32.iter().position(|&a| a == c)? as u16;
        let b = n * 5;
        let i = b / 8;
        let j = b % 8;
        let v = digit << j;
        out[i] |= (v & 0xff) as u8;
        let carry = (v >> 8) as u8;
        if i + 1 < size {
            out[i + 1] |= carry;
        } else if carry != 0 {
            return None;
        }
    }
    Some(out)
}

/// A SHA-256 NAR hash in any of the spellings Nix prints: `sha256:<nix-base32>`,
/// `sha256:<hex>`, or SRI `sha256-<base64>`.
pub fn parse_nar_hash(s: &str) -> Option<[u8; 32]> {
    let bytes = if let Some(b64) = s.strip_prefix("sha256-") {
        STANDARD.decode(b64).ok()?
    } else {
        let v = s.strip_prefix("sha256:")?;
        if v.len() == 64 {
            hex_decode(v)?
        } else {
            base32_decode(v, 32)?
        }
    };
    bytes.try_into().ok()
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

/// The string Nix signs for a store path.
pub fn fingerprint(
    path: &str,
    nar_hash: &[u8; 32],
    nar_size: u64,
    references: &[String],
) -> String {
    let mut refs: Vec<&str> = references.iter().map(String::as_str).collect();
    refs.sort_unstable();
    format!(
        "1;{path};sha256:{};{nar_size};{}",
        base32_encode(nar_hash),
        refs.join(",")
    )
}

/// A Nix public key, `name:base64(32 bytes)`.
#[derive(Debug, Clone)]
pub struct PublicKey {
    pub name: String,
    key: VerifyingKey,
}

impl PublicKey {
    pub fn parse(s: &str) -> Option<PublicKey> {
        let (name, b64) = s.trim().split_once(':')?;
        if name.is_empty() {
            return None;
        }
        let raw: [u8; 32] = STANDARD.decode(b64).ok()?.try_into().ok()?;
        let key = VerifyingKey::from_bytes(&raw).ok()?;
        Some(PublicKey {
            name: name.to_string(),
            key,
        })
    }

    /// Whether any of `sigs` (`name:base64(64 bytes)`) is this key's signature of `fingerprint`.
    pub fn verifies(&self, fingerprint: &str, sigs: &[String]) -> bool {
        sigs.iter().any(|sig| {
            let Some((name, b64)) = sig.split_once(':') else {
                return false;
            };
            if name != self.name {
                return false;
            }
            let Some(raw) = STANDARD
                .decode(b64)
                .ok()
                .and_then(|v| <[u8; 64]>::try_from(v).ok())
            else {
                return false;
            };
            self.key
                .verify(fingerprint.as_bytes(), &Signature::from_bytes(&raw))
                .is_ok()
        })
    }
}

/// What `nix path-info --json --sigs` says about one path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathInfo {
    pub path: String,
    pub nar_hash: [u8; 32],
    pub nar_size: u64,
    /// Full store paths.
    pub references: Vec<String>,
    pub signatures: Vec<String>,
    /// Set for content-addressed paths.
    pub ca: Option<String>,
}

/// Parse `nix path-info --json` output for `path`. Accepts the formats Nix has used: an
/// array of objects with `path`, or an object keyed by path; `signatures` or `sigs`;
/// references as full paths or bare names.
pub fn parse_path_info(json: &str, path: &str) -> Result<PathInfo, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("bad path-info JSON: {e}"))?;
    let base = path.strip_prefix("/nix/store/").unwrap_or(path);
    let entry = match &v {
        // `--json-format 1` keys by path; 2 nests `{"info": {<base name>: …}}`.
        Value::Object(map) => map.get(path).or_else(|| map.get(base)).or_else(|| {
            map.get("info")
                .and_then(|i| i.get(path).or_else(|| i.get(base)))
        }),
        Value::Array(items) => items
            .iter()
            .find(|e| e.get("path").and_then(Value::as_str) == Some(path)),
        _ => None,
    }
    .filter(|e| !e.is_null())
    .ok_or_else(|| format!("{path} is not valid in the store"))?;

    let nar_hash = entry
        .get("narHash")
        .and_then(Value::as_str)
        .and_then(parse_nar_hash)
        .ok_or("path-info has no SHA-256 narHash")?;
    let nar_size = entry
        .get("narSize")
        .and_then(Value::as_u64)
        .ok_or("path-info has no narSize")?;
    let references = entry
        .get("references")
        .and_then(Value::as_array)
        .ok_or("path-info has no references")?
        .iter()
        .map(|r| {
            r.as_str()
                .map(|s| {
                    if s.starts_with('/') {
                        s.to_string()
                    } else {
                        format!("/nix/store/{s}")
                    }
                })
                .ok_or("a reference is not a string")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let signatures = entry
        .get("signatures")
        .or_else(|| entry.get("sigs"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let ca = entry.get("ca").and_then(|c| match c {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        other => Some(other.to_string()),
    });
    Ok(PathInfo {
        path: path.to_string(),
        nar_hash,
        nar_size,
        references,
        signatures,
        ca,
    })
}

/// Why a path is not acceptable, or `Ok` when `key` signed it.
pub fn check_signed_by(info: &PathInfo, key: &PublicKey) -> Result<(), String> {
    if info.ca.is_some() {
        return Err(format!(
            "{} is content-addressed; a system update must be an input-addressed path signed by the cache",
            info.path
        ));
    }
    let fp = fingerprint(&info.path, &info.nar_hash, info.nar_size, &info.references);
    if key.verifies(&fp, &info.signatures) {
        Ok(())
    } else {
        Err(format!(
            "{} carries no valid signature from {}",
            info.path, key.name
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn base32_matches_nix() {
        // `nix hash convert --to nix32 sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=`
        // (the SHA-256 of the empty string).
        let h = parse_nar_hash("sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=").unwrap();
        assert_eq!(
            base32_encode(&h),
            "0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73"
        );
        assert_eq!(
            parse_nar_hash("sha256:0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73"),
            Some(h)
        );
        assert_eq!(
            parse_nar_hash(
                "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            ),
            Some(h)
        );
        assert_eq!(parse_nar_hash("sha1:abc"), None);
        assert_eq!(parse_nar_hash("sha256:zzzz"), None);
    }

    #[test]
    fn base32_round_trips() {
        for len in [1usize, 20, 32] {
            let bytes: Vec<u8> = (0..len as u8).map(|b| b.wrapping_mul(37)).collect();
            let enc = base32_encode(&bytes);
            assert_eq!(base32_decode(&enc, len).unwrap(), bytes);
        }
    }

    fn signer() -> (SigningKey, PublicKey) {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = format!("cakeos:{}", STANDARD.encode(sk.verifying_key().to_bytes()));
        (sk, PublicKey::parse(&pk).unwrap())
    }

    fn info(sigs: Vec<String>) -> PathInfo {
        PathInfo {
            path: "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-nixos-system".into(),
            nar_hash: [1; 32],
            nar_size: 1234,
            references: vec![
                "/nix/store/vr7ds8vwbl2fz7pr221d5y0f8n9a5wda-glibc".into(),
                "/nix/store/0p8b2lqk47fvxm9hc6c8mnln5l8x51q1-nixos-system".into(),
            ],
            signatures: sigs,
            ca: None,
        }
    }

    #[test]
    fn signatures() {
        let (sk, pk) = signer();
        let unsigned = info(vec![]);
        let fp = fingerprint(
            &unsigned.path,
            &unsigned.nar_hash,
            unsigned.nar_size,
            &unsigned.references,
        );
        assert!(fp.starts_with("1;/nix/store/0p8b"));
        assert!(fp.ends_with("-nixos-system,/nix/store/vr7ds8vwbl2fz7pr221d5y0f8n9a5wda-glibc"));
        let sig = format!(
            "cakeos:{}",
            STANDARD.encode(sk.sign(fp.as_bytes()).to_bytes())
        );

        assert!(check_signed_by(&info(vec![sig.clone()]), &pk).is_ok());
        assert!(check_signed_by(&unsigned, &pk).is_err());
        // Another key's name, or a signature over something else, does not count.
        let other = format!("cache.nixos.org-1:{}", sig.split_once(':').unwrap().1);
        assert!(check_signed_by(&info(vec![other]), &pk).is_err());
        let mut tampered = info(vec![sig.clone()]);
        tampered.nar_size += 1;
        assert!(check_signed_by(&tampered, &pk).is_err());
        let mut ca = info(vec![sig]);
        ca.ca = Some("fixed:r:sha256:abc".into());
        assert!(check_signed_by(&ca, &pk).is_err());
    }

    #[test]
    fn public_keys() {
        assert!(PublicKey::parse("cakeos:").is_none());
        assert!(PublicKey::parse(":AAAA").is_none());
        assert!(PublicKey::parse("nocolon").is_none());
        assert!(
            PublicKey::parse("cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=")
                .is_some()
        );
    }

    /// Real output of `nix path-info --json --sigs` (Nix 2.34) for a path signed with
    /// `nix store sign` by the key in `public-key`, in both JSON formats.
    #[test]
    fn verifies_what_nix_signed() {
        let path = "/nix/store/3km45gzvnpin7xddlm9gpj5fac4wvjvn-nix-2.34.6";
        let key = PublicKey::parse(include_str!("../tests/fixtures/public-key")).unwrap();
        for json in [
            include_str!("../tests/fixtures/path-info-v1.json"),
            include_str!("../tests/fixtures/path-info-v2.json"),
        ] {
            let info = parse_path_info(json, path).unwrap();
            assert_eq!(info.references.len(), 11);
            assert!(check_signed_by(&info, &key).is_ok());
            let mut other = info.clone();
            other.references.pop();
            assert!(check_signed_by(&other, &key).is_err());
        }
        let wrong =
            PublicKey::parse("cakeos-test:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=").unwrap();
        let info =
            parse_path_info(include_str!("../tests/fixtures/path-info-v1.json"), path).unwrap();
        assert!(check_signed_by(&info, &wrong).is_err());
    }

    #[test]
    fn path_info_formats() {
        let p = "/nix/store/3km45gzvnpin7xddlm9gpj5fac4wvjvn-nix-2.34.6";
        let keyed = format!(
            r#"{{"{p}":{{"ca":null,"narHash":"sha256-oH6jQBhez/OtpAuMakd4x+JKsiPH1KgdptLIEv/g6P0=","narSize":3902304,"references":["{p}"],"signatures":["a:b"],"ultimate":false}}}}"#
        );
        let i = parse_path_info(&keyed, p).unwrap();
        assert_eq!(i.nar_size, 3902304);
        assert_eq!(i.references, vec![p.to_string()]);
        assert_eq!(i.signatures, vec!["a:b".to_string()]);
        assert_eq!(i.ca, None);

        let array = format!(
            r#"[{{"path":"{p}","narHash":"sha256:0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73","narSize":1,"references":["3km45gzvnpin7xddlm9gpj5fac4wvjvn-nix-2.34.6"],"sigs":[],"ca":"fixed:r:sha256:x"}}]"#
        );
        let i = parse_path_info(&array, p).unwrap();
        assert_eq!(i.references, vec![p.to_string()]);
        assert!(i.ca.is_some());

        assert!(parse_path_info(&format!(r#"{{"{p}":null}}"#), p).is_err());
        assert!(parse_path_info("[]", p).is_err());
    }
}
