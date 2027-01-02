//! cakeos-installer: the graphical CakeOS installer, in haiiro, run by cage on tty1 of the ISO.
//!
//! It asks the questions, one step a window beside a rail of the steps, over live blobs, and
//! hands the answers to `cake-install-backend.sh`, which the text installer drives too.
//!
//! `cakeos-installer [--step <id>]`. `CAKEOS_INSTALLER_BACKEND` and `CAKEOS_INSTALLER_RUN`
//! point it at another backend and run directory (the harness's fake one).
//! `CAKEOS_REDUCED_MOTION=1`, or the tiny-skia renderer (`ICED_BACKEND=tiny-skia`, set here
//! when only CPU adapters exist and by the launcher when the first try fails), holds the blobs
//! still and cuts every transition. `--probe-gpu` exits 3 without a GPU.

mod backend;
mod blobs;
mod model;
mod view;

use std::time::{Duration, Instant};

use haiiro_iced::iced::keyboard::{Key, key::Named};
use haiiro_iced::iced::widget::{Id, operation};
use haiiro_iced::iced::{self, Size, Subscription, Task, event, window};
use haiiro_iced::{app, theme};

use backend::Paths;
use model::{Answers, Install, Machine, Phase, STEPS, Step, Wifi};

pub struct App {
    paths: Paths,
    /// Blobs still, transitions cut.
    still: bool,
    /// Drawn on the CPU: the blobs step less often.
    software: bool,
    size: Size,
    sky: blobs::Sky,
    last_tick: Option<Instant>,
    spinner: usize,
    /// The step on screen, and how many times the step changed (the transition's key).
    current: usize,
    moves: usize,
    machine: Machine,
    answers: Answers,
    wifi: Wifi,
    zone_filter: String,
    mainframe_asked: u64,
    install: Install,
}

#[derive(Debug, Clone)]
pub enum Message {
    Resized(Size),
    Tick(Instant),
    Spin,
    Key(Named),
    Go(usize),
    Start,
    Leave(&'static str),
    Reboot,
    Probe,
    Probed(Result<backend::Probe, String>),
    Timezones(Vec<String>),
    MainframeAsk(u64),
    /// The device and the kernel the probe numbered `.0` found, each empty when there is none.
    Mainframe(u64, String, String),
    Scan,
    Scanned(Vec<String>),
    Ssid(String),
    WifiPassword(String),
    Connect,
    Connected(Result<(), String>),
    Disk(String),
    Desktop(String),
    Hostname(String),
    Username(String),
    UserPassword(String),
    UserPasswordAgain(String),
    RootPassword(String),
    RootPasswordAgain(String),
    AutoLogin(bool),
    UseMainframe(bool),
    MainframeSsh(bool),
    ZoneFilter(String),
    Zone(String),
    ZoneMove(i32),
    Layout(String),
    HuQwerty(bool),
    Group(&'static str, bool),
    Hardware(&'static str, bool),
    Kernel(String),
    Swap(i32),
    TmpfsTmp(bool),
    TmpfsEtc(bool),
    ShowLog,
    Installed(backend::Event),
}

pub const ZONES_ID: &str = "zones";
pub const ZONE_ROW: f32 = 28.;

impl App {
    fn new(start: usize) -> (Self, Task<Message>) {
        let paths = Paths::from_env();
        let reduced = std::env::var("CAKEOS_REDUCED_MOTION").is_ok_and(|v| v == "1");
        let software = std::env::var("ICED_BACKEND").is_ok_and(|v| v.contains("tiny-skia"));
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(7);
        let app = Self {
            paths: paths.clone(),
            still: reduced || software,
            software,
            size: Size::new(1280., 800.),
            sky: blobs::Sky::new(seed),
            last_tick: None,
            spinner: 0,
            current: start,
            moves: 0,
            machine: Machine::default(),
            answers: Answers::default(),
            wifi: Wifi::default(),
            zone_filter: String::new(),
            mainframe_asked: 0,
            install: Install::default(),
        };
        let tasks = Task::batch([
            Task::perform(backend::probe(paths.clone()), Message::Probed),
            Task::perform(backend::timezones(paths.clone()), Message::Timezones),
            Task::done(Message::MainframeAsk(0)),
            app.focus_for(start),
            // `--step install` runs the install straight away (the harness's fake backend)
            if STEPS[start] == Step::Install {
                Task::done(Message::Start)
            } else {
                Task::none()
            },
        ]);
        (app, tasks)
    }

    fn step(&self) -> Step {
        STEPS[self.current]
    }

    fn valid(&self, step: Step) -> bool {
        let a = &self.answers;
        match step {
            Step::Disk => !a.disk.is_empty(),
            Step::Desktop => !a.desktop.is_empty(),
            Step::Account => a.account_valid(),
            Step::Region => !a.time_zone.is_empty() && !a.layouts.is_empty(),
            Step::System => a.swap_valid(),
            Step::Install => false,
            _ => true,
        }
    }

    /// The furthest step that can be opened: the first one still missing an answer.
    fn reachable(&self) -> usize {
        STEPS
            .iter()
            .position(|s| !self.valid(*s))
            .unwrap_or(STEPS.len() - 1)
    }

    fn installing(&self) -> bool {
        self.install.phase != Phase::Idle
    }

    fn reviewing(&self) -> bool {
        self.current == STEPS.len() - 2
    }

    pub fn compact(&self) -> bool {
        self.size.height < 860. || self.size.width < 1280.
    }

    fn go(&mut self, i: usize) -> Task<Message> {
        if self.installing() || i > self.reachable().min(STEPS.len() - 2) || i == self.current {
            return Task::none();
        }
        self.current = i;
        self.moves += 1;
        self.focus_for(i)
    }

    /// Where the keyboard starts on a step.
    fn focus_for(&self, i: usize) -> Task<Message> {
        let id = match STEPS[i] {
            Step::Disk => "disks",
            Step::Desktop => "desktops",
            Step::Account => "hostname",
            Step::Region => "zone-search",
            _ => return Task::none(),
        };
        operation::focus(Id::new(id))
    }

    fn ask_mainframe(&mut self) -> Task<Message> {
        self.mainframe_asked += 1;
        let n = self.mainframe_asked;
        Task::perform(tokio::time::sleep(Duration::from_millis(400)), move |_| {
            Message::MainframeAsk(n)
        })
    }

    pub fn zone_matches(&self) -> Vec<&String> {
        let needle = self.zone_filter.to_lowercase().replace(' ', "_");
        self.machine
            .timezones
            .iter()
            .filter(|z| z.to_lowercase().contains(&needle))
            .collect()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let a = &mut self.answers;
        match message {
            Message::Resized(size) => {
                self.size = size;
                self.sky.resize(size.width, size.height, self.still);
            }
            Message::Tick(now) => {
                let dt = self
                    .last_tick
                    .map(|t| now.duration_since(t).as_secs_f32())
                    .unwrap_or(1. / 30.);
                self.last_tick = Some(now);
                self.sky.advance(dt);
            }
            Message::Spin => self.spinner = self.spinner.wrapping_add(1),
            Message::Key(Named::PageDown) => {
                if self.valid(self.step()) && !self.reviewing() {
                    return self.go(self.current + 1);
                }
            }
            Message::Key(Named::PageUp) => {
                if self.current > 0 {
                    return self.go(self.current - 1);
                }
            }
            Message::Key(_) => {}
            Message::Go(i) => return self.go(i),
            Message::Start => {
                if self.installing() {
                    return Task::none();
                }
                self.current = STEPS.len() - 1;
                self.moves += 1;
                self.install = Install {
                    phase: Phase::Running,
                    show_log: false,
                    ..Install::default()
                };
                let answers = self.answers.json(self.machine.ram_gb);
                match backend::write_answers(&self.paths, &answers) {
                    Ok(file) => {
                        return Task::run(backend::install(self.paths.clone(), file), Message::Installed);
                    }
                    Err(e) => {
                        self.install.error = e;
                        self.install.phase = Phase::Failed;
                        self.install.show_log = true;
                    }
                }
            }
            Message::Installed(backend::Event::Line(line)) => self.install.consume(line),
            Message::Installed(backend::Event::Exited(code)) => {
                if code == 0 {
                    self.install.phase = Phase::Done;
                } else {
                    self.install.phase = Phase::Failed;
                    self.install.show_log = true;
                    if self.install.error.is_empty() {
                        self.install.error = format!("The installer stopped with status {code}.");
                    }
                }
            }
            Message::ShowLog => self.install.show_log = !self.install.show_log,
            Message::Leave(next) => {
                backend::leave(&self.paths, next);
                return iced::exit();
            }
            Message::Reboot => backend::reboot(),
            Message::Probe => {
                self.machine.probing = true;
                return Task::perform(backend::probe(self.paths.clone()), Message::Probed);
            }
            Message::Probed(result) => {
                self.machine.probing = false;
                match result {
                    Ok(p) => {
                        self.machine.probe_error.clear();
                        self.machine.online = p.online;
                        self.machine.has_wifi = p.wifi;
                        self.machine.ram_gb = p.ram_gb;
                        self.machine.disks = p.disks;
                        self.machine.desktops = p.desktops;
                        if a.swap_size.is_empty() {
                            a.swap_size = p.swap_default;
                        }
                        let mut tasks = Vec::new();
                        if self.machine.disks.len() == 1 && a.disk.is_empty() {
                            a.disk = self.machine.disks[0].path.clone();
                            tasks.push(self.ask_mainframe());
                        }
                        // offline with a Wi-Fi adapter: have the networks listed already
                        if !self.machine.online && self.machine.has_wifi && self.wifi.networks.is_empty() {
                            tasks.push(self.update(Message::Scan));
                        }
                        return Task::batch(tasks);
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        self.machine.probe_error = e;
                    }
                }
            }
            Message::Timezones(zones) => self.machine.timezones = zones,
            Message::MainframeAsk(n) => {
                if n == self.mainframe_asked {
                    return Task::perform(
                        backend::mainframe(self.paths.clone(), a.username.clone(), a.disk.clone()),
                        move |(device, kernel)| Message::Mainframe(n, device, kernel),
                    );
                }
            }
            Message::Mainframe(n, device, kernel) => {
                // a slow probe must not overwrite the answer to a newer question
                if n == self.mainframe_asked {
                    if device.is_empty() {
                        a.mainframe = false;
                    }
                    self.machine.mainframe_device = device;
                    a.recognised(&self.machine.pc_kernel, &kernel);
                    self.machine.pc_kernel = kernel;
                }
            }
            Message::Scan => {
                self.wifi.scanning = true;
                self.wifi.error.clear();
                return Task::perform(backend::wifi_scan(self.paths.clone()), Message::Scanned);
            }
            Message::Scanned(networks) => {
                self.wifi.scanning = false;
                if networks.is_empty() {
                    self.wifi.error = "No networks found.".into();
                }
                self.wifi.networks = networks;
            }
            Message::Ssid(ssid) => {
                self.wifi.ssid = ssid;
                return operation::focus(Id::new("wifi-password"));
            }
            Message::WifiPassword(p) => self.wifi.password = p,
            Message::Connect => {
                if self.wifi.connecting || self.wifi.ssid.is_empty() {
                    return Task::none();
                }
                self.wifi.connecting = true;
                self.wifi.error.clear();
                let password = std::mem::take(&mut self.wifi.password);
                return Task::perform(
                    backend::wifi_connect(self.paths.clone(), self.wifi.ssid.clone(), password),
                    Message::Connected,
                );
            }
            Message::Connected(result) => {
                self.wifi.connecting = false;
                match result {
                    Ok(()) => self.machine.online = true,
                    Err(e) => self.wifi.error = e,
                }
            }
            Message::Disk(d) => {
                if a.disk != d {
                    a.disk = d;
                    return self.ask_mainframe();
                }
            }
            Message::Desktop(d) => a.desktop = d,
            Message::Hostname(v) => a.hostname = v,
            Message::Username(v) => {
                if a.username != v {
                    a.username = v;
                    return self.ask_mainframe();
                }
            }
            Message::UserPassword(v) => a.user_password = v,
            Message::UserPasswordAgain(v) => a.user_password_again = v,
            Message::RootPassword(v) => a.root_password = v,
            Message::RootPasswordAgain(v) => a.root_password_again = v,
            Message::AutoLogin(v) => a.auto_login = v,
            Message::UseMainframe(v) => a.mainframe = v,
            Message::MainframeSsh(v) => a.mainframe_ssh = v,
            Message::ZoneFilter(v) => self.zone_filter = v,
            Message::Zone(z) => a.time_zone = z,
            Message::ZoneMove(by) => {
                let matches = self.zone_matches();
                if matches.is_empty() {
                    return Task::none();
                }
                let at = matches.iter().position(|z| **z == self.answers.time_zone);
                let next = match at {
                    None => 0,
                    Some(i) => (i as i64 + i64::from(by)).clamp(0, matches.len() as i64 - 1) as usize,
                };
                self.answers.time_zone = matches[next].clone();
                // keep the chosen row in view, two rows down from the top
                let y = (next.saturating_sub(2)) as f32 * ZONE_ROW;
                return operation::scroll_to(
                    Id::new(ZONES_ID),
                    iced::widget::scrollable::AbsoluteOffset { x: 0., y },
                );
            }
            Message::Layout(l) => {
                let on = !a.layouts.contains(&l);
                let next = model::toggled(&a.layouts, &l, on);
                if !next.is_empty() {
                    a.layouts = next;
                }
            }
            Message::HuQwerty(v) => a.hu_qwerty = v,
            Message::Group(g, on) => a.groups = model::toggled(&a.groups, g, on),
            Message::Hardware(h, on) => a.hardware = model::toggled(&a.hardware, h, on),
            // The name and not the row: the list grows when this PC is recognised.
            Message::Kernel(id) => {
                if self.machine.kernels().iter().any(|k| k.0 == id) {
                    a.kernel = id;
                    a.kernel_by_hand = true;
                }
            }
            Message::Swap(by) => {
                let n = a.swap_number().unwrap_or(1) as i64 + i64::from(by);
                a.swap_size = format!("{}G", n.clamp(1, 256));
            }
            Message::TmpfsTmp(v) => a.tmpfs_tmp = v,
            Message::TmpfsEtc(v) => a.tmpfs_etc = v,
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![event::listen_with(|event, status, _| match event {
            iced::Event::Window(window::Event::Opened { size, .. })
            | iced::Event::Window(window::Event::Resized(size)) => Some(Message::Resized(size)),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: Key::Named(n @ (Named::PageUp | Named::PageDown)),
                ..
            }) if status == event::Status::Ignored => Some(Message::Key(n)),
            _ => None,
        })];
        if !self.still {
            // nixos-install wants the CPU more than the background does, and without a GPU
            // every frame is drawn on the CPU too
            let fps = match (self.install.phase == Phase::Running, self.software) {
                (true, _) => 8,
                (false, false) => 30,
                (false, true) => 15,
            };
            subs.push(iced::time::every(Duration::from_millis(1000 / fps)).map(Message::Tick));
        }
        if self.install.phase == Phase::Running && !self.still {
            subs.push(iced::time::every(Duration::from_millis(125)).map(|_| Message::Spin));
        }
        Subscription::batch(subs)
    }
}

/// `--probe-gpu`'s exit status when only CPU adapters can draw.
const CPU_ONLY: i32 = 3;

/// Whether wgpu finds nothing but CPU adapters (llvmpipe, lavapipe) or none at all, as in a VM
/// without 3D. They draw, so the launcher's retry never runs, but a whole window of them takes
/// most of the cores.
fn cpu_only() -> bool {
    use iced::wgpu;
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
    instance
        .enumerate_adapters(wgpu::Backends::from_env().unwrap_or_default())
        .iter()
        .all(|a| a.get_info().device_type == wgpu::DeviceType::Cpu)
}

/// Whether `probe` says only the CPU can draw. One still running after `limit` is stopped and
/// counts as yes: a driver that hangs when asked would hang the window too.
fn says_cpu_only(mut probe: std::process::Command, limit: Duration) -> bool {
    let Ok(mut child) = probe.spawn() else {
        return false;
    };
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code() == Some(CPU_ONLY),
            Ok(None) if start.elapsed() < limit => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return true;
            }
        }
    }
}

/// Ask a second copy of this program, so that no thread of a GPU driver runs in this one yet
/// when the environment changes. A probe that fails leaves iced to choose.
fn use_software_without_a_gpu() {
    if std::env::var_os("ICED_BACKEND").is_some() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut probe = std::process::Command::new(exe);
    probe.arg("--probe-gpu");
    if says_cpu_only(probe, Duration::from_secs(15)) {
        eprintln!("no GPU: drawing in software");
        // SAFETY: called first thing in main, before any other thread exists.
        unsafe { std::env::set_var("ICED_BACKEND", "tiny-skia") };
    }
}

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--probe-gpu") {
        std::process::exit(if cpu_only() { CPU_ONLY } else { 0 });
    }
    if args.iter().any(|a| a == "--list-steps") {
        for s in STEPS {
            println!("{}", s.id());
        }
        return Ok(());
    }
    let start = args
        .iter()
        .position(|a| a == "--step")
        .and_then(|i| args.get(i + 1))
        .and_then(|id| STEPS.iter().position(|s| s.id() == id))
        .unwrap_or(0);
    use_software_without_a_gpu();
    let application = iced::application(move || App::new(start), App::update, App::view)
        .title("CakeOS Installer")
        .subscription(App::subscription)
        .theme(|_: &App| theme())
        .decorations(false)
        .window_size((1280., 800.));
    app(application).run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gpu_probe_answers_or_is_given_up_on() {
        let says = |script: &str, limit| {
            let mut sh = std::process::Command::new("sh");
            sh.args(["-c", script]);
            says_cpu_only(sh, limit)
        };
        let enough = Duration::from_secs(10);
        assert!(says("exit 3", enough));
        assert!(!says("exit 0", enough));
        assert!(!says("kill -SEGV $$", enough));
        // a hung driver
        assert!(says("exec sleep 30", Duration::from_millis(100)));
    }

    #[test]
    fn a_stale_mainframe_answer_is_dropped() {
        let (mut app, _) = App::new(0);
        // two questions asked, the second one the current one
        app.mainframe_asked = 2;
        let _ = app.update(Message::Mainframe(2, "/dev/sdb1".into(), "cachyos-v3".into()));
        app.answers.mainframe = true;
        // the first question's answer, late: an empty one would also switch the mainframe off
        let _ = app.update(Message::Mainframe(1, String::new(), String::new()));
        assert_eq!(app.machine.mainframe_device, "/dev/sdb1");
        assert!(app.answers.mainframe);
        assert_eq!(app.answers.kernel, "cachyos-v3");
    }

    #[test]
    fn the_kernel_for_this_pc_is_picked_but_not_over_a_choice() {
        let (mut app, _) = App::new(0);
        let found = |app: &mut App, device: &str, kernel: &str| {
            let _ = app.update(Message::Mainframe(0, device.into(), kernel.into()));
        };
        let ids = |app: &App| -> Vec<String> { app.machine.kernels().into_iter().map(|k| k.0).collect() };
        // any other machine: not picked, not even listed
        found(&mut app, "", "");
        assert_eq!(app.answers.kernel, "latest");
        assert_eq!(ids(&app), ["latest", "cachyos", "lts"]);
        // this one
        found(&mut app, "/dev/sdb1", "cachyos-v3");
        assert_eq!(app.answers.kernel, "cachyos-v3");
        assert_eq!(ids(&app), ["cachyos-v3", "latest", "cachyos", "lts"]);
        // another user name after all
        found(&mut app, "", "");
        assert_eq!(app.answers.kernel, "latest");
        // turned off by hand, which a later look must not undo
        found(&mut app, "/dev/sdb1", "cachyos-v3");
        let _ = app.update(Message::Kernel("cachyos".into()));
        assert_eq!(app.answers.kernel, "cachyos");
        found(&mut app, "/dev/sdb1", "cachyos-v3");
        assert_eq!(app.answers.kernel, "cachyos");
        // picked by hand, then no longer this PC: it can't stay, nothing lists it any more
        let _ = app.update(Message::Kernel("cachyos-v3".into()));
        found(&mut app, "", "");
        assert_eq!(app.answers.kernel, "latest");
        // a click on a row that went away just before
        let _ = app.update(Message::Kernel("cachyos-v3".into()));
        assert_eq!(app.answers.kernel, "latest");
    }
}
