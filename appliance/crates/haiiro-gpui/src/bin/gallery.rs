//! The component gallery: every part of the kit, in every state, on nine pages.
//!
//! ```text
//! haiiro-gallery                  start on the first page; the words at the top switch pages
//! haiiro-gallery --page fields    start on a page
//! haiiro-gallery --list-pages     print the page names
//! ```
//!
//! States a still picture cannot reach by itself (focus, an open list) are drawn with the parts'
//! `show_focus` / `show_open`; everything else is live and can be clicked and typed into.

use haiiro_gpui::{
    Badge, Blobs, BoxField, Chip, CodeBlock, DisplayTitle, Filter, Frame, HaiiroStyled, Ink,
    InkButton, InputEvent, KeyValueSheet, Keycap, ListRow, Modal, Progress, ProgressState,
    PromptField, PromptLine, Role, Scroll, Segmented, Select, SelectOption, SettingRow, Spin,
    Stage, StageList, StageState, StatTile, Status, StatusBadge, Stepper, TabBar, TextInput, Toast,
    Toggle, button_row, caption,
    gpui::{
        AnyElement, App, Context, Div, Entity, FocusHandle, SharedString, Window, div, prelude::*,
        px,
    },
    heading, hint, hr, label, list, narration, rich, root, seg, text, toast_stack,
    tokens::{self, palette},
};

const PAGES: [&str; 9] = [
    "tokens",
    "controls",
    "fields",
    "lists",
    "data",
    "toasts",
    "modal",
    "setup",
    "dashboard",
];

const STEPS: [&str; 11] = [
    "welcome", "disk", "network", "storage", "restore", "attic", "updates", "access", "review",
    "install", "done",
];

const REGIONS: [(&str, &str); 6] = [
    ("fsn1", "falkenstein"),
    ("nbg1", "nuremberg"),
    ("hel1", "helsinki"),
    ("ash", "ashburn"),
    ("hil", "hillsboro"),
    ("sin", "singapore"),
];

struct Gallery {
    focus: FocusHandle,
    page: usize,
    endpoint: Entity<TextInput>,
    bucket: Entity<TextInput>,
    secret: Entity<TextInput>,
    empty: Entity<TextInput>,
    wrong: Entity<TextInput>,
    locked: Entity<TextInput>,
    boxed: Entity<TextInput>,
    boxed_bad: Entity<TextInput>,
    boxed_fixed: Entity<TextInput>,
    boxed_off: Entity<TextInput>,
    pin: Entity<TextInput>,
    port: Entity<TextInput>,
    region: Option<usize>,
    channel: usize,
    keep: i32,
    auto: bool,
    ssh: bool,
    disk: usize,
    step: usize,
    tab: usize,
    modal: bool,
    submitted: Option<SharedString>,
}

impl Gallery {
    fn new(page: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let bucket = cx.new(|cx| TextInput::new(cx).with_text("attic-cache").max_len(63));
        cx.subscribe(&bucket, |this: &mut Self, input, event, cx| {
            if matches!(event, InputEvent::Submit) {
                this.submitted = Some(input.read(cx).value());
                cx.notify();
            }
        })
        .detach();
        Self {
            focus,
            page,
            endpoint: cx.new(|cx| {
                TextInput::new(cx)
                    .with_text("https://fsn1.your-objectstorage.com")
                    .filter(Filter::NoSpaces)
            }),
            bucket,
            secret: cx.new(|cx| TextInput::new(cx).secret().with_text("hunter2hunter2")),
            empty: cx.new(|cx| TextInput::new(cx).placeholder("attic.example.org")),
            wrong: cx.new(|cx| TextInput::new(cx).with_text("Attic Cache")),
            locked: cx.new(|cx| TextInput::new(cx).with_text("cakeos").disabled(true)),
            boxed: cx.new(|cx| TextInput::new(cx).with_text("attic.haiiro.moe")),
            boxed_bad: cx.new(|cx| TextInput::new(cx).with_text("not a host")),
            boxed_fixed: cx.new(|cx| TextInput::new(cx).with_text("ed25519").read_only(true)),
            boxed_off: cx.new(|cx| TextInput::new(cx).with_text("eth0").disabled(true)),
            pin: cx.new(|cx| {
                TextInput::new(cx)
                    .secret()
                    .filter(Filter::Digits)
                    .max_len(12)
                    .with_text("246810")
            }),
            port: cx.new(|cx| {
                TextInput::new(cx)
                    .filter(Filter::Digits)
                    .max_len(5)
                    .align_right()
                    .with_text("8080")
            }),
            region: Some(0),
            channel: 0,
            keep: 14,
            auto: true,
            ssh: false,
            disk: 0,
            step: 3,
            tab: 0,
            modal: true,
            submitted: None,
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Frame::new()
            .prompt(PromptLine::shell("~/haiiro-gpui", "gallery").arg(PAGES[self.page]))
            .flex_none()
            .child(
                div()
                    .px(px(8.))
                    .child(
                        TabBar::new("pages", PAGES)
                            .current(self.page)
                            .on_change(cx.listener(|this, page: &usize, _, cx| {
                                this.page = *page;
                                this.modal = true;
                                cx.notify();
                            })),
                    ),
            )
    }

    // ---- tokens ----

    fn page_tokens(&self) -> AnyElement {
        let swatch = |name: &'static str, value: u32| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .w(px(112.))
                .child(
                    div()
                        .h(px(40.))
                        .border_1()
                        .border_color(Ink::InkMuted.color())
                        .bg(tokens::hex(value)),
                )
                .child(text(Role::Small, name))
                .child(caption(format!("#{value:06x}")))
        };
        let inks = [
            ("c1 muted", Ink::Muted),
            ("c2 love", Ink::Love),
            ("c3 gold", Ink::Gold),
            ("c4 rose", Ink::Rose),
            ("c5 pine", Ink::Pine),
            ("c6 foam", Ink::Foam),
            ("c7 iris", Ink::Iris),
            ("text", Ink::Text),
            ("subtle", Ink::Subtle),
            ("ink-muted", Ink::InkMuted),
        ];
        let roles = [
            ("nav 32", Role::Nav),
            ("value-lg 20", Role::ValueLg),
            ("body 16", Role::Body),
            ("heading-sm 14", Role::HeadingSm),
            ("code 14", Role::Code),
            ("small 13", Role::Small),
            ("label 12", Role::Label),
            ("caption 12", Role::Caption),
            ("badge 11", Role::Badge),
        ];
        let spaces = [
            ("space-1", tokens::SPACE_1),
            ("space-2", tokens::SPACE_2),
            ("space-3", tokens::SPACE_3),
            ("space-4", tokens::SPACE_4),
            ("space-6", tokens::SPACE_6),
            ("space-8", tokens::SPACE_8),
            ("space-12", tokens::SPACE_12),
            ("space-20", tokens::SPACE_20),
        ];
        columns()
            .child(
                column()
                    .w(px(660.))
                    .child(
                        group("cat theme/haiiro.nix").child(
                            div().flex().flex_row().flex_wrap().gap(px(12.)).children(
                                palette::ALL
                                    .iter()
                                    .map(|(name, value)| swatch(name, *value)),
                            ),
                        ),
                    )
                    .child(
                        group("inks")
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_x(px(24.))
                                    .gap_y(px(4.))
                                    .children(inks.map(|(name, ink)| div().ink(ink).child(name))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(24.))
                                    .items_center()
                                    .child(caption("ink-hairline"))
                                    .child(div().w(px(96.)).h(px(1.)).bg(Ink::InkHairline.color()))
                                    .child(caption("ink-track"))
                                    .child(div().w(px(96.)).h(px(10.)).bg(Ink::InkTrack.color()))
                                    .child(caption("highlight low, med, high"))
                                    .child(
                                        div().w(px(32.)).h(px(18.)).bg(Ink::HighlightLow.color()),
                                    )
                                    .child(
                                        div().w(px(32.)).h(px(18.)).bg(Ink::HighlightMed.color()),
                                    )
                                    .child(
                                        div().w(px(32.)).h(px(18.)).bg(Ink::HighlightHigh.color()),
                                    ),
                            ),
                    )
                    .child(
                        group("space").child(
                            div()
                                .flex()
                                .flex_row()
                                .items_end()
                                .gap(px(16.))
                                .children(spaces.map(|(name, space)| {
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.))
                                        .child(div().w(space).h(space).bg(Ink::Pine.color()))
                                        .child(caption(name))
                                })),
                        ),
                    ),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        group("type: Cantrip 8x16").children(roles.map(|(name, role)| {
                            div()
                                .flex()
                                .flex_row()
                                .items_end()
                                .gap(px(16.))
                                .child(div().w(px(120.)).child(caption(name)))
                                .child(text(role, "The computer hums."))
                        })),
                    )
                    .child(
                        group("faces")
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_end()
                                    .gap(px(16.))
                                    .child(div().w(px(120.)).child(caption("cuts")))
                                    .child(div().child("attic"))
                                    .child(div().bold().child("attic"))
                                    .child(div().italic().child("attic"))
                                    .child(div().bold().italic().child("attic")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_end()
                                    .gap(px(16.))
                                    .child(div().w(px(120.)).child(caption("not in Cantrip")))
                                    .child(div().child("λόγος Жук"))
                                    .child(div().bold().child("λόγος Жук"))
                                    .child(div().italic().child("λόγος Жук"))
                                    .child(div().bold().italic().child("λόγος Жук")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_end()
                                    .gap(px(16.))
                                    .child(div().w(px(120.)).child(caption("Jacquard 24, 56px")))
                                    .child(div().display_face(56.).ink(Ink::Gold).child("attic")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_end()
                                    .gap(px(16.))
                                    .child(div().w(px(120.)).child(caption("Unifont fallback")))
                                    .child("★ ☂ ♞ 猫 あ árvíztűrő tükörfúrógép"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_end()
                                    .gap(px(16.))
                                    .child(div().w(px(120.)).child(caption("glyphs in use")))
                                    .child("» ‹ › ✓ × · > @ ~ $ │ ─ █ ▀ ▄"),
                            ),
                    )
                    .child(
                        group("prompt line")
                            .child(PromptLine::shell("~/attic", "status").arg("--verbose"))
                            .child(narration("The cache answers. Nothing is on fire.").px_0()),
                    ),
            )
            .into_any_element()
    }

    // ---- controls ----

    fn page_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let row = || {
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(12.))
        };
        columns()
            .child(
                column()
                    .w(px(600.))
                    .child(
                        group("ink buttons")
                            .child(label("inks"))
                            .child(
                                row()
                                    .child(InkButton::new("plain", "continue"))
                                    .child(InkButton::new("gold", "install").gold())
                                    .child(InkButton::new("love", "wipe").love())
                                    .child(InkButton::new("muted", "cancel").muted())
                                    .child(InkButton::new("pine", "keep").pine())
                                    .child(InkButton::new("foam", "done").foam())
                                    .child(InkButton::new("rose", "rose").ink(Ink::Rose))
                                    .child(InkButton::new("iris", "iris").ink(Ink::Iris)),
                            )
                            .child(label("flat, on, disabled, focused"))
                            .child(
                                row()
                                    .child(InkButton::new("flat", "logs").flat())
                                    .child(InkButton::new("flat-on", "follow").flat().on(true))
                                    .child(InkButton::new("off", "install").gold().disabled(true))
                                    .child(InkButton::new("flat-off", "logs").flat().disabled(true))
                                    .child(InkButton::new("focus", "continue").show_focus(true))
                                    .child(
                                        InkButton::new("focus-gold", "install")
                                            .gold()
                                            .show_focus(true),
                                    )
                                    .child(
                                        InkButton::new("tip", "hover me")
                                            .pine()
                                            .tooltip("a tooltip: a few words, never a control"),
                                    ),
                            )
                            .child(label("a button row"))
                            .child(
                                button_row()
                                    .px_0()
                                    .child(InkButton::new("row-go", "write to disk").gold())
                                    .child(InkButton::new("row-back", "back").muted()),
                            ),
                    )
                    .child(
                        group("chips, badges, keycaps")
                            .child(label("chip"))
                            .child(
                                row()
                                    .child(Chip::new("x86_64-linux").on(true))
                                    .child(Chip::new("aarch64-linux"))
                                    .child(Chip::new("garbage collected").on(true)),
                            )
                            .child(label("toggle: on, off, focused, disabled"))
                            .child(
                                row()
                                    .child(Toggle::new("t-auto", self.auto).on_change(cx.listener(
                                        |this, on: &bool, _, cx| {
                                            this.auto = *on;
                                            cx.notify();
                                        },
                                    )))
                                    .child(Toggle::new("t-ssh", self.ssh).on_change(cx.listener(
                                        |this, on: &bool, _, cx| {
                                            this.ssh = *on;
                                            cx.notify();
                                        },
                                    )))
                                    .child(Toggle::new("t-focus", true).show_focus(true))
                                    .child(Toggle::new("t-off", true).disabled(true))
                                    .child(Toggle::new("t-off2", false).disabled(true))
                                    .child(
                                        Toggle::new("t-words", true).words("enabled", "disabled"),
                                    ),
                            )
                            .child(label("badge and status badge"))
                            .child(
                                row()
                                    .child(Badge::new("beta"))
                                    .child(Badge::new("default").ink(Ink::Foam))
                                    .child(StatusBadge::new(Status::Ok, "serving"))
                                    .child(StatusBadge::new(Status::Busy, "syncing"))
                                    .child(StatusBadge::new(Status::Warn, "token expires"))
                                    .child(StatusBadge::new(Status::Bad, "down"))
                                    .child(StatusBadge::new(Status::Off, "not set up")),
                            )
                            .child(label("keycap"))
                            .child(
                                row()
                                    .gap(px(16.))
                                    .text_role(Role::Caption)
                                    .ink(Ink::InkMuted)
                                    .child(hint("tab", "next"))
                                    .child(hint("shift+tab", "back"))
                                    .child(hint("enter", "continue"))
                                    .child(hint("esc", "cancel"))
                                    .child(Keycap::new("←"))
                                    .child(Keycap::new("→")),
                            ),
                    ),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        group("segmented and spin")
                            .child(label("segmented: live, focused, disabled"))
                            .child(
                                row()
                                    .gap(px(24.))
                                    .child(
                                        Segmented::new("seg", ["stable", "testing", "pinned"])
                                            .selected(self.channel)
                                            .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                                this.channel = *ix;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Segmented::new("seg-focus", ["dhcp", "static"])
                                            .selected(1)
                                            .show_focus(true),
                                    )
                                    .child(
                                        Segmented::new("seg-off", ["on boot", "never"])
                                            .disabled(true),
                                    ),
                            )
                            .child(label("spin: live, focused, disabled"))
                            .child(
                                row()
                                    .gap(px(24.))
                                    .child(
                                        Spin::new("spin", format!("{} days", self.keep))
                                            .value_cells(7)
                                            .on_step(cx.listener(|this, by: &i32, _, cx| {
                                                this.keep = (this.keep + by).clamp(1, 90);
                                                cx.notify();
                                            })),
                                    )
                                    .child(Spin::new("spin-focus", "04:00").show_focus(true))
                                    .child(Spin::new("spin-off", "5s").disabled(true)),
                            ),
                    )
                    .child(
                        group("tab bar")
                            .child(
                                TabBar::new(
                                    "tabs",
                                    [
                                        "status", "settings", "tokens", "backups", "updates",
                                        "power",
                                    ],
                                )
                                .current(self.tab)
                                .on_change(cx.listener(
                                    |this, ix: &usize, _, cx| {
                                        this.tab = *ix;
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(caption("one word focused:"))
                            .child(
                                TabBar::new("tabs-focus", ["status", "settings", "tokens"])
                                    .current(0)
                                    .show_focus(1),
                            ),
                    )
                    .child(
                        group("window frames")
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(16.))
                                    .pt(px(8.))
                                    .child(
                                        Frame::new()
                                            .label("pine")
                                            .flex_1()
                                            .child(caption("the default")),
                                    )
                                    .child(
                                        Frame::new()
                                            .gold()
                                            .label("gold")
                                            .flex_1()
                                            .child(caption("you are needed")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(16.))
                                    .pt(px(8.))
                                    .child(
                                        Frame::new()
                                            .love()
                                            .label("love")
                                            .flex_1()
                                            .child(caption("destructive, failed")),
                                    )
                                    .child(
                                        Frame::new()
                                            .foam()
                                            .label("foam")
                                            .flex_1()
                                            .child(caption("finished"))
                                            .foot(hint("esc", "close"))
                                            .foot_right("a footer"),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    // ---- fields ----

    fn page_fields(&self, cx: &mut Context<Self>) -> AnyElement {
        let regions = || {
            REGIONS
                .iter()
                .map(|(code, city)| SelectOption::new(*code).meta(*city))
                .chain([SelectOption::new("syd").meta("not offered").disabled(true)])
        };
        let on_region = cx.listener(|this: &mut Self, ix: &usize, _, cx| {
            this.region = Some(*ix);
            cx.notify();
        });
        let cells = PromptField::natural_prompt_cells("attic", "secret key");
        columns()
            .child(
                column()
                    .w(px(640.))
                    .child(
                        group("prompt fields")
                            .gap(px(0.))
                            .child(heading("where the cache lives").first())
                            .child(
                                PromptField::new(&self.endpoint)
                                    .label("endpoint")
                                    .prompt_cells(cells),
                            )
                            .child(
                                PromptField::new(&self.bucket)
                                    .label("bucket")
                                    .prompt_cells(cells)
                                    .hint(match &self.submitted {
                                        Some(value) => format!("3 to 63 characters. Enter sent: {value}"),
                                        None => "3 to 63 characters. Enter submits.".to_string(),
                                    }),
                            )
                            .child(
                                PromptField::new(&self.secret)
                                    .label("secret key")
                                    .prompt_cells(cells)
                                    .show_focus(true)
                                    .hint("A secret: iris bullets. Shown focused."),
                            )
                            .child(
                                PromptField::new(&self.empty)
                                    .label("domain")
                                    .prompt_cells(cells),
                            )
                            .child(
                                PromptField::new(&self.wrong)
                                    .label("bucket")
                                    .prompt_cells(cells)
                                    .error(Some("Lowercase letters, digits and dashes only.")),
                            )
                            .child(
                                PromptField::new(&self.locked)
                                    .label("hostname")
                                    .prompt_cells(cells)
                                    .hint("Disabled: set by the image."),
                            )
                            .child(heading("who is asking"))
                            .child(PromptField::new(&self.pin).user("console").label("pin").hint(
                                "Digits only, 6 to 12. The prompt's user is the caller's choice.",
                            )),
                    ),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        group("box fields")
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(16.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(label("plain"))
                                            .child(BoxField::new(&self.boxed)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(label("focused"))
                                            .child(BoxField::new(&self.boxed).show_focus(true)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(16.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(label("wrong"))
                                            .child(
                                                BoxField::new(&self.boxed_bad)
                                                    .error(Some("That is not a host name.")),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(label("read only"))
                                            .child(BoxField::new(&self.boxed_fixed).w(px(120.))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(label("disabled"))
                                            .child(BoxField::new(&self.boxed_off).w(px(120.))),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(label("number"))
                                            .child(BoxField::new(&self.port).num()),
                                    ),
                            ),
                    )
                    .child(
                        group("select")
                            .child(label("closed, placeholder, wrong, disabled, focused"))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(16.))
                                    .child(
                                        Select::new("region", regions())
                                            .selected(self.region)
                                            .on_change(on_region),
                                    )
                                    .child(
                                        Select::new("region-none", regions())
                                            .placeholder("region…"),
                                    )
                                    .child(Select::new("region-bad", regions()).bad(true))
                                    .child(
                                        Select::new("region-off", regions())
                                            .selected(2)
                                            .disabled(true),
                                    )
                                    .child(
                                        Select::new("region-focus", regions())
                                            .selected(1)
                                            .show_focus(true),
                                    ),
                            )
                            .child(caption(
                                "Left and Right step it closed. Enter or Down opens the list; a \
                                 letter jumps to a row; Esc closes.",
                            ))
                            .child(label("open"))
                            .child(
                                div().flex().flex_row().h(px(250.)).child(
                                    Select::new("region-open", regions())
                                        .selected(1)
                                        .show_open(true),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    // ---- lists ----

    fn page_lists(&self, cx: &mut Context<Self>) -> AnyElement {
        let disks = [
            ("nvme0n1  Samsung 980", "476 GiB"),
            ("sda  QEMU HARDDISK", "64 GiB"),
            ("sdb  Kingston DataTraveler", "14 GiB"),
        ];
        columns()
            .child(
                column()
                    .w(px(380.))
                    .child(
                        group("list rows")
                            .gap(px(0.))
                            .child(div().px(px(8.)).pb(px(4.)).child(label("disks")))
                            .child(list().children(disks.iter().enumerate().map(
                                |(ix, (name, size))| {
                                    ListRow::new(("disk", ix), *name)
                                        .meta(*size)
                                        .selected(ix == self.disk)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.disk = ix;
                                            cx.notify();
                                        }))
                                },
                            )))
                            .child(hr())
                            .child(div().px(px(8.)).pb(px(4.)).child(label("states")))
                            .child(
                                list()
                                    .child(
                                        ListRow::new("row-focus", "the keyboard is here")
                                            .active(true)
                                            .meta("focus"),
                                    )
                                    .child(
                                        ListRow::new("row-off", "loop0  the live image")
                                            .meta("in use")
                                            .disabled(true),
                                    )
                                    .child(
                                        ListRow::new("row-chip", "attic-ci")
                                            .label_ink(Ink::Iris)
                                            .meta("push")
                                            .child(Chip::new("valid").on(true)),
                                    )
                                    .child(
                                        ListRow::new(
                                            "row-long",
                                            "a label far too long for its row is cut with an ellipsis",
                                        )
                                        .meta("…"),
                                    ),
                            ),
                    )
                    .child(
                        group("scroll").child(Scroll::new("scroll").h(px(150.)).children(
                            (1..=14usize).map(|n| {
                                ListRow::new(("path", n), format!("/nix/store/…-cakeos-{n:02}"))
                                    .meta(format!("{} MiB", n * 37))
                            }),
                        )),
                    ),
            )
            .child(
                column().w(px(300.)).child(
                    group("stepper").gap(px(0.)).child(
                        Stepper::new("steps", STEPS)
                            .current(self.step)
                            .on_select(cx.listener(|this, step: &usize, _, cx| {
                                this.step = *step;
                                cx.notify();
                            })),
                    ).child(
                        button_row()
                            .child(InkButton::new("step-next", "next step").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.step = (this.step + 1).min(STEPS.len() - 1);
                                    cx.notify();
                                },
                            ))),
                    ),
                ),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        group("stage list")
                            .gap(px(0.))
                            .child(StageList::new([
                                Stage::new("partition the disk", StageState::Done),
                                Stage::new("copy the system", StageState::Done),
                                Stage::new("install the boot loader", StageState::Running),
                                Stage::new("write the settings", StageState::Waiting),
                            ]))
                            .child(hr())
                            .child(StageList::new([
                                Stage::new("reach the object storage", StageState::Done),
                                Stage::new("create the bucket", StageState::Failed),
                                Stage::new("start the cache", StageState::Waiting),
                            ]))
                            .child(
                                narration("The storage said 403. The key may not write there.")
                                    .ink(Ink::Love),
                            )
                            .child(
                                button_row()
                                    .child(InkButton::new("retry", "retry").gold())
                                    .child(InkButton::new("dismiss", "back").muted()),
                            ),
                    )
                    .child(
                        group("progress")
                            .gap(px(10.))
                            .child(
                                Progress::new("waiting", 0.)
                                    .state(ProgressState::Waiting)
                                    .count("0 / 4.6 GiB"),
                            )
                            .child(
                                Progress::new("checking the image", 0.3)
                                    .state(ProgressState::Preparing)
                                    .count("30%"),
                            )
                            .child(Progress::new("copying the system", 0.42).count("1.9 / 4.6 GiB"))
                            .child(
                                Progress::new("done", 1.)
                                    .state(ProgressState::Done)
                                    .count("4.6 GiB"),
                            )
                            .child(
                                Progress::new("failed", 0.66)
                                    .state(ProgressState::Failed)
                                    .count("the disk is full"),
                            ),
                    ),
            )
            .into_any_element()
    }

    // ---- data ----

    fn page_data(&self, cx: &mut Context<Self>) -> AnyElement {
        let regions = REGIONS
            .iter()
            .map(|(code, city)| SelectOption::new(*code).meta(*city));
        columns()
            .child(
                column().w(px(600.)).child(
                    group("cat attic.toml")
                        .gap(px(0.))
                        .child(heading("updates").first())
                        .child(
                            SettingRow::new("automatic updates")
                                .description("Checks at 04:00 and restarts the cache if it has to.")
                                .control(Toggle::new("d-auto", self.auto).on_change(cx.listener(
                                    |this, on: &bool, _, cx| {
                                        this.auto = *on;
                                        cx.notify();
                                    },
                                ))),
                        )
                        .child(
                            SettingRow::new("channel").control(
                                Segmented::new("d-channel", ["stable", "testing"])
                                    .selected(self.channel.min(1))
                                    .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                        this.channel = *ix;
                                        cx.notify();
                                    })),
                            ),
                        )
                        .child(
                            SettingRow::new("keep old generations")
                                .description("Older ones are collected after an update.")
                                .control(
                                    Spin::new("d-keep", format!("{} days", self.keep))
                                        .value_cells(7)
                                        .on_step(cx.listener(|this, by: &i32, _, cx| {
                                            this.keep = (this.keep + by).clamp(1, 90);
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(heading("storage"))
                        .child(
                            SettingRow::new("region").control(
                                Select::new("d-region", regions)
                                    .selected(self.region)
                                    .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                        this.region = Some(*ix);
                                        cx.notify();
                                    })),
                            ),
                        )
                        .child(
                            SettingRow::new("port")
                                .description("Where the cache listens behind the proxy.")
                                .control(BoxField::new(&self.port).num()),
                        )
                        .child(
                            SettingRow::new("backups to a second bucket")
                                .description("Needs a second storage box. Not set up.")
                                .control(Toggle::new("d-backup", false).disabled(true))
                                .disabled(true),
                        ),
                ),
            )
            .child(
                column()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(16.))
                            .child(
                                StatTile::new("stored", "41.8")
                                    .unit("GiB")
                                    .note("of 100 GiB, as of 04:00")
                                    .flex_1()
                                    .bg(Ink::Surface.color()),
                            )
                            .child(
                                StatTile::new("paths", "18204")
                                    .note("312 added today")
                                    .flex_1()
                                    .bg(Ink::Surface.color()),
                            )
                            .child(
                                StatTile::new("backups", "none")
                                    .note("nothing yet")
                                    .off(true)
                                    .flex_1()
                                    .bg(Ink::Surface.color()),
                            ),
                    )
                    .child(
                        group("key value sheet").child(
                            KeyValueSheet::new()
                                .row("endpoint", "https://attic.haiiro.moe")
                                .row("cache", div().ink(Ink::Foam).child("cakeos-main"))
                                .row("state", StatusBadge::new(Status::Ok, "serving"))
                                .row(
                                    "public key",
                                    div().ink(Ink::Iris).child(
                                        "cakeos-main:kq3FZ0ePzyh5q1o2yDvT8wJc1hXkq1m0b8dOaV2s7uE=",
                                    ),
                                ),
                        ),
                    )
                    .child(
                        group("code block")
                            .child(
                                CodeBlock::new()
                                    .line([
                                        seg("$ ", Ink::Muted),
                                        seg("attic login ", Ink::Text),
                                        seg("cakeos https://attic.haiiro.moe ", Ink::Foam),
                                        seg(
                                            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJjaSJ9.x8Jr2m",
                                            Ink::Iris,
                                        ),
                                    ])
                                    .line([
                                        seg("$ ", Ink::Muted),
                                        seg("attic push cakeos-main ./result", Ink::Text),
                                    ])
                                    .line([seg("# the token is shown once", Ink::Muted)]),
                            )
                            .child(
                                button_row()
                                    .px_0()
                                    .child(InkButton::new("copy", "copy the token"))
                                    .child(div().ink(Ink::Foam).child("copied.")),
                            ),
                    )
                    .child(
                        group("state lines")
                            .gap(px(4.))
                            .child(
                                narration(
                                    "No backups yet. The shelf is bare, and the lamp is still on.",
                                )
                                .px_0(),
                            )
                            .child(
                                narration("The server did not answer. It said 502.")
                                    .px_0()
                                    .ink(Ink::Love),
                            )
                            .child(div().child(rich([
                                seg("Fetching the paths ", Ink::Rose),
                                seg("[ ▀▄ ]", Ink::Muted),
                            ]))),
                    ),
            )
            .into_any_element()
    }

    // ---- toasts ----

    fn page_toasts(&self) -> AnyElement {
        div()
            .relative()
            .flex_1()
            .child(
                div().w(px(640.)).child(
                    group("toasts")
                        .child(narration(
                            "Toasts stack at the top right, 22px apart. The frame colour carries \
                             the urgency. They cut in and out; nothing slides.",
                        ).px_0())
                        .child(caption(
                            "The kit runs no timers: the app removes a toast from its own state.",
                        )),
                ),
            )
            .child(
                toast_stack()
                    .top_0()
                    .right_0()
                    .child(Toast::new("attic").child("The cache restarted after the update."))
                    .child(
                        Toast::new("attic")
                            .foam()
                            .child("Copied the push token.")
                            .child(caption("It is shown once. Keep it somewhere safe.")),
                    )
                    .child(
                        Toast::new("updates")
                            .gold()
                            .child("A new release is ready. Restart to finish.")
                            .child(
                                button_row()
                                    .px_0()
                                    .pt_0()
                                    .child(InkButton::new("toast-go", "restart").gold())
                                    .child(InkButton::new("toast-later", "later").muted()),
                            ),
                    )
                    .child(
                        Toast::new("storage")
                            .love()
                            .child("The bucket refused a write. It said 403.")
                            .child(
                                button_row()
                                    .px_0()
                                    .pt_0()
                                    .child(InkButton::new("toast-x", "dismiss").muted()),
                            ),
                    ),
            )
            .into_any_element()
    }

    // ---- modal: the page under it is the dashboard ----

    fn modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let close = cx.listener(|this: &mut Self, _: &(), _, cx| {
            this.modal = false;
            cx.notify();
        });
        Modal::new(
            Frame::new()
                .love()
                .label("confirm: ~/attic/wipe")
                .child(narration(
                    "Every cached path is deleted from the bucket. The tokens and the settings \
                     stay.",
                ))
                .child(
                    div()
                        .px(px(8.))
                        .pt(px(8.))
                        .child(PromptField::new(&self.pin).user("console").label("pin")),
                )
                .child(
                    button_row()
                        .child(InkButton::new("m-wipe", "wipe the cache").love())
                        .child(
                            InkButton::new("m-cancel", "cancel")
                                .muted()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.modal = false;
                                    cx.notify();
                                })),
                        ),
                )
                .foot(hint("esc", "cancel"))
                .foot(hint("tab", "next")),
        )
        .on_dismiss(close)
    }

    // ---- setup: how a step of the setup app is put together ----

    fn page_setup(&self, cx: &mut Context<Self>) -> AnyElement {
        let cells = PromptField::natural_prompt_cells("attic", "secret key");
        let regions = REGIONS
            .iter()
            .map(|(code, city)| SelectOption::new(*code).meta(*city));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(24.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(px(24.))
                    .pl(px(8.))
                    .child(DisplayTitle::new("attic").size(96.))
                    .child(
                        div()
                            .mb(px(12.))
                            .px(px(8.))
                            .bg(Ink::Base.color())
                            .ink(Ink::Rose)
                            .child("You are setting up a cache. It takes about ten minutes."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .gap(px(24.))
                    .child(
                        Frame::new()
                            .label("setup")
                            .w(px(260.))
                            .flex_none()
                            .padding(px(4.))
                            .child(
                                Stepper::new("setup-steps", STEPS)
                                    .current(3)
                                    .numbered(false),
                            ),
                    )
                    .child(
                        Frame::new()
                            .prompt(PromptLine::shell("~/setup", "storage"))
                            .flex_1()
                            .child(heading("where the cache lives").first())
                            .child(narration(
                                "The cache keeps its paths in object storage. Give it a bucket and \
                                 a key that may write there.",
                            ))
                            .child(div().h(px(8.)))
                            .child(
                                PromptField::new(&self.endpoint)
                                    .label("endpoint")
                                    .prompt_cells(cells),
                            )
                            .child(
                                PromptField::new(&self.bucket)
                                    .label("bucket")
                                    .prompt_cells(cells)
                                    .hint("3 to 63 characters: lowercase letters, digits, dashes."),
                            )
                            .child(
                                PromptField::new(&self.secret)
                                    .label("secret key")
                                    .prompt_cells(cells),
                            )
                            .child(heading("region"))
                            .child(
                                SettingRow::new("region")
                                    .description("Where the bucket was made.")
                                    .control(
                                        Select::new("s-region", regions)
                                            .selected(self.region)
                                            .on_change(cx.listener(|this, ix: &usize, _, cx| {
                                                this.region = Some(*ix);
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .child(
                                SettingRow::new("path style addressing")
                                    .description("Most storage that is not AWS wants this on.")
                                    .control(Toggle::new("s-path", self.auto).on_change(
                                        cx.listener(|this, on: &bool, _, cx| {
                                            this.auto = *on;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(div().flex_1())
                            .child(
                                button_row()
                                    .child(InkButton::new("s-next", "continue").gold())
                                    .child(InkButton::new("s-back", "back").muted())
                                    .child(div().flex_1())
                                    .child(InkButton::new("s-test", "test the connection").flat()),
                            )
                            .foot(hint("tab", "next field"))
                            .foot(hint("enter", "continue"))
                            .foot(hint("esc", "back"))
                            .foot_right("4 / 11"),
                    ),
            )
            .into_any_element()
    }

    // ---- dashboard: how a dashboard page is put together ----

    fn page_dashboard(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .gap(px(24.))
            .child(
                Frame::new()
                    .prompt(PromptLine::shell("~/attic", "status"))
                    .flex_1()
                    .child(
                        div().px(px(8.)).pb(px(12.)).child(
                            TabBar::new(
                                "dash-tabs",
                                [
                                    "status", "settings", "tokens", "backups", "updates", "power",
                                ],
                            )
                            .current(self.tab)
                            .on_change(cx.listener(
                                |this, ix: &usize, _, cx| {
                                    this.tab = *ix;
                                    cx.notify();
                                },
                            )),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(16.))
                            .px(px(8.))
                            .child(
                                StatTile::new("stored", "41.8")
                                    .unit("GiB")
                                    .note("of 100 GiB")
                                    .flex_1(),
                            )
                            .child(
                                StatTile::new("paths", "18204")
                                    .note("312 added today")
                                    .flex_1(),
                            )
                            .child(
                                StatTile::new("uptime", "12")
                                    .unit("days")
                                    .note("since the last update")
                                    .flex_1(),
                            ),
                    )
                    .child(heading("services"))
                    .child(
                        list()
                            .child(
                                ListRow::new("svc-attic", "atticd")
                                    .meta("port 8080")
                                    .child(StatusBadge::new(Status::Ok, "serving")),
                            )
                            .child(
                                ListRow::new("svc-proxy", "caddy")
                                    .meta("attic.haiiro.moe")
                                    .child(StatusBadge::new(Status::Ok, "serving")),
                            )
                            .child(
                                ListRow::new("svc-gc", "garbage collection")
                                    .meta("next at 04:00")
                                    .child(StatusBadge::new(Status::Busy, "running")),
                            )
                            .child(
                                ListRow::new("svc-backup", "backups")
                                    .meta("no second bucket")
                                    .child(StatusBadge::new(Status::Off, "not set up")),
                            ),
                    )
                    .child(heading("storage"))
                    .child(
                        div().px(px(8.)).child(
                            Progress::new("bucket attic-cache", 0.418).count("41.8 / 100 GiB"),
                        ),
                    )
                    .child(div().flex_1())
                    .foot(hint("←", "page"))
                    .foot(hint("→", "page"))
                    .foot(hint("tab", "next"))
                    .foot_right("attic 0.4.2 on cakeos 26.05"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(380.))
                    .flex_none()
                    .gap(px(24.))
                    .child(
                        Frame::new()
                            .gold()
                            .label("updates")
                            .widget()
                            .child(narration("A new release is ready.").px_0())
                            .child(
                                KeyValueSheet::new()
                                    .row("running", "26.05.1142")
                                    .row("ready", div().ink(Ink::Gold).child("26.05.1160")),
                            )
                            .child(
                                button_row()
                                    .px_0()
                                    .child(InkButton::new("d-restart", "restart now").gold())
                                    .child(InkButton::new("d-later", "tonight").muted()),
                            ),
                    )
                    .child(
                        Frame::new().label("cat /var/log/attic").flex_1().child(
                            CodeBlock::new()
                                .line([
                                    seg("04:00 ", Ink::Muted),
                                    seg("gc: 212 paths, 1.9 GiB", Ink::Text),
                                ])
                                .line([seg("04:02 ", Ink::Muted), seg("update: none", Ink::Text)])
                                .line([
                                    seg("09:14 ", Ink::Muted),
                                    seg("push ci: 37 paths", Ink::Foam),
                                ])
                                .line([
                                    seg("09:31 ", Ink::Muted),
                                    seg("token ci expires in 6 days", Ink::Gold),
                                ]),
                        ),
                    ),
            )
            .into_any_element()
    }
}

fn columns() -> Div {
    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_h_0()
        .gap(px(24.))
        .items_start()
}

fn column() -> Div {
    div().flex().flex_col().gap(px(24.))
}

/// A labelled window with the widget spacing: one group of parts.
fn group(name: &'static str) -> Frame {
    Frame::new().label(name).widget()
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = PAGES[self.page];
        let page = match name {
            "tokens" => self.page_tokens(),
            "controls" => self.page_controls(cx),
            "fields" => self.page_fields(cx),
            "lists" => self.page_lists(cx),
            "data" => self.page_data(cx),
            "toasts" => self.page_toasts(),
            "setup" => self.page_setup(cx),
            _ => self.page_dashboard(cx),
        };
        root(&self.focus)
            .child(Blobs::new())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .pt(px(30.))
                    .px(px(24.))
                    .pb(px(24.))
                    .child(self.header(cx))
                    .child(page),
            )
            .when(name == "modal" && self.modal, |this| {
                this.child(self.modal(cx))
            })
            .when(name == "controls", |this| {
                // a tooltip, held still: gpui shows the live one at the pointer after a rest
                this.child(
                    div()
                        .absolute()
                        .top(px(240.))
                        .left(px(312.))
                        .child(tip_card("a tooltip: a few words, never a control")),
                )
            })
    }
}

/// The tooltip's card drawn in place, as `tip` draws it at the pointer.
fn tip_card(words: &'static str) -> impl IntoElement {
    div()
        .max_w(px(46. * 8.))
        .py(px(8.))
        .px(px(12.))
        .bg(Ink::Overlay.color())
        .border_1()
        .border_color(Ink::InkMuted.color())
        .line_height(px(22.))
        .child(words)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut page = 0;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--list-pages" => {
                println!("{}", PAGES.join("\n"));
                return;
            }
            "--page" => {
                let name = args.next().unwrap_or_default();
                match PAGES.iter().position(|page| *page == name) {
                    Some(index) => page = index,
                    None => {
                        eprintln!("no page called {name:?}; pages: {}", PAGES.join(", "));
                        std::process::exit(2);
                    }
                }
            }
            other => {
                eprintln!("usage: haiiro-gallery [--page <name>] [--list-pages] (got {other:?})");
                std::process::exit(2);
            }
        }
    }
    haiiro_gpui::run(move |cx: &mut App| {
        let options = haiiro_gpui::window_options("haiiro-gallery", cx);
        cx.open_window(options, |window, cx| {
            cx.new(|cx| Gallery::new(page, window, cx))
        })
        .expect("the gallery window opens");
    });
}
