//! The setup window: a rail of steps on the left, the current step in a window on the right,
//! drawn with the haiiro-gpui kit at 1280x800.
//!
//! The view keeps every answer (the text fields as `TextInput` entities, the rest as plain
//! values) and turns them into a [`Form`] whenever it needs to check them, so the rules are
//! exactly the headless mode's. Work that waits on the network or the disk runs on a
//! background thread; nothing runs or redraws while the person is not doing anything.

mod steps;

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use futures::StreamExt;
use futures::channel::mpsc;

use cakeos_attic_settings::{
    FieldError, HetznerRegion, NetworkMode, Secrets, Settings, Storage, ValidationErrors,
};
use haiiro_gpui::{
    Filter, InputEvent, StageState, TextInput,
    gpui::{App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Window},
};

use crate::host::{self, Backup, Disk, Event, Host, Live, Outcome, Stage, Tested};
use crate::model::{Form, Step, number, split_list};

/// Exit status when the person asks for a shell (the ISO's tty1 script drops to one).
pub const EXIT_SHELL: i32 = 10;
/// Exit status after writing the Done screen's values to [`DONE_TEXT`], for the ISO's tty1
/// script to print on the console.
pub const EXIT_SHOW_TEXT: i32 = 11;
/// The Done screen's values as text (0600, on the ISO's tmpfs).
pub const DONE_TEXT: &str = "/run/cakeos-attic-setup/done.txt";

/// Lines of install output kept for the log view.
const LOG_LINES: usize = 12;
/// SSH keys the form takes (the settings allow 32).
const MAX_KEYS: usize = 8;

/// Something that runs in the background and ends with a `T`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Job<T> {
    #[default]
    Idle,
    Running,
    Done(T),
}

#[derive(Clone, Debug, Default)]
pub struct InstallView {
    pub stages: Vec<(Stage, StageState)>,
    pub log: VecDeque<String>,
    pub failed: Option<(Stage, String)>,
    pub running: bool,
}

/// How the app starts (the command line's choices).
pub struct Start {
    pub host: Arc<dyn Host>,
    pub root: String,
    pub step: Step,
    /// Fill the answers with examples (the demo's screenshots).
    pub example: bool,
}

pub struct Setup {
    focus: FocusHandle,
    host: Arc<dyn Host>,
    root: String,
    system: Option<String>,
    pub(crate) step: Step,
    furthest: Step,
    disks: Result<Vec<Disk>, String>,
    live: Live,

    disk_ix: Option<usize>,
    erase: bool,

    net_static: bool,
    iface_ix: usize,
    hostname: Entity<TextInput>,
    address: Entity<TextInput>,
    prefix: Entity<TextInput>,
    gateway: Entity<TextInput>,
    dns: Entity<TextInput>,
    net_note: Option<Result<String, String>>,

    hetzner: bool,
    region_ix: usize,
    endpoint: Entity<TextInput>,
    s3_region: Entity<TextInput>,
    bucket: Entity<TextInput>,
    access_key: Entity<TextInput>,
    secret_key: Entity<TextInput>,
    storage_test: Job<Tested>,

    backups: bool,
    backup_prefix: Entity<TextInput>,
    scan: Job<Result<Backup, String>>,
    /// The bucket and prefix the last look was for, so coming back does not look again.
    scanned: Option<String>,
    restore: bool,

    public_url: Entity<TextInput>,
    cache_name: Entity<TextInput>,
    port: Entity<TextInput>,
    proxy: Entity<TextInput>,
    retention: Entity<TextInput>,

    webhook: Entity<TextInput>,
    interval: u32,
    reminder: u32,
    discord_test: Job<Tested>,

    keys: Vec<Entity<TextInput>>,
    pin: Entity<TextInput>,
    pin_again: Entity<TextInput>,
    idle: u32,

    /// Steps whose problems are shown (the person tried to go on from them).
    shown: BTreeSet<Step>,
    confirm: bool,
    install: InstallView,
    outcome: Option<Outcome>,
    copied: Option<&'static str>,
    notice: Option<String>,
}

fn input(
    window: &Window,
    cx: &mut Context<Setup>,
    build: impl FnOnce(TextInput) -> TextInput,
) -> Entity<TextInput> {
    let e = cx.new(|cx| build(TextInput::new(cx)));
    cx.subscribe_in(
        &e,
        window,
        |this: &mut Setup, _, event, window, cx| match event {
            InputEvent::Change => {
                this.copied = None;
                cx.notify();
            }
            // Enter in a field: go on.
            InputEvent::Submit => {
                if this.step < Step::Review {
                    this.next(window, cx);
                }
            }
        },
    )
    .detach();
    e
}

impl Setup {
    pub fn new(start: Start, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let defaults = Settings::default();
        let host = start.host;
        let disks = host.disks();
        let live = host.live();
        let system = host.system();
        let disk_ix = match &disks {
            Ok(d) if d.len() == 1 => Some(0),
            _ => None,
        };
        let mut this = Self {
            focus,
            root: start.root,
            system,
            step: Step::Welcome,
            furthest: Step::Welcome,
            disks,
            live,
            disk_ix,
            erase: false,
            net_static: false,
            iface_ix: 0,
            hostname: input(window, cx, |t| {
                t.with_text(defaults.hostname.clone())
                    .filter(Filter::NoSpaces)
                    .max_len(63)
            }),
            address: input(window, cx, |t| {
                t.placeholder("10.20.0.10").filter(Filter::NoSpaces)
            }),
            prefix: input(window, cx, |t| {
                t.placeholder("24").filter(Filter::Digits).max_len(3)
            }),
            gateway: input(window, cx, |t| {
                t.placeholder("10.20.0.1").filter(Filter::NoSpaces)
            }),
            dns: input(window, cx, |t| t.placeholder("1.1.1.1 9.9.9.9")),
            net_note: None,
            hetzner: true,
            region_ix: 0,
            endpoint: input(window, cx, |t| {
                t.placeholder("https://s3.example.org")
                    .filter(Filter::NoSpaces)
            }),
            s3_region: input(window, cx, |t| {
                t.placeholder("us-east-1").filter(Filter::NoSpaces)
            }),
            bucket: input(window, cx, |t| {
                t.placeholder("attic-cache")
                    .filter(Filter::NoSpaces)
                    .max_len(63)
            }),
            access_key: input(window, cx, |t| t.filter(Filter::NoSpaces)),
            secret_key: input(window, cx, |t| t.secret().filter(Filter::NoSpaces)),
            storage_test: Job::Idle,
            backups: defaults.backup.litestream,
            backup_prefix: input(window, cx, |t| {
                t.with_text(defaults.backup.prefix.clone())
                    .filter(Filter::NoSpaces)
            }),
            scan: Job::Idle,
            scanned: None,
            restore: false,
            public_url: input(window, cx, |t| {
                t.with_text(defaults.attic.public_url.clone())
                    .filter(Filter::NoSpaces)
            }),
            cache_name: input(window, cx, |t| {
                t.with_text(defaults.attic.cache_name.clone())
                    .filter(Filter::NoSpaces)
                    .max_len(50)
            }),
            port: input(window, cx, |t| {
                t.with_text(defaults.attic.listen_port.to_string())
                    .filter(Filter::Digits)
                    .max_len(5)
            }),
            proxy: input(window, cx, |t| {
                t.placeholder("10.8.0.1").filter(Filter::NoSpaces)
            }),
            retention: input(window, cx, |t| {
                t.with_text(defaults.attic.retention_days.to_string())
                    .filter(Filter::Digits)
                    .max_len(4)
            }),
            webhook: input(window, cx, |t| {
                t.placeholder("https://discord.com/api/webhooks/…")
                    .secret()
                    .filter(Filter::NoSpaces)
            }),
            interval: defaults.updates.check_interval_hours,
            reminder: defaults.updates.reminder_after_days,
            discord_test: Job::Idle,
            keys: Vec::new(),
            pin: input(window, cx, |t| {
                t.secret().filter(Filter::Digits).max_len(32)
            }),
            pin_again: input(window, cx, |t| {
                t.secret().filter(Filter::Digits).max_len(32)
            }),
            idle: defaults.ui.idle_lock_minutes,
            shown: BTreeSet::new(),
            confirm: false,
            install: InstallView::default(),
            outcome: None,
            copied: None,
            notice: None,
            host,
        };
        this.add_key(window, cx);
        if start.example {
            this.fill_example(start.step, cx);
        }
        match start.step {
            Step::Install if start.example => this.start_install(window, cx),
            Step::Done if start.example => {
                this.outcome = Some(crate::demo::outcome());
                this.go(Step::Done, window, cx);
            }
            step => this.go(step, window, cx),
        }
        this
    }

    /// Example answers for the demo's screenshots: what a filled-in step looks like.
    fn fill_example(&mut self, step: Step, cx: &mut Context<Self>) {
        let set = |e: &Entity<TextInput>, text: &str, cx: &mut Context<Self>| {
            e.update(cx, |t, cx| t.set_text(text, cx));
        };
        self.disk_ix = Some(0);
        self.erase = step > Step::Disk;
        set(&self.hostname, "attic", cx);
        set(&self.bucket, "attic-cache", cx);
        set(&self.access_key, "JH2K8Q5WZ1M4X7C0V3B6", cx);
        set(&self.secret_key, "f3Kd9sLq2Zx8Vb1Nm4Pw7Rt0Yu6Hj5Gc", cx);
        set(&self.proxy, "10.8.0.1", cx);
        set(
            &self.webhook,
            "https://discord.com/api/webhooks/1311111111111111111/Xa9Bc8De7Fg6Hi5Jk4Lm3No2Pq1",
            cx,
        );
        set(
            &self.keys[0],
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIK0wmN/Cr3JXqmLW7u+g9pTh+Kd2s6dY1kQ3Xh4pZbRe cakes@universe",
            cx,
        );
        set(&self.pin, "246810", cx);
        set(&self.pin_again, "246810", cx);
        if step > Step::Storage {
            self.storage_test = Job::Done(Tested {
                ok: true,
                message: "Connected: attic-cache is reachable and the keys can list it.".into(),
            });
        }
        if step > Step::Restore {
            self.restore = true;
            self.scanned = Some(self.scan_key(cx));
            self.scan = Job::Done(Ok(Backup::Found {
                latest: Some("2026-12-02T04:00:12Z".into()),
                txid: Some("0000000000000a3f".into()),
            }));
        }
        self.furthest = step.min(Step::Review);
    }

    // ---- reading the answers ----

    fn text(e: &Entity<TextInput>, cx: &App) -> String {
        e.read(cx).text().trim().to_string()
    }

    /// The answers as they stand.
    pub(crate) fn form(&self, cx: &App) -> Form {
        let t = |e: &Entity<TextInput>| Self::text(e, cx);
        let mut extra: Vec<FieldError> = Vec::new();
        let mut s = Settings {
            hostname: t(&self.hostname),
            ..Settings::default()
        };
        s.network.mode = if self.net_static {
            NetworkMode::Static
        } else {
            NetworkMode::Dhcp
        };
        s.network.interface = self
            .iface_ix
            .checked_sub(1)
            .and_then(|i| self.live.ifaces.get(i))
            .map(|i| i.name.clone())
            .unwrap_or_default();
        s.network.address = t(&self.address);
        let prefix = t(&self.prefix);
        s.network.prefix = if prefix.is_empty() {
            None
        } else {
            number(&prefix, "network.prefix", "a prefix length", &mut extra)
        };
        s.network.gateway = t(&self.gateway);
        s.network.dns = split_list(&t(&self.dns));

        s.storage = if self.hetzner {
            let mut st = Storage::default();
            st.apply_hetzner_preset(HetznerRegion::ALL[self.region_ix.min(2)]);
            st
        } else {
            Storage {
                endpoint: t(&self.endpoint),
                region: t(&self.s3_region),
                ..Storage::default()
            }
        };
        s.storage.bucket = t(&self.bucket);

        s.backup.litestream = self.backups;
        s.backup.prefix = t(&self.backup_prefix);

        s.attic.public_url = t(&self.public_url);
        s.attic.cache_name = t(&self.cache_name);
        if let Some(p) = number(&t(&self.port), "attic.listen_port", "a port", &mut extra) {
            s.attic.listen_port = p;
        }
        s.attic.allowed_proxy = t(&self.proxy);
        if let Some(d) = number(
            &t(&self.retention),
            "attic.retention_days",
            "the days to keep paths",
            &mut extra,
        ) {
            s.attic.retention_days = d;
        }

        s.updates.check_interval_hours = self.interval;
        s.updates.reminder_after_days = self.reminder;
        s.ssh.authorized_keys = self.keys.iter().map(t).filter(|k| !k.is_empty()).collect();
        s.ui.idle_lock_minutes = self.idle;

        let nonempty = |s: String| (!s.is_empty()).then_some(s);
        Form {
            disk: self
                .disk_ix
                .and_then(|i| self.disks.as_ref().ok()?.get(i))
                .map(|d| d.path.clone()),
            erase: self.erase,
            settings: s,
            secrets: Secrets {
                s3_access_key_id: nonempty(t(&self.access_key)),
                s3_secret_access_key: nonempty(t(&self.secret_key)),
                discord_webhook_url: nonempty(t(&self.webhook)),
                ..Secrets::default()
            },
            pin: t(&self.pin),
            pin_again: t(&self.pin_again),
            restore: self.restore && self.backups,
            restore_timestamp: None,
            ci_token_days: crate::model::CI_TOKEN_DAYS,
            extra_errors: extra,
        }
    }

    /// The problems shown on the current step (none until the person tried to go on).
    pub(crate) fn shown_errors(&self, cx: &App) -> ValidationErrors {
        if self.shown.contains(&self.step) {
            self.form(cx).errors_for(self.step)
        } else {
            ValidationErrors::default()
        }
    }

    /// The SSH key inputs that hold a key, by their place in the list the settings get.
    pub(crate) fn key_index(&self, cx: &App) -> Vec<usize> {
        self.keys
            .iter()
            .enumerate()
            .filter(|(_, k)| !Self::text(k, cx).is_empty())
            .map(|(i, _)| i)
            .collect()
    }

    // ---- moving between steps ----

    pub(crate) fn go(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        if step > self.furthest {
            self.furthest = step;
        }
        self.confirm = false;
        match step {
            Step::Restore => self.look_for_backup(false, cx),
            Step::Network => self.live = self.host.live(),
            _ => {}
        }
        let first = match step {
            Step::Network => Some(self.hostname.clone()),
            Step::Storage => Some(if self.hetzner {
                self.bucket.clone()
            } else {
                self.endpoint.clone()
            }),
            Step::Attic => Some(self.public_url.clone()),
            Step::Updates => Some(self.webhook.clone()),
            Step::Access => self.keys.first().cloned(),
            _ => None,
        };
        match first {
            Some(f) => f.update(cx, |t, cx| t.focus(window, cx)),
            None => self.focus.focus(window, cx),
        }
        cx.notify();
    }

    pub(crate) fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.step;
        match step {
            Step::Welcome => return self.go(Step::Disk, window, cx),
            Step::Review => {
                let form = self.form(cx);
                match form.first_bad_step() {
                    Some(bad) => {
                        self.shown.insert(bad);
                        self.go(bad, window, cx);
                    }
                    None => {
                        self.confirm = true;
                        cx.notify();
                    }
                }
                return;
            }
            Step::Install | Step::Done => return,
            _ => {}
        }
        let form = self.form(cx);
        if !form.errors_for(step).is_empty() {
            self.shown.insert(step);
            cx.notify();
            return;
        }
        self.shown.remove(&step);
        if step == Step::Network && self.net_static {
            let host = self.host.clone();
            let network = form.settings.network.clone();
            self.net_note = Some(host.apply_static(&network))
                .filter(|r| r.as_ref().map_or(true, |s| !s.is_empty()));
        }
        if step == Step::Restore && matches!(self.scan, Job::Running) {
            return;
        }
        self.go(step.next(), window, cx);
    }

    pub(crate) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm {
            self.confirm = false;
            cx.notify();
            return;
        }
        if self.step > Step::Welcome && self.step <= Step::Review {
            let to = self.step.prev();
            self.go(to, window, cx);
        }
    }

    /// The rail: only steps already reached, and never once the install started.
    pub(crate) fn jump(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let to = Step::from_index(ix);
        if self.step >= Step::Install || to > self.furthest || to >= Step::Install {
            return;
        }
        self.go(to, window, cx);
    }

    // ---- per-step actions ----

    pub(crate) fn pick_disk(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.disk_ix != Some(ix) {
            self.erase = false;
        }
        self.disk_ix = Some(ix);
        cx.notify();
    }

    pub(crate) fn set_erase(&mut self, on: bool, cx: &mut Context<Self>) {
        self.erase = on;
        cx.notify();
    }

    pub(crate) fn set_static(&mut self, on: bool, cx: &mut Context<Self>) {
        self.net_static = on;
        self.net_note = None;
        cx.notify();
    }

    pub(crate) fn set_iface(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.iface_ix = ix;
        cx.notify();
    }

    pub(crate) fn set_hetzner(&mut self, on: bool, cx: &mut Context<Self>) {
        self.hetzner = on;
        self.storage_test = Job::Idle;
        cx.notify();
    }

    pub(crate) fn set_region(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.region_ix = ix;
        self.storage_test = Job::Idle;
        cx.notify();
    }

    pub(crate) fn test_storage(&mut self, cx: &mut Context<Self>) {
        let form = self.form(cx);
        let errs = form.errors_for(Step::Storage);
        if !errs.is_empty() {
            self.shown.insert(Step::Storage);
            cx.notify();
            return;
        }
        self.storage_test = Job::Running;
        cx.notify();
        let host = self.host.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.test_storage(&form.settings, &form.secrets) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.storage_test = Job::Done(result);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn set_backups(&mut self, on: bool, cx: &mut Context<Self>) {
        self.backups = on;
        if !on {
            self.restore = false;
        }
        self.look_for_backup(false, cx);
        cx.notify();
    }

    pub(crate) fn set_restore(&mut self, on: bool, cx: &mut Context<Self>) {
        self.restore = on;
        cx.notify();
    }

    fn scan_key(&self, cx: &App) -> String {
        let f = self.form(cx);
        format!(
            "{} {} {} {}",
            f.settings.storage.endpoint,
            f.settings.storage.bucket,
            f.settings.backup.prefix,
            f.secrets.s3_access_key_id.unwrap_or_default()
        )
    }

    /// Look in the bucket for a Litestream backup; `again` looks even if nothing changed.
    pub(crate) fn look_for_backup(&mut self, again: bool, cx: &mut Context<Self>) {
        if !self.backups {
            self.scan = Job::Idle;
            self.scanned = None;
            return;
        }
        let key = self.scan_key(cx);
        if !again && self.scanned.as_deref() == Some(key.as_str()) {
            return;
        }
        if matches!(self.scan, Job::Running) {
            return;
        }
        self.scanned = Some(key);
        self.scan = Job::Running;
        let form = self.form(cx);
        let host = self.host.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.find_backup(&form.settings, &form.secrets) })
                .await;
            let _ = this.update(cx, |this, cx| {
                // A backup found: restoring it is what someone who has one usually wants.
                this.restore = matches!(result, Ok(Backup::Found { .. }));
                this.scan = Job::Done(result);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn test_discord(&mut self, cx: &mut Context<Self>) {
        let url = Self::text(&self.webhook, cx);
        if url.is_empty() {
            self.discord_test = Job::Done(Tested {
                ok: false,
                message: "Paste the webhook URL first.".into(),
            });
            cx.notify();
            return;
        }
        self.discord_test = Job::Running;
        cx.notify();
        let host = self.host.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.test_discord(&url) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.discord_test = Job::Done(result);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn step_interval(&mut self, by: i32, cx: &mut Context<Self>) {
        self.interval = step_u32(self.interval, by, 1, 168);
        cx.notify();
    }

    pub(crate) fn step_reminder(&mut self, by: i32, cx: &mut Context<Self>) {
        self.reminder = step_u32(self.reminder, by, 0, 365);
        cx.notify();
    }

    pub(crate) fn step_idle(&mut self, by: i32, cx: &mut Context<Self>) {
        self.idle = step_u32(self.idle, by, 1, 240);
        cx.notify();
    }

    pub(crate) fn add_key(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.keys.len() >= MAX_KEYS {
            return;
        }
        let key = input(window, cx, |t| {
            t.placeholder("ssh-ed25519 AAAA… you@machine")
        });
        self.keys.push(key);
        cx.notify();
    }

    pub(crate) fn add_key_and_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.add_key(window, cx);
        if let Some(k) = self.keys.last() {
            k.update(cx, |t, cx| t.focus(window, cx));
        }
    }

    // ---- install ----

    pub(crate) fn start_install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = self.form(cx);
        if let Some(bad) = form.first_bad_step() {
            self.shown.insert(bad);
            return self.go(bad, window, cx);
        }
        let Some(system) = self.system.clone() else {
            self.notice = Some(
                "This installer does not know which system to install: start it with --system or $CAKEOS_ATTIC_SYSTEM."
                    .into(),
            );
            self.confirm = false;
            cx.notify();
            return;
        };
        self.notice = None;
        let plan = crate::headless::plan(&form, system, &self.root);
        self.install = InstallView {
            stages: Stage::for_plan(plan.restore)
                .into_iter()
                .map(|s| (s, StageState::Waiting))
                .collect(),
            log: VecDeque::new(),
            failed: None,
            running: true,
        };
        self.go(Step::Install, window, cx);

        let (tx, mut rx) = mpsc::unbounded::<Result<Event, Result<Outcome, (Stage, String)>>>();
        let host = self.host.clone();
        std::thread::spawn(move || {
            let events = tx.clone();
            let result = host::install(host.as_ref(), &plan, &mut |e| {
                let _ = events.unbounded_send(Ok(e));
            });
            let _ = tx.unbounded_send(Err(result));
        });
        cx.spawn(async move |this, cx| {
            while let Some(first) = rx.next().await {
                // Take whatever else is waiting too: one redraw per batch, not per line.
                let mut batch = vec![first];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }
                let done = this.update(cx, |this, cx| {
                    let mut done = false;
                    for item in batch {
                        done |= this.on_install(item);
                    }
                    cx.notify();
                    done
                });
                if done.unwrap_or(true) {
                    break;
                }
            }
        })
        .detach();
    }

    /// One thing the install reported. True once it ended.
    fn on_install(&mut self, item: Result<Event, Result<Outcome, (Stage, String)>>) -> bool {
        let set = |v: &mut InstallView, stage: Stage, state: StageState| {
            if let Some(s) = v.stages.iter_mut().find(|(s, _)| *s == stage) {
                s.1 = state;
            }
        };
        match item {
            Ok(Event::Started(s)) => set(&mut self.install, s, StageState::Running),
            Ok(Event::Finished(s)) => set(&mut self.install, s, StageState::Done),
            Ok(Event::Log(line)) => {
                if self.install.log.len() == LOG_LINES {
                    self.install.log.pop_front();
                }
                self.install.log.push_back(line);
            }
            Err(Ok(outcome)) => {
                self.install.running = false;
                self.outcome = Some(outcome);
                self.step = Step::Done;
                self.furthest = Step::Done;
                return true;
            }
            Err(Err((stage, message))) => {
                set(&mut self.install, stage, StageState::Failed);
                self.install.running = false;
                self.install.failed = Some((stage, message));
                return true;
            }
        }
        false
    }

    pub(crate) fn back_to_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.install = InstallView::default();
        self.go(Step::Review, window, cx);
    }

    // ---- done ----

    pub(crate) fn copy(&mut self, what: &'static str, cx: &mut Context<Self>) {
        let Some(o) = &self.outcome else { return };
        let text = match what {
            "key" => o.public_key.clone(),
            _ => o.ci_token.clone(),
        };
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.copied = Some(what);
            cx.notify();
        }
    }

    pub(crate) fn reboot(&mut self, cx: &mut Context<Self>) {
        let host = self.host.clone();
        match host.reboot() {
            Ok(()) => cx.quit(),
            Err(e) => {
                self.notice = Some(e);
                cx.notify();
            }
        }
    }

    /// Write the Done screen's values for the console and leave.
    pub(crate) fn show_as_text(&mut self, cx: &mut Context<Self>) {
        let Some(o) = &self.outcome else { return };
        let mut text = format!(
            "CakeOS Attic is installed.\n\nOn every CakeOS machine:\n  substituters = {}\n",
            o.substituter
        );
        if let Some(k) = &o.public_key {
            text.push_str(&format!("  trusted-public-keys = {k}\n"));
        }
        if let Some(t) = &o.ci_token {
            text.push_str(&format!(
                "\nCI push token (expires {}):\n{t}\n",
                o.ci_token_expires.as_deref().unwrap_or("in a year")
            ));
        }
        let path = std::path::Path::new(DONE_TEXT);
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                cakeos_attic_settings::fsio::atomic_write(path, text.as_bytes(), 0o600)
                    .map_err(std::io::Error::other)
            });
        match written {
            Ok(()) => std::process::exit(EXIT_SHOW_TEXT),
            Err(e) => {
                self.notice = Some(format!("{DONE_TEXT}: {e}"));
                cx.notify();
            }
        }
    }

    pub(crate) fn open_shell(&mut self, _: &mut Context<Self>) {
        std::process::exit(EXIT_SHELL);
    }
}

fn step_u32(v: u32, by: i32, min: u32, max: u32) -> u32 {
    (i64::from(v) + i64::from(by)).clamp(i64::from(min), i64::from(max)) as u32
}

/// Open the setup window.
pub fn open(start: Start, cx: &mut App) {
    let options = haiiro_gpui::window_options("cakeos-attic-setup", cx);
    cx.open_window(options, |window, cx| {
        cx.new(|cx| Setup::new(start, window, cx))
    })
    .expect("the setup window opens");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinners_stay_in_range() {
        assert_eq!(step_u32(1, -1, 1, 168), 1);
        assert_eq!(step_u32(6, 1, 1, 168), 7);
        assert_eq!(step_u32(168, 5, 1, 168), 168);
        assert_eq!(step_u32(0, -1, 0, 365), 0);
    }
}
