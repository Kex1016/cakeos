//! Backups: Litestream's copy of atticd's database in the bucket, and putting it back.

use haiiro_gpui::{
    HaiiroStyled, Ink, InkButton, KeyValueSheet, SettingRow, Status, StatusBadge, button_row,
    caption,
    gpui::{AnyElement, Context, div, prelude::*, px},
    heading, narration,
};

use crate::app::{Dash, Page};
use crate::fmt;
use crate::pages::status::{loading_or_error, unit_badge};

impl Dash {
    pub fn page_backups(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = fmt::now();
        let body: AnyElement = match &self.backup.value {
            None => loading_or_error(
                self.backup.loading,
                self.backup.error.as_deref(),
                "Asking the bucket how far the backup is… (this talks to the bucket, so it can take a few seconds)",
            ),
            Some(b) if !b.enabled => div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .px(px(8.))
                        .child(StatusBadge::new(Status::Off, "backups are off")),
                )
                .child(narration(
                    "Litestream is turned off, so the database (and with it the cache's signing \
                     key) lives only on this disk. Turn it on in settings, under backups.",
                ))
                .into_any_element(),
            Some(b) => {
                let in_step = b.local_txid.is_some() && b.local_txid == b.remote_txid;
                let verdict = if b.remote_error.is_some() {
                    StatusBadge::new(Status::Bad, "bucket unreadable")
                } else if b.unit.as_ref().is_some_and(|u| u.active != "active") {
                    StatusBadge::new(Status::Bad, "litestream stopped")
                } else if in_step {
                    StatusBadge::new(Status::Ok, "up to date")
                } else {
                    StatusBadge::new(Status::Busy, "catching up")
                };
                let txid = |t: &Option<String>| t.clone().unwrap_or_else(|| "—".into());
                let mut sheet = KeyValueSheet::new()
                    .row(
                        "litestream",
                        match &b.unit {
                            Some(u) => div().child(unit_badge(u)),
                            None => div().ink(Ink::InkMuted).child("not running"),
                        },
                    )
                    .row(
                        "database",
                        div()
                            .ink(match b.local_status.as_deref() {
                                Some("ok") => Ink::Foam,
                                Some(_) => Ink::Gold,
                                None => Ink::InkMuted,
                            })
                            .child(b.local_status.clone().unwrap_or_else(|| "unknown".into())),
                    )
                    .row(
                        "on this disk",
                        div().ink(Ink::Iris).child(txid(&b.local_txid)),
                    )
                    .row(
                        "in the bucket",
                        div()
                            .ink(if in_step { Ink::Iris } else { Ink::Gold })
                            .child(txid(&b.remote_txid)),
                    )
                    .row(
                        "last upload",
                        div().child(
                            b.remote_latest
                                .as_deref()
                                .map(|t| fmt::ago_rfc3339(t, now))
                                .unwrap_or_else(|| "never".into()),
                        ),
                    );
                if let Some(e) = &b.remote_error {
                    sheet = sheet.row("bucket", div().ink(Ink::Love).child(e.clone()));
                }
                div()
                    .flex()
                    .flex_col()
                    .child(div().flex().px(px(8.)).pb(px(12.)).child(verdict))
                    .child(div().px(px(8.)).child(sheet))
                    .child(div().px(px(8.)).pt(px(8.)).child(caption(
                        "The last upload grows while nothing is pushed; matching positions are what count.",
                    )))
                    .into_any_element()
            }
        };
        let bucket = &self.form.base.storage;
        let replica = format!(
            "s3://{}/{}",
            if bucket.bucket.is_empty() {
                "…"
            } else {
                &bucket.bucket
            },
            self.form.base.backup.prefix
        );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(heading("litestream").first())
            .child(body)
            .child(
                button_row().child(
                    InkButton::new(
                        "bk-refresh",
                        if self.backup.loading {
                            "asking the bucket…"
                        } else {
                            "check again"
                        },
                    )
                    .flat()
                    .disabled(self.backup.loading)
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_backup(cx))),
                ),
            )
            .child(heading("where"))
            .child(
                div().px(px(8.)).child(
                    KeyValueSheet::new()
                        .row("replica", div().ink(Ink::Iris).child(replica))
                        .row("endpoint", div().child(bucket.endpoint.clone())),
                ),
            )
            .child(heading("restore"))
            .child(
                SettingRow::new("restore from the bucket")
                    .description(
                        "Replaces the database with the newest backup: for a damaged disk or a \
                         reinstall. Asks for the cache name first.",
                    )
                    .control(
                        InkButton::new("bk-restore", "restore…")
                            .love()
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.open_restore(cx))),
                    ),
            )
            .child(
                SettingRow::new("change what is backed up")
                    .description("Turning Litestream on or off and its path are settings.")
                    .control(InkButton::new("bk-settings", "settings").muted().on_click(
                        cx.listener(|this, _, _, cx| {
                            this.section = 4;
                            this.go(Page::Settings, cx);
                        }),
                    )),
            )
            .into_any_element()
    }
}
