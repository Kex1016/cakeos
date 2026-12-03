//! What each step draws. The frame around them, the rail and the title are in `render`.

use haiiro_gpui::{
    Blobs, CodeBlock, DisplayTitle, Frame, HaiiroStyled, Ink, InkButton, KeyValueSheet, ListRow,
    Modal, Progress, PromptField, PromptLine, Scroll, Segmented, Select, SelectOption, SettingRow,
    Spin, Stage as KitStage, StageList, StageState, Status, StatusBadge, Stepper, Toggle,
    button_row, caption,
    gpui::{
        AnyElement, Context, Div, IntoElement, KeyDownEvent, ParentElement, Render, SharedString,
        Styled, Window, div, prelude::*, px,
    },
    heading, hint, list, narration, root, seg,
};

use cakeos_attic_settings::{HetznerRegion, ValidationErrors};

use super::{Job, Setup};
use crate::host::{Backup, Tested};
use crate::model::{Step, date, human_bytes, when};

/// Prompt width shared by the fields of one step, so their values line up.
fn cells(labels: &[&str]) -> usize {
    labels
        .iter()
        .map(|l| PromptField::natural_prompt_cells("attic", l))
        .max()
        .unwrap_or(0)
}

fn err(errors: &ValidationErrors, field: &str) -> Option<SharedString> {
    errors
        .for_field(field)
        .map(|m| SharedString::from(m.to_string()))
}

/// A problem that has no field of its own: a love line under what it is about.
fn problem(message: Option<SharedString>) -> Option<Div> {
    message.map(problem_line)
}

fn problem_line(message: impl Into<SharedString>) -> Div {
    div()
        .px(px(8.))
        .ink(Ink::Love)
        .child(format!("× {}", message.into()))
}

/// The answer of a test (connection, Discord), in its status colour.
fn tested(job: &Job<Tested>, running: &'static str) -> Option<Div> {
    let line = |ink: Ink, text: String| Some(div().px(px(8.)).ink(ink).child(text));
    match job {
        Job::Idle => None,
        Job::Running => line(Ink::Subtle, format!("> {running}")),
        Job::Done(t) if t.ok => line(Ink::Foam, format!("✓ {}", t.message)),
        Job::Done(t) => line(Ink::Love, format!("× {}", t.message)),
    }
}

/// The first segment of a store path's name without the hash.
fn system_name(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    base.split_once('-')
        .map_or(base, |(_, rest)| rest)
        .to_string()
}

/// A long value cut into lines for a CodeBlock.
fn chunks(s: &str, width: usize) -> Vec<String> {
    s.chars()
        .collect::<Vec<_>>()
        .chunks(width)
        .map(|c| c.iter().collect())
        .collect()
}

impl Setup {
    fn narrator(&self) -> &'static str {
        match self.step {
            Step::Welcome => "The computer hums. It is waiting to become a cache.",
            Step::Disk => "You pick the disk. Everything on it goes.",
            Step::Network => "You decide how the cache finds the network.",
            Step::Storage => "You point the cache at its bucket.",
            Step::Restore => "You look in the bucket for an older cache.",
            Step::Attic => "You name the cache and say who may reach it.",
            Step::Updates => "You choose where news of updates goes.",
            Step::Access => "You decide who gets in.",
            Step::Review => "You read it all back, once.",
            Step::Install if self.install.failed.is_some() => {
                "Something went wrong. Nothing is lost but time."
            }
            Step::Install => "The disk spins. You wait.",
            Step::Done => "The cache is ready. So are you.",
        }
    }

    fn welcome(&self, cx: &mut Context<Self>) -> (Vec<AnyElement>, Div) {
        let disks = match &self.disks {
            Ok(d) if d.is_empty() => div().ink(Ink::Love).child("none found"),
            Ok(d) => div().child(
                d.iter()
                    .map(|d| format!("{} ({})", d.path, human_bytes(d.size)))
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            Err(e) => div().ink(Ink::Love).child(e.clone()),
        };
        let system = match &self.system {
            Some(s) => div().ink(Ink::Foam).child(system_name(s)),
            None => div().ink(Ink::Love).child("not given (--system)"),
        };
        let body = vec![
            heading("first-time setup").first().into_any_element(),
            narration(
                "This installs the CakeOS Attic appliance: a Nix binary cache that keeps its \
                 paths in object storage. Setup asks for the disk, the network, the bucket and \
                 who may get in. Nothing is written until you say so on the review.",
            )
            .into_any_element(),
            heading("this machine").into_any_element(),
            div()
                .px(px(8.))
                .child(
                    KeyValueSheet::new()
                        .row("disks", disks)
                        .row("network", div().child(self.live.summary()))
                        .row("system", system),
                )
                .into_any_element(),
            heading("have ready").into_any_element(),
        ];
        let mut body = body;
        for (glyph, ink, line) in [
            (
                "·",
                Ink::Muted,
                "an S3 bucket, and a key that may read and write it",
            ),
            (
                "·",
                Ink::Muted,
                "the address of the VPS that proxies the cache",
            ),
            ("·", Ink::Muted, "your SSH public key"),
            (
                "·",
                Ink::Muted,
                "a Discord webhook, if you want to hear about updates",
            ),
            ("·", Ink::Muted, "a PIN for the dashboard: 6 digits or more"),
        ] {
            body.push(
                div()
                    .px(px(8.))
                    .flex()
                    .gap(px(8.))
                    .child(div().ink(ink).child(glyph))
                    .child(line)
                    .into_any_element(),
            );
        }
        let buttons = button_row()
            .child(
                InkButton::new("begin", "begin")
                    .gold()
                    .on_click(cx.listener(|this, _, window, cx| this.next(window, cx))),
            )
            .child(div().flex_1())
            .child(
                InkButton::new("shell", "open a shell")
                    .flat()
                    .on_click(cx.listener(|this, _, _, cx| this.open_shell(cx))),
            );
        (body, buttons)
    }

    fn disk(&self, errors: &ValidationErrors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut body = vec![
            heading("where it goes").first().into_any_element(),
            narration("The appliance takes a whole disk. Pick it, then say it may be erased.")
                .into_any_element(),
        ];
        match &self.disks {
            Ok(disks) if !disks.is_empty() => {
                let rows = disks.iter().enumerate().map(|(i, d)| {
                    let state = if d.partitions == 0 {
                        StatusBadge::new(Status::Off, "empty")
                    } else {
                        StatusBadge::new(
                            Status::Warn,
                            format!(
                                "{} partition{}",
                                d.partitions,
                                if d.partitions == 1 { "" } else { "s" }
                            ),
                        )
                    };
                    ListRow::new(("disk", i), d.path.clone())
                        .meta(format!("{} · {}", human_bytes(d.size), d.model))
                        .selected(self.disk_ix == Some(i))
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_disk(i, cx)))
                        .child(state)
                });
                body.push(list().children(rows).into_any_element());
            }
            Ok(_) => body.push(
                problem_line("There is no disk to install to. Add one to the VM.")
                    .into_any_element(),
            ),
            Err(e) => body.push(problem_line(e.clone()).into_any_element()),
        }
        body.extend(problem(err(errors, "disk")).map(IntoElement::into_any_element));
        let path = self
            .disk_ix
            .and_then(|i| self.disks.as_ref().ok()?.get(i))
            .map_or("the disk".to_string(), |d| d.path.clone());
        body.push(heading("erase").into_any_element());
        body.push(
            SettingRow::new("erase it")
                .first()
                .description(format!(
                    "Everything on {path} is deleted when the install starts."
                ))
                .control(
                    Toggle::new("erase", self.erase)
                        .words("yes", "no")
                        .on_change(cx.listener(|this, on: &bool, _, cx| this.set_erase(*on, cx))),
                )
                .into_any_element(),
        );
        body.extend(problem(err(errors, "disk.erase")).map(IntoElement::into_any_element));
        body
    }

    fn network(&self, errors: &ValidationErrors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = cells(&["hostname", "address", "prefix", "gateway", "dns"]);
        let ifaces = std::iter::once(SelectOption::new("every ethernet card")).chain(
            self.live
                .ifaces
                .iter()
                .map(|i| SelectOption::new(i.name.clone()).meta(i.mac.clone())),
        );
        let mut body = vec![
            heading("the machine's name").first().into_any_element(),
            PromptField::new(&self.hostname)
                .label("hostname")
                .prompt_cells(c)
                .hint("Lowercase letters, digits and dashes.")
                .error(err(errors, "hostname"))
                .into_any_element(),
            heading("address").into_any_element(),
            SettingRow::new("how")
                .first()
                .description("DHCP, or an address you give it.")
                .control(
                    Segmented::new("net-mode", ["dhcp", "static"])
                        .selected(usize::from(self.net_static))
                        .on_change(
                            cx.listener(|this, ix: &usize, _, cx| this.set_static(*ix == 1, cx)),
                        ),
                )
                .into_any_element(),
            SettingRow::new("interface")
                .description("Which network card. Every one, unless the VM has several.")
                .control(
                    Select::new("net-iface", ifaces)
                        .selected(self.iface_ix)
                        .bad(errors.for_field("network.interface").is_some())
                        .on_change(cx.listener(|this, ix: &usize, _, cx| this.set_iface(*ix, cx))),
                )
                .into_any_element(),
        ];
        if self.net_static {
            body.push(div().h(px(8.)).into_any_element());
            body.push(
                PromptField::new(&self.address)
                    .label("address")
                    .prompt_cells(c)
                    .error(err(errors, "network.address"))
                    .into_any_element(),
            );
            body.push(
                PromptField::new(&self.prefix)
                    .label("prefix")
                    .prompt_cells(c)
                    .error(err(errors, "network.prefix"))
                    .into_any_element(),
            );
            body.push(
                PromptField::new(&self.gateway)
                    .label("gateway")
                    .prompt_cells(c)
                    .error(err(errors, "network.gateway"))
                    .into_any_element(),
            );
            let dns = errors
                .iter()
                .find(|f| f.field.starts_with("network.dns"))
                .map(|f| SharedString::from(f.message.clone()));
            body.push(
                PromptField::new(&self.dns)
                    .label("dns")
                    .prompt_cells(c)
                    .hint("One or more, separated by spaces.")
                    .error(dns)
                    .into_any_element(),
            );
        }
        body.push(div().h(px(8.)).into_any_element());
        body.push(
            div()
                .px(px(8.))
                .ink(Ink::Subtle)
                .child(format!(
                    "Right now the installer has {}.",
                    self.live.summary()
                ))
                .into_any_element(),
        );
        match &self.net_note {
            Some(Ok(n)) => body.push(
                div()
                    .px(px(8.))
                    .ink(Ink::Foam)
                    .child(n.clone())
                    .into_any_element(),
            ),
            Some(Err(e)) => body.push(problem_line(e.clone()).into_any_element()),
            None => {}
        }
        body
    }

    fn storage(&self, errors: &ValidationErrors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = cells(&["endpoint", "region", "bucket", "access key", "secret key"]);
        let mut body = vec![
            heading("where the cache lives").first().into_any_element(),
            narration(
                "The cache keeps its paths in object storage. Give it a bucket and a key that \
                 may write there.",
            )
            .into_any_element(),
            SettingRow::new("provider")
                .first()
                .description("Hetzner fills in the endpoint from the region.")
                .control(
                    Segmented::new("provider", ["hetzner", "other s3"])
                        .selected(usize::from(!self.hetzner))
                        .on_change(
                            cx.listener(|this, ix: &usize, _, cx| this.set_hetzner(*ix == 0, cx)),
                        ),
                )
                .into_any_element(),
        ];
        if self.hetzner {
            let regions = HetznerRegion::ALL
                .iter()
                .map(|r| SelectOption::new(r.id()).meta(r.label().to_lowercase()));
            body.push(
                SettingRow::new("region")
                    .description("Where the bucket was made.")
                    .control(
                        Select::new("region", regions)
                            .selected(self.region_ix)
                            .on_change(
                                cx.listener(|this, ix: &usize, _, cx| this.set_region(*ix, cx)),
                            ),
                    )
                    .into_any_element(),
            );
            body.push(div().h(px(8.)).into_any_element());
        } else {
            body.push(div().h(px(8.)).into_any_element());
            body.push(
                PromptField::new(&self.endpoint)
                    .label("endpoint")
                    .prompt_cells(c)
                    .hint("Scheme and host, like https://s3.example.org:9000.")
                    .error(err(errors, "storage.endpoint"))
                    .into_any_element(),
            );
            body.push(
                PromptField::new(&self.s3_region)
                    .label("region")
                    .prompt_cells(c)
                    .error(err(errors, "storage.region"))
                    .into_any_element(),
            );
        }
        body.push(
            PromptField::new(&self.bucket)
                .label("bucket")
                .prompt_cells(c)
                .hint("3 to 63 characters: lowercase letters, digits, dashes.")
                .error(err(errors, "storage.bucket"))
                .into_any_element(),
        );
        body.push(
            PromptField::new(&self.access_key)
                .label("access key")
                .prompt_cells(c)
                .error(err(errors, "secrets.s3_access_key_id"))
                .into_any_element(),
        );
        body.push(
            PromptField::new(&self.secret_key)
                .label("secret key")
                .prompt_cells(c)
                .error(err(errors, "secrets.s3_secret_access_key"))
                .into_any_element(),
        );
        body.extend(
            tested(&self.storage_test, "testing the connection…")
                .map(|d| d.mt(px(8.)).into_any_element()),
        );
        body
    }

    fn restore_step(&self, errors: &ValidationErrors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = cells(&["backup path"]);
        let mut body = vec![
            heading("an older cache?").first().into_any_element(),
            narration(
                "If this bucket held a cache before, its database can come back, and its \
                 signing key with it: CakeOS machines go on trusting it.",
            )
            .into_any_element(),
            SettingRow::new("back up the database")
                .first()
                .description("Litestream copies every change into the bucket.")
                .control(
                    Toggle::new("backups", self.backups)
                        .on_change(cx.listener(|this, on: &bool, _, cx| this.set_backups(*on, cx))),
                )
                .into_any_element(),
        ];
        if !self.backups {
            body.push(
                div()
                    .px(px(8.))
                    .pt(px(8.))
                    .ink(Ink::Gold)
                    .child(
                        "! Without backups there is nothing to restore from, and a lost disk \
                         means a new signing key on every CakeOS machine.",
                    )
                    .into_any_element(),
            );
            return body;
        }
        body.push(div().h(px(8.)).into_any_element());
        body.push(
            PromptField::new(&self.backup_prefix)
                .label("backup path")
                .prompt_cells(c)
                .hint("Where in the bucket the backup lives.")
                .error(err(errors, "backup.prefix"))
                .into_any_element(),
        );
        body.push(heading("what is there").into_any_element());
        let bucket = Self::text(&self.bucket, cx);
        let prefix = Self::text(&self.backup_prefix, cx);
        match &self.scan {
            Job::Idle | Job::Running => body.push(
                div()
                    .px(px(8.))
                    .ink(Ink::Subtle)
                    .child(format!("> looking in {bucket}/{prefix}…"))
                    .into_any_element(),
            ),
            Job::Done(Ok(Backup::None)) => body.push(
                div()
                    .px(px(8.))
                    .ink(Ink::Subtle)
                    .child(format!(
                        "· Nothing in {bucket}/{prefix} yet: this will be a new cache."
                    ))
                    .into_any_element(),
            ),
            Job::Done(Ok(Backup::Found { latest, txid })) => {
                body.push(
                    div()
                        .px(px(8.))
                        .pb(px(8.))
                        .child(
                            KeyValueSheet::new()
                                .row(
                                    "backup",
                                    div().ink(Ink::Foam).child(format!("{bucket}/{prefix}")),
                                )
                                .row(
                                    "newest change",
                                    div().child(latest.as_deref().map_or("unknown".into(), when)),
                                )
                                .row(
                                    "transaction",
                                    div().ink(Ink::Iris).child(txid.clone().unwrap_or_default()),
                                ),
                        )
                        .into_any_element(),
                );
                body.push(
                    SettingRow::new("use it")
                        .first()
                        .description(
                            "Restoring brings back the cache, its paths and its public key.",
                        )
                        .control(
                            Segmented::new("restore", ["restore it", "start fresh"])
                                .selected(usize::from(!self.restore))
                                .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                    this.set_restore(*ix == 0, cx)
                                })),
                        )
                        .into_any_element(),
                );
            }
            Job::Done(Err(e)) => body.push(problem_line(e.clone()).into_any_element()),
        }
        body
    }

    fn attic(&self, errors: &ValidationErrors) -> Vec<AnyElement> {
        let c = cells(&[
            "public url",
            "cache name",
            "port",
            "allowed proxy",
            "keep paths",
        ]);
        vec![
            heading("the cache").first().into_any_element(),
            PromptField::new(&self.public_url)
                .label("public url")
                .prompt_cells(c)
                .hint("Where CakeOS machines reach it, through the VPS proxy.")
                .error(err(errors, "attic.public_url"))
                .into_any_element(),
            PromptField::new(&self.cache_name)
                .label("cache name")
                .prompt_cells(c)
                .hint("The last part of the substituter URL.")
                .error(err(errors, "attic.cache_name"))
                .into_any_element(),
            PromptField::new(&self.retention)
                .label("keep paths")
                .prompt_cells(c)
                .hint("Days an unused path stays. 0 keeps everything.")
                .error(err(errors, "attic.retention_days"))
                .into_any_element(),
            heading("who may reach it").into_any_element(),
            PromptField::new(&self.port)
                .label("port")
                .prompt_cells(c)
                .error(err(errors, "attic.listen_port"))
                .into_any_element(),
            PromptField::new(&self.proxy)
                .label("allowed proxy")
                .prompt_cells(c)
                .hint("The only address let through to the port: the VPS proxy. An IP or a range.")
                .error(err(errors, "attic.allowed_proxy"))
                .into_any_element(),
        ]
    }

    fn updates(&self, errors: &ValidationErrors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let c = cells(&["discord webhook"]);
        let mut body = vec![
            heading("update alerts").first().into_any_element(),
            narration(
                "Nothing updates by itself. When an update is ready, Discord hears of it, and \
                 the dashboard shows it.",
            )
            .into_any_element(),
            div().h(px(8.)).into_any_element(),
            PromptField::new(&self.webhook)
                .label("discord webhook")
                .prompt_cells(c)
                .hint("Optional. Without it, only the dashboard knows.")
                .error(err(errors, "secrets.discord_webhook_url"))
                .into_any_element(),
        ];
        body.extend(
            tested(&self.discord_test, "sending a test message…")
                .map(IntoElement::into_any_element),
        );
        body.push(heading("how often").into_any_element());
        body.push(
            SettingRow::new("check every")
                .first()
                .description("How often the appliance asks whether a new system is out.")
                .control(
                    Spin::new("interval", format!("{} h", self.interval))
                        .value_cells(5)
                        .on_step(cx.listener(|this, by: &i32, _, cx| this.step_interval(*by, cx))),
                )
                .into_any_element(),
        );
        body.push(
            SettingRow::new("remind after")
                .description("Says it again when an update waits this long.")
                .control(
                    Spin::new(
                        "reminder",
                        if self.reminder == 0 {
                            "never".to_string()
                        } else {
                            format!("{} d", self.reminder)
                        },
                    )
                    .value_cells(5)
                    .on_step(cx.listener(|this, by: &i32, _, cx| this.step_reminder(*by, cx))),
                )
                .into_any_element(),
        );
        body
    }

    fn access(&self, errors: &ValidationErrors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let labels: Vec<String> = (1..=self.keys.len()).map(|i| format!("key {i}")).collect();
        let c = cells(&["key 1", "pin", "pin again"]);
        let mut body = vec![
            heading("ssh").first().into_any_element(),
            narration("Root may log in over SSH with these keys, and with nothing else.")
                .into_any_element(),
            div().h(px(8.)).into_any_element(),
        ];
        let filled = self.key_index(cx);
        for (i, key) in self.keys.iter().enumerate() {
            let error = filled
                .iter()
                .position(|j| *j == i)
                .and_then(|n| err(errors, &format!("ssh.authorized_keys[{n}]")));
            body.push(
                PromptField::new(key)
                    .label(labels[i].clone())
                    .prompt_cells(c)
                    .error(error)
                    .into_any_element(),
            );
        }
        body.extend(problem(err(errors, "ssh.authorized_keys")).map(IntoElement::into_any_element));
        if filled.is_empty() && err(errors, "ssh.authorized_keys").is_none() {
            body.push(
                narration(
                    "No key yet: SSH is the only way back from a forgotten PIN. Without one that means the VM's console and a reinstall.",
                )
                .ink(Ink::Gold)
                .into_any_element(),
            );
        }
        if self.keys.len() < super::MAX_KEYS {
            body.push(
                button_row()
                    .child(
                        InkButton::new("add-key", "add another key")
                            .flat()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_key_and_focus(window, cx)
                            })),
                    )
                    .into_any_element(),
            );
        }
        body.push(heading("dashboard pin").into_any_element());
        body.push(
            narration("The console opens on a lock screen. This PIN unlocks it: 6 digits or more.")
                .into_any_element(),
        );
        body.push(div().h(px(8.)).into_any_element());
        body.push(
            PromptField::new(&self.pin)
                .label("pin")
                .prompt_cells(c)
                .error(err(errors, "pin"))
                .into_any_element(),
        );
        body.push(
            PromptField::new(&self.pin_again)
                .label("pin again")
                .prompt_cells(c)
                .error(err(errors, "pin_again"))
                .into_any_element(),
        );
        body.push(
            SettingRow::new("lock after")
                .first()
                .description("Minutes without a key press before the dashboard locks again.")
                .control(
                    Spin::new("idle", format!("{} min", self.idle))
                        .value_cells(7)
                        .on_step(cx.listener(|this, by: &i32, _, cx| this.step_idle(*by, cx))),
                )
                .into_any_element(),
        );
        body
    }

    fn review(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let form = self.form(cx);
        let s = &form.settings;
        let disk = self
            .disk_ix
            .and_then(|i| self.disks.as_ref().ok()?.get(i))
            .map_or("none".to_string(), |d| {
                format!("{} · {} · erased", d.path, human_bytes(d.size))
            });
        let iface = if s.network.interface.is_empty() {
            "every ethernet card".to_string()
        } else {
            s.network.interface.clone()
        };
        let network = if self.net_static {
            format!(
                "{}/{} via {} on {iface}",
                s.network.address,
                s.network.prefix.map_or("?".into(), |p| p.to_string()),
                if s.network.gateway.is_empty() {
                    "no gateway"
                } else {
                    &s.network.gateway
                }
            )
        } else {
            format!("dhcp on {iface}")
        };
        let storage = format!("{}/{}", s.storage.endpoint, s.storage.bucket);
        let database = if !s.backup.litestream {
            "new · not backed up".to_string()
        } else if form.restore {
            match &self.scan {
                Job::Done(Ok(Backup::Found { latest, .. })) => format!(
                    "restored from the backup of {}",
                    latest.as_deref().map_or("unknown time".into(), when)
                ),
                _ => "restored from the backup".to_string(),
            }
        } else {
            format!("new · backed up to {}", s.backup.prefix)
        };
        let cache = format!(
            "{}{}",
            crate::host::with_slash(&s.attic.public_url),
            s.attic.cache_name
        );
        let reach = format!(
            "port {} from {}",
            s.attic.listen_port, s.attic.allowed_proxy
        );
        let keep = if s.attic.retention_days == 0 {
            "every path, forever".to_string()
        } else {
            format!("unused paths for {} days", s.attic.retention_days)
        };
        let alerts = if form.secrets.discord_webhook_url.is_some() {
            format!(
                "discord · checks every {} h",
                s.updates.check_interval_hours
            )
        } else {
            format!(
                "dashboard only · checks every {} h",
                s.updates.check_interval_hours
            )
        };
        let keys = s.ssh.authorized_keys.len();
        let access = format!(
            "{} ssh key{} · pin set · locks after {} min",
            keys,
            if keys == 1 { "" } else { "s" },
            s.ui.idle_lock_minutes
        );
        let mut body = vec![
            heading("about to install").first().into_any_element(),
            div()
                .px(px(8.))
                .child(
                    KeyValueSheet::new()
                        .row("disk", div().ink(Ink::Love).child(disk))
                        .row("hostname", div().ink(Ink::Foam).child(s.hostname.clone()))
                        .row("network", div().child(network))
                        .row("storage", div().ink(Ink::Foam).child(storage))
                        .row("database", div().child(database))
                        .row("cache", div().ink(Ink::Foam).child(cache))
                        .row("reachable", div().child(reach))
                        .row("keeps", div().child(keep))
                        .row("alerts", div().child(alerts))
                        .row("access", div().child(access)),
                )
                .into_any_element(),
        ];
        if let Some(bad) = form.first_bad_step() {
            body.push(
                problem_line(format!("Some answers on the {bad} step need another look."))
                    .into_any_element(),
            );
        } else {
            body.push(
                div()
                    .px(px(8.))
                    .pt(px(8.))
                    .ink(Ink::Subtle)
                    .child(
                        "The rail on the left goes back to any step. Install when it reads right.",
                    )
                    .into_any_element(),
            );
        }
        if let Some(n) = &self.notice {
            body.push(problem_line(n.clone()).into_any_element());
        }
        body
    }

    fn install_step(&self, cx: &mut Context<Self>) -> (Vec<AnyElement>, Option<Div>) {
        let v = &self.install;
        let done = v
            .stages
            .iter()
            .filter(|(_, s)| *s == StageState::Done)
            .count();
        let total = v.stages.len().max(1);
        let progress = match &v.failed {
            Some((stage, _)) => Progress::new(
                format!("failed: {}", stage.label()),
                done as f32 / total as f32,
            )
            .state(haiiro_gpui::ProgressState::Failed)
            .count(format!("{done} / {total}")),
            None => Progress::new(
                v.stages
                    .iter()
                    .find(|(_, s)| *s == StageState::Running)
                    .map_or("installing", |(s, _)| s.label()),
                done as f32 / total as f32,
            )
            .count(format!("{done} / {total}")),
        };
        let mut body = vec![
            heading(if v.failed.is_some() {
                "the install stopped"
            } else {
                "installing"
            })
            .first()
            .into_any_element(),
            div()
                .px(px(8.))
                .pb(px(8.))
                .child(progress)
                .into_any_element(),
            StageList::new(
                v.stages
                    .iter()
                    .map(|(s, state)| KitStage::new(s.label(), *state)),
            )
            .into_any_element(),
        ];
        if let Some((_, message)) = &v.failed {
            body.push(problem_line(message.clone()).into_any_element());
        }
        body.push(heading("log").into_any_element());
        let mut code = CodeBlock::new();
        for (i, line) in v.log.iter().enumerate() {
            let ink = if i + 1 == v.log.len() {
                Ink::Text
            } else {
                Ink::Subtle
            };
            code = code.line([seg(line.clone(), ink)]);
        }
        if v.log.is_empty() {
            code = code.line([seg("waiting for the first line…", Ink::Muted)]);
        }
        body.push(div().px(px(8.)).child(code).into_any_element());
        let buttons =
            v.failed.as_ref().map(|_| {
                button_row()
                    .child(InkButton::new("retry", "try again").gold().on_click(
                        cx.listener(|this, _, window, cx| this.start_install(window, cx)),
                    ))
                    .child(
                        InkButton::new("to-review", "back to the review")
                            .muted()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.back_to_review(window, cx)),
                            ),
                    )
                    .child(div().flex_1())
                    .child(
                        InkButton::new("shell", "open a shell")
                            .flat()
                            .on_click(cx.listener(|this, _, _, cx| this.open_shell(cx))),
                    )
            });
        (body, buttons)
    }

    fn done(&self, cx: &mut Context<Self>) -> (Vec<AnyElement>, Div) {
        let o = self.outcome.clone().unwrap_or_default();
        let mut body = vec![
            heading("the cache is ready").first().into_any_element(),
            narration(
                "Every CakeOS machine needs the two lines below to trust the cache. The push \
                 token lets CI upload to it. It is shown here once and kept nowhere.",
            )
            .into_any_element(),
            heading("nix.conf").into_any_element(),
        ];
        let mut conf = CodeBlock::new().line([
            seg("substituters = ", Ink::Muted),
            seg(o.substituter.clone(), Ink::Foam),
        ]);
        if let Some(k) = &o.public_key {
            conf = conf.line([
                seg("trusted-public-keys = ", Ink::Muted),
                seg(k.clone(), Ink::Text),
            ]);
        }
        body.push(div().px(px(8.)).child(conf).into_any_element());
        if let Some(t) = &o.ci_token {
            body.push(
                heading(format!(
                    "ci push token, until {}",
                    o.ci_token_expires
                        .as_deref()
                        .map_or("next year".into(), date)
                ))
                .into_any_element(),
            );
            let mut code = CodeBlock::new();
            for line in chunks(t, 104) {
                code = code.line([seg(line, Ink::Iris)]);
            }
            body.push(div().px(px(8.)).child(code).into_any_element());
        }
        if let Some(n) = &o.cache_note {
            body.push(
                div()
                    .px(px(8.))
                    .pt(px(8.))
                    .ink(Ink::Gold)
                    .child(format!(
                        "! The cache was not made from the installer ({n}). First boot makes it; \
                         the dashboard then shows its key and makes tokens."
                    ))
                    .into_any_element(),
            );
        }
        if o.restored {
            body.push(
                div()
                    .px(px(8.))
                    .pt(px(8.))
                    .ink(Ink::Subtle)
                    .child("The database came back from the backup, with the cache's own key.")
                    .into_any_element(),
            );
        }
        if let Some(n) = &self.notice {
            body.push(problem_line(n.clone()).into_any_element());
        }
        let copied = |what: &'static str| self.copied == Some(what);
        let mut buttons = button_row().child(
            InkButton::new("reboot", "reboot")
                .gold()
                .on_click(cx.listener(|this, _, _, cx| this.reboot(cx))),
        );
        buttons = buttons.child(div().flex_1());
        if o.public_key.is_some() {
            buttons = buttons.child(
                InkButton::new(
                    "copy-key",
                    if copied("key") {
                        "copied."
                    } else {
                        "copy the key"
                    },
                )
                .flat()
                .on(copied("key"))
                .on_click(cx.listener(|this, _, _, cx| this.copy("key", cx))),
            );
        }
        if o.ci_token.is_some() {
            buttons = buttons.child(
                InkButton::new(
                    "copy-token",
                    if copied("token") {
                        "copied."
                    } else {
                        "copy the token"
                    },
                )
                .flat()
                .on(copied("token"))
                .on_click(cx.listener(|this, _, _, cx| this.copy("token", cx))),
            );
        }
        buttons = buttons.child(
            InkButton::new("as-text", "show as text")
                .flat()
                .tooltip("Leaves setup and prints these on the console.")
                .on_click(cx.listener(|this, _, _, cx| this.show_as_text(cx))),
        );
        (body, buttons)
    }

    fn confirm_modal(&self, cx: &mut Context<Self>) -> Modal {
        let disk = self
            .disk_ix
            .and_then(|i| self.disks.as_ref().ok()?.get(i))
            .map_or("the disk".to_string(), |d| {
                format!("{} ({})", d.path, human_bytes(d.size))
            });
        Modal::new(
            Frame::new()
                .love()
                .label("confirm: ~/setup/install")
                .child(narration(format!(
                    "Everything on {disk} is erased, then the appliance is installed. This \
                     cannot be undone."
                )))
                .child(
                    button_row()
                        .child(
                            InkButton::new("erase-install", "erase and install")
                                .love()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.start_install(window, cx)
                                })),
                        )
                        .child(
                            InkButton::new("cancel", "cancel")
                                .muted()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm = false;
                                    cx.notify();
                                })),
                        ),
                )
                .foot(hint("esc", "cancel"))
                .foot(hint("tab", "next")),
        )
        .on_dismiss(cx.listener(|this, _: &(), _, cx| {
            this.confirm = false;
            cx.notify();
        }))
    }

    /// continue / back, and the step's own extra on the right.
    fn nav(&self, extra: Option<InkButton>, cx: &mut Context<Self>) -> Div {
        let label = if self.step == Step::Review {
            "install"
        } else {
            "continue"
        };
        let mut row = button_row()
            .child(
                InkButton::new("next", label)
                    .gold()
                    .on_click(cx.listener(|this, _, window, cx| this.next(window, cx))),
            )
            .child(
                InkButton::new("back", "back")
                    .muted()
                    .on_click(cx.listener(|this, _, window, cx| this.back(window, cx))),
            );
        if let Some(extra) = extra {
            row = row.child(div().flex_1()).child(extra);
        }
        row
    }
}

impl Render for Setup {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let errors = self.shown_errors(cx);
        let step = self.step;
        let (body, buttons): (Vec<AnyElement>, Option<Div>) = match step {
            Step::Welcome => {
                let (b, n) = self.welcome(cx);
                (b, Some(n))
            }
            Step::Disk => (self.disk(&errors, cx), Some(self.nav(None, cx))),
            Step::Network => (self.network(&errors, cx), Some(self.nav(None, cx))),
            Step::Storage => {
                let test = InkButton::new("test", "test the connection")
                    .flat()
                    .disabled(matches!(self.storage_test, Job::Running))
                    .on_click(cx.listener(|this, _, _, cx| this.test_storage(cx)));
                (self.storage(&errors, cx), Some(self.nav(Some(test), cx)))
            }
            Step::Restore => {
                let again = self.backups.then(|| {
                    InkButton::new("look", "look again")
                        .flat()
                        .disabled(matches!(self.scan, Job::Running))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.look_for_backup(true, cx);
                            cx.notify();
                        }))
                });
                (self.restore_step(&errors, cx), Some(self.nav(again, cx)))
            }
            Step::Attic => (self.attic(&errors), Some(self.nav(None, cx))),
            Step::Updates => {
                let test = InkButton::new("send-test", "send a test")
                    .flat()
                    .disabled(matches!(self.discord_test, Job::Running))
                    .on_click(cx.listener(|this, _, _, cx| this.test_discord(cx)));
                (self.updates(&errors, cx), Some(self.nav(Some(test), cx)))
            }
            Step::Access => (self.access(&errors, cx), Some(self.nav(None, cx))),
            Step::Review => (self.review(cx), Some(self.nav(None, cx))),
            Step::Install => self.install_step(cx),
            Step::Done => {
                let (b, n) = self.done(cx);
                (b, Some(n))
            }
        };

        let mut frame = Frame::new()
            .prompt(PromptLine::shell("~/setup", step.name()))
            .flex_1()
            .min_w_0()
            .child(
                Scroll::new(("step", step.index()))
                    .flex_1()
                    .min_h_0()
                    .children(body),
            );
        if let Some(b) = buttons {
            frame = frame.child(div().pt(px(8.)).child(b));
        }
        frame = match step {
            Step::Welcome => frame.foot(hint("enter", "begin")),
            Step::Install if self.install.running => frame.foot(caption(
                "this takes a few minutes, mostly copying the system",
            )),
            Step::Install => frame.foot(hint("tab", "next")).foot(hint("enter", "press")),
            Step::Done => frame.foot(hint("tab", "next")).foot(hint("enter", "press")),
            _ => frame
                .foot(hint("tab", "next field"))
                .foot(hint("enter", "continue"))
                .foot(hint("esc", "back")),
        };
        frame = frame.foot_right(format!("{} / {}", step.index() + 1, Step::ALL.len()));

        let rail = Frame::new()
            .label("setup")
            .w(px(260.))
            .flex_none()
            .padding(px(4.))
            .child(
                Stepper::new("steps", Step::ALL.map(Step::name))
                    .current(step.index())
                    .numbered(false)
                    .on_select(
                        cx.listener(|this, ix: &usize, window, cx| this.jump(*ix, window, cx)),
                    ),
            );

        let narrator = self.narrator();
        root(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                // Enter goes on when nothing else has the focus (a field or a button takes
                // its own Enter).
                if e.keystroke.key == "escape" && !this.confirm {
                    this.back(window, cx);
                } else if e.keystroke.key == "enter"
                    && this.step <= Step::Review
                    && !this.confirm
                    && this.focus.is_focused(window)
                {
                    this.next(window, cx);
                }
            }))
            .child(Blobs::new())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .pt(px(24.))
                    .px(px(24.))
                    .pb(px(24.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_end()
                            .gap(px(24.))
                            .pl(px(8.))
                            .child(DisplayTitle::new("attic").size(96.))
                            .child(
                                div()
                                    .mb(px(12.))
                                    .px(px(8.))
                                    .bg(Ink::Base.color())
                                    .ink(Ink::Rose)
                                    .child(narrator),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_h_0()
                            .gap(px(24.))
                            .child(rail)
                            .child(frame),
                    ),
            )
            .when(self.confirm, |this| this.child(self.confirm_modal(cx)))
    }
}
