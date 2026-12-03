//! The lock screen: what the console shows at every start and after the idle minutes. Also
//! the screens for "ctl is not answering" and "no PIN yet", which have nothing behind them.

use std::time::Instant;

use haiiro_gpui::{
    CodeBlock, DisplayTitle, Frame, HaiiroStyled, Ink, InkButton, PromptField, Status, StatusBadge,
    button_row, caption,
    gpui::{AnyElement, Context, div, prelude::*, px},
    hint, narration, seg,
};

use crate::app::{Dash, Screen};
use crate::fmt;

impl Dash {
    pub fn lock_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let host = self
            .status
            .value
            .as_ref()
            .map(|s| s.hostname.clone())
            .unwrap_or_else(|| "cakeos-attic".into());
        let window = match &self.screen {
            Screen::Connecting => Frame::new()
                .label("~/attic")
                .child(narration("Asking cakeos-attic-ctl how things are…")),
            Screen::Unreachable(why) => Frame::new()
                .love()
                .label("~/attic: no answer")
                .child(narration(
                    "cakeos-attic-ctl is not answering, so nothing can be changed from here. \
                     systemd starts it again by itself; this screen asks every five seconds.",
                ))
                .child(
                    div()
                        .px(px(8.))
                        .pt(px(8.))
                        .child(caption(why.clone()).ink(Ink::Love)),
                )
                .child(
                    div().px(px(8.)).pt(px(12.)).child(
                        CodeBlock::new()
                            .line([seg("# over ssh", Ink::Muted)])
                            .line([
                                seg("systemctl status ", Ink::Gold),
                                seg("cakeos-attic-ctl.socket", Ink::Iris),
                            ]),
                    ),
                )
                .foot_right(host),
            Screen::NoPin => Frame::new()
                .gold()
                .label("~/attic: no pin")
                .child(narration(
                    "No dashboard PIN has been set, so this screen cannot be unlocked. Set one \
                     over SSH; the console picks it up by itself.",
                ))
                .child(div().px(px(8.)).pt(px(12.)).child(CodeBlock::new().line([
                    seg("cakeos-attic-ctl ", Ink::Gold),
                    seg("pin reset", Ink::Iris),
                ])))
                .foot_right(host),
            Screen::Locked | Screen::Unlocked => self.pin_window(&host, cx),
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap(px(24.))
            .child(
                div()
                    .w(px(560.))
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(px(16.))
                    .child(DisplayTitle::new("attic").size(96.))
                    .child(
                        div()
                            .mb(px(12.))
                            .px(px(8.))
                            .bg(Ink::Base.color())
                            .ink(Ink::Rose)
                            .child("the cache, at the console."),
                    ),
            )
            .child(window.w(px(560.)))
            .into_any_element()
    }

    fn pin_window(&self, host: &str, cx: &mut Context<Self>) -> Frame {
        let wait = self
            .retry_at
            .map(|at| at.saturating_duration_since(Instant::now()).as_secs() + 1)
            .filter(|_| self.retry_at.is_some_and(|at| at > Instant::now()));
        let error = match (wait, &self.pin_error) {
            (Some(secs), _) => Some(format!(
                "Too many wrong PINs. The next try is checked in {}.",
                fmt::countdown(secs)
            )),
            (None, Some(e)) => Some(e.clone()),
            (None, None) => None,
        };
        let mut frame = Frame::new()
            .label_segs([seg("~/attic", Ink::Text), seg(" locked", Ink::Muted)])
            .child(narration(
                "This console runs the cache. Type the dashboard PIN chosen during setup.",
            ))
            .child(
                div().px(px(8.)).pt(px(12.)).child(
                    PromptField::new(&self.pin)
                        .user("console")
                        .label("pin")
                        .error(error)
                        .hint("Forgot it? Over SSH: cakeos-attic-ctl pin reset"),
                ),
            )
            .child(
                button_row()
                    .child(
                        InkButton::new(
                            "unlock",
                            if self.unlocking {
                                "checking…"
                            } else {
                                "unlock"
                            },
                        )
                        .gold()
                        .disabled(self.unlocking || wait.is_some())
                        .on_click(cx.listener(|this, _, _, cx| this.unlock(cx))),
                    )
                    .child(div().flex_1())
                    .when(self.backend.is_demo(), |row| {
                        row.child(StatusBadge::new(Status::Warn, "demo: pin 246810"))
                    }),
            )
            .foot(hint("enter", "unlock"))
            .foot_right(host.to_string());
        if wait.is_some() {
            frame = frame.love();
        }
        frame
    }
}
