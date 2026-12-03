//! The Settings page's form: one field per setting, the same ones setup asks for, filled from
//! `settings.get` and turned back into a `Settings` plus the secrets that were typed.
//!
//! Secrets are never shown: ctl only says whether each one is set. An empty secret field keeps
//! the saved value; typing replaces it.

use std::collections::BTreeMap;

use cakeos_attic_ctl::{
    error::Field,
    protocol::{SecretsPatch, SecretsPresence, SettingsView},
};
use cakeos_attic_settings::{HetznerRegion, NetworkMode, Settings};
use haiiro_gpui::{
    Filter, TextInput,
    gpui::{App, AppContext as _, Context, Entity},
};

/// The form's sections, in the order the Settings page lists them.
pub const SECTIONS: [(&str, &str); 7] = [
    ("machine", "host name and network"),
    ("access", "ssh keys and the pin"),
    ("storage", "the bucket"),
    ("attic", "the cache and its proxy"),
    ("backups", "litestream"),
    ("updates", "checks and discord"),
    ("console", "this screen"),
];

/// Which section a field name from ctl (`storage.bucket`, `network.dns[1]`,
/// `secrets.discord_webhook_url`) belongs to.
pub fn section_of(field: &str) -> usize {
    let head = field.split(['.', '[']).next().unwrap_or(field);
    match head {
        "hostname" | "network" => 0,
        "ssh" | "pin" | "new" => 1,
        "storage" => 2,
        "attic" => 3,
        "backup" => 4,
        "updates" => 5,
        "ui" => 6,
        "secrets" => match field {
            "secrets.discord_webhook_url" => 5,
            _ => 2,
        },
        _ => 0,
    }
}

/// The Hetzner regions as the storage section offers them, then "another provider".
pub fn region_choices() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = HetznerRegion::ALL
        .iter()
        .map(|r| (r.id().to_string(), r.label().to_string()))
        .collect();
    out.push(("custom".into(), "any S3 endpoint".into()));
    out
}

/// Split a list typed on one line (`1.1.1.1, 9.9.9.9`).
pub fn split_list(text: &str) -> Vec<String> {
    text.split([',', ' '])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// A whole number from a digits field. Empty is `None`.
pub fn parse_num<T: std::str::FromStr>(text: &str) -> Result<Option<T>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse()
        .map(Some)
        .map_err(|_| "That number is too big.".to_string())
}

pub struct SettingsForm {
    /// What ctl last gave, for the parts the form does not show (the public key).
    pub base: Settings,
    pub secrets: SecretsPresence,
    pub hostname: Entity<TextInput>,
    pub net_mode: NetworkMode,
    pub interface: Entity<TextInput>,
    pub address: Entity<TextInput>,
    pub prefix: Entity<TextInput>,
    pub gateway: Entity<TextInput>,
    pub dns: Entity<TextInput>,
    pub ssh_keys: Vec<Entity<TextInput>>,
    pub pin_current: Entity<TextInput>,
    pub pin_new: Entity<TextInput>,
    pub pin_again: Entity<TextInput>,
    /// Index into [`region_choices`]; the last one is a custom endpoint.
    pub region: usize,
    pub endpoint: Entity<TextInput>,
    pub s3_region: Entity<TextInput>,
    pub bucket: Entity<TextInput>,
    pub access_key: Entity<TextInput>,
    pub secret_key: Entity<TextInput>,
    pub public_url: Entity<TextInput>,
    pub cache_name: Entity<TextInput>,
    pub retention: Entity<TextInput>,
    pub port: Entity<TextInput>,
    pub allowed_proxy: Entity<TextInput>,
    pub litestream: bool,
    pub backup_prefix: Entity<TextInput>,
    pub manifest_url: Entity<TextInput>,
    pub check_hours: Entity<TextInput>,
    pub reminder_days: Entity<TextInput>,
    pub webhook: Entity<TextInput>,
    /// Remove the saved webhook on the next apply.
    pub forget_webhook: bool,
    pub reduced_motion: bool,
    pub idle_minutes: Entity<TextInput>,
    /// Field problems by ctl's field name, from the last apply or check.
    pub errors: BTreeMap<String, String>,
    /// The form has been filled from ctl at least once.
    pub loaded: bool,
    /// The last bucket test: whether it worked and what ctl said.
    pub storage_test: Option<(bool, String)>,
    pub testing_storage: bool,
    pub pin_error: Option<String>,
}

fn field<V: 'static>(cx: &mut Context<V>, filter: Filter) -> Entity<TextInput> {
    cx.new(|cx| TextInput::new(cx).filter(filter))
}

fn number<V: 'static>(cx: &mut Context<V>, max: usize) -> Entity<TextInput> {
    cx.new(|cx| {
        TextInput::new(cx)
            .filter(Filter::Digits)
            .max_len(max)
            .align_right()
    })
}

fn secret<V: 'static>(cx: &mut Context<V>) -> Entity<TextInput> {
    cx.new(|cx| TextInput::new(cx).secret().filter(Filter::NoSpaces))
}

fn pin<V: 'static>(cx: &mut Context<V>) -> Entity<TextInput> {
    cx.new(|cx| {
        TextInput::new(cx)
            .secret()
            .filter(Filter::Digits)
            .max_len(cakeos_attic_settings::pin::MAX_PIN_LEN)
    })
}

impl SettingsForm {
    pub fn new<V: 'static>(cx: &mut Context<V>) -> Self {
        SettingsForm {
            base: Settings::default(),
            secrets: SecretsPresence::default(),
            hostname: field(cx, Filter::NoSpaces),
            net_mode: NetworkMode::Dhcp,
            interface: field(cx, Filter::NoSpaces),
            address: field(cx, Filter::NoSpaces),
            prefix: number(cx, 3),
            gateway: field(cx, Filter::NoSpaces),
            dns: field(cx, Filter::Any),
            ssh_keys: Vec::new(),
            pin_current: pin(cx),
            pin_new: pin(cx),
            pin_again: pin(cx),
            region: 0,
            endpoint: field(cx, Filter::NoSpaces),
            s3_region: field(cx, Filter::NoSpaces),
            bucket: field(cx, Filter::NoSpaces),
            access_key: secret(cx),
            secret_key: secret(cx),
            public_url: field(cx, Filter::NoSpaces),
            cache_name: field(cx, Filter::NoSpaces),
            retention: number(cx, 5),
            port: number(cx, 5),
            allowed_proxy: field(cx, Filter::NoSpaces),
            litestream: true,
            backup_prefix: field(cx, Filter::NoSpaces),
            manifest_url: field(cx, Filter::NoSpaces),
            check_hours: number(cx, 3),
            reminder_days: number(cx, 3),
            webhook: secret(cx),
            forget_webhook: false,
            reduced_motion: true,
            idle_minutes: number(cx, 3),
            errors: BTreeMap::new(),
            loaded: false,
            storage_test: None,
            testing_storage: false,
            pin_error: None,
        }
    }

    /// Fill every field from what ctl has saved. Typed secrets are dropped.
    pub fn load<V: 'static>(&mut self, view: &SettingsView, cx: &mut Context<V>) {
        let s = &view.settings;
        let set = |input: &Entity<TextInput>, text: &str, cx: &mut Context<V>| {
            input.update(cx, |input, cx| input.set_text(text, cx));
        };
        set(&self.hostname, &s.hostname, cx);
        self.net_mode = s.network.mode;
        set(&self.interface, &s.network.interface, cx);
        set(&self.address, &s.network.address, cx);
        set(
            &self.prefix,
            &s.network.prefix.map(|p| p.to_string()).unwrap_or_default(),
            cx,
        );
        set(&self.gateway, &s.network.gateway, cx);
        set(&self.dns, &s.network.dns.join(", "), cx);
        self.ssh_keys = s
            .ssh
            .authorized_keys
            .iter()
            .map(|key| cx.new(|cx| TextInput::new(cx).with_text(key.clone())))
            .collect();
        if self.ssh_keys.is_empty() {
            self.add_ssh_key(cx);
        }
        self.region = match s.storage.hetzner_preset() {
            Some(r) => HetznerRegion::ALL.iter().position(|x| *x == r).unwrap_or(0),
            None => HetznerRegion::ALL.len(),
        };
        set(&self.endpoint, &s.storage.endpoint, cx);
        set(&self.s3_region, &s.storage.region, cx);
        set(&self.bucket, &s.storage.bucket, cx);
        set(&self.public_url, &s.attic.public_url, cx);
        set(&self.cache_name, &s.attic.cache_name, cx);
        set(&self.retention, &s.attic.retention_days.to_string(), cx);
        set(&self.port, &s.attic.listen_port.to_string(), cx);
        set(&self.allowed_proxy, &s.attic.allowed_proxy, cx);
        self.litestream = s.backup.litestream;
        set(&self.backup_prefix, &s.backup.prefix, cx);
        set(&self.manifest_url, &s.updates.manifest_url, cx);
        set(
            &self.check_hours,
            &s.updates.check_interval_hours.to_string(),
            cx,
        );
        set(
            &self.reminder_days,
            &s.updates.reminder_after_days.to_string(),
            cx,
        );
        self.reduced_motion = s.ui.reduced_motion;
        set(&self.idle_minutes, &s.ui.idle_lock_minutes.to_string(), cx);
        self.clear_secrets(cx);
        self.forget_webhook = false;
        self.base = s.clone();
        self.secrets = view.secrets.clone();
        self.errors = view
            .errors
            .iter()
            .map(|f| (f.field.clone(), f.message.clone()))
            .collect();
        self.loaded = true;
    }

    /// Empty every secret and PIN field (after an apply, and when the screen locks).
    pub fn clear_secrets<V: 'static>(&mut self, cx: &mut Context<V>) {
        for input in [
            &self.access_key,
            &self.secret_key,
            &self.webhook,
            &self.pin_current,
            &self.pin_new,
            &self.pin_again,
        ] {
            input.update(cx, |input, cx| input.clear(cx));
        }
    }

    /// Every text field of the form, the SSH keys included.
    pub fn inputs(&self) -> Vec<Entity<TextInput>> {
        let mut out = vec![
            self.hostname.clone(),
            self.interface.clone(),
            self.address.clone(),
            self.prefix.clone(),
            self.gateway.clone(),
            self.dns.clone(),
            self.endpoint.clone(),
            self.s3_region.clone(),
            self.bucket.clone(),
            self.access_key.clone(),
            self.secret_key.clone(),
            self.public_url.clone(),
            self.cache_name.clone(),
            self.retention.clone(),
            self.port.clone(),
            self.allowed_proxy.clone(),
            self.backup_prefix.clone(),
            self.manifest_url.clone(),
            self.check_hours.clone(),
            self.reminder_days.clone(),
            self.webhook.clone(),
            self.idle_minutes.clone(),
        ];
        out.extend(self.ssh_keys.iter().cloned());
        out
    }

    pub fn add_ssh_key<V: 'static>(&mut self, cx: &mut Context<V>) {
        let input = cx.new(|cx| TextInput::new(cx).placeholder("ssh-ed25519 AAAA… you@somewhere"));
        self.ssh_keys.push(input);
    }

    /// Choosing a region fills in its endpoint and region name, as setup does.
    pub fn pick_region<V: 'static>(&mut self, ix: usize, cx: &mut Context<V>) {
        self.region = ix;
        if let Some(r) = HetznerRegion::ALL.get(ix) {
            self.endpoint
                .update(cx, |input, cx| input.set_text(r.endpoint(), cx));
            self.s3_region
                .update(cx, |input, cx| input.set_text(r.id(), cx));
        }
    }

    /// The settings as the form has them, or the fields that are not even numbers.
    pub fn collect(&self, cx: &App) -> Result<(Settings, SecretsPatch), Vec<Field>> {
        let text = |input: &Entity<TextInput>| input.read(cx).text().trim().to_string();
        let mut bad = Vec::new();
        let mut num = |input: &Entity<TextInput>, name: &str, default: u32| -> u32 {
            match parse_num::<u32>(&text(input)) {
                Ok(Some(n)) => n,
                Ok(None) => {
                    bad.push(Field {
                        field: name.into(),
                        message: "Type a number.".into(),
                    });
                    default
                }
                Err(message) => {
                    bad.push(Field {
                        field: name.into(),
                        message,
                    });
                    default
                }
            }
        };
        let mut s = self.base.clone();
        s.attic.retention_days = num(&self.retention, "attic.retention_days", 0);
        let port = num(&self.port, "attic.listen_port", 0);
        s.updates.check_interval_hours = num(&self.check_hours, "updates.check_interval_hours", 0);
        s.updates.reminder_after_days = num(&self.reminder_days, "updates.reminder_after_days", 0);
        s.ui.idle_lock_minutes = num(&self.idle_minutes, "ui.idle_lock_minutes", 0);
        match u16::try_from(port) {
            Ok(p) => s.attic.listen_port = p,
            Err(_) => bad.push(Field {
                field: "attic.listen_port".into(),
                message: "A port is at most 65535.".into(),
            }),
        }
        s.network.prefix = match parse_num::<u8>(&text(&self.prefix)) {
            Ok(p) => p,
            Err(_) => {
                bad.push(Field {
                    field: "network.prefix".into(),
                    message: "A prefix is at most 128.".into(),
                });
                None
            }
        };
        s.hostname = text(&self.hostname);
        s.network.mode = self.net_mode;
        s.network.interface = text(&self.interface);
        s.network.address = text(&self.address);
        s.network.gateway = text(&self.gateway);
        s.network.dns = split_list(&text(&self.dns));
        s.ssh.authorized_keys = self
            .ssh_keys
            .iter()
            .map(text)
            .filter(|k| !k.is_empty())
            .collect();
        s.storage.endpoint = text(&self.endpoint);
        s.storage.region = text(&self.s3_region);
        s.storage.bucket = text(&self.bucket);
        s.attic.public_url = text(&self.public_url);
        s.attic.cache_name = text(&self.cache_name);
        s.attic.allowed_proxy = text(&self.allowed_proxy);
        s.backup.litestream = self.litestream;
        s.backup.prefix = text(&self.backup_prefix);
        s.updates.manifest_url = text(&self.manifest_url);
        s.ui.reduced_motion = self.reduced_motion;

        let typed = |input: &Entity<TextInput>| {
            let t = text(input);
            (!t.is_empty()).then_some(t)
        };
        let secrets = SecretsPatch {
            s3_access_key_id: typed(&self.access_key),
            s3_secret_access_key: typed(&self.secret_key),
            discord_webhook_url: if self.forget_webhook {
                Some(String::new())
            } else {
                typed(&self.webhook)
            },
        };
        if bad.is_empty() {
            Ok((s, secrets))
        } else {
            Err(bad)
        }
    }

    /// The form differs from what is saved (or a secret was typed).
    pub fn is_dirty(&self, cx: &App) -> bool {
        match self.collect(cx) {
            Ok((s, secrets)) => s != self.base || !secrets.is_empty(),
            Err(_) => true,
        }
    }

    pub fn error(&self, field: &str) -> Option<String> {
        self.errors.get(field).cloned()
    }

    /// The first error of any field that starts with `prefix` (`network.dns` covers
    /// `network.dns[1]`).
    pub fn error_under(&self, prefix: &str) -> Option<String> {
        self.errors
            .iter()
            .find(|(k, _)| {
                k.as_str() == prefix
                    || k.strip_prefix(prefix)
                        .is_some_and(|rest| rest.starts_with(['[', '.']))
            })
            .map(|(_, v)| v.clone())
    }

    /// How many problems each section has.
    pub fn errors_per_section(&self) -> [usize; SECTIONS.len()] {
        let mut out = [0; SECTIONS.len()];
        for field in self.errors.keys() {
            out[section_of(field)] += 1;
        }
        out
    }

    pub fn set_errors(&mut self, fields: &[Field]) {
        self.errors = fields
            .iter()
            .map(|f| (f.field.clone(), f.message.clone()))
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_find_their_section() {
        assert_eq!(section_of("hostname"), 0);
        assert_eq!(section_of("network.dns[1]"), 0);
        assert_eq!(section_of("ssh.authorized_keys[0]"), 1);
        assert_eq!(section_of("storage.bucket"), 2);
        assert_eq!(section_of("secrets.s3_access_key_id"), 2);
        assert_eq!(section_of("secrets.discord_webhook_url"), 5);
        assert_eq!(section_of("attic.allowed_proxy"), 3);
        assert_eq!(section_of("backup.prefix"), 4);
        assert_eq!(section_of("ui.idle_lock_minutes"), 6);
    }

    #[test]
    fn lists_and_numbers() {
        assert_eq!(
            split_list("1.1.1.1, 9.9.9.9  8.8.8.8,"),
            ["1.1.1.1", "9.9.9.9", "8.8.8.8"]
        );
        assert!(split_list("  ").is_empty());
        assert_eq!(parse_num::<u32>(" 30 "), Ok(Some(30)));
        assert_eq!(parse_num::<u32>(""), Ok(None));
        assert!(parse_num::<u8>("300").is_err());
    }

    #[test]
    fn regions_end_with_custom() {
        let r = region_choices();
        assert_eq!(r.len(), HetznerRegion::ALL.len() + 1);
        assert_eq!(r[0].0, "fsn1");
        assert_eq!(r.last().unwrap().0, "custom");
    }
}
