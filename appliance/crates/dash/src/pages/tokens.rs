//! Tokens: what has been made, a form to make one, and the signing key behind them all.
//!
//! atticd keeps no list of tokens, so ctl's register is all there is, and a token cannot be
//! revoked by itself: a new signing key revokes every one at once.

use cakeos_attic_ctl::protocol::*;
use haiiro_gpui::{
    Ink, InkButton, ListRow, PromptField, Segmented, SettingRow, Spin, Status, StatusBadge,
    button_row, caption,
    gpui::{AnyElement, Context, SharedString, div, prelude::*, px},
    heading, list, narration,
};

use crate::app::{Dash, TOKEN_DAYS};
use crate::fmt;
use crate::modal::{Modal, access_word};
use crate::pages::status::loading_or_error;

impl Dash {
    pub fn make_token(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let subject = self.token_subject.read(cx).text().trim().to_string();
        if subject.is_empty() {
            self.token_error = Some("Say who the token is for: ci, a machine's name.".into());
            cx.notify();
            return;
        }
        self.token_error = None;
        self.busy = Some("token");
        cx.notify();
        let access = if self.token_push {
            TokenAccess::Push
        } else {
            TokenAccess::Pull
        };
        self.ask(
            Call::TokenMake(TokenMake {
                subject,
                access,
                validity_days: TOKEN_DAYS[self.token_days],
            }),
            cx,
            |this, answer: Result<TokenMade, _>, cx| {
                this.busy = None;
                match answer {
                    Ok(made) => {
                        this.note(
                            Ink::Foam,
                            &format!(
                                "{} token made for {}.",
                                access_word(made.access),
                                made.subject
                            ),
                        );
                        this.token_subject.update(cx, |input, cx| input.clear(cx));
                        this.modal = Some(Modal::TokenMade {
                            made,
                            copied: false,
                        });
                        this.load_tokens(cx);
                    }
                    Err(e) => {
                        this.token_error = Some(
                            e.ctl()
                                .and_then(|c| c.fields.first())
                                .map(|f| f.message.clone())
                                .unwrap_or_else(|| e.message()),
                        );
                    }
                }
            },
        );
    }

    pub fn page_tokens(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = fmt::now();
        let rows: AnyElement = match &self.tokens.value {
            None => loading_or_error(
                self.tokens.loading,
                self.tokens.error.as_deref(),
                "Reading the tokens…",
            ),
            Some(l) if l.tokens.is_empty() => {
                narration("No tokens yet. CI needs a push token.").into_any_element()
            }
            Some(l) => list()
                .children(l.tokens.iter().enumerate().map(|(i, t)| {
                    let badge = if t.revoked {
                        StatusBadge::new(Status::Off, "revoked")
                    } else if t.expired {
                        StatusBadge::new(Status::Bad, "expired")
                    } else {
                        let left = fmt::parse_rfc3339(&t.expires_at)
                            .map(|e| e.saturating_sub(now))
                            .unwrap_or(u64::MAX);
                        if left < 14 * 86_400 {
                            StatusBadge::new(Status::Warn, format!("{} left", fmt::duration(left)))
                        } else {
                            StatusBadge::new(Status::Ok, "valid")
                        }
                    };
                    let dim = t.revoked || t.expired;
                    ListRow::new(SharedString::from(format!("tok-{i}")), t.subject.clone())
                        .label_ink(if dim { Ink::InkMuted } else { Ink::Text })
                        .meta(format!(
                            "{} · made {} · until {}",
                            access_word(t.access),
                            fmt::date(&t.issued_at),
                            fmt::date(&t.expires_at)
                        ))
                        .tab_stop(false)
                        .child(badge)
                }))
                .into_any_element(),
        };
        let key_made = self
            .tokens
            .value
            .as_ref()
            .and_then(|l| l.key_created_at.as_deref())
            .map(fmt::date)
            .unwrap_or_else(|| "at setup".into());
        let days = TOKEN_DAYS[self.token_days];
        let days_word = if days >= 365 && days.is_multiple_of(365) {
            format!(
                "{} {}",
                days / 365,
                if days == 365 { "year" } else { "years" }
            )
        } else {
            format!("{days} days")
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(heading("made here").first())
            .child(rows)
            .child(heading("make a token"))
            .child(
                div().px(px(8.)).child(
                    PromptField::new(&self.token_subject)
                        .user("attic")
                        .label("for")
                        .hint("ci, or a machine's name. Letters, digits, . _ and -.")
                        .error(self.token_error.clone()),
                ),
            )
            .child(
                SettingRow::new("access")
                    .description("Push uploads paths (CI). Pull only downloads; the cache is public, so machines rarely need one.")
                    .control(
                        Segmented::new("tok-access", ["pull", "push"])
                            .selected(usize::from(self.token_push))
                            .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                this.token_push = *ix == 1;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                SettingRow::new("valid for")
                    .description("After that it stops working and a new one is needed.")
                    .control(
                        Spin::new("tok-days", days_word)
                            .value_cells(8)
                            .on_step(cx.listener(|this, step: &i32, _, cx| {
                                let next = this.token_days as i32 + step;
                                this.token_days = next.clamp(0, TOKEN_DAYS.len() as i32 - 1) as usize;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                button_row().child(
                    InkButton::new("tok-make", if self.busy == Some("token") { "making…" } else { "make the token" })
                        .gold()
                        .disabled(self.busy.is_some())
                        .on_click(cx.listener(|this, _, _, cx| this.make_token(cx))),
                ),
            )
            .child(heading("signing key"))
            .child(
                SettingRow::new("new signing key")
                    .description(format!(
                        "In use since {key_made}. A new one revokes every token above at once."
                    ))
                    .control(
                        InkButton::new("tok-rotate", "rotate…")
                            .love()
                            .on_click(cx.listener(|this, _, _, cx| this.open_rotate_key(cx))),
                    ),
            )
            .child(div().flex_1())
            .child(div().px(px(8.)).child(caption(
                "Tokens are shown once, when they are made. This list keeps who and when, never the token.",
            )))
            .into_any_element()
    }
}
