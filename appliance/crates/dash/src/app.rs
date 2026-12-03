//! The dashboard: one window, a PIN lock in front, six pages behind it.
//!
//! Everything privileged is a call to `cakeos-attic-ctl` ([`Backend`]); the calls block, so
//! each runs on a thread of its own and its answer comes back to the view through a channel.
//! The view draws nothing at rest: a one-second tick looks after the idle lock, the PIN
//! back-off countdown, toasts and the status refresh, and asks for a frame only when one of
//! those changed what is on screen.

use std::sync::Arc;
use std::time::{Duration, Instant};

use cakeos_attic_ctl::protocol::*;
use cakeos_attic_update::state::State as UpdateState;
use haiiro_gpui::{
    Blobs, Filter, Frame, HaiiroStyled, Ink, InputEvent, PromptLine, TabBar, TextInput, Toast,
    gpui::{
        AnyElement, Context, Entity, FocusHandle, Focusable as _, KeyDownEvent, SharedString,
        Window, div, prelude::*, px,
    },
    hint, root, toast_stack,
};
use serde::de::DeserializeOwned;

use crate::backend::{Backend, CallError, decode};
use crate::fmt;
use crate::form::SettingsForm;
use crate::modal::Modal;

/// The pages, in the order of the tab bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Status,
    Settings,
    Tokens,
    Backups,
    Updates,
    Power,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Status,
        Page::Settings,
        Page::Tokens,
        Page::Backups,
        Page::Updates,
        Page::Power,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Page::Status => "status",
            Page::Settings => "settings",
            Page::Tokens => "tokens",
            Page::Backups => "backups",
            Page::Updates => "updates",
            Page::Power => "power",
        }
    }

    pub fn index(self) -> usize {
        Page::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    pub fn from_name(name: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.name() == name)
    }
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Asking ctl who we are.
    Connecting,
    /// ctl does not answer; tried again every few seconds.
    Unreachable(String),
    /// No PIN has been set (only SSH can set one).
    NoPin,
    Locked,
    Unlocked,
}

/// One line of the activity column.
#[derive(Clone, Debug)]
pub struct LogLine {
    pub at: u64,
    pub ink: Ink,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub ink: Ink,
    pub app: &'static str,
    pub text: String,
    pub detail: Option<String>,
    pub until: Instant,
}

/// Something loaded from ctl, with whether a load is under way and what last went wrong.
#[derive(Clone, Debug)]
pub struct Loaded<T> {
    pub value: Option<T>,
    pub loading: bool,
    pub error: Option<String>,
}

impl<T> Default for Loaded<T> {
    fn default() -> Self {
        Self {
            value: None,
            loading: false,
            error: None,
        }
    }
}

/// How the app was started.
pub struct Options {
    pub page: Page,
    /// Skip the lock (the demo's screenshots of a page).
    pub unlocked: bool,
    /// The settings section to open on.
    pub section: usize,
    /// Demo only: open this window once unlocked (`token`, `rotate`, `restore`, `update`,
    /// `update-run`, `rollback`, `power`, `apply-errors`), for screenshots.
    pub then: Option<String>,
}

pub struct Dash {
    pub backend: Arc<dyn Backend>,
    pub focus: FocusHandle,
    pub screen: Screen,
    pub hello: Option<Hello>,
    pub session: Option<String>,
    pub idle_minutes: u32,

    pub pin: Entity<TextInput>,
    pub pin_error: Option<String>,
    /// No PIN is checked before this (ctl's back-off).
    pub retry_at: Option<Instant>,
    pub unlocking: bool,

    pub page: Page,
    pub status: Loaded<Status>,
    pub form: SettingsForm,
    pub section: usize,
    pub applying: bool,
    pub tokens: Loaded<TokenList>,
    pub token_subject: Entity<TextInput>,
    pub token_days: usize,
    pub token_error: Option<String>,
    pub backup: Loaded<BackupStatus>,
    pub update: UpdateState,
    pub checking: bool,
    pub generations: Loaded<Generations>,
    pub busy: Option<&'static str>,

    pub modal: Option<Modal>,
    pub toasts: Vec<ToastItem>,
    pub log: Vec<LogLine>,

    last_input: Instant,
    last_touch: Instant,
    last_refresh: Instant,
    /// Give this handle focus on the next frame (set where no window is at hand).
    pub pending_focus: Option<FocusHandle>,
    /// Whether the settings form was drawn as changed, so typing redraws the page only when
    /// that flips.
    pub dirty_shown: std::cell::Cell<bool>,
    then: Option<String>,
}

/// Token lifetimes the tokens page steps through.
pub const TOKEN_DAYS: [u32; 6] = [7, 30, 90, 180, 365, 730];

enum Msg {
    Progress(Progress),
    Done(Result<serde_json::Value, CallError>),
}

impl Dash {
    pub fn new(
        backend: Arc<dyn Backend>,
        options: Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let pin = cx.new(|cx| {
            TextInput::new(cx)
                .secret()
                .filter(Filter::Digits)
                .max_len(cakeos_attic_settings::pin::MAX_PIN_LEN)
        });
        cx.subscribe(&pin, |this: &mut Self, _, event, cx| {
            if matches!(event, InputEvent::Submit) {
                this.unlock(cx);
            }
        })
        .detach();
        let token_subject = cx.new(|cx| TextInput::new(cx).filter(Filter::NoSpaces).max_len(64));
        cx.subscribe(&token_subject, |this: &mut Self, _, event, cx| {
            if matches!(event, InputEvent::Submit) {
                this.make_token(cx);
            }
        })
        .detach();
        let update = backend.update_state();
        let now = Instant::now();
        let mut dash = Dash {
            backend,
            focus,
            screen: Screen::Connecting,
            hello: None,
            session: None,
            idle_minutes: cakeos_attic_settings::schema::DEFAULT_IDLE_LOCK_MINUTES,
            pin,
            pin_error: None,
            retry_at: None,
            unlocking: false,
            page: options.page,
            status: Loaded::default(),
            form: SettingsForm::new(cx),
            section: 0,
            applying: false,
            tokens: Loaded::default(),
            token_subject,
            token_days: 4,
            token_error: None,
            backup: Loaded::default(),
            update,
            checking: false,
            generations: Loaded::default(),
            busy: None,
            modal: None,
            toasts: Vec::new(),
            log: Vec::new(),
            last_input: now,
            last_touch: now,
            last_refresh: now,
            pending_focus: None,
            dirty_shown: std::cell::Cell::new(false),
            then: options.then.filter(|_| options.unlocked),
        };
        dash.section = options.section.min(crate::form::SECTIONS.len() - 1);
        dash.seed_log();
        for input in dash.form.inputs() {
            dash.watch(&input, cx);
        }
        dash.hello(options.unlocked, cx);
        dash.start_ticking(cx);
        dash
    }

    /// Redraw when typing in `input` changes whether the settings form differs from what is
    /// saved (the apply button and the badge follow it).
    pub fn watch(&mut self, input: &Entity<TextInput>, cx: &mut Context<Self>) {
        cx.subscribe(input, |this: &mut Self, _, event, cx| {
            if matches!(event, InputEvent::Change)
                && this.page == Page::Settings
                && this.form.is_dirty(cx) != this.dirty_shown.get()
            {
                cx.notify();
            }
        })
        .detach();
    }

    // ---- talking to ctl --------------------------------------------------------------------

    /// Make a call on a thread of its own. `done` gets the decoded answer, unless the answer
    /// is that the session is gone: then the dashboard locks instead.
    pub fn ask<T: DeserializeOwned + 'static>(
        &mut self,
        call: Call,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Result<T, CallError>, &mut Context<Self>) + 'static,
    ) {
        self.ask_with_progress(call, cx, |_, _, _| {}, done);
    }

    /// [`Self::ask`], with every progress line ctl sends passed to `progress`.
    pub fn ask_with_progress<T: DeserializeOwned + 'static>(
        &mut self,
        call: Call,
        cx: &mut Context<Self>,
        progress: impl Fn(&mut Self, Progress, &mut Context<Self>) + 'static,
        done: impl FnOnce(&mut Self, Result<T, CallError>, &mut Context<Self>) + 'static,
    ) {
        let backend = self.backend.clone();
        let session = self.session.clone();
        let (tx, rx) = async_channel::unbounded::<Msg>();
        std::thread::Builder::new()
            .name("ctl-call".into())
            .spawn(move || {
                let lines = tx.clone();
                let answer = backend.call(session, call, &mut |p| {
                    let _ = lines.try_send(Msg::Progress(p));
                });
                let _ = tx.try_send(Msg::Done(answer));
            })
            .expect("a thread for the call");
        cx.spawn(async move |this, cx| {
            let mut done = Some(done);
            while let Ok(msg) = rx.recv().await {
                let finished = matches!(msg, Msg::Done(_));
                let alive = this.update(cx, |this, cx| {
                    match msg {
                        Msg::Progress(p) => progress(this, p, cx),
                        Msg::Done(answer) => {
                            let answer = decode::<T>(answer);
                            match answer {
                                Err(e) if e.is_locked() && this.screen == Screen::Unlocked => {
                                    this.lock(Some("The session ended. Type the PIN again."), cx);
                                }
                                answer => {
                                    if let Some(done) = done.take() {
                                        done(this, answer, cx);
                                    }
                                }
                            }
                        }
                    }
                    cx.notify();
                });
                if alive.is_err() || finished {
                    break;
                }
            }
        })
        .detach();
    }

    fn hello(&mut self, unlocked: bool, cx: &mut Context<Self>) {
        self.ask(
            Call::Hello,
            cx,
            move |this, answer: Result<Hello, _>, cx| match answer {
                Ok(hello) => {
                    this.idle_minutes = hello.idle_lock_minutes.max(1);
                    let was_unreachable = matches!(this.screen, Screen::Unreachable(_));
                    if !hello.pin_set && !hello.root {
                        this.screen = Screen::NoPin;
                    } else if this.screen != Screen::Unlocked {
                        this.screen = Screen::Locked;
                        if let Some(secs) =
                            (hello.retry_after_secs > 0).then_some(hello.retry_after_secs)
                        {
                            this.retry_at = Some(Instant::now() + Duration::from_secs(secs));
                        }
                        this.pending_focus = Some(this.pin.read(cx).focus_handle(cx));
                    }
                    if was_unreachable {
                        this.note(Ink::Foam, "cakeos-attic-ctl answers again.");
                    }
                    this.hello = Some(hello);
                    if unlocked && this.backend.is_demo() {
                        this.pin
                            .update(cx, |pin, cx| pin.set_text(crate::demo::PIN, cx));
                        this.unlock(cx);
                    }
                }
                Err(e) => {
                    this.screen = Screen::Unreachable(e.message());
                }
            },
        );
    }

    pub fn unlock(&mut self, cx: &mut Context<Self>) {
        if self.unlocking || self.screen != Screen::Locked {
            return;
        }
        if let Some(at) = self.retry_at
            && at > Instant::now()
        {
            return;
        }
        let pin = self.pin.read(cx).text().to_string();
        if pin.is_empty() {
            self.pin_error = Some("Type the PIN first.".into());
            cx.notify();
            return;
        }
        self.unlocking = true;
        self.pin_error = None;
        cx.notify();
        self.ask(
            Call::PinUnlock(PinUnlock { pin }),
            cx,
            |this, answer: Result<Unlocked, _>, cx| {
                this.unlocking = false;
                this.pin.update(cx, |pin, cx| pin.clear(cx));
                match answer {
                    Ok(unlocked) => {
                        this.session = Some(unlocked.session);
                        this.idle_minutes = unlocked.idle_lock_minutes.max(1);
                        this.screen = Screen::Unlocked;
                        this.retry_at = None;
                        this.pin_error = None;
                        this.last_input = Instant::now();
                        this.last_touch = Instant::now();
                        this.note(Ink::Foam, "unlocked.");
                        this.pending_focus = Some(this.focus.clone());
                        this.load_everything(cx);
                        if let Some(then) = this.then.take() {
                            this.demo_open(&then, cx);
                        }
                    }
                    Err(e) => {
                        let retry = e.ctl().and_then(|c| c.retry_after_secs).unwrap_or(0);
                        if retry > 0 {
                            this.retry_at = Some(Instant::now() + Duration::from_secs(retry));
                        }
                        this.pin_error = Some(e.message());
                        if let CallError::Unreachable(why) = e {
                            this.screen = Screen::Unreachable(why);
                        }
                        this.pending_focus = Some(this.pin.read(cx).focus_handle(cx));
                    }
                }
            },
        );
    }

    /// Back to the PIN: the session is closed at ctl and everything typed is dropped.
    pub fn lock(&mut self, why: Option<&str>, cx: &mut Context<Self>) {
        if self.screen != Screen::Unlocked {
            return;
        }
        if self.session.is_some() {
            self.ask(Call::SessionLock, cx, |_, _: Result<Done, _>, _| {});
        }
        self.session = None;
        self.screen = Screen::Locked;
        self.modal = None;
        self.form.clear_secrets(cx);
        self.token_subject.update(cx, |input, cx| input.clear(cx));
        self.pin_error = why.map(str::to_string);
        self.pending_focus = Some(self.pin.read(cx).focus_handle(cx));
        self.note(Ink::Muted, "locked.");
        cx.notify();
    }

    /// The demo's `--then`: a window or a state that a still picture cannot reach by itself.
    fn demo_open(&mut self, what: &str, cx: &mut Context<Self>) {
        use crate::modal::UpdateKind;
        match what {
            "token" => {
                self.token_subject
                    .update(cx, |input, cx| input.set_text("ci-forgejo", cx));
                self.make_token(cx);
            }
            "rotate" => self.open_rotate_key(cx),
            "restore" => self.open_restore(cx),
            "update" => self.open_update(UpdateKind::Apply(Mode::Auto), cx),
            "update-run" => {
                self.open_update(UpdateKind::Apply(Mode::Auto), cx);
                self.run_update(cx);
            }
            "rollback" => self.open_update(UpdateKind::Rollback, cx),
            "power" => self.open_power(false, cx),
            "apply-errors" => {
                self.ask(
                    Call::SettingsGet,
                    cx,
                    |this, answer: Result<SettingsView, _>, cx| {
                        if let Ok(view) = answer {
                            this.form.load(&view, cx);
                        }
                        this.form
                            .bucket
                            .update(cx, |i, cx| i.set_text("Attic_Cache", cx));
                        this.form
                            .endpoint
                            .update(cx, |i, cx| i.set_text("fsn1.your-objectstorage.com", cx));
                        this.apply_settings(false, cx);
                    },
                );
            }
            "check" => self.check_updates(cx),
            _ => log::warn!("--then {what:?} is not a thing the demo can show"),
        }
    }

    fn load_everything(&mut self, cx: &mut Context<Self>) {
        self.refresh_status(cx);
        self.load_settings(cx);
        self.load_tokens(cx);
        self.refresh_update(cx);
        self.load_generations(cx);
        if self.page == Page::Backups {
            self.refresh_backup(cx);
        }
    }

    pub fn refresh_status(&mut self, cx: &mut Context<Self>) {
        self.status.loading = true;
        self.last_refresh = Instant::now();
        self.ask(Call::Status, cx, |this, answer: Result<Status, _>, _| {
            this.status.loading = false;
            match answer {
                Ok(status) => {
                    this.status.value = Some(status);
                    this.status.error = None;
                }
                Err(e) => this.status.error = Some(e.message()),
            }
        });
    }

    pub fn load_settings(&mut self, cx: &mut Context<Self>) {
        self.ask(
            Call::SettingsGet,
            cx,
            |this, answer: Result<SettingsView, _>, cx| match answer {
                Ok(view) => {
                    this.form.load(&view, cx);
                    for input in this.form.ssh_keys.clone() {
                        this.watch(&input, cx);
                    }
                }
                Err(e) => this.toast(Ink::Love, "settings", e.message(), None),
            },
        );
    }

    pub fn load_tokens(&mut self, cx: &mut Context<Self>) {
        self.tokens.loading = true;
        self.ask(
            Call::TokenList,
            cx,
            |this, answer: Result<TokenList, _>, _| {
                this.tokens.loading = false;
                match answer {
                    Ok(list) => {
                        this.tokens.value = Some(list);
                        this.tokens.error = None;
                    }
                    Err(e) => this.tokens.error = Some(e.message()),
                }
            },
        );
    }

    pub fn refresh_backup(&mut self, cx: &mut Context<Self>) {
        if self.backup.loading {
            return;
        }
        self.backup.loading = true;
        self.ask(
            Call::BackupStatus,
            cx,
            |this, answer: Result<BackupStatus, _>, _| {
                this.backup.loading = false;
                match answer {
                    Ok(b) => {
                        this.backup.value = Some(b);
                        this.backup.error = None;
                    }
                    Err(e) => this.backup.error = Some(e.message()),
                }
            },
        );
    }

    /// Re-read the updater's state file (no session needed).
    pub fn refresh_update(&mut self, cx: &mut Context<Self>) {
        let state = self.backend.update_state();
        if state != self.update {
            self.update = state;
            cx.notify();
        }
    }

    pub fn load_generations(&mut self, cx: &mut Context<Self>) {
        self.generations.loading = true;
        self.ask(
            Call::SystemGenerations,
            cx,
            |this, answer: Result<Generations, _>, _| {
                this.generations.loading = false;
                match answer {
                    Ok(g) => {
                        this.generations.value = Some(g);
                        this.generations.error = None;
                    }
                    Err(e) => this.generations.error = Some(e.message()),
                }
            },
        );
    }

    pub fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == page {
            return;
        }
        self.page = page;
        // Focus may sit on an element of the old page that is no longer drawn, and then the
        // window's key bindings (alt+1..6) stop reaching the dashboard.
        self.pending_focus = Some(self.focus.clone());
        match page {
            Page::Status => self.refresh_status(cx),
            Page::Backups if self.backup.value.is_none() => self.refresh_backup(cx),
            Page::Updates => {
                self.refresh_update(cx);
                self.load_generations(cx);
            }
            Page::Tokens => self.load_tokens(cx),
            _ => {}
        }
        cx.notify();
    }

    // ---- toasts and the activity column -------------------------------------------------

    pub fn toast(
        &mut self,
        ink: Ink,
        app: &'static str,
        text: impl Into<String>,
        detail: Option<String>,
    ) {
        let text = text.into();
        self.note(ink, &text);
        self.toasts.push(ToastItem {
            ink,
            app,
            text,
            detail,
            until: Instant::now() + Duration::from_secs(if ink == Ink::Love { 12 } else { 6 }),
        });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    /// Start the activity column with what the updater did while nobody was looking.
    fn seed_log(&mut self) {
        let u = &self.update;
        if let Some(a) = &u.last_action {
            let verb = if a.kind == "rollback" {
                "rolled back"
            } else {
                "updated"
            };
            self.log.push(LogLine {
                at: a.at,
                ink: if a.error.is_some() {
                    Ink::Love
                } else if a.warning.is_some() {
                    Ink::Gold
                } else {
                    Ink::Text
                },
                text: match (&a.error, &a.warning) {
                    (Some(_), _) => format!("{} failed", a.kind),
                    (None, Some(_)) => format!(
                        "{verb} to {}, with warnings",
                        fmt::system_version(&a.store_path)
                    ),
                    (None, None) => format!("{verb} to {}", fmt::system_version(&a.store_path)),
                },
            });
        }
        if let Some(m) = &u.available
            && u.notified_at > 0
        {
            self.log.push(LogLine {
                at: u.notified_at,
                ink: Ink::Gold,
                text: format!("discord: build {} is ready", fmt::short_rev(&m.rev)),
            });
        }
        if u.last_check_at > 0 {
            self.log.push(LogLine {
                at: u.last_check_at,
                ink: if u.last_error.is_some() {
                    Ink::Love
                } else {
                    Ink::Muted
                },
                text: match (&u.last_error, &u.available) {
                    (Some(_), _) => "update check failed".into(),
                    (None, Some(_)) => "update check: a build is waiting".into(),
                    (None, None) => "update check: up to date".into(),
                },
            });
        }
        self.log.sort_by_key(|l| l.at);
    }

    pub fn note(&mut self, ink: Ink, text: &str) {
        self.log.push(LogLine {
            at: fmt::now(),
            ink,
            text: text.to_string(),
        });
        if self.log.len() > 60 {
            self.log.remove(0);
        }
    }

    // ---- the tick: idle lock, countdowns, toasts, refreshes ---------------------------------

    fn start_ticking(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let mut changed = false;

        let before = self.toasts.len();
        self.toasts.retain(|t| t.until > now);
        changed |= self.toasts.len() != before;

        match &self.screen {
            Screen::Unreachable(_) | Screen::Connecting => {
                if now.duration_since(self.last_refresh) >= Duration::from_secs(5) {
                    self.last_refresh = now;
                    self.hello(false, cx);
                }
            }
            Screen::Locked => {
                if let Some(at) = self.retry_at {
                    // the countdown changes once a second while it runs
                    changed = true;
                    if at <= now {
                        self.retry_at = None;
                    }
                }
            }
            Screen::NoPin => {
                if now.duration_since(self.last_refresh) >= Duration::from_secs(10) {
                    self.last_refresh = now;
                    self.hello(false, cx);
                }
            }
            Screen::Unlocked => {
                let idle = now.duration_since(self.last_input);
                let busy =
                    self.busy.is_some() || self.modal.as_ref().is_some_and(Modal::is_running);
                if !busy && idle >= Duration::from_secs(u64::from(self.idle_minutes) * 60) {
                    self.lock(None, cx);
                    return;
                }
                let refresh = now.duration_since(self.last_refresh);
                if self.page == Page::Status && refresh >= Duration::from_secs(30) {
                    self.refresh_status(cx);
                }
                if self.page == Page::Updates && refresh >= Duration::from_secs(30) {
                    self.last_refresh = now;
                    self.refresh_update(cx);
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Someone pressed a key or moved the pointer.
    fn touched(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.last_input = now;
        if self.screen == Screen::Unlocked
            && now.duration_since(self.last_touch) >= Duration::from_secs(60)
        {
            self.last_touch = now;
            self.ask(Call::SessionTouch, cx, |_, _: Result<Done, _>, _| {});
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.touched(cx);
        if self.screen != Screen::Unlocked || self.modal.is_some() {
            return;
        }
        let ks = &event.keystroke;
        if ks.modifiers.control && ks.key == "l" {
            self.lock(None, cx);
            cx.stop_propagation();
            return;
        }
        if ks.modifiers.alt
            && let Some(n) = ks.key.parse::<usize>().ok().filter(|n| (1..=6).contains(n))
        {
            self.go(Page::ALL[n - 1], cx);
            cx.stop_propagation();
        }
    }

    // ---- drawing --------------------------------------------------------------------------

    fn frame_main(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = self.page;
        let content = match page {
            Page::Status => self.page_status(cx),
            Page::Settings => self.page_settings(cx),
            Page::Tokens => self.page_tokens(cx),
            Page::Backups => self.page_backups(cx),
            Page::Updates => self.page_updates(cx),
            Page::Power => self.page_power(cx),
        };
        let host = self
            .status
            .value
            .as_ref()
            .map(|s| s.hostname.clone())
            .or_else(|| {
                (!self.form.base.hostname.is_empty()).then(|| self.form.base.hostname.clone())
            })
            .unwrap_or_else(|| "attic".into());
        let version = self
            .hello
            .as_ref()
            .map(|h| h.version.clone())
            .unwrap_or_default();
        Frame::new()
            .prompt(
                PromptLine::new()
                    .at()
                    .path(format!("~/{host}"))
                    .arrow()
                    .cmd(page.name()),
            )
            .flex_1()
            .min_w_0()
            .child(
                div().px(px(8.)).pb(px(12.)).child(
                    TabBar::new("pages", Page::ALL.map(Page::name))
                        .current(page.index())
                        .on_change(cx.listener(|this, ix: &usize, _, cx| {
                            this.go(Page::ALL[*ix], cx);
                        })),
                ),
            )
            .child(div().flex().flex_col().flex_1().min_h_0().child(content))
            .foot(hint("alt 1-6", "page"))
            .foot(hint("tab", "next"))
            .foot(hint("ctrl l", "lock"))
            .foot_right(SharedString::from(if self.backend.is_demo() {
                format!("demo · cakeos-attic-dash {version}")
            } else {
                format!("cakeos-attic {version}")
            }))
            .into_any_element()
    }

    fn toasts_view(&self) -> impl IntoElement {
        toast_stack()
            .top(px(24.))
            .right(px(24.))
            .children(self.toasts.iter().rev().map(|t| {
                let toast = Toast::new(t.app).child(t.text.clone());
                let toast = match t.ink {
                    Ink::Love => toast.love(),
                    Ink::Gold => toast.gold(),
                    Ink::Foam => toast.foam(),
                    _ => toast,
                };
                match &t.detail {
                    Some(d) => toast.child(haiiro_gpui::caption(d.clone())),
                    None => toast,
                }
            }))
    }
}

impl Render for Dash {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(handle) = self.pending_focus.take() {
            // after this frame: a field in a modal only exists once the modal has been drawn,
            // and the modal takes the focus for itself while it holds none
            window.on_next_frame(move |window, cx| window.focus(&handle, cx));
        }
        let body: AnyElement = match self.screen {
            Screen::Unlocked => div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .flex_row()
                .gap(px(24.))
                .pt(px(30.))
                .px(px(24.))
                .pb(px(24.))
                .child(self.frame_main(cx))
                .child(self.side_column(cx))
                .into_any_element(),
            _ => self.lock_screen(cx),
        };
        root(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .on_mouse_move(cx.listener(|this, _, _, cx| this.touched(cx)))
            .child(Blobs::new())
            .child(body)
            .when(self.screen == Screen::Unlocked, |this| {
                this.when_some(self.modal_view(cx), |this, modal| this.child(modal))
            })
            .child(self.toasts_view())
            .ink(Ink::Text)
    }
}
