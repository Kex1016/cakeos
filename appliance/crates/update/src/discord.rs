//! Discord webhook messages: an update is available, a reminder, the result of an apply or
//! rollback, and the test message from the setup app and the dashboard.
//!
//! A webhook takes a `POST` of JSON with no bot or OAuth; the URL is the credential, so it
//! is never put in an error message or a log line. `allowed_mentions.parse = []` keeps a
//! package called `@everyone` from pinging anyone.

use std::time::Duration;

use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::http::Http;
use crate::manifest::{Manifest, truncate};
use crate::time;

const YELLOW: u32 = 0xE5B567;
const BLUE: u32 = 0x6E9EDC;
const GREEN: u32 = 0x7FBF7F;
const RED: u32 = 0xD96B6B;

/// How many package lines go in one embed before "and N more".
const MAX_LISTED: usize = 15;
const MAX_WAIT: Duration = Duration::from_secs(10);

fn embed(title: &str, description: String, color: u32, fields: Vec<Value>) -> Value {
    json!({
        "username": "CakeOS Attic",
        "allowed_mentions": { "parse": [] },
        "embeds": [{
            "title": truncate(title, 256),
            "description": truncate(&description, 3500),
            "color": color,
            "fields": fields,
            "timestamp": time::iso8601(time::now()),
            "footer": { "text": "CakeOS Attic appliance" },
        }],
    })
}

fn field(name: &str, value: String) -> Value {
    json!({ "name": name, "value": truncate(&value, 1000), "inline": true })
}

fn package_list(m: &Manifest) -> String {
    if m.changed_packages.is_empty() {
        return "No package changes listed.".into();
    }
    let mut lines: Vec<String> = m
        .changed_packages
        .iter()
        .take(MAX_LISTED)
        .map(|p| format!("• {}", p.describe()))
        .collect();
    let more = m.changed_packages.len().saturating_sub(MAX_LISTED);
    if more > 0 {
        lines.push(format!("…and {more} more"));
    }
    lines.join("\n")
}

fn update_fields(m: &Manifest) -> Vec<Value> {
    let mut f = vec![
        field("Version", format!("`{}`", m.short_rev())),
        field(
            "Reboot",
            if m.kernel_changed {
                "needed (new kernel)".into()
            } else {
                "not needed".into()
            },
        ),
    ];
    if let Some(url) = &m.commit_url {
        f.push(field("Commit", format!("[{}]({url})", m.short_rev())));
    }
    f
}

/// First alert for a new update.
pub fn update_available(m: &Manifest) -> Value {
    embed(
        &format!("Update available: {}", m.short_rev()),
        format!(
            "A newer appliance system is ready. Nothing has been applied; open the dashboard \
             (Updates) or run `cakeos-attic-update apply` over SSH.\n\n{}",
            package_list(m)
        ),
        YELLOW,
        update_fields(m),
    )
}

/// The same update, still unapplied after the reminder period.
pub fn reminder(m: &Manifest, days_waiting: u64) -> Value {
    embed(
        &format!("Still waiting: update {}", m.short_rev()),
        format!(
            "This update has been available for {days_waiting} days and is not applied yet.\n\n{}",
            package_list(m)
        ),
        BLUE,
        update_fields(m),
    )
}

/// What an apply or rollback did.
pub fn applied(kind: &str, m: Option<&Manifest>, reboot_pending: bool) -> Value {
    let title = match (kind, m) {
        ("rollback", _) => "Rolled back to the previous system".to_string(),
        (_, Some(m)) => format!("Update applied: {}", m.short_rev()),
        _ => "Update applied".to_string(),
    };
    let body = if reboot_pending {
        "The new system will start at the next reboot (the kernel changed)."
    } else {
        "The new system is running."
    };
    embed(&title, body.into(), GREEN, Vec::new())
}

/// The new system runs, but `switch-to-configuration` reported a problem on the way.
pub fn applied_with_warning(kind: &str, m: Option<&Manifest>, warning: &str) -> Value {
    let title = match (kind, m) {
        ("rollback", _) => "Rolled back, with warnings".to_string(),
        (_, Some(m)) => format!("Update applied with warnings: {}", m.short_rev()),
        _ => "Update applied with warnings".to_string(),
    };
    embed(
        &title,
        format!(
            "The new system is running, but switching reported a problem:\n```\n{}\n```",
            truncate(warning, 1500)
        ),
        YELLOW,
        Vec::new(),
    )
}

pub fn failed(kind: &str, error: &str) -> Value {
    embed(
        &format!("Update {kind} failed"),
        format!(
            "```\n{}\n```\nThe system that was running before stays the running and boot default.",
            truncate(error, 1500)
        ),
        RED,
        Vec::new(),
    )
}

pub fn test_message() -> Value {
    embed(
        "Test message from the CakeOS Attic appliance",
        "Update alerts will arrive here. Nothing needs doing.".into(),
        BLUE,
        Vec::new(),
    )
}

/// Post `message`; wait and retry once when Discord says 429 (up to 10 s).
pub fn send(http: &dyn Http, url: &str, message: &Value, sleep: &dyn Fn(Duration)) -> Result<()> {
    let body = message.to_string();
    let mut retried = false;
    loop {
        let r = http.post_json(url, &body)?;
        match r.status {
            200..=299 => return Ok(()),
            429 if !retried => {
                retried = true;
                sleep(
                    r.retry_after
                        .unwrap_or(Duration::from_secs(2))
                        .min(MAX_WAIT),
                );
            }
            429 => {
                return Err(Error::Discord(
                    "Discord is rate limiting this webhook; try again in a minute".into(),
                ));
            }
            401 | 403 | 404 => {
                return Err(Error::Discord(format!(
                    "Discord answered HTTP {}: the webhook was deleted or its URL is wrong",
                    r.status
                )));
            }
            s => return Err(Error::Discord(format!("Discord answered HTTP {s}"))),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::http::Posted;
    use crate::manifest::PackageChange;
    use crate::manifest::tests::{PATH_A, sample};
    use std::cell::RefCell;

    /// Records posts, answers from a script.
    pub struct Fake {
        pub posts: RefCell<Vec<(String, Value)>>,
        pub replies: RefCell<Vec<Posted>>,
        pub get_body: RefCell<Result<Vec<u8>, String>>,
    }

    impl Fake {
        pub fn new() -> Fake {
            Fake {
                posts: RefCell::default(),
                replies: RefCell::default(),
                get_body: RefCell::new(Err("no manifest".into())),
            }
        }
        pub fn status(code: u16) -> Posted {
            Posted {
                status: code,
                retry_after: None,
            }
        }
    }

    impl Http for Fake {
        fn get(&self, _url: &str, _max: usize) -> Result<Vec<u8>> {
            self.get_body.borrow().clone().map_err(Error::Http)
        }
        fn post_json(&self, url: &str, body: &str) -> Result<Posted> {
            self.posts
                .borrow_mut()
                .push((url.into(), serde_json::from_str(body).unwrap()));
            let mut r = self.replies.borrow_mut();
            Ok(if r.is_empty() {
                Fake::status(204)
            } else {
                r.remove(0)
            })
        }
    }

    #[test]
    fn available_embed_shape() {
        let mut m = sample(PATH_A);
        m.kernel_changed = true;
        let v = update_available(&m);
        assert_eq!(v["allowed_mentions"]["parse"], json!([]));
        let e = &v["embeds"][0];
        assert_eq!(e["title"], "Update available: 0123456");
        assert!(
            e["description"]
                .as_str()
                .unwrap()
                .contains("atticd 0.1 → 0.2")
        );
        let fields = e["fields"].as_array().unwrap();
        assert_eq!(fields[1]["value"], "needed (new kernel)");
        assert!(fields[2]["value"].as_str().unwrap().contains("github.com"));
        assert!(e["timestamp"].as_str().unwrap().ends_with('Z'));
    }

    #[test]
    fn long_package_lists_are_cut_inside_discords_limits() {
        let mut m = sample(PATH_A);
        m.changed_packages = (0..400)
            .map(|i| PackageChange {
                name: format!("pkg-{i}-{}", "x".repeat(150)),
                old: Some("1".into()),
                new: Some("2".into()),
            })
            .collect();
        let v = update_available(&m);
        let d = v["embeds"][0]["description"].as_str().unwrap();
        assert!(d.contains("…and 385 more"));
        assert!(d.chars().count() <= 4096);
        let r = reminder(&m, 7);
        assert!(
            r["embeds"][0]["title"]
                .as_str()
                .unwrap()
                .starts_with("Still waiting")
        );
    }

    #[test]
    fn other_messages() {
        let m = sample(PATH_A);
        assert_eq!(
            applied("apply", Some(&m), true)["embeds"][0]["description"],
            "The new system will start at the next reboot (the kernel changed)."
        );
        assert_eq!(
            applied("rollback", None, false)["embeds"][0]["title"],
            "Rolled back to the previous system"
        );
        assert!(
            failed("apply", "boom")["embeds"][0]["description"]
                .as_str()
                .unwrap()
                .contains("boom")
        );
        assert!(
            test_message()["embeds"][0]["title"]
                .as_str()
                .unwrap()
                .starts_with("Test")
        );
    }

    #[test]
    fn send_retries_once_on_429_then_gives_up() {
        let f = Fake::new();
        *f.replies.borrow_mut() = vec![
            Posted {
                status: 429,
                retry_after: Some(Duration::from_secs(300)),
            },
            Fake::status(204),
        ];
        let waited = RefCell::new(Vec::new());
        send(&f, "u", &test_message(), &|d| waited.borrow_mut().push(d)).unwrap();
        assert_eq!(*waited.borrow(), vec![MAX_WAIT]);
        assert_eq!(f.posts.borrow().len(), 2);

        let f = Fake::new();
        *f.replies.borrow_mut() = vec![Fake::status(429), Fake::status(429)];
        let e = send(&f, "u", &test_message(), &|_| {})
            .unwrap_err()
            .to_string();
        assert!(e.contains("rate limiting"));
    }

    #[test]
    fn send_explains_dead_webhooks() {
        let f = Fake::new();
        *f.replies.borrow_mut() = vec![Fake::status(404)];
        let e = send(
            &f,
            "https://discord.com/api/webhooks/1/SECRET",
            &test_message(),
            &|_| {},
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("deleted") && !e.contains("SECRET"), "{e}");
    }
}
