//! `cakeos-attic-setup --answers answers.toml`: the same install with no window, for the VM
//! test and for reinstalls over the serial console.
//!
//! ```toml
//! disk = "/dev/vda"        # the disk to erase and install to
//! erase = true             # must be true: everything on the disk is erased
//! pin = "246810"           # dashboard PIN, 6 to 32 digits
//! restore = false          # true: restore the database from the Litestream backup
//! # restore_timestamp = "2026-12-01T04:00:00Z"
//! ci_token_days = 365      # 0: no CI push token
//!
//! [settings]               # settings.toml, the same schema (only what differs from the defaults)
//! storage = { endpoint = "https://fsn1.your-objectstorage.com", region = "fsn1", bucket = "attic" }
//! attic = { allowed_proxy = "10.0.0.2" }
//!
//! [secrets]
//! s3_access_key_id = "…"
//! s3_secret_access_key = "…"
//! # discord_webhook_url = "https://discord.com/api/webhooks/…"
//! ```
//!
//! Progress goes to stderr, one line per stage and per line of output. The result goes to
//! stdout: the public key and the CI token as `key = value` lines, or JSON with `--json`.
//! Exit status 0 installed, 1 the install failed, 3 the answers have problems (each printed
//! as `field: message`).

use std::path::Path;

use serde::Deserialize;

use cakeos_attic_settings::{Secrets, Settings};

use crate::host::{self, Backup, Event, Host, Plan};
use crate::model::{CI_TOKEN_DAYS, Form};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answers {
    disk: String,
    #[serde(default)]
    erase: bool,
    pin: String,
    #[serde(default)]
    restore: bool,
    #[serde(default)]
    restore_timestamp: Option<String>,
    #[serde(default = "default_days")]
    ci_token_days: u32,
    #[serde(default)]
    system: Option<String>,
    #[serde(default)]
    settings: toml::Table,
    #[serde(default)]
    secrets: SecretAnswers,
}

fn default_days() -> u32 {
    CI_TOKEN_DAYS
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SecretAnswers {
    #[serde(default)]
    s3_access_key_id: String,
    #[serde(default)]
    s3_secret_access_key: String,
    #[serde(default)]
    discord_webhook_url: String,
}

fn some(s: String) -> Option<String> {
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Read an answers file into a form (and the system it names, if any).
pub fn load(path: &Path) -> Result<(Form, Option<String>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text, path)
}

pub fn parse(text: &str, path: &Path) -> Result<(Form, Option<String>), String> {
    let a: Answers = toml::from_str(text).map_err(|e| format!("{}: {e}", path.display()))?;
    let settings_text = toml::to_string(&a.settings).map_err(|e| e.to_string())?;
    let settings = Settings::from_toml(&settings_text, path).map_err(|e| e.to_string())?;
    let form = Form {
        disk: some(a.disk),
        erase: a.erase,
        settings,
        secrets: Secrets {
            s3_access_key_id: some(a.secrets.s3_access_key_id),
            s3_secret_access_key: some(a.secrets.s3_secret_access_key),
            discord_webhook_url: some(a.secrets.discord_webhook_url),
            ..Secrets::default()
        },
        pin_again: a.pin.clone(),
        pin: a.pin,
        restore: a.restore,
        restore_timestamp: a.restore_timestamp,
        ci_token_days: a.ci_token_days,
        extra_errors: Vec::new(),
    };
    Ok((form, a.system))
}

pub fn plan(form: &Form, system: String, root: &str) -> Plan {
    Plan {
        disk: form.disk.clone().unwrap_or_default(),
        system,
        root: root.to_string(),
        settings: form.settings.clone(),
        secrets: form.secrets.clone(),
        pin: form.pin.clone(),
        restore: form.restore,
        restore_timestamp: form.restore_timestamp.clone(),
        ci_token_days: form.ci_token_days,
    }
}

/// Run the install from answers; returns the exit status.
pub fn run(host: &dyn Host, answers: &Path, system: Option<String>, root: &str, json: bool) -> i32 {
    let (form, named) = match load(answers) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{e}");
            return 3;
        }
    };
    let errors = form.errors();
    if !errors.is_empty() {
        for f in errors.iter() {
            eprintln!("{}: {}", f.field, f.message);
        }
        return 3;
    }
    // It holds the S3 secret and the PIN in plain text: gone once read and valid (a file
    // with mistakes stays, to be fixed and run again).
    let _ = std::fs::remove_file(answers);
    let Some(system) = system.or(named).or_else(|| host.system()) else {
        eprintln!(
            "system: name the appliance system to install (--system, $CAKEOS_ATTIC_SYSTEM or `system` in the answers)."
        );
        return 3;
    };
    if form.restore {
        match host.find_backup(&form.settings, &form.secrets) {
            Ok(Backup::Found { latest, .. }) => eprintln!(
                "restore: backup found, newest file {}",
                latest.as_deref().unwrap_or("of unknown age")
            ),
            Ok(Backup::None) => {
                eprintln!("restore: there is no backup under backup.prefix in this bucket.");
                return 3;
            }
            Err(e) => {
                eprintln!("restore: {e}");
                return 1;
            }
        }
    }
    let plan = plan(&form, system, root);
    let result = host::install(host, &plan, &mut |e| match e {
        Event::Started(s) => eprintln!("> {}", s.label()),
        Event::Finished(s) => eprintln!("✓ {}", s.label()),
        Event::Log(l) => eprintln!("  {l}"),
    });
    match result {
        Ok(o) => {
            if json {
                let v = serde_json::json!({
                    "cache": o.cache,
                    "substituter": o.substituter,
                    "public_key": o.public_key,
                    "ci_token": o.ci_token,
                    "ci_token_expires": o.ci_token_expires,
                    "cache_note": o.cache_note,
                    "restored": o.restored,
                });
                println!("{v}");
            } else {
                println!("substituter = {}", o.substituter);
                if let Some(k) = &o.public_key {
                    println!("public_key = {k}");
                }
                if let Some(t) = &o.ci_token {
                    println!("ci_token = {t}");
                }
                if let Some(n) = &o.cache_note {
                    eprintln!("cache: not set up from the installer ({n}); first boot does it.");
                }
            }
            0
        }
        Err((stage, e)) => {
            eprintln!("× {}: {e}", stage.label());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;
    use crate::model::Step;

    const GOOD: &str = r#"
disk = "/dev/vda"
erase = true
pin = "246810"
[settings]
hostname = "attic"
storage = { endpoint = "http://10.0.0.3:3900", region = "garage", bucket = "attic" }
attic = { allowed_proxy = "10.0.0.2", cache_name = "cakeos" }
[secrets]
s3_access_key_id = "GK1"
s3_secret_access_key = "secret"
"#;

    #[test]
    fn answers_become_a_form() {
        let (f, sys) = parse(GOOD, Path::new("a.toml")).unwrap();
        assert!(f.errors().is_empty(), "{:?}", f.errors());
        assert_eq!(sys, None);
        assert_eq!(f.settings.hostname, "attic");
        assert_eq!(f.settings.attic.listen_port, 8080, "defaults fill the rest");
        assert_eq!(f.ci_token_days, CI_TOKEN_DAYS);
        assert_eq!(f.secrets.discord_webhook_url, None);
    }

    #[test]
    fn bad_answers_say_which_step() {
        let text = GOOD.replace("erase = true", "").replace("246810", "12");
        let (f, _) = parse(&text, Path::new("a.toml")).unwrap();
        assert_eq!(f.first_bad_step(), Some(Step::Disk));
        assert!(f.errors().for_field("pin").is_some());
        assert!(parse("disk = 1", Path::new("a.toml")).is_err());
        assert!(parse(&format!("{GOOD}\nbogus = 1\n"), Path::new("a.toml")).is_err());
    }

    #[test]
    fn the_demo_installs() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.toml");
        std::fs::write(&file, GOOD).unwrap();
        let demo = Demo {
            pace: std::time::Duration::ZERO,
            ..Demo::default()
        };
        assert_eq!(run(&demo, &file, None, "/mnt", true), 0);
        assert!(
            !file.exists(),
            "the answers file holds secrets and goes once read"
        );
        std::fs::write(&file, GOOD).unwrap();
        let failing = Demo {
            fail_at: Some(host::Stage::System),
            ..Demo::default()
        };
        assert_eq!(run(&failing, &file, None, "/mnt", false), 1);
        std::fs::write(&file, GOOD.replace("erase = true", "")).unwrap();
        assert_eq!(run(&demo, &file, None, "/mnt", false), 3);
        assert!(file.exists(), "a file with mistakes stays to be fixed");
    }
}
