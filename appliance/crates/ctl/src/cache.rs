//! The binary cache itself: creating it on first boot and reading its public key (both
//! through atticd's API on loopback), and its size (from atticd's database).

use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use cakeos_attic_settings::{Settings, validate::Parsed};

use crate::config::Config;
use crate::curl::{self, Outcome, Request};
use crate::error::{CtlError, CtlResult};
use crate::exec::{self, Cmd};
use crate::nixsig::PublicKey;
use crate::protocol::{Bootstrapped, CacheBootstrap, CacheStats, Progress, TokenAccess, TokenMake};
use crate::{apply, check, system, time, tokens};

/// How long to wait for atticd to answer after (re)starting it.
const API_WAIT: Duration = Duration::from_secs(90);

fn api_url(cfg: &Config, parsed: &Parsed) -> String {
    format!(
        "http://{}:{}/_api/v1/cache-config/{}",
        cfg.atticd_host, parsed.listen_port, parsed.cache_name
    )
}

/// GET the cache's config. `Ok(None)` when atticd answers that it does not exist (or
/// that we may not see it, which atticd reports the same way for a missing cache).
fn get_config(cfg: &Config, parsed: &Parsed, token: &str) -> CtlResult<Option<Value>> {
    let deadline = Instant::now() + API_WAIT;
    loop {
        let out = curl::send(
            cfg,
            &Request {
                method: "GET",
                url: api_url(cfg, parsed),
                bearer: Some(token),
                timeout_secs: 10,
                ..Request::default()
            },
        );
        match out {
            Outcome::Http { status: 200, body } => {
                return serde_json::from_str(&body)
                    .map(Some)
                    .map_err(|e| CtlError::failed(format!("atticd sent a bad cache config: {e}")));
            }
            Outcome::Http {
                status: 401 | 403 | 404,
                ..
            } => return Ok(None),
            // Still starting: connection refused, or the proxy-less 502/503 of a restart.
            Outcome::Transport { code: Some(7), .. }
            | Outcome::Http {
                status: 502 | 503, ..
            } if Instant::now() < deadline => {
                thread::sleep(Duration::from_secs(1));
            }
            Outcome::Http { status, body } => {
                return Err(CtlError::failed(format!(
                    "atticd answered {status}: {}",
                    body.chars().take(200).collect::<String>()
                )));
            }
            Outcome::Transport { code, message } => {
                return Err(CtlError::failed(format!(
                    "atticd did not answer: {}",
                    curl::transport_message(code, &message)
                )));
            }
        }
    }
}

fn create(cfg: &Config, parsed: &Parsed, token: &str) -> CtlResult<()> {
    let body = json!({
        "keypair": "Generate",
        "is_public": true,
        "store_dir": "/nix/store",
        "priority": 41,
        "upstream_cache_key_names": ["cache.nixos.org-1"],
    });
    match curl::send(
        cfg,
        &Request {
            method: "POST",
            url: api_url(cfg, parsed),
            bearer: Some(token),
            json_body: Some(body.to_string()),
            timeout_secs: 30,
            ..Request::default()
        },
    ) {
        Outcome::Http {
            status: 200..=299, ..
        } => Ok(()),
        // CacheAlreadyExists: someone else made it in between; fine.
        Outcome::Http { status: 400, body } if body.contains("CacheAlreadyExists") => Ok(()),
        Outcome::Http { status, body } => Err(CtlError::failed(format!(
            "atticd refused to create the cache ({status}): {}",
            body.chars().take(200).collect::<String>()
        ))),
        Outcome::Transport { code, message } => Err(CtlError::failed(format!(
            "atticd did not answer: {}",
            curl::transport_message(code, &message)
        ))),
    }
}

fn public_key_of(config: &Value) -> CtlResult<String> {
    let key = config
        .get("public_key")
        .and_then(Value::as_str)
        .ok_or_else(|| CtlError::failed("atticd did not report the cache's public key"))?;
    if PublicKey::parse(key).is_none() {
        return Err(CtlError::failed("atticd reported a malformed public key"));
    }
    Ok(key.to_string())
}

/// Read the public key of the configured cache from atticd (which must be running).
/// `create` makes the cache first when it does not exist. Returns `(key, created)`.
pub fn fetch_public_key(
    cfg: &Config,
    parsed: &Parsed,
    create_missing: bool,
) -> CtlResult<(String, bool)> {
    let token = tokens::admin_token(cfg, &parsed.cache_name)?;
    if let Some(c) = get_config(cfg, parsed, &token)? {
        return Ok((public_key_of(&c)?, false));
    }
    if !create_missing {
        return Err(CtlError::not_found(format!(
            "The cache {} does not exist.",
            parsed.cache_name
        )));
    }
    create(cfg, parsed, &token)?;
    let c = get_config(cfg, parsed, &token)?
        .ok_or_else(|| CtlError::failed("The cache was created but atticd does not show it."))?;
    Ok((public_key_of(&c)?, true))
}

/// Store a newly learnt public key in the settings and nix.conf.
pub fn record_public_key(cfg: &Config, key: &str) -> CtlResult<bool> {
    let path = cfg.settings_path();
    let mut settings = Settings::load(&path)?;
    if settings.attic.public_key == key {
        return Ok(false);
    }
    settings.attic.public_key = key.to_string();
    let parsed = settings.parse()?;
    settings.save(&path)?;
    apply::write_rendered(cfg, &parsed)?;
    system::systemctl(cfg, "try-restart", &[cfg.units.nix_daemon.as_str()])?;
    Ok(true)
}

/// First boot (and safe to repeat): signing key, atticd running, the cache made public,
/// its public key in the settings, and optionally a push token for CI.
pub fn bootstrap(
    cfg: &Config,
    args: &CacheBootstrap,
    progress: &mut dyn FnMut(Progress),
) -> CtlResult<Bootstrapped> {
    if let Some(d) = args.ci_token_days {
        check::validity_days(d)?;
    }
    let settings = Settings::load(&cfg.settings_path())?;
    let parsed = settings.parse()?;

    progress(Progress {
        step: "key".into(),
        message: "Checking the token signing key".into(),
    });
    let fresh_key = tokens::ensure_signing_key(cfg)?;
    let secrets = cakeos_attic_settings::Secrets::load(&cfg.secrets_path())?;
    secrets.validate_for_attic()?;

    progress(Progress {
        step: "start".into(),
        message: "Starting atticd".into(),
    });
    system::systemctl(
        cfg,
        if fresh_key { "restart" } else { "start" },
        &[cfg.units.atticd.as_str()],
    )?;

    progress(Progress {
        step: "cache".into(),
        message: format!("Setting up the cache {}", parsed.cache_name),
    });
    let (public_key, created) = fetch_public_key(cfg, &parsed, true)?;
    record_public_key(cfg, &public_key)?;

    let ci_token = match args.ci_token_days {
        Some(days) => Some(tokens::make(
            cfg,
            &Settings::load(&cfg.settings_path())?,
            &TokenMake {
                subject: "ci".into(),
                access: TokenAccess::Push,
                validity_days: days,
            },
        )?),
        None => None,
    };
    Ok(Bootstrapped {
        cache: parsed.cache_name.clone(),
        substituter: parsed.substituter_url(),
        public_key,
        created,
        ci_token,
    })
}

const STATS_SQL: &str = "SELECT \
 (SELECT COUNT(*) FROM object o JOIN cache c ON c.id = o.cache_id WHERE c.deleted_at IS NULL) AS objects, \
 (SELECT MAX(created_at) FROM object) AS last_push, \
 (SELECT COALESCE(SUM(file_size), 0) FROM chunk) AS stored_bytes, \
 (SELECT COALESCE(SUM(nar_size), 0) FROM nar) AS nar_bytes;";

/// Counts and sizes from atticd's database (read-only).
pub fn stats(cfg: &Config) -> CtlResult<CacheStats> {
    let db = cfg.database_path();
    if !db.exists() {
        return Ok(CacheStats::default());
    }
    let out = exec::run_ok(
        cfg,
        &Cmd::new("sqlite3")
            // -safe: the database is atticd's, so untrusted input to a root process.
            .args(["-readonly", "-safe", "-json", "-bail"])
            .arg(&db)
            .arg(STATS_SQL)
            .timeout(Duration::from_secs(20)),
    )?;
    parse_stats(&out.stdout_str())
}

pub fn parse_stats(text: &str) -> CtlResult<CacheStats> {
    let rows: Vec<Value> = serde_json::from_str(text)
        .map_err(|e| CtlError::failed(format!("sqlite3 printed something unexpected: {e}")))?;
    let row = rows.first().cloned().unwrap_or(Value::Null);
    let n = |k: &str| row.get(k).and_then(Value::as_u64).unwrap_or(0);
    Ok(CacheStats {
        objects: n("objects"),
        nar_bytes: n("nar_bytes"),
        stored_bytes: n("stored_bytes"),
        last_push: row
            .get("last_push")
            .and_then(Value::as_str)
            .and_then(time::normalise_db_timestamp),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_rows() {
        let s = parse_stats(
            r#"[{"objects":12,"last_push":"2026-12-02 23:09:27.5 UTC","stored_bytes":1000,"nar_bytes":4000}]"#,
        )
        .unwrap();
        assert_eq!(s.objects, 12);
        assert_eq!(s.stored_bytes, 1000);
        assert_eq!(s.last_push.as_deref(), Some("2026-12-02T23:09:27Z"));
        assert_eq!(
            parse_stats(r#"[{"objects":0,"last_push":null,"stored_bytes":0,"nar_bytes":0}]"#)
                .unwrap(),
            CacheStats::default()
        );
        assert!(parse_stats("nope").is_err());
    }

    #[test]
    fn public_keys_are_checked() {
        assert!(
            public_key_of(
                &json!({"public_key": "cakeos:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY="})
            )
            .is_ok()
        );
        assert!(public_key_of(&json!({"public_key": "cakeos:short"})).is_err());
        assert!(public_key_of(&json!({})).is_err());
    }
}
