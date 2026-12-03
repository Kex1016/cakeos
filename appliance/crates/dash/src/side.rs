//! The column beside every page: the update, if there is one, and what happened at this
//! console since it was unlocked.

use haiiro_gpui::{
    CodeBlock, Frame, HaiiroStyled, Ink, InkButton, KeyValueSheet, button_row,
    gpui::{AnyElement, Context, div, prelude::*, px},
    narration, seg,
};

use crate::app::{Dash, Page};
use crate::fmt;
use crate::modal::UpdateKind;
use cakeos_attic_ctl::protocol::Mode;

impl Dash {
    pub fn side_column(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .w(px(380.))
            .flex_none()
            .gap(px(24.))
            .child(self.update_widget(cx))
            .child(self.activity())
            .into_any_element()
    }

    fn update_widget(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = fmt::now();
        match &self.update.available {
            Some(m) => {
                Frame::new()
                    .gold()
                    .label("updates")
                    .widget()
                    .child(narration("A new appliance build is ready.").px_0())
                    .child(
                        KeyValueSheet::new()
                            .row("running", self.running_version())
                            .row(
                                "ready",
                                div()
                                    .ink(Ink::Gold)
                                    .child(fmt::system_version(&m.store_path)),
                            )
                            .row("built", fmt::date(&m.date)),
                    )
                    .when(m.kernel_changed, |f| {
                        f.child(div().ink(Ink::Gold).child("New kernel: it needs a reboot."))
                    })
                    .child(
                        button_row()
                            .px_0()
                            .child(
                                InkButton::new("w-apply", "apply now")
                                    .gold()
                                    .disabled(self.busy.is_some())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_update(UpdateKind::Apply(Mode::Auto), cx)
                                    })),
                            )
                            .child(InkButton::new("w-look", "what changed").muted().on_click(
                                cx.listener(|this, _, _, cx| this.go(Page::Updates, cx)),
                            )),
                    )
                    .into_any_element()
            }
            None => Frame::new()
                .label("updates")
                .widget()
                .child(
                    KeyValueSheet::new()
                        .row("running", self.running_version())
                        .row(
                            "checked",
                            match &self.update.last_error {
                                Some(_) => div().ink(Ink::Love).child("failed"),
                                None => div().child(fmt::ago(self.update.last_check_at, now)),
                            },
                        ),
                )
                .child(
                    narration(if self.update.last_error.is_some() {
                        "The last check did not get through."
                    } else {
                        "This is the newest build."
                    })
                    .px_0(),
                )
                .into_any_element(),
        }
    }

    fn activity(&self) -> AnyElement {
        let lines = self.log.iter().rev().take(24).collect::<Vec<_>>();
        let mut block = CodeBlock::new();
        if lines.is_empty() {
            block = block.line([seg("nothing yet", Ink::Muted)]);
        }
        for line in lines.into_iter().rev() {
            let time = fmt::date_time(line.at);
            // today's lines by the time, older ones by the date
            let stamp = if time[..10] == fmt::date_time(fmt::now())[..10] {
                time[11..].to_string()
            } else {
                time[5..10].to_string()
            };
            block = block.line([
                seg(format!("{stamp} "), Ink::Muted),
                seg(line.text.clone(), line.ink),
            ]);
        }
        Frame::new()
            .label("tail ~/attic/console")
            .flex_1()
            .min_h_0()
            .child(div().overflow_hidden().child(block))
            .into_any_element()
    }
}
