//! Power: restart, shut down, lock. Each of the first two asks once more.

use haiiro_gpui::{
    HaiiroStyled, Ink, InkButton, SettingRow, Status, StatusBadge,
    gpui::{AnyElement, Context, div, prelude::*, px},
    heading, narration,
};

use crate::app::Dash;
use crate::fmt;

impl Dash {
    pub fn page_power(&self, cx: &mut Context<Self>) -> AnyElement {
        let reboot_needed = self.status.value.as_ref().is_some_and(|s| s.reboot_needed)
            || self
                .update
                .last_action
                .as_ref()
                .is_some_and(|a| a.reboot_pending);
        let up = self
            .status
            .value
            .as_ref()
            .map(|s| fmt::duration(s.uptime_secs))
            .unwrap_or_else(|| "…".into());
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(heading("this machine").first())
            .child(div().flex().px(px(8.)).pb(px(4.)).child(if reboot_needed {
                StatusBadge::new(Status::Warn, "a reboot is waiting")
            } else {
                StatusBadge::new(Status::Ok, format!("up {up}"))
            }))
            .when(reboot_needed, |d| {
                d.child(narration(
                    "An update was set up for the next boot, or the running kernel is older than \
                     the installed one. Restart when nothing is being pushed.",
                ).ink(Ink::Gold))
            })
            .child(
                SettingRow::new("restart")
                    .description(
                        "The cache is away for about a minute. This screen comes back locked.",
                    )
                    .control(
                        InkButton::new("pw-reboot", "restart…")
                            .gold()
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.open_power(false, cx))),
                    ),
            )
            .child(
                SettingRow::new("shut down")
                    .description("The cache stays down until the VM is started from Proxmox.")
                    .control(
                        InkButton::new("pw-off", "shut down…")
                            .love()
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.open_power(true, cx))),
                    ),
            )
            .child(heading("this console"))
            .child(
                SettingRow::new("lock now")
                    .description(format!(
                        "Back to the PIN. It also locks by itself after {} idle minutes.",
                        self.idle_minutes
                    ))
                    .control(
                        InkButton::new("pw-lock", "lock")
                            .muted()
                            .on_click(cx.listener(|this, _, _, cx| this.lock(None, cx))),
                    ),
            )
            .into_any_element()
    }
}
