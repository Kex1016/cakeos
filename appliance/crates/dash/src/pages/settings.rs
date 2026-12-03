//! Settings: every value setup asked for, in seven sections, applied together. Apply
//! validates, saves, re-renders and restarts only what changed (ctl does that); "check" is the
//! same call as a dry run.

use cakeos_attic_ctl::{
    error::ErrorCode,
    protocol::{
        Applied, Call, Done, PinChange, SecretsPatch, SettingsApply, StorageTest, StorageTestArgs,
    },
};
use cakeos_attic_settings::{NetworkMode, Storage};
use haiiro_gpui::{
    BoxField, HaiiroStyled, Ink, InkButton, ListRow, PromptField, Segmented, Select, SelectOption,
    SettingRow, Status, StatusBadge, TextInput, Toggle, button_row, caption,
    gpui::{AnyElement, Context, Entity, Focusable as _, SharedString, div, prelude::*, px},
    heading, list, narration,
};

use crate::app::Dash;
use crate::form::{SECTIONS, region_choices, section_of};

impl Dash {
    pub fn apply_settings(&mut self, dry_run: bool, cx: &mut Context<Self>) {
        if self.applying {
            return;
        }
        let (settings, secrets) = match self.form.collect(cx) {
            Ok(v) => v,
            Err(bad) => {
                self.form.set_errors(&bad);
                self.section = section_of(&bad[0].field);
                cx.notify();
                return;
            }
        };
        self.applying = true;
        cx.notify();
        self.ask(
            Call::SettingsApply(Box::new(SettingsApply {
                settings: settings.clone(),
                secrets,
                dry_run,
            })),
            cx,
            move |this, answer: Result<Applied, _>, cx| {
                this.applying = false;
                match answer {
                    Ok(applied) => {
                        this.form.errors.clear();
                        let restarted = if applied.restarted.is_empty() {
                            "nothing".to_string()
                        } else {
                            applied
                                .restarted
                                .iter()
                                .map(|u| u.trim_end_matches(".service"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        };
                        if applied.changed.is_empty() {
                            this.toast(Ink::Text, "settings", "Nothing changed.", None);
                        } else if dry_run {
                            this.toast(
                                Ink::Gold,
                                "settings",
                                "All fine. Applying would restart:",
                                Some(restarted),
                            );
                        } else {
                            this.idle_minutes = settings.ui.idle_lock_minutes.max(1);
                            this.toast(
                                Ink::Foam,
                                "settings",
                                "Applied.",
                                Some(format!("restarted: {restarted}")),
                            );
                            this.load_settings(cx);
                            this.refresh_status(cx);
                        }
                    }
                    Err(e) if e.code() == Some(ErrorCode::Validation) => {
                        let fields = e.ctl().map(|c| c.fields.clone()).unwrap_or_default();
                        this.form.set_errors(&fields);
                        if let Some(first) = fields.first() {
                            this.section = section_of(&first.field);
                        }
                        this.toast(
                            Ink::Love,
                            "settings",
                            format!("{} settings need fixing.", fields.len().max(1)),
                            None,
                        );
                    }
                    Err(e) => this.toast(Ink::Love, "settings", "Not applied.", Some(e.message())),
                }
            },
        );
    }

    fn revert_settings(&mut self, cx: &mut Context<Self>) {
        self.form.storage_test = None;
        self.load_settings(cx);
    }

    fn test_storage(&mut self, cx: &mut Context<Self>) {
        let text = |i: &Entity<TextInput>| i.read(cx).text().trim().to_string();
        let storage = Storage {
            endpoint: text(&self.form.endpoint),
            region: text(&self.form.s3_region),
            bucket: text(&self.form.bucket),
        };
        let typed = |i: &Entity<TextInput>| Some(text(i)).filter(|t| !t.is_empty());
        let secrets = SecretsPatch {
            s3_access_key_id: typed(&self.form.access_key),
            s3_secret_access_key: typed(&self.form.secret_key),
            discord_webhook_url: None,
        };
        self.form.testing_storage = true;
        self.form.storage_test = None;
        cx.notify();
        self.ask(
            Call::StorageTest(StorageTestArgs {
                storage: Some(storage),
                secrets,
            }),
            cx,
            |this, answer: Result<StorageTest, _>, _| {
                this.form.testing_storage = false;
                this.form.storage_test = Some(match answer {
                    Ok(t) => (t.ok, t.message),
                    Err(e) => (false, e.message()),
                });
            },
        );
    }

    fn change_pin(&mut self, cx: &mut Context<Self>) {
        let read = |i: &Entity<TextInput>| i.read(cx).text().to_string();
        let (current, new, again) = (
            read(&self.form.pin_current),
            read(&self.form.pin_new),
            read(&self.form.pin_again),
        );
        let problem = if current.is_empty() {
            Some("Type the current PIN.".to_string())
        } else if new != again {
            Some("The new PIN and its repeat differ.".to_string())
        } else {
            cakeos_attic_settings::pin::check_format(&new).err()
        };
        if let Some(p) = problem {
            self.form.pin_error = Some(p);
            cx.notify();
            return;
        }
        self.form.pin_error = None;
        self.busy = Some("pin");
        cx.notify();
        self.ask(
            Call::PinChange(PinChange { current, new }),
            cx,
            |this, answer: Result<Done, _>, cx| {
                this.busy = None;
                match answer {
                    Ok(_) => {
                        for i in [
                            &this.form.pin_current,
                            &this.form.pin_new,
                            &this.form.pin_again,
                        ] {
                            i.update(cx, |i, cx| i.clear(cx));
                        }
                        this.toast(Ink::Foam, "pin", "The PIN is changed.", None);
                    }
                    Err(e) => {
                        this.form.pin_error = Some(
                            e.ctl()
                                .and_then(|c| c.fields.first())
                                .map(|f| f.message.clone())
                                .unwrap_or_else(|| e.message()),
                        )
                    }
                }
            },
        );
    }

    pub fn page_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.form.loaded {
            return narration("Reading the settings…").into_any_element();
        }
        let counts = self.form.errors_per_section();
        let nav = list()
            .w(px(230.))
            .flex_none()
            .children(SECTIONS.iter().enumerate().map(|(i, (name, what))| {
                let row = ListRow::new(SharedString::from(format!("sec-{i}")), *name)
                    .selected(self.section == i)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.section = i;
                        // The clicked row keeps focus otherwise, and the page's keys
                        // (alt+1..6) stop once it is gone.
                        this.pending_focus = Some(this.focus.clone());
                        cx.notify();
                    }));
                if counts[i] > 0 {
                    row.meta(format!("{} to fix", counts[i]))
                        .marker("!", Ink::Love)
                } else {
                    row.meta(*what)
                }
            }));
        let fields = match self.section {
            0 => self.sec_machine(cx),
            1 => self.sec_access(cx),
            2 => self.sec_storage(cx),
            3 => self.sec_attic(),
            4 => self.sec_backups(cx),
            5 => self.sec_updates(cx),
            _ => self.sec_console(cx),
        };
        let dirty = self.form.is_dirty(cx);
        self.dirty_shown.set(dirty);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .gap(px(16.))
                    .child(nav)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(heading(SECTIONS[self.section].0).first())
                            .child(fields),
                    ),
            )
            .child(
                button_row()
                    .child(
                        InkButton::new(
                            "set-apply",
                            if self.applying {
                                "applying…"
                            } else {
                                "apply"
                            },
                        )
                        .gold()
                        .disabled(self.applying || !dirty)
                        .on_click(cx.listener(|this, _, _, cx| this.apply_settings(false, cx))),
                    )
                    .child(
                        InkButton::new("set-check", "check")
                            .flat()
                            .disabled(self.applying)
                            .tooltip("Validate and show what would restart, without saving.")
                            .on_click(cx.listener(|this, _, _, cx| this.apply_settings(true, cx))),
                    )
                    .child(
                        InkButton::new("set-revert", "revert")
                            .muted()
                            .disabled(self.applying || !dirty)
                            .on_click(cx.listener(|this, _, _, cx| this.revert_settings(cx))),
                    )
                    .child(div().flex_1())
                    .child(if dirty {
                        StatusBadge::new(Status::Warn, "not applied")
                    } else {
                        StatusBadge::new(Status::Ok, "saved")
                    }),
            )
            .into_any_element()
    }

    fn prompt(
        &self,
        input: &Entity<TextInput>,
        label: &str,
        field: &str,
        cells: usize,
    ) -> PromptField {
        PromptField::new(input)
            .label(label.to_string())
            .prompt_cells(cells)
            .error(self.form.error_under(field))
    }

    fn number_row(
        &self,
        name: &str,
        description: &str,
        input: &Entity<TextInput>,
        field: &str,
    ) -> SettingRow {
        SettingRow::new(name.to_string())
            .description(description.to_string())
            .control(BoxField::new(input).num().error(self.form.error(field)))
    }

    fn sec_machine(&self, cx: &mut Context<Self>) -> AnyElement {
        let cells = PromptField::natural_prompt_cells("attic", "interface");
        let f = &self.form;
        let is_static = f.net_mode == NetworkMode::Static;
        div()
            .flex()
            .flex_col()
            .child(
                self.prompt(&f.hostname, "host name", "hostname", cells)
                    .hint("One word: letters, digits and dashes."),
            )
            .child(
                SettingRow::new("address")
                    .description("DHCP for most; a fixed address if the proxy points at one.")
                    .control(
                        Segmented::new("net-mode", ["dhcp", "static"])
                            .selected(usize::from(is_static))
                            .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                this.form.net_mode = if *ix == 1 {
                                    NetworkMode::Static
                                } else {
                                    NetworkMode::Dhcp
                                };
                                cx.notify();
                            })),
                    ),
            )
            .child(
                self.prompt(&f.interface, "interface", "network.interface", cells)
                    .hint("Empty: every Ethernet link (the VM has one)."),
            )
            .when(is_static, |d| {
                d.child(self.prompt(&f.address, "address", "network.address", cells))
                    .child(
                        self.prompt(&f.prefix, "prefix", "network.prefix", cells)
                            .hint("24 for 255.255.255.0."),
                    )
                    .child(self.prompt(&f.gateway, "gateway", "network.gateway", cells))
                    .child(
                        self.prompt(&f.dns, "dns", "network.dns", cells)
                            .hint("One or more, with commas between."),
                    )
            })
            .into_any_element()
    }

    fn sec_access(&self, cx: &mut Context<Self>) -> AnyElement {
        let f = &self.form;
        let cells = PromptField::natural_prompt_cells("attic", "repeat");
        let keys = f.ssh_keys.iter().enumerate().map(|(i, input)| {
            PromptField::new(input)
                .label(format!("key {}", i + 1))
                .prompt_cells(PromptField::natural_prompt_cells("attic", "key 1"))
                .error(self.form.error(&format!("ssh.authorized_keys[{i}]")))
        });
        div()
            .flex()
            .flex_col()
            .child(narration(
                "Who may log in as root over SSH: one public key per line. There are no \
                 passwords, so with no key only this console is left.",
            ))
            .children(keys)
            .when_some(self.form.error("ssh.authorized_keys"), |d, e| {
                d.child(div().px(px(8.)).child(caption(e).ink(Ink::Love)))
            })
            .child(
                button_row().child(InkButton::new("ssh-add", "add a key").flat().on_click(
                    cx.listener(|this, _, _, cx| {
                        this.form.add_ssh_key(cx);
                        if let Some(input) = this.form.ssh_keys.last().cloned() {
                            this.watch(&input, cx);
                            this.pending_focus = Some(input.read(cx).focus_handle(cx));
                        }
                        cx.notify();
                    }),
                )),
            )
            .child(heading("dashboard pin"))
            .child(self.prompt(&f.pin_current, "current", "pin", cells))
            .child(
                self.prompt(&f.pin_new, "new", "new", cells)
                    .hint("6 digits or more."),
            )
            .child(
                PromptField::new(&f.pin_again)
                    .label("repeat")
                    .prompt_cells(cells)
                    .error(f.pin_error.clone()),
            )
            .child(
                button_row().child(
                    InkButton::new(
                        "pin-change",
                        if self.busy == Some("pin") {
                            "changing…"
                        } else {
                            "change the pin"
                        },
                    )
                    .gold()
                    .disabled(self.busy.is_some())
                    .on_click(cx.listener(|this, _, _, cx| this.change_pin(cx))),
                ),
            )
            .into_any_element()
    }

    fn sec_storage(&self, cx: &mut Context<Self>) -> AnyElement {
        let f = &self.form;
        let cells = PromptField::natural_prompt_cells("attic", "secret key");
        let saved = |set: bool| {
            if set {
                "saved; type to replace"
            } else {
                "not set"
            }
        };
        let regions = region_choices()
            .into_iter()
            .map(|(id, label)| SelectOption::new(id).meta(label));
        div()
            .flex()
            .flex_col()
            .child(
                SettingRow::new("provider")
                    .description("A Hetzner location fills in the endpoint and region.")
                    .control(
                        Select::new("s3-region", regions)
                            .selected(Some(f.region))
                            .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                this.form.pick_region(*ix, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(self.prompt(&f.endpoint, "endpoint", "storage.endpoint", cells))
            .child(self.prompt(&f.s3_region, "region", "storage.region", cells))
            .child(
                self.prompt(&f.bucket, "bucket", "storage.bucket", cells)
                    .hint("3 to 63 characters: lowercase letters, digits, dashes."),
            )
            .child(
                self.prompt(
                    &f.access_key,
                    "access key",
                    "secrets.s3_access_key_id",
                    cells,
                )
                .hint(saved(f.secrets.s3_access_key_id)),
            )
            .child(
                self.prompt(
                    &f.secret_key,
                    "secret key",
                    "secrets.s3_secret_access_key",
                    cells,
                )
                .hint(saved(f.secrets.s3_secret_access_key)),
            )
            .child(
                button_row()
                    .child(
                        InkButton::new(
                            "s3-test",
                            if f.testing_storage {
                                "asking the bucket…"
                            } else {
                                "test the bucket"
                            },
                        )
                        .flat()
                        .disabled(f.testing_storage)
                        .on_click(cx.listener(|this, _, _, cx| this.test_storage(cx))),
                    )
                    .when_some(f.storage_test.clone(), |row, (ok, message)| {
                        row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .ink(if ok { Ink::Foam } else { Ink::Love })
                                .child(message),
                        )
                    }),
            )
            .into_any_element()
    }

    fn sec_attic(&self) -> AnyElement {
        let f = &self.form;
        let cells = PromptField::natural_prompt_cells("attic", "public url");
        div()
            .flex()
            .flex_col()
            .child(
                self.prompt(&f.public_url, "public url", "attic.public_url", cells)
                    .hint("Where clients reach the cache, through the proxy."),
            )
            .child(
                self.prompt(&f.cache_name, "cache", "attic.cache_name", cells)
                    .hint("Fixed once the cache exists: CI pushes here. Re-run setup for a new cache."),
            )
            .child(
                self.prompt(&f.allowed_proxy, "proxy", "attic.allowed_proxy", cells)
                    .hint("The only address (or network) let through to the port below."),
            )
            .child(self.number_row(
                "port",
                "atticd listens here, behind the proxy. 1024 or higher.",
                &f.port,
                "attic.listen_port",
            ))
            .child(self.number_row(
                "keep paths for",
                "Days since a path was last fetched before it is deleted. 0 keeps everything.",
                &f.retention,
                "attic.retention_days",
            ))
            .into_any_element()
    }

    fn sec_backups(&self, cx: &mut Context<Self>) -> AnyElement {
        let f = &self.form;
        let cells = PromptField::natural_prompt_cells("attic", "path");
        div()
            .flex()
            .flex_col()
            .child(
                SettingRow::new("litestream")
                    .description(
                        "Copies atticd's database (and the cache's signing key) to the bucket \
                         as it changes. Without it a lost disk means a new key everywhere.",
                    )
                    .control(
                        Toggle::new("litestream", f.litestream).on_change(cx.listener(
                            |this, on: &bool, _, cx| {
                                this.form.litestream = *on;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(
                self.prompt(&f.backup_prefix, "path", "backup.prefix", cells)
                    .hint("Inside the bucket, as it is: nothing is added to it."),
            )
            .into_any_element()
    }

    fn sec_updates(&self, cx: &mut Context<Self>) -> AnyElement {
        let f = &self.form;
        let cells = PromptField::natural_prompt_cells("attic", "manifest");
        let webhook_hint = match (f.secrets.discord_webhook_url, f.forget_webhook) {
            (_, true) => "removed on apply",
            (true, false) => "saved; type to replace",
            (false, false) => "not set: no alerts",
        };
        div()
            .flex()
            .flex_col()
            .child(
                self.prompt(&f.manifest_url, "manifest", "updates.manifest_url", cells)
                    .hint("appliance.json, published by CI with every build."),
            )
            .child(
                self.prompt(&f.webhook, "discord", "secrets.discord_webhook_url", cells)
                    .hint(webhook_hint),
            )
            .when(f.secrets.discord_webhook_url, |d| {
                d.child(
                    button_row().child(
                        InkButton::new(
                            "hook-forget",
                            if f.forget_webhook {
                                "keep the webhook"
                            } else {
                                "remove the webhook"
                            },
                        )
                        .flat()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.form.forget_webhook = !this.form.forget_webhook;
                            cx.notify();
                        })),
                    ),
                )
            })
            .child(self.number_row(
                "check every",
                "Hours between checks. Nothing is ever applied by itself.",
                &f.check_hours,
                "updates.check_interval_hours",
            ))
            .child(self.number_row(
                "remind after",
                "Days an update may wait before Discord hears about it again. 0: never.",
                &f.reminder_days,
                "updates.reminder_after_days",
            ))
            .into_any_element()
    }

    fn sec_console(&self, cx: &mut Context<Self>) -> AnyElement {
        let f = &self.form;
        div()
            .flex()
            .flex_col()
            .child(self.number_row(
                "lock after",
                "Idle minutes before this screen asks for the PIN again.",
                &f.idle_minutes,
                "ui.idle_lock_minutes",
            ))
            .child(
                SettingRow::new("still background")
                    .description("The blobs never move: the VM draws on its CPU.")
                    .control(
                        Toggle::new("still", f.reduced_motion).on_change(cx.listener(
                            |this, on: &bool, _, cx| {
                                this.form.reduced_motion = *on;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .into_any_element()
    }
}
