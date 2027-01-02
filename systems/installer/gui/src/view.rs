//! What the installer looks like: the live blobs under a veil, the step as a display title with
//! the prompt that would run it, the steps in a rail window and the current one in a window of
//! its own, back/next under them. Laid out like the shell's settings dashboard.

use haiiro_iced::iced::alignment::Horizontal;
use haiiro_iced::iced::keyboard::{Key, key::Named};
use haiiro_iced::iced::widget::{
    Column, Id, Row, Space, column, container, keyed_column, row, scrollable, stack,
};
use haiiro_iced::iced::{Alignment, Element, Length, Padding};
use haiiro_iced::shell::{code_block, display_title, heading};
use haiiro_iced::tokens::CH;
use haiiro_iced::{
    Frame, Ink, InkButton, Job, ListRow, Pixelate, PromptLine, Role, Seg, SettingRow, TextInput, Toggle,
    button_row, caption, chip, choice::segmented, choice::spin, draw, field_with_note, hint, hr, label,
    press, progress, scroll, seg, text, veil,
};

use crate::model::{self, GROUPS, HARDWARE, LAYOUTS, Phase, STAGES, STEPS, Step};
use crate::{App, Message, ZONE_ROW, ZONES_ID};

type El<'a> = Element<'a, Message>;

/// A line that wraps: body copy, rose narration, a love warning, a subtle caption.
fn line<'a>(words: impl Into<String>, ink: Ink) -> El<'a> {
    text(Role::Body, words).ink(ink).wrap().width(Length::Fill).into()
}

fn small<'a>(words: impl Into<String>, ink: Ink) -> El<'a> {
    text(Role::Caption, words)
        .ink(ink)
        .wrap()
        .width(Length::Fill)
        .into()
}

fn gap<'a>(h: f32) -> El<'a> {
    Space::new().height(h).into()
}

/// Two columns side by side.
fn halves<'a>(left: Vec<El<'a>>, right: Vec<El<'a>>) -> El<'a> {
    row![
        Column::with_children(left).width(Length::Fill),
        Column::with_children(right).width(Length::Fill),
    ]
    .spacing(24)
    .into()
}

fn buttons<'a>(items: Vec<El<'a>>) -> El<'a> {
    container(button_row(items))
        .padding(Padding {
            top: 12.,
            left: 8.,
            ..Padding::ZERO
        })
        .into()
}

/// An on/off setting: a SettingRow whose chip, or the row itself, flips it.
fn toggle<'a>(
    name: impl Into<String>,
    description: impl Into<String>,
    checked: bool,
    disabled: bool,
    on: impl Fn(bool) -> Message + 'a,
) -> El<'a> {
    let flip = on(!checked);
    press(
        SettingRow::new(name)
            .description(description)
            .disabled(disabled)
            .control(Toggle::new(checked).on_toggle(on).disabled(disabled)),
    )
    .width(Length::Fill)
    .on_press_maybe((!disabled).then_some(flip))
    .focusable(false)
    .into()
}

/// One row of a [`choices`] list.
pub struct Item {
    key: String,
    title: String,
    description: String,
    meta: String,
}

fn item(key: &str, title: &str, description: &str, meta: &str) -> Item {
    Item {
        key: key.into(),
        title: title.into(),
        description: description.into(),
        meta: meta.into(),
    }
}

/// One choice out of a few (disks, desktops, networks): the chosen row an overlay band with a
/// rose » in front, a subtle second line under the name and a value on the right. The list is
/// one tab stop; Up and Down move the choice.
fn choices<'a>(
    id: &'static str,
    items: Vec<Item>,
    current: &str,
    on: impl Fn(String) -> Message + Clone + 'a,
) -> El<'a> {
    let at = items.iter().position(|i| i.key == current);
    let keys: Vec<String> = items.iter().map(|i| i.key.clone()).collect();
    let rows = items.into_iter().map(|i| {
        let selected = i.key == current;
        let mut words = Column::new().spacing(2).width(Length::Fill).push(
            text(Role::Body, i.title)
                .ink(Ink::Text)
                .truncate()
                .width(Length::Fill),
        );
        if !i.description.is_empty() {
            words = words.push(small(i.description, Ink::Subtle));
        }
        let mut r = Row::new()
            .spacing(12)
            .push(
                text(Role::Body, if selected { "»" } else { "" })
                    .ink(Ink::Rose)
                    .width(CH),
            )
            .push(words);
        if !i.meta.is_empty() {
            r = r.push(text(Role::Body, i.meta).ink(if selected { Ink::Foam } else { Ink::Subtle }));
        }
        press(r)
            .width(Length::Fill)
            .padding([6., 8.])
            .on_press(on(i.key))
            .focusable(false)
            .paint(move |rd, b, s| {
                if selected {
                    draw::rect(rd, b, Ink::Overlay);
                } else if s.hovered {
                    draw::rect(rd, b, Ink::HighlightLow);
                }
            })
            .into()
    });
    let list: El<'a> = Column::with_children(rows).width(Length::Fill).into();
    if keys.is_empty() {
        return list;
    }
    press(list)
        .id(Id::new(id))
        .width(Length::Fill)
        .keys(move |key, _| {
            let by = match key {
                Key::Named(Named::ArrowUp) => -1i64,
                Key::Named(Named::ArrowDown) => 1,
                _ => return None,
            };
            let next = at.map_or(0, |i| (i as i64 + by).clamp(0, keys.len() as i64 - 1) as usize);
            Some(on(keys[next].clone()))
        })
        .into()
}

/// The prompt fields of a group line up after the longest prompt.
fn prompt_cells(prompts: &[(&str, &str)]) -> usize {
    prompts
        .iter()
        .map(|(user, label)| {
            PromptLine::new()
                .at()
                .path(*user)
                .arrow()
                .cmd(format!("{label}:"))
                .cells()
        })
        .max()
        .unwrap_or(0)
}

fn field<'a>(
    id: &'static str,
    user: &str,
    label: &str,
    cells: usize,
    value: &str,
    on: impl Fn(String) -> Message + 'a,
) -> TextInput<'a, Message> {
    TextInput::new(value)
        .prompt(user, label)
        .prompt_cells(cells)
        .id(Id::new(id))
        .on_input(on)
}

impl App {
    pub fn view(&self) -> El<'_> {
        let compact = self.compact();
        let side = if compact { 32. } else { 50. };
        let step = self.step();

        let head = row![
            container(display_title(step.id(), if compact { 96. } else { 120. })).width(Length::Fill),
            container(
                column![
                    El::from(PromptLine::shell("~/install", "cake-install").arg(step.id())),
                    caption("CakeOS · live system").ink(Ink::InkMuted),
                ]
                .spacing(4)
                .align_x(Horizontal::Right)
            )
            .padding(Padding {
                bottom: 10.,
                ..Padding::ZERO
            }),
        ]
        .spacing(24)
        .align_y(Alignment::End);

        let page = Pixelate::new(self.page(step), true)
            .initial(self.moves > 0)
            .reduced_motion(self.still);
        let body = row![
            self.rail(if compact { 240. } else { 280. }),
            keyed_column([(self.moves, El::from(page))])
                .width(Length::Fill)
                .height(Length::Fill),
        ]
        .spacing(24)
        .height(Length::Fill);

        let mut content = Column::new()
            .spacing(18)
            .padding(Padding {
                top: if compact { 20. } else { 32. },
                right: side,
                bottom: if compact { 20. } else { 24. },
                left: side,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .push(head)
            .push(body);
        if !self.installing() {
            content = content.push(self.nav());
        }

        haiiro_iced::focus::walk(
            stack![
                self.sky.view(),
                veil(false).width(Length::Fill).height(Length::Fill),
                content,
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
    }

    /// back, where you are, next
    fn nav(&self) -> El<'_> {
        let mut r = Row::new().spacing(16).align_y(Alignment::Center);
        if self.current > 0 {
            r = r.push(
                InkButton::new("back")
                    .ink(Ink::C1)
                    .on_press(Message::Go(self.current - 1)),
            );
        }
        r = r.push(Space::new().width(Length::Fill));
        if self.reviewing() {
            r = r
                .push(caption(format!("this erases {}", self.answers.disk)).ink(Ink::Love))
                .push(
                    InkButton::new("erase and install")
                        .ink(Ink::C2)
                        .on_press(Message::Start),
                );
        } else {
            let valid = self.valid(self.step());
            r = r
                .push(caption(format!("step {} of {}", self.current + 1, STEPS.len() - 1)).ink(Ink::InkMuted))
                .push(
                    InkButton::new("next")
                        .ink(Ink::C3)
                        .disabled(!valid)
                        .on_press(Message::Go(self.current + 1)),
                );
        }
        r.into()
    }

    /// The steps, as the settings dashboard's `ls` rail: the current one an overlay band with a
    /// rose », finished ones ticked, the ones you can't reach yet dimmed. Under them, what the
    /// installer found on this machine.
    fn rail(&self, width: f32) -> El<'_> {
        let reachable = self.reachable().min(STEPS.len() - 2);
        let installing = self.installing();
        let phase = self.install.phase;
        let rows = STEPS.iter().enumerate().map(|(i, s)| {
            let last = i == STEPS.len() - 1;
            let open = if installing { last } else { i <= reachable };
            let done = if installing {
                !last || phase == Phase::Done
            } else {
                i < self.current
            };
            let meta = if last && phase == Phase::Failed {
                "failed"
            } else if done {
                "✓"
            } else if last && phase == Phase::Running {
                "running"
            } else {
                ""
            };
            let mut r = ListRow::new(s.id())
                .selected(self.current == i)
                .disabled(!open && !done && self.current != i)
                .on_press(Message::Go(i));
            if !meta.is_empty() {
                r = r.meta(meta);
            }
            El::from(r)
        });
        let m = &self.machine;
        let fact = |k: &'static str, v: String, ink: Ink| -> El<'_> {
            row![
                caption(k).ink(Ink::Subtle),
                Space::new().width(Length::Fill),
                caption(v).ink(ink),
            ]
            .padding([2., 8.])
            .into()
        };
        let (net, net_ink) = match (m.probing, m.online) {
            (true, _) => ("…", Ink::Text),
            (false, true) => ("online", Ink::Foam),
            (false, false) => ("offline", Ink::Love),
        };
        let dots = |s: String| if m.probing { "…".to_string() } else { s };
        Frame::new()
            .label("ls ~/install")
            .width(width)
            .height(Length::Fill)
            .push(gap(6.))
            .extend(rows)
            .push(hr())
            .push(container(label("this machine")).padding([2., 8.]))
            .push(fact("memory", dots(format!("{} GB", m.ram_gb)), Ink::Text))
            .push(fact("network", net.to_string(), net_ink))
            .push(fact(
                "disks",
                dots(format!("{} to choose from", m.disks.len())),
                Ink::Text,
            ))
            .into()
    }

    /// One step's window: labelled like the command that would show it, its lines in a
    /// scrolling column, key hints in the footer.
    fn window<'a>(&self, label: &str, tone: Ink, note: String, hints: bool, lines: Vec<El<'a>>) -> El<'a> {
        let mut f = Frame::new()
            .label(label)
            .tone(tone)
            .width(Length::Fill)
            .height(Length::Fill)
            .push(
                scroll(Column::with_children(lines).width(Length::Fill).padding(Padding {
                    right: 16.,
                    ..Padding::ZERO
                }))
                .height(Length::Fill),
            );
        if hints {
            f = f
                .foot(hint("pgup", "back"))
                .foot(hint("pgdn", "next"))
                .foot(hint("tab", "move"));
        }
        if !note.is_empty() {
            f = f.foot_right(caption(note).ink(Ink::InkMuted));
        }
        f.into()
    }

    fn page(&self, step: Step) -> El<'_> {
        match step {
            Step::Welcome => self.welcome(),
            Step::Disk => self.disk(),
            Step::Desktop => self.desktop(),
            Step::Account => self.account(),
            Step::Region => self.region(),
            Step::Software => self.software(),
            Step::System => self.system(),
            Step::Review => self.review(),
            Step::Install => self.install_page(),
        }
    }

    fn welcome(&self) -> El<'_> {
        let m = &self.machine;
        let w = &self.wifi;
        let mut lines = vec![
            line("The computer hums. A disk is about to become CakeOS.", Ink::Rose),
            gap(12.),
            line(
                "This installer erases one disk, sets CakeOS up on it and builds your system there. \
                 Most of the system is downloaded while it runs, so it wants a connection.",
                Ink::Text,
            ),
            heading("connection", false),
            SettingRow::new("internet")
                .first()
                .description(if m.probing {
                    "Looking for a way out."
                } else if !m.probe_error.is_empty() {
                    "Couldn't look at this machine. Look again, or use the text installer below."
                } else if m.online {
                    "Connected. The binary cache is reachable."
                } else if m.has_wifi {
                    "No connection yet. Pick a network below, or plug in a cable and look again."
                } else {
                    "No connection and no Wi-Fi adapter. Plug in a cable and look again."
                })
                .control(chip(
                    if m.probing {
                        "checking"
                    } else if m.online {
                        "online"
                    } else {
                        "offline"
                    },
                    m.online,
                ))
                .into(),
        ];
        if !m.probing && !m.online && m.has_wifi {
            if !w.networks.is_empty() {
                lines.push(container(label("networks")).padding([10., 8.]).into());
            }
            lines.push(choices(
                "networks",
                w.networks.iter().map(|n| item(n, n, "", "")).collect(),
                &w.ssid,
                Message::Ssid,
            ));
            if !w.ssid.is_empty() {
                let cells = prompt_cells(&[(&w.ssid, "password")]);
                let f = TextInput::new(&w.password)
                    .prompt(&w.ssid, "password")
                    .prompt_cells(cells)
                    .secret()
                    .id(Id::new("wifi-password"))
                    .on_input(Message::WifiPassword)
                    .on_submit(Message::Connect);
                lines.push(gap(8.));
                lines.push(field_with_note(
                    f,
                    None,
                    (!w.error.is_empty()).then_some(w.error.as_str()),
                ));
            } else if !w.error.is_empty() {
                lines.push(gap(6.));
                lines.push(small(w.error.clone(), Ink::Love));
            }
        }
        if !m.probing && !m.online {
            let mut b: Vec<El<'_>> = Vec::new();
            if m.has_wifi {
                let words = if w.scanning {
                    "scanning…"
                } else if w.networks.is_empty() {
                    "scan for networks"
                } else {
                    "scan again"
                };
                let mut scan = InkButton::new(words).disabled(w.scanning).on_press(Message::Scan);
                if !w.networks.is_empty() {
                    scan = scan.ink(Ink::C1);
                }
                b.push(scan.into());
            }
            if !w.ssid.is_empty() {
                b.push(
                    InkButton::new(if w.connecting { "connecting…" } else { "connect" })
                        .ink(Ink::C3)
                        .disabled(w.connecting)
                        .on_press(Message::Connect)
                        .into(),
                );
            }
            b.push(
                InkButton::new("look again")
                    .flat()
                    .on_press(Message::Probe)
                    .into(),
            );
            lines.push(buttons(b));
        }
        lines.extend([
            heading("other ways in", false),
            line(
                "The text installer asks the same questions in the console. A shell is a root \
                 prompt on the live system; cake-install-gui brings this back.",
                Ink::Subtle,
            ),
            buttons(vec![
                InkButton::new("text installer")
                    .ink(Ink::C1)
                    .on_press(Message::Leave("tui"))
                    .into(),
                InkButton::new("open a shell")
                    .ink(Ink::C1)
                    .on_press(Message::Leave("shell"))
                    .into(),
            ]),
        ]);
        self.window("cake-install: hello", Ink::Pine, String::new(), true, lines)
    }

    fn disk(&self) -> El<'_> {
        let m = &self.machine;
        let mut lines = vec![
            line("Pick the disk CakeOS will live on.", Ink::Rose),
            line("Everything on it is erased.", Ink::Love),
            heading("disks", false),
        ];
        if m.probing {
            lines.push(line("Looking for disks…", Ink::Subtle));
        } else if m.disks.is_empty() {
            lines.push(line(m.no_disks(), Ink::Love));
            lines.push(buttons(vec![
                InkButton::new("look again")
                    .ink(Ink::C1)
                    .on_press(Message::Probe)
                    .into(),
            ]));
        }
        lines.push(choices(
            "disks",
            m.disks
                .iter()
                .map(|d| item(&d.path, &d.model, &d.path, &d.size))
                .collect(),
            &self.answers.disk,
            Message::Disk,
        ));
        self.window(
            "lsblk",
            Ink::Pine,
            "USB drives and disks under 50 GB are left out".into(),
            true,
            lines,
        )
    }

    fn desktop(&self) -> El<'_> {
        let m = &self.machine;
        let mut lines = vec![
            line(
                "Each desktop brings its own session, apps and extras. Pick the one you will live in.",
                Ink::Rose,
            ),
            heading("desktops", false),
        ];
        if m.probing {
            lines.push(line("Reading the desktops this flake offers…", Ink::Subtle));
        }
        lines.push(choices(
            "desktops",
            m.desktops
                .iter()
                .map(|d| {
                    // "hecate - the haiiro desktop" reads "the haiiro desktop"
                    let description = match d.description.split_once(" - ") {
                        Some((head, rest)) if !head.contains('-') => rest,
                        _ => d.description.as_str(),
                    };
                    item(
                        &d.name,
                        &d.name,
                        description,
                        if d.name == "hecate" { "haiiro" } else { "" },
                    )
                })
                .collect(),
            &self.answers.desktop,
            Message::Desktop,
        ));
        self.window(
            "ls desktops/",
            Ink::Pine,
            "switch later with cakeos-wm".into(),
            true,
            lines,
        )
    }

    fn account(&self) -> El<'_> {
        let a = &self.answers;
        let cells = prompt_cells(&[
            ("root", "hostname"),
            ("root", "username"),
            (&a.username, "password"),
            (&a.username, "again"),
            ("root", "password"),
            ("root", "again"),
        ]);
        let mismatch =
            |v: &str, first: &str| (!v.is_empty() && v != first).then_some("That's not the same password.");
        let left = vec![
            heading("this computer", false),
            field_with_note(
                field(
                    "hostname",
                    "root",
                    "hostname",
                    cells,
                    &a.hostname,
                    Message::Hostname,
                ),
                None,
                (!model::hostname_valid(&a.hostname))
                    .then_some("Letters, digits and dashes, not starting or ending with a dash."),
            ),
            heading("you", false),
            field_with_note(
                field(
                    "username",
                    "root",
                    "username",
                    cells,
                    &a.username,
                    Message::Username,
                ),
                None,
                (!model::username_valid(&a.username)).then_some(
                    "Lowercase letters, digits, - and _, starting with a letter, and not a system name.",
                ),
            ),
            field_with_note(
                field(
                    "user-password",
                    &a.username,
                    "password",
                    cells,
                    &a.user_password,
                    Message::UserPassword,
                )
                .secret(),
                None,
                None,
            ),
            field_with_note(
                field(
                    "user-again",
                    &a.username,
                    "again",
                    cells,
                    &a.user_password_again,
                    Message::UserPasswordAgain,
                )
                .secret(),
                None,
                mismatch(&a.user_password_again, &a.user_password),
            ),
            gap(6.),
            toggle(
                "log in automatically",
                format!(
                    "Skip the login screen and start {}'s session at boot.",
                    a.username
                ),
                a.auto_login,
                false,
                Message::AutoLogin,
            ),
        ];
        let mut right = vec![
            heading("root", false),
            field_with_note(
                field(
                    "root-password",
                    "root",
                    "password",
                    cells,
                    &a.root_password,
                    Message::RootPassword,
                )
                .secret(),
                None,
                None,
            ),
            field_with_note(
                field(
                    "root-again",
                    "root",
                    "again",
                    cells,
                    &a.root_password_again,
                    Message::RootPasswordAgain,
                )
                .secret(),
                None,
                mismatch(&a.root_password_again, &a.root_password),
            ),
        ];
        let device = &self.machine.mainframe_device;
        if !device.is_empty() {
            right.extend([
                heading("data disk", false),
                toggle(
                    "set up the Mainframe data disk",
                    format!(
                        "Found {device}. It is mounted at /large and grafted into your home as \
                         ~/Documents, ~/Downloads, ~/Projects and friends."
                    ),
                    a.mainframe,
                    false,
                    Message::UseMainframe,
                ),
                toggle(
                    "also link ~/.ssh to the data disk",
                    "Your keys are there on first boot. This turns off the flake's ssh config \
                     module, which would otherwise overwrite the config on the disk.",
                    a.mainframe_ssh,
                    !a.mainframe,
                    Message::MainframeSsh,
                ),
            ]);
        }
        let lines = vec![
            line("The machine wants a name, and so do you.", Ink::Rose),
            halves(left, right),
        ];
        self.window(
            "passwd",
            Ink::Pine,
            "passwords are hashed before they reach the disk".into(),
            true,
            lines,
        )
    }

    fn region(&self) -> El<'_> {
        let a = &self.answers;
        let matches = self.zone_matches();
        let filter = self.zone_filter.replace('_', " ");
        let search = TextInput::new(&self.zone_filter)
            .prompt("/usr/share/zoneinfo", "find")
            .id(Id::new("zone-search"))
            .on_input(Message::ZoneFilter);
        let search = haiiro_iced::focus::on_keys(search, |key, _| match key {
            Key::Named(Named::ArrowUp) => Some(Message::ZoneMove(-1)),
            Key::Named(Named::ArrowDown) => Some(Message::ZoneMove(1)),
            _ => None,
        });
        let zones: El<'_> = if matches.is_empty() {
            container(
                text(
                    Role::Body,
                    if self.machine.timezones.is_empty() {
                        "Reading the zone list…"
                    } else {
                        "No zone matches that."
                    },
                )
                .ink(Ink::Subtle),
            )
            .center(Length::Fill)
            .into()
        } else {
            scroll(Column::with_children(matches.into_iter().map(|z| {
                let shown = z.replace('_', " ");
                let mut r = ListRow::new(shown.clone())
                    .selected(*z == a.time_zone)
                    .tab_stop(false)
                    .on_press(Message::Zone(z.clone()));
                if !filter.is_empty() {
                    r = r.label_ink(Ink::Text);
                }
                El::from(r)
            })))
            .id(Id::new(ZONES_ID))
            .height(Length::Fill)
            .into()
        };
        let zone_box = haiiro_iced::deco(container(zones).padding(4.))
            .width(Length::Fill)
            .height(7. * ZONE_ROW * 1.25 + 8.)
            .under(|r, b| draw::rect(r, b, Ink::Base));
        let left = vec![
            heading("time zone", false),
            SettingRow::new("time zone")
                .first()
                .control(text(Role::Body, a.time_zone.clone()).ink(Ink::Foam))
                .into(),
            container(search)
                .padding(Padding {
                    top: 8.,
                    ..Padding::ZERO
                })
                .into(),
            gap(6.),
            zone_box.into(),
        ];
        let chips = Row::with_children(LAYOUTS.iter().map(|l| {
            let on = a.layouts.iter().any(|x| x == l);
            press(chip(*l, on))
                .on_press(Message::Layout((*l).to_string()))
                .into()
        }))
        .spacing(8)
        .wrap()
        .vertical_spacing(8);
        let mut right = vec![
            heading("keyboard", false),
            small(
                format!(
                    "Layouts are kept in the order you pick them, and the first one is the default. Order: {}",
                    a.keyboard_layouts().join(", ")
                ),
                Ink::Subtle,
            ),
            container(chips).padding([8., 0.]).into(),
        ];
        if a.layouts.iter().any(|l| l == "hu") {
            right.push(toggle(
                "hungarian qwerty",
                "Hungarian keyboards are overwhelmingly QWERTY in practice, not the QWERTZ default xkb ships.",
                a.hu_qwerty,
                false,
                Message::HuQwerty,
            ));
        }
        let lines = vec![
            line(
                "Where in the world is this machine, and what does its keyboard say?",
                Ink::Rose,
            ),
            halves(left, right),
        ];
        self.window("timedatectl", Ink::Pine, String::new(), true, lines)
    }

    fn software(&self) -> El<'_> {
        let a = &self.answers;
        let desktop = if a.desktop.is_empty() {
            "your desktop"
        } else {
            &a.desktop
        };
        let mut left = vec![heading("package groups", false)];
        left.extend(GROUPS.iter().map(|g| {
            let on = a.groups.iter().any(|x| x == g.id);
            let id = g.id;
            toggle(g.name, g.description, on, false, move |c| Message::Group(id, c))
        }));
        let mut right = vec![heading("hardware", false)];
        right.extend(HARDWARE.iter().map(|h| {
            let on = a.hardware.iter().any(|x| x == h.id);
            let id = h.id;
            toggle(h.name, h.description, on, false, move |c| {
                Message::Hardware(id, c)
            })
        }));
        let lines = vec![
            line("What is this machine for? Nothing here is forever.", Ink::Rose),
            gap(12.),
            line(
                format!(
                    "Each group also installs extras for {desktop}. Change cakeos.groups in \
                     gen/cakeos.nix later and rebuild."
                ),
                Ink::Subtle,
            ),
            halves(left, right),
        ];
        self.window(
            "cat groups.nix",
            Ink::Pine,
            "cakeos.groups, cakeos.hardware".into(),
            true,
            lines,
        )
    }

    fn system(&self) -> El<'_> {
        let a = &self.answers;
        let ram = self.machine.ram_gb;
        let kernels = self.machine.kernels();
        let at = kernels.iter().position(|k| k.0 == a.kernel).unwrap_or(0);
        let mut left = vec![
            heading("swap", false),
            SettingRow::new("swap partition")
                .first()
                .description("Its own partition on the same disk. The default is picked from your memory.")
                .control(spin(a.swap_size.clone(), 4, Message::Swap))
                .into(),
            heading("kernel", false),
        ];
        let row = SettingRow::new("kernel")
            .first()
            .description(format!("{}.", kernels[at].1));
        // This PC's own kernel makes the choice too wide for a small screen to fit the words
        // beside it, and they say why it is picked.
        let below = kernels.len() > 3;
        let ids: Vec<String> = kernels.into_iter().map(|k| k.0).collect();
        let choice = segmented(ids.clone(), at, move |i| Message::Kernel(ids[i].clone()));
        if below {
            left.extend([row.into(), choice]);
        } else {
            left.push(row.control(choice).into());
        }
        let mut right = Vec::new();
        if ram > 16 {
            right.extend([
                heading("memory", false),
                toggle(
                    "/tmp and /var/cache in RAM",
                    "Faster, and less wear on the disk.",
                    a.tmpfs_tmp,
                    false,
                    Message::TmpfsTmp,
                ),
                toggle(
                    "/etc in RAM",
                    "Impermanence: /etc is rebuilt from the configuration at every boot. Needs about 1 GB of RAM.",
                    a.tmpfs_etc,
                    false,
                    Message::TmpfsEtc,
                ),
            ]);
        }
        let lines = vec![
            line(
                format!("The machine has {ram} GB of memory. A few things depend on that."),
                Ink::Rose,
            ),
            halves(left, right),
        ];
        self.window("cat system.nix", Ink::Pine, String::new(), true, lines)
    }

    fn review(&self) -> El<'_> {
        let a = &self.answers;
        let disk = self.machine.disks.iter().find(|d| d.path == a.disk);
        let nix = a.nix(disk, self.machine.ram_gb);
        let model = disk.map(|d| d.model.clone()).filter(|m| !m.is_empty());
        let lines = vec![
            line(
                "Last look. Nothing has been touched yet, and you can still go back and change any of it.",
                Ink::Rose,
            ),
            gap(12.),
            code_block(nix.iter().map(|l| styled(l)).collect()),
            gap(12.),
            line(
                format!(
                    "Installing erases everything on {}{}.",
                    a.disk,
                    model.map(|m| format!(" ({m})")).unwrap_or_default()
                ),
                Ink::Love,
            ),
        ];
        self.window(
            "cat gen/cakeos.nix",
            Ink::Gold,
            "written to /mnt/etc/cakeos/gen/cakeos.nix".into(),
            true,
            lines,
        )
    }

    fn install_page(&self) -> El<'_> {
        let i = &self.install;
        let (running, done, failed) = (
            i.phase == Phase::Running,
            i.phase == Phase::Done,
            i.phase == Phase::Failed,
        );
        let narration = if done {
            "It's built. Take the installer out and restart into your new system.".to_string()
        } else if failed {
            if i.error.is_empty() {
                "Something went wrong.".into()
            } else {
                i.error.clone()
            }
        } else {
            "The machine is building itself. Most of CakeOS is downloaded or compiled now, so this \
             takes a while."
                .into()
        };
        let mut lines = vec![
            line(narration, if failed { Ink::Love } else { Ink::Rose }),
            heading("stages", false),
        ];
        // A spinner made of steps, like everything else that moves.
        let frame = ["|", "/", "-", "\\"][self.spinner % 4];
        for (id, name) in STAGES {
            let finished = done || i.stages_done.iter().any(|s| s == id);
            let current = i.stage == id && !done;
            let (glyph, gi) = if finished {
                ("✓", Ink::Foam)
            } else if current {
                if failed {
                    ("×", Ink::Love)
                } else {
                    (if self.still { ">" } else { frame }, Ink::Rose)
                }
            } else {
                ("·", Ink::Muted)
            };
            let mut r = row![
                text(Role::Body, glyph).ink(gi).width(CH * 2.),
                text(Role::Body, name)
                    .ink(if finished || current {
                        Ink::Text
                    } else {
                        Ink::Muted
                    })
                    .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center);
            if current {
                r = r.push(
                    caption(if failed { "stopped here" } else { "now" }).ink(if failed {
                        Ink::Love
                    } else {
                        Ink::InkMuted
                    }),
                );
            }
            lines.push(container(r).height(28.).padding([0., 8.]).center_y(28.).into());
        }
        let n = STAGES.len();
        let f = i.finished() as f32 / n as f32;
        let count = format!("{} / {n}", i.finished());
        let job = if done {
            Job::Done
        } else if failed {
            Job::Failed(f, "stopped".into())
        } else {
            Job::Running(f)
        };
        lines.push(gap(12.));
        lines.push(progress(
            if done {
                "installed"
            } else if failed {
                "stopped"
            } else {
                "installing"
            },
            count,
            job,
        ));
        if running && !i.status.is_empty() {
            lines.push(gap(6.));
            lines.push(
                text(Role::Code, i.status.clone())
                    .ink(Ink::InkMuted)
                    .truncate()
                    .width(Length::Fill)
                    .into(),
            );
        }
        if failed && !i.crash_report.is_empty() {
            let ram = if i.crash_report.starts_with("/mnt/") {
                "."
            } else {
                ". It lives in RAM and is gone after a restart, so copy it off first."
            };
            lines.push(gap(6.));
            lines.push(small(
                format!("A crash report is at {}{ram}", i.crash_report),
                Ink::Love,
            ));
        }
        if !running {
            let mut b: Vec<El<'_>> = Vec::new();
            if done {
                b.push(
                    InkButton::new("restart now")
                        .ink(Ink::C3)
                        .on_press(Message::Reboot)
                        .into(),
                );
            }
            if failed {
                b.push(
                    InkButton::new("open a shell")
                        .ink(Ink::C3)
                        .on_press(Message::Leave("shell"))
                        .into(),
                );
                b.push(
                    InkButton::new("restart")
                        .ink(Ink::C1)
                        .on_press(Message::Reboot)
                        .into(),
                );
            }
            lines.push(buttons(b));
        }
        lines.push(heading("output", false));
        lines.push(
            container(
                InkButton::new(if i.show_log {
                    "hide the output"
                } else {
                    "show the output"
                })
                .flat()
                .on(i.show_log)
                .on_press(Message::ShowLog),
            )
            .padding([0., 8.])
            .into(),
        );
        if i.show_log {
            let log = Column::with_children(i.log.iter().map(|l| {
                let lower = l.to_lowercase();
                let bad = lower.contains("error") || lower.contains("fail");
                text(Role::Small, l.clone())
                    .ink(if bad { Ink::Love } else { Ink::Subtle })
                    .wrap()
                    .width(Length::Fill)
                    .into()
            }));
            let view = scrollable(log).anchor_bottom().height(260.).width(Length::Fill);
            lines.push(gap(6.));
            lines.push(
                haiiro_iced::deco(container(view).padding(8.))
                    .width(Length::Fill)
                    .under(|r, b| draw::rect(r, b, Ink::Base))
                    .into(),
            );
        }
        let (label, tone) = if done {
            ("nixos-install: done", Ink::Foam)
        } else if failed {
            ("nixos-install: failed", Ink::Love)
        } else {
            ("nixos-install", Ink::Pine)
        };
        let note = if failed && !i.crash_report.is_empty() {
            i.crash_report.clone()
        } else {
            "/var/log/cake-installer.log".into()
        };
        self.window(label, tone, note, false, lines)
    }
}

/// A line of gen/cakeos.nix in colour: comments muted, names in text, strings foam, true and
/// false gold, the rest subtle.
fn styled(line: &str) -> Vec<Seg> {
    if line.starts_with('#') {
        return vec![seg(line, Ink::Muted)];
    }
    let Some((name, rest)) = line.split_once(" = ") else {
        return vec![seg(line, Ink::Subtle)];
    };
    let (value, semi) = match rest.strip_suffix(';') {
        Some(v) => (v, ";"),
        None => (rest, ""),
    };
    let indent = name.len() - name.trim_start().len();
    let mut out = vec![
        seg(&name[..indent], Ink::Text),
        seg(name.trim_start(), Ink::Text),
        seg(" = ", Ink::Muted),
    ];
    let mut plain = String::new();
    let mut chars = value.char_indices().peekable();
    let flush = |plain: &mut String, out: &mut Vec<Seg>| {
        if !plain.is_empty() {
            out.push(seg(std::mem::take(plain), Ink::Subtle));
        }
    };
    while let Some((at, c)) = chars.next() {
        if c == '"' {
            flush(&mut plain, &mut out);
            let end = value[at + 1..].find('"').map_or(value.len(), |e| at + 2 + e);
            out.push(seg(&value[at..end], Ink::Foam));
            while chars.peek().is_some_and(|(i, _)| *i < end) {
                chars.next();
            }
        } else if let Some(word) = ["true", "false"].iter().find(|w| {
            value[at..].starts_with(**w) && (at == 0 || !value[..at].ends_with(|c: char| c.is_alphanumeric()))
        }) {
            flush(&mut plain, &mut out);
            out.push(seg(*word, Ink::Gold));
            let end = at + word.len();
            while chars.peek().is_some_and(|(i, _)| *i < end) {
                chars.next();
            }
        } else {
            plain.push(c);
        }
    }
    flush(&mut plain, &mut out);
    out.push(seg(semi, Ink::Muted));
    out.into_iter().filter(|s| !s.text.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::styled;
    use haiiro_iced::Ink;

    #[test]
    fn colours_values() {
        let segs = styled("  keyboardLayouts = [ \"us\" \"hu\" ];");
        let inks: Vec<(String, Option<Ink>)> = segs.into_iter().map(|s| (s.text, s.ink)).collect();
        assert!(inks.contains(&("\"us\"".into(), Some(Ink::Foam))));
        assert!(inks.contains(&("keyboardLayouts".into(), Some(Ink::Text))));
        let segs = styled("  autoLogin = false;");
        assert!(segs.iter().any(|s| s.text == "false" && s.ink == Some(Ink::Gold)));
        assert_eq!(styled("# disko: /dev/vda")[0].ink, Some(Ink::Muted));
    }
}
