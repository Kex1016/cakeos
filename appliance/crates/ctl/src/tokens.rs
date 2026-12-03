//! Attic tokens and the key that signs them.
//!
//! Attic tokens are JWTs signed with the RS256 key in `secrets.env`; atticd keeps no list
//! of them, so a single token cannot be revoked. What ctl can do is (a) keep a register of
//! the tokens it made (subject, access, expiry; never the token) and (b) replace the
//! signing key, which revokes every token at once. The register marks tokens made with an
//! older key as revoked.

use std::path::PathBuf;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

use cakeos_attic_settings::{Secrets, Settings, fsio};

use crate::check;
use crate::config::Config;
use crate::error::{CtlError, CtlResult};
use crate::exec::{self, Cmd};
use crate::protocol::{KeyRotated, TokenAccess, TokenList, TokenMade, TokenMake, TokenRecord};
use crate::system;
use crate::time;

/// The atticadm wrapper on the appliance (runs atticadm with atticd's config and env).
pub const ATTICADM: &str = "atticd-atticadm";
/// Entries kept in the register; the oldest expired ones go first.
const MAX_RECORDS: usize = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Register {
    /// Bumped each time ctl replaces the signing key.
    key_generation: u32,
    key_created_at: Option<u64>,
    tokens: Vec<Entry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    subject: String,
    access: TokenAccess,
    cache: String,
    issued_at: u64,
    expires_at: u64,
    key_generation: u32,
}

fn register_path(cfg: &Config) -> PathBuf {
    cfg.ctl_dir().join("tokens.json")
}

fn load_register(cfg: &Config) -> Register {
    std::fs::read(register_path(cfg))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_register(cfg: &Config, r: &Register) -> CtlResult<()> {
    cfg.ensure_ctl_dir()
        .map_err(|e| CtlError::failed(format!("{}: {e}", cfg.ctl_dir().display())))?;
    let path = register_path(cfg);
    let text = serde_json::to_vec_pretty(r).map_err(|e| CtlError::failed(e.to_string()))?;
    fsio::atomic_write(&path, &text, 0o600)
        .map_err(|e| CtlError::failed(format!("{}: {e}", path.display())))
}

/// A new RS256 key for atticd, as `ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64` wants it:
/// base64 of a PKCS#1 PEM (`openssl genrsa -traditional 4096`).
pub fn generate_signing_key(cfg: &Config) -> CtlResult<String> {
    let out = exec::run_ok(
        cfg,
        &Cmd::new("openssl")
            .args(["genrsa", "-traditional", "4096"])
            .timeout(Duration::from_secs(300)),
    )?;
    let pem = out.stdout_str();
    if !pem
        .trim_start()
        .starts_with("-----BEGIN RSA PRIVATE KEY-----")
        || !pem.trim_end().ends_with("-----END RSA PRIVATE KEY-----")
    {
        return Err(CtlError::failed(
            "openssl did not print a PKCS#1 RSA key (is it OpenSSL 3?)",
        ));
    }
    Ok(STANDARD.encode(pem.as_bytes()))
}

/// Make sure `secrets.env` has a signing key. Returns true when one was made (atticd
/// then needs a restart).
pub fn ensure_signing_key(cfg: &Config) -> CtlResult<bool> {
    let path = cfg.secrets_path();
    let mut secrets = Secrets::load_or_default(&path)?;
    if secrets
        .attic_rs256_secret_base64
        .as_deref()
        .is_some_and(|v| !v.is_empty())
    {
        return Ok(false);
    }
    secrets.attic_rs256_secret_base64 = Some(generate_signing_key(cfg)?);
    secrets.save(&path)?;
    let mut reg = load_register(cfg);
    reg.key_generation += 1;
    reg.key_created_at = Some(time::now());
    save_register(cfg, &reg)?;
    Ok(true)
}

/// Run `atticd-atticadm make-token`. The cache name comes from validated settings, the
/// subject and validity from [`check`], and each is its own argv entry (no shell).
fn atticadm_token(
    cfg: &Config,
    subject: &str,
    validity: &str,
    perms: &[(&str, &str)],
) -> CtlResult<String> {
    let mut cmd = Cmd::new(ATTICADM).args(["make-token", "--sub", subject, "--validity", validity]);
    for (flag, cache) in perms {
        cmd = cmd.arg(flag).arg(cache);
    }
    let out = exec::run_ok(cfg, &cmd.timeout(Duration::from_secs(60)))?;
    let token = out.stdout_str().trim().to_string();
    if !check::looks_like_jwt(&token) {
        return Err(CtlError::failed("atticadm did not print a token."));
    }
    Ok(token)
}

/// A ten-minute token that may read and create this cache, for ctl's own use of the API.
pub(crate) fn admin_token(cfg: &Config, cache: &str) -> CtlResult<String> {
    atticadm_token(
        cfg,
        "cakeos-attic-ctl",
        "10m",
        &[("--pull", cache), ("--create-cache", cache)],
    )
}

pub fn make(cfg: &Config, settings: &Settings, args: &TokenMake) -> CtlResult<TokenMade> {
    let subject = check::token_subject(&args.subject)?;
    let days = check::validity_days(args.validity_days)?;
    let parsed = settings.parse()?;
    let cache = parsed.cache_name.as_str();
    let mut perms = vec![("--pull", cache)];
    if args.access == TokenAccess::Push {
        perms.push(("--push", cache));
    }
    if ensure_signing_key(cfg)? {
        system::systemctl(cfg, "try-restart", &[cfg.units.atticd.as_str()])?;
    }
    let token = atticadm_token(cfg, subject, &format!("{days}d"), &perms)?;

    let now = time::now();
    let expires = now + u64::from(days) * 86_400;
    let mut reg = load_register(cfg);
    if reg.key_generation == 0 {
        reg.key_generation = 1;
    }
    reg.tokens.push(Entry {
        subject: subject.to_string(),
        access: args.access,
        cache: cache.to_string(),
        issued_at: now,
        expires_at: expires,
        key_generation: reg.key_generation,
    });
    prune(&mut reg, now);
    save_register(cfg, &reg)?;
    Ok(TokenMade {
        token,
        subject: subject.to_string(),
        access: args.access,
        cache: cache.to_string(),
        expires_at: time::rfc3339(expires),
    })
}

fn prune(reg: &mut Register, now: u64) {
    while reg.tokens.len() > MAX_RECORDS {
        let victim = reg
            .tokens
            .iter()
            .enumerate()
            .min_by_key(|(_, e)| {
                (
                    e.expires_at > now && e.key_generation == reg.key_generation,
                    e.issued_at,
                )
            })
            .map(|(i, _)| i);
        match victim {
            Some(i) => {
                reg.tokens.remove(i);
            }
            None => break,
        }
    }
}

pub fn list(cfg: &Config) -> TokenList {
    let reg = load_register(cfg);
    let now = time::now();
    let mut tokens: Vec<TokenRecord> = reg
        .tokens
        .iter()
        .map(|e| TokenRecord {
            subject: e.subject.clone(),
            access: e.access,
            cache: e.cache.clone(),
            issued_at: time::rfc3339(e.issued_at),
            expires_at: time::rfc3339(e.expires_at),
            revoked: e.key_generation != reg.key_generation.max(1),
            expired: e.expires_at <= now,
        })
        .collect();
    tokens.reverse();
    TokenList {
        tokens,
        key_created_at: reg.key_created_at.map(time::rfc3339),
    }
}

/// Replace the signing key and restart atticd: every token stops working.
pub fn rotate_key(cfg: &Config, settings: &Settings, confirm: &str) -> CtlResult<KeyRotated> {
    let parsed = settings.parse()?;
    check::confirm(confirm, &parsed.cache_name)?;
    let path = cfg.secrets_path();
    let mut secrets = Secrets::load_or_default(&path)?;
    secrets.attic_rs256_secret_base64 = Some(generate_signing_key(cfg)?);
    secrets.save(&path)?;

    let now = time::now();
    let mut reg = load_register(cfg);
    let old = reg.key_generation.max(1);
    let revoked = reg
        .tokens
        .iter()
        .filter(|e| e.key_generation == old && e.expires_at > now)
        .count();
    reg.key_generation = old + 1;
    reg.key_created_at = Some(now);
    save_register(cfg, &reg)?;
    system::systemctl(cfg, "try-restart", &[cfg.units.atticd.as_str()])?;
    Ok(KeyRotated { revoked })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pruning_drops_dead_tokens_first() {
        let mut reg = Register {
            key_generation: 2,
            key_created_at: None,
            tokens: Vec::new(),
        };
        let live = |i: u64| Entry {
            subject: format!("live{i}"),
            access: TokenAccess::Pull,
            cache: "c".into(),
            issued_at: i,
            expires_at: 10_000,
            key_generation: 2,
        };
        for i in 0..MAX_RECORDS as u64 {
            reg.tokens.push(live(i));
        }
        reg.tokens.push(Entry {
            key_generation: 1,
            subject: "revoked".into(),
            ..live(9_999)
        });
        prune(&mut reg, 100);
        assert_eq!(reg.tokens.len(), MAX_RECORDS);
        assert!(reg.tokens.iter().all(|e| e.subject != "revoked"));
    }
}
