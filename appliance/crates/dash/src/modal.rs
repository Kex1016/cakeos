//! The windows that come up over a page: confirmations of things that cannot be taken back,
//! the token that is shown once, and the progress of a long job.

use cakeos_attic_ctl::protocol::*;
use haiiro_gpui::{
    CodeBlock, Filter, Frame, HaiiroStyled, Ink, InkButton, KeyValueSheet, Modal as KitModal,
    PromptField, Stage, StageList, StageState, TextInput, button_row, caption,
    gpui::{
        AnyElement, AppContext as _, ClipboardItem, Context, Entity, Focusable as _, div,
        prelude::*, px,
    },
    hint, narration, seg,
};

use crate::app::Dash;
use crate::backend::CallError;
use crate::fmt;

/// What a running job has said so far.
#[derive(Clone, Debug, Default)]
pub struct Job {
    pub running: bool,
    pub steps: Vec<Progress>,
    pub error: Option<String>,
    /// Set when it finished well.
    pub output: Option<String>,
}

impl Job {
    fn stages(&self) -> StageList {
        let n = self.steps.len();
        StageList::new(self.steps.iter().enumerate().map(|(i, p)| {
            let last = i + 1 == n;
            let state = if !last {
                StageState::Done
            } else if self.running {
                StageState::Running
            } else if self.error.is_some() {
                StageState::Failed
            } else {
                StageState::Done
            };
            Stage::new(p.message.to_lowercase(), state)
        }))
    }

    fn finished(&self) -> bool {
        !self.running && (self.error.is_some() || self.output.is_some())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateKind {
    Apply(Mode),
    Rollback,
}

pub enum Modal {
    TokenMade {
        made: TokenMade,
        copied: bool,
    },
    RotateKey {
        confirm: Entity<TextInput>,
        job: Job,
    },
    Restore {
        confirm: Entity<TextInput>,
        job: Job,
        result: Option<Restored>,
    },
    Update {
        kind: UpdateKind,
        job: Job,
    },
    Power {
        off: bool,
        job: Job,
    },
}

impl Modal {
    /// A job is under way: the idle lock waits, and Esc does nothing.
    pub fn is_running(&self) -> bool {
        match self {
            Modal::TokenMade { .. } => false,
            Modal::RotateKey { job, .. }
            | Modal::Restore { job, .. }
            | Modal::Update { job, .. }
            | Modal::Power { job, .. } => job.running,
        }
    }

    fn job_mut(&mut self) -> Option<&mut Job> {
        match self {
            Modal::TokenMade { .. } => None,
            Modal::RotateKey { job, .. }
            | Modal::Restore { job, .. }
            | Modal::Update { job, .. }
            | Modal::Power { job, .. } => Some(job),
        }
    }
}

fn confirm_input(cx: &mut Context<Dash>) -> Entity<TextInput> {
    cx.new(|cx| TextInput::new(cx).filter(Filter::NoSpaces).max_len(64))
}

impl Dash {
    pub fn cache_name(&self) -> String {
        self.status
            .value
            .as_ref()
            .map(|s| s.cache_name.clone())
            .unwrap_or_else(|| self.form.base.attic.cache_name.clone())
    }

    pub fn open_rotate_key(&mut self, cx: &mut Context<Self>) {
        let confirm = confirm_input(cx);
        self.pending_focus = Some(confirm.read(cx).focus_handle(cx));
        self.modal = Some(Modal::RotateKey {
            confirm,
            job: Job::default(),
        });
        cx.notify();
    }

    pub fn open_restore(&mut self, cx: &mut Context<Self>) {
        let confirm = confirm_input(cx);
        self.pending_focus = Some(confirm.read(cx).focus_handle(cx));
        self.modal = Some(Modal::Restore {
            confirm,
            job: Job::default(),
            result: None,
        });
        cx.notify();
    }

    pub fn open_update(&mut self, kind: UpdateKind, cx: &mut Context<Self>) {
        self.modal = Some(Modal::Update {
            kind,
            job: Job::default(),
        });
        cx.notify();
    }

    pub fn open_power(&mut self, off: bool, cx: &mut Context<Self>) {
        self.modal = Some(Modal::Power {
            off,
            job: Job::default(),
        });
        cx.notify();
    }

    fn close_modal(&mut self, cx: &mut Context<Self>) {
        if self.modal.as_ref().is_some_and(Modal::is_running) {
            return;
        }
        self.modal = None;
        self.pending_focus = Some(self.focus.clone());
        cx.notify();
    }

    fn job_progress(this: &mut Self, p: Progress, _: &mut Context<Self>) {
        if let Some(job) = this.modal.as_mut().and_then(Modal::job_mut) {
            job.steps.push(p);
        }
    }

    fn job_done(&mut self, answer: Result<String, CallError>) {
        if let Some(job) = self.modal.as_mut().and_then(Modal::job_mut) {
            job.running = false;
            match answer {
                Ok(out) => job.output = Some(out),
                Err(e) => job.error = Some(e.message()),
            }
        }
    }

    fn start_job(&mut self, first: &str) -> bool {
        match self.modal.as_mut().and_then(Modal::job_mut) {
            Some(job) if !job.running => {
                *job = Job {
                    running: true,
                    steps: vec![Progress {
                        step: "start".into(),
                        message: first.into(),
                    }],
                    ..Job::default()
                };
                true
            }
            _ => false,
        }
    }

    fn run_rotate_key(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::RotateKey { confirm, .. }) = &self.modal else {
            return;
        };
        let typed = confirm.read(cx).text().to_string();
        if !self.start_job("Making a new signing key") {
            return;
        }
        cx.notify();
        self.ask_with_progress(
            Call::TokenRotateKey(Confirm { confirm: typed }),
            cx,
            Self::job_progress,
            |this, answer: Result<KeyRotated, _>, cx| {
                let answer = answer.map(|r| {
                    format!(
                        "{} tokens stopped working. Make new ones for CI and the machines.",
                        r.revoked
                    )
                });
                if let Ok(text) = &answer {
                    this.note(Ink::Gold, &format!("signing key rotated: {text}"));
                }
                this.job_done(answer);
                this.load_tokens(cx);
            },
        );
    }

    fn run_restore(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Restore { confirm, .. }) = &self.modal else {
            return;
        };
        let typed = confirm.read(cx).text().to_string();
        if !self.start_job("Asking the bucket for the backup") {
            return;
        }
        cx.notify();
        self.ask_with_progress(
            Call::BackupRestore(BackupRestore {
                confirm: typed,
                timestamp: None,
            }),
            cx,
            Self::job_progress,
            |this, answer: Result<Restored, _>, cx| {
                let text = answer
                    .as_ref()
                    .map(|_| "The database was restored.".to_string());
                if let (Some(Modal::Restore { result, .. }), Ok(r)) = (this.modal.as_mut(), &answer)
                {
                    *result = Some(r.clone());
                }
                match &text {
                    Ok(t) => this.note(Ink::Foam, t),
                    Err(e) => this.note(Ink::Love, &format!("restore failed: {}", e.message())),
                }
                this.job_done(text.map_err(|e| e.clone()));
                this.refresh_backup(cx);
                this.refresh_status(cx);
            },
        );
    }

    pub fn run_update(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Update { kind, .. }) = &self.modal else {
            return;
        };
        let kind = *kind;
        let (call, first) = match kind {
            UpdateKind::Apply(mode) => (
                Call::UpdateApply(UpdateMode { mode }),
                "Handing the update to cakeos-attic-update",
            ),
            UpdateKind::Rollback => (
                Call::UpdateRollback(UpdateMode { mode: Mode::Auto }),
                "Going back to the previous generation",
            ),
        };
        if !self.start_job(first) {
            return;
        }
        self.busy = Some("update");
        cx.notify();
        self.ask_with_progress(
            call,
            cx,
            Self::job_progress,
            move |this, answer: Result<UpdateRan, _>, cx| {
                this.busy = None;
                let answer = answer.map(|r| r.output);
                match (&answer, kind) {
                    (Ok(_), UpdateKind::Apply(Mode::Boot)) => this.toast(
                        Ink::Gold,
                        "updates",
                        "The update starts at the next reboot.",
                        None,
                    ),
                    (Ok(_), UpdateKind::Apply(_)) => {
                        this.toast(Ink::Foam, "updates", "The update is applied.", None)
                    }
                    (Ok(_), UpdateKind::Rollback) => this.toast(
                        Ink::Gold,
                        "updates",
                        "Rolled back to the previous system.",
                        None,
                    ),
                    (Err(e), _) => this.note(Ink::Love, &format!("update failed: {}", e.message())),
                }
                this.job_done(answer);
                this.refresh_update(cx);
                this.load_generations(cx);
                this.refresh_status(cx);
            },
        );
    }

    fn run_power(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Power { off, .. }) = &self.modal else {
            return;
        };
        let off = *off;
        if !self.start_job(if off { "Shutting down" } else { "Restarting" }) {
            return;
        }
        cx.notify();
        self.ask(
            if off {
                Call::PowerOff
            } else {
                Call::PowerReboot
            },
            cx,
            move |this, answer: Result<Done, _>, _| {
                // the job stays "running": the machine is going down
                if let Err(e) = answer {
                    this.job_done(Err(e));
                }
            },
        );
    }

    pub fn modal_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.modal.as_ref()?;
        let close = cx.listener(|this, _: &(), _, cx| this.close_modal(cx));
        let cancel = |label: &'static str, cx: &mut Context<Self>| {
            InkButton::new("m-cancel", label)
                .muted()
                .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
        };
        let pad = || div().px(px(8.)).pt(px(8.));
        let frame = match modal {
            Modal::TokenMade { made, copied } => {
                let token = made.token.clone();
                Frame::new()
                    .foam()
                    .label(format!("token: {}", made.subject))
                    .child(narration(format!(
                        "A {} token for {}, valid until {}. It is shown once: copy it now.",
                        access_word(made.access),
                        made.cache,
                        fmt::date(&made.expires_at)
                    )))
                    .child(
                        pad().child(
                            wrap(&made.token, 56)
                                .into_iter()
                                .fold(CodeBlock::new(), |b, l| b.line([seg(l, Ink::Iris)])),
                        ),
                    )
                    .child(
                        button_row()
                            .child(
                                InkButton::new("m-copy", if *copied { "copied" } else { "copy" })
                                    .gold()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            token.clone(),
                                        ));
                                        if let Some(Modal::TokenMade { copied, .. }) =
                                            &mut this.modal
                                        {
                                            *copied = true;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(cancel("done", cx)),
                    )
                    .when(made.access == TokenAccess::Push, |f| {
                        f.child(pad().pb(px(8.)).child(caption(
                            "For CI: save it as the ATTIC_TOKEN secret and run attic login.",
                        )))
                    })
                    .foot(hint("esc", "close"))
            }
            Modal::RotateKey { confirm, job } => {
                let name = self.cache_name();
                let mut f = Frame::new()
                    .love()
                    .label("confirm: new signing key")
                    .child(narration(
                        "Every token made so far stops working at once: CI and every machine \
                         that pushes or pulls with a token needs a new one. The cache and its \
                         paths stay.",
                    ));
                if job.finished() {
                    f = f.child(pad().child(job.stages()));
                    f = result_lines(f, job);
                    f.child(button_row().child(cancel("close", cx)))
                } else {
                    f.child(
                        pad().child(
                            PromptField::new(confirm)
                                .user("console")
                                .label(format!("type {name}")),
                        ),
                    )
                    .when(job.running, |f| f.child(pad().child(job.stages())))
                    .child(
                        button_row()
                            .child(
                                InkButton::new("m-rotate", "make a new key")
                                    .love()
                                    .disabled(job.running)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.run_rotate_key(cx)),
                                    ),
                            )
                            .child(cancel("cancel", cx)),
                    )
                }
                .foot(hint("esc", "cancel"))
            }
            Modal::Restore {
                confirm,
                job,
                result,
            } => {
                let name = self.cache_name();
                let mut f = Frame::new()
                    .love()
                    .label("confirm: restore the database")
                    .child(narration(
                        "atticd stops, the database is replaced with the newest backup in the \
                         bucket, and atticd starts again. Pushes made since that backup are \
                         forgotten. The current database is kept beside it.",
                    ));
                if job.running || job.finished() {
                    f = f.child(pad().child(job.stages()));
                }
                if let Some(r) = result {
                    let mut sheet = KeyValueSheet::new();
                    if let Some(saved) = &r.previous_saved_to {
                        sheet = sheet.row("old db", div().ink(Ink::Iris).child(saved.clone()));
                    }
                    f = f.child(pad().child(sheet));
                    if r.public_key_changed {
                        f = f.child(
                            narration(
                                "The cache's public key changed with the restore: every CakeOS \
                             machine needs the new one in its trusted keys.",
                            )
                            .ink(Ink::Gold),
                        );
                    }
                }
                if job.finished() {
                    f = result_lines(f, job);
                    f.child(button_row().child(cancel("close", cx)))
                } else {
                    f.child(
                        pad().child(
                            PromptField::new(confirm)
                                .user("console")
                                .label(format!("type {name}")),
                        ),
                    )
                    .child(
                        button_row()
                            .child(
                                InkButton::new("m-restore", "restore")
                                    .love()
                                    .disabled(job.running)
                                    .on_click(cx.listener(|this, _, _, cx| this.run_restore(cx))),
                            )
                            .child(cancel("cancel", cx)),
                    )
                }
                .foot(hint("esc", "cancel"))
            }
            Modal::Update { kind, job } => {
                let (title, words, button) = match kind {
                    UpdateKind::Apply(Mode::Boot) => (
                        "update at the next reboot",
                        "The new system is fetched and verified now and becomes the default; \
                         the machine keeps running this one until it restarts.",
                        "apply at reboot",
                    ),
                    UpdateKind::Apply(_) => (
                        "update now",
                        "The new system is fetched from the cache, its signature checked, and \
                         switched to. atticd restarts if it changed; a push under way may fail \
                         and be retried.",
                        "apply now",
                    ),
                    UpdateKind::Rollback => (
                        "roll back",
                        "The machine goes back to the generation before this one. The update \
                         stays available, so it can be applied again later.",
                        "roll back",
                    ),
                };
                let mut f = Frame::new().gold().label(format!("confirm: {title}"));
                if let (UpdateKind::Apply(_), Some(m)) = (kind, &self.update.available) {
                    f = f.child(
                        pad().child(
                            KeyValueSheet::new()
                                .row("running", self.running_version())
                                .row(
                                    "new",
                                    div()
                                        .ink(Ink::Gold)
                                        .child(fmt::system_version(&m.store_path)),
                                ),
                        ),
                    );
                }
                f = f.child(narration(words));
                if job.running || job.finished() {
                    f = f.child(pad().child(job.stages()));
                }
                if job.finished() {
                    f = result_lines(f, job);
                    f.child(button_row().child(cancel("close", cx)))
                } else {
                    f.child(
                        button_row()
                            .child(
                                InkButton::new("m-update", button)
                                    .gold()
                                    .disabled(job.running)
                                    .on_click(cx.listener(|this, _, _, cx| this.run_update(cx))),
                            )
                            .child(cancel("cancel", cx).disabled(job.running)),
                    )
                }
                .foot(hint("esc", "cancel"))
            }
            Modal::Power { off, job } => {
                let (title, words, button) = if *off {
                    (
                        "shut down",
                        "The cache stops serving until the VM is started again from Proxmox.",
                        "shut down",
                    )
                } else {
                    (
                        "restart",
                        "The cache is away for about a minute while the VM restarts. This \
                         screen comes back locked.",
                        "restart",
                    )
                };
                let f = Frame::new()
                    .love()
                    .label(format!("confirm: {title}"))
                    .child(narration(words));
                if job.running {
                    f.child(
                        pad().pb(px(8.)).child(
                            div()
                                .ink(Ink::Rose)
                                .child(format!("{}…", job.steps[0].message)),
                        ),
                    )
                } else {
                    let f = match &job.error {
                        Some(e) => f.child(pad().child(div().ink(Ink::Love).child(e.clone()))),
                        None => f,
                    };
                    f.child(
                        button_row()
                            .child(
                                InkButton::new("m-power", button)
                                    .love()
                                    .on_click(cx.listener(|this, _, _, cx| this.run_power(cx))),
                            )
                            .child(cancel("cancel", cx)),
                    )
                }
                .foot(hint("esc", "cancel"))
            }
        };
        let modal = KitModal::new(frame).on_dismiss(close);
        let modal = match self.modal {
            Some(Modal::TokenMade { .. }) => modal.wide(),
            _ => modal,
        };
        Some(modal.into_any_element())
    }

    pub fn running_version(&self) -> String {
        self.status
            .value
            .as_ref()
            .and_then(|s| s.current_system.as_deref())
            .map(fmt::system_version)
            .unwrap_or_else(|| "…".into())
    }
}

fn result_lines(f: Frame, job: &Job) -> Frame {
    let pad = || div().px(px(8.)).pt(px(8.));
    match (&job.error, &job.output) {
        (Some(e), _) => f.child(pad().child(div().ink(Ink::Love).child(e.clone()))),
        (None, Some(out)) if !out.trim().is_empty() => {
            f.child(pad().child(CodeBlock::new().line([seg(out.trim().to_string(), Ink::Text)])))
        }
        _ => f,
    }
}

pub fn access_word(access: TokenAccess) -> &'static str {
    match access {
        TokenAccess::Pull => "pull",
        TokenAccess::Push => "push",
    }
}

/// Cut a long token into lines of `width` characters.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    text.as_bytes()
        .chunks(width.max(1))
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_wrap() {
        assert_eq!(wrap("abcdef", 4), ["abcd", "ef"]);
        assert!(wrap("", 4).is_empty());
    }
}
