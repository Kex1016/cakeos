//! Updates: the build that runs, the one that is ready, what changed, and the generations
//! to go back to. Applying is always a button here (or SSH); the timer only checks.

use cakeos_attic_ctl::protocol::{Call, Mode};
use cakeos_attic_update::state::State as UpdateState;
use haiiro_gpui::{
    HaiiroStyled, Ink, InkButton, KeyValueSheet, ListRow, Scroll, Status, StatusBadge, button_row,
    caption,
    gpui::{AnyElement, Context, SharedString, div, prelude::*, px},
    heading, list, narration, rich, seg,
};

use crate::app::Dash;
use crate::fmt;
use crate::modal::UpdateKind;
use crate::pages::status::loading_or_error;

impl Dash {
    pub fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        cx.notify();
        self.ask(
            Call::UpdateCheck,
            cx,
            |this, answer: Result<UpdateState, _>, cx| {
                this.checking = false;
                match answer {
                    Ok(state) => {
                        let found = state.available.is_some();
                        this.update = state;
                        match (found, &this.update.last_error) {
                            (_, Some(e)) => {
                                let e = e.clone();
                                this.toast(Ink::Love, "updates", "The check failed.", Some(e))
                            }
                            (true, None) => {
                                this.toast(Ink::Gold, "updates", "A new build is ready.", None)
                            }
                            (false, None) => {
                                this.note(Ink::Foam, "checked: this is the newest build.")
                            }
                        }
                    }
                    Err(e) => {
                        this.toast(Ink::Love, "updates", "The check failed.", Some(e.message()))
                    }
                }
                this.refresh_update(cx);
            },
        );
    }

    fn test_discord(&mut self, cx: &mut Context<Self>) {
        self.busy = Some("discord");
        cx.notify();
        self.ask(
            Call::UpdateTestDiscord,
            cx,
            |this, answer: Result<cakeos_attic_ctl::protocol::Done, _>, _| {
                this.busy = None;
                match answer {
                    Ok(_) => this.toast(Ink::Foam, "discord", "The test message went out.", None),
                    Err(e) => this.toast(
                        Ink::Love,
                        "discord",
                        "Discord did not take it.",
                        Some(e.message()),
                    ),
                }
            },
        );
    }

    pub fn page_updates(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = fmt::now();
        let u = &self.update;
        let checked = match &u.last_error {
            Some(_) => format!("{} (failed)", fmt::ago(u.last_check_at, now)),
            None => fmt::ago(u.last_check_at, now),
        };
        let mut top = div().flex().flex_col();
        match &u.available {
            Some(m) => {
                let short = fmt::short_rev(&m.rev).to_string();
                top = top
                    .child(div().flex().px(px(8.)).pb(px(12.)).child(StatusBadge::new(
                        Status::Warn,
                        if m.kernel_changed {
                            "update ready · needs a reboot"
                        } else {
                            "update ready"
                        },
                    )))
                    .child(
                        div().px(px(8.)).child(
                            KeyValueSheet::new()
                                .row("running", self.running_version())
                                .row(
                                    "ready",
                                    div()
                                        .ink(Ink::Gold)
                                        .child(fmt::system_version(&m.store_path)),
                                )
                                .row(
                                    "built",
                                    format!("{} from cakeos {short}", fmt::date(&m.date)),
                                )
                                .row("checked", checked.clone()),
                        ),
                    )
                    .child(heading(format!(
                        "what changed ({})",
                        m.changed_packages.len()
                    )))
                    .child(
                        Scroll::new("changes")
                            .max_h(px(170.))
                            .child(list().children(m.changed_packages.iter().enumerate().map(
                                |(i, p)| {
                                    let (marker, ink) = match (&p.old, &p.new) {
                                        (None, Some(_)) => ("+", Ink::Foam),
                                        (Some(_), None) => ("-", Ink::Love),
                                        _ => ("~", Ink::Gold),
                                    };
                                    let meta = match (&p.old, &p.new) {
                                        (Some(o), Some(n)) => format!("{o} → {n}"),
                                        (None, Some(n)) => format!("new, {n}"),
                                        (Some(o), None) => format!("removed, was {o}"),
                                        (None, None) => String::new(),
                                    };
                                    ListRow::new(
                                        SharedString::from(format!("chg-{i}")),
                                        p.name.clone(),
                                    )
                                    .marker(marker, ink)
                                    .meta(meta)
                                    .tab_stop(false)
                                },
                            ))),
                    )
                    .when(m.changed_packages.is_empty(), |d| {
                        d.child(narration(
                            "The build changed no package versions (configuration only).",
                        ))
                    })
                    .when_some(m.commit_url.clone(), |d, url| {
                        d.child(
                            div()
                                .px(px(8.))
                                .pt(px(8.))
                                .child(rich([seg("commit ", Ink::Muted), seg(url, Ink::Iris)])),
                        )
                    })
                    .child(
                        button_row()
                            .child(
                                InkButton::new("up-apply", "apply now")
                                    .gold()
                                    .disabled(self.busy.is_some())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_update(UpdateKind::Apply(Mode::Auto), cx)
                                    })),
                            )
                            .child(
                                InkButton::new("up-boot", "apply at next reboot")
                                    .muted()
                                    .disabled(self.busy.is_some())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_update(UpdateKind::Apply(Mode::Boot), cx)
                                    })),
                            )
                            .child(div().flex_1())
                            .child(self.check_button(cx)),
                    );
            }
            None => {
                top = top
                    .child(
                        div()
                            .flex()
                            .px(px(8.))
                            .pb(px(12.))
                            .child(match &u.last_error {
                                Some(_) => StatusBadge::new(Status::Bad, "the last check failed"),
                                None => StatusBadge::new(Status::Ok, "up to date"),
                            }),
                    )
                    .child(
                        div().px(px(8.)).child(
                            KeyValueSheet::new()
                                .row("running", self.running_version())
                                .row("checked", checked.clone()),
                        ),
                    )
                    .when_some(u.last_error.clone(), |d, e| {
                        d.child(narration(e).ink(Ink::Love))
                    })
                    .child(button_row().child(self.check_button(cx)));
            }
        }

        let gens: AnyElement = match &self.generations.value {
            None => loading_or_error(
                self.generations.loading,
                self.generations.error.as_deref(),
                "Reading the generations…",
            ),
            Some(g) => list()
                .children(g.generations.iter().take(4).map(|g| {
                    let mut words = Vec::new();
                    if g.current {
                        words.push("running");
                    }
                    if g.booted && !g.current {
                        words.push("booted");
                    }
                    if g.default && !g.current {
                        words.push("next boot");
                    }
                    ListRow::new(
                        SharedString::from(format!("gen-{}", g.number)),
                        format!("#{} {}", g.number, fmt::system_version(&g.store_path)),
                    )
                    .label_ink(if g.current { Ink::Foam } else { Ink::Text })
                    .meta(words.join(", "))
                    .tab_stop(false)
                }))
                .into_any_element(),
        };
        let can_roll_back = self
            .generations
            .value
            .as_ref()
            .is_some_and(|g| g.generations.iter().any(|g| !g.current));

        let last = u.last_action.as_ref().map(|a| {
            let what = if a.kind == "rollback" {
                "rollback"
            } else {
                "update"
            };
            match (&a.error, &a.warning) {
                (Some(e), _) => (
                    format!(
                        "last {what} failed {}: {}",
                        fmt::ago(a.at, now),
                        e.lines().next().unwrap_or("")
                    ),
                    Ink::Love,
                ),
                (None, Some(w)) => (
                    format!(
                        "last {what}: {} to {}, with warnings: {}",
                        fmt::ago(a.at, now),
                        fmt::system_version(&a.store_path),
                        // switch-to-configuration names what failed in a "warning:" line
                        w.lines()
                            .find(|l| l.starts_with("warning:"))
                            .or_else(|| w.lines().find(|l| l.starts_with("Failed")))
                            .unwrap_or("see the updater's log")
                    ),
                    Ink::Gold,
                ),
                (None, None) => (
                    format!(
                        "last {what}: {} to {}{}",
                        fmt::ago(a.at, now),
                        fmt::system_version(&a.store_path),
                        if a.reboot_pending {
                            ", waiting for a reboot"
                        } else {
                            ""
                        }
                    ),
                    Ink::Subtle,
                ),
            }
        });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(heading("this appliance").first())
            .child(top)
            .child(heading("generations"))
            .child(gens)
            .when_some(last, |d, (last, ink)| {
                d.child(div().px(px(8.)).pt(px(4.)).child(caption(last).ink(ink)))
            })
            .child(div().flex_1())
            .child(
                button_row()
                    .child(
                        InkButton::new("up-rollback", "roll back…")
                            .muted()
                            .disabled(!can_roll_back || self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_update(UpdateKind::Rollback, cx)
                            })),
                    )
                    .child(
                        InkButton::new(
                            "up-discord",
                            if self.busy == Some("discord") {
                                "sending…"
                            } else {
                                "test discord"
                            },
                        )
                        .flat()
                        .disabled(self.busy.is_some() || !self.form.secrets.discord_webhook_url)
                        .tooltip("Posts a test message to the saved webhook.")
                        .on_click(cx.listener(|this, _, _, cx| this.test_discord(cx))),
                    )
                    .child(div().flex_1())
                    .child(caption(format!(
                        "checks every {} h · alerts on discord{}",
                        self.form.base.updates.check_interval_hours,
                        if self.form.secrets.discord_webhook_url {
                            ""
                        } else {
                            " (no webhook)"
                        }
                    ))),
            )
            .into_any_element()
    }

    fn check_button(&self, cx: &mut Context<Self>) -> InkButton {
        InkButton::new(
            "up-check",
            if self.checking {
                "checking…"
            } else {
                "check now"
            },
        )
        .flat()
        .disabled(self.checking)
        .on_click(cx.listener(|this, _, _, cx| this.check_updates(cx)))
    }
}
