//! The parts a window's content is made of: headings, narration, setting rows, sheets, tiles,
//! code blocks, progress bars, the display title.

use gpui::{
    AnyElement, App, Div, SharedString, StyleRefinement, Window, div, prelude::*, px, relative,
};

use crate::{
    text::{HaiiroStyled, Seg, cells, label, rich},
    tokens::{DISABLED, Ink, Role, SHADOW_TITLE},
};

/// Heading: the foam `.hd` line over a group inside a window. Lowercase.
#[derive(IntoElement)]
pub struct Heading {
    words: SharedString,
    first: bool,
}

/// A foam heading inside a window.
pub fn heading(words: impl Into<SharedString>) -> Heading {
    Heading {
        words: words.into(),
        first: false,
    }
}

impl Heading {
    /// The first heading of a window sits closer to the frame.
    pub fn first(mut self) -> Self {
        self.first = true;
        self
    }
}

impl RenderOnce for Heading {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .pt(px(if self.first { 4. } else { 14. }))
            .px(px(8.))
            .pb(px(6.))
            .ink(Ink::Foam)
            .child(self.words)
    }
}

/// Narration: the `.nar` line, the narrator answering in rose. Second person, present tense, no
/// exclamation marks. Empty, loading and failed states are narration lines, never spinners.
/// It wraps; give it `.ink(Ink::Love)` when it states the cause of a failure.
pub fn narration(words: impl Into<SharedString>) -> Div {
    div().px(px(8.)).ink(Ink::Rose).child(words.into())
}

/// SettingRow: a setting's name on the left, its control on the right (a [`crate::Toggle`],
/// [`crate::Segmented`], [`crate::Spin`], [`crate::Select`] or a field), an optional subtle
/// description under the name. Rows are split by hairlines.
///
/// ```ignore
/// SettingRow::new("automatic updates")
///     .description("Checks at 04:00 and restarts the cache if it has to.")
///     .control(Toggle::new("auto", self.auto))
/// ```
#[derive(IntoElement)]
pub struct SettingRow {
    name: SharedString,
    description: Option<SharedString>,
    control: Option<AnyElement>,
    disabled: bool,
    first: bool,
}

impl SettingRow {
    /// A row for the setting called `name`.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            description: None,
            control: None,
            disabled: false,
            first: false,
        }
    }

    /// A subtle line under the name.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The control on the right.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// A setting that does not apply right now: the whole row at 55%. Disable the control too.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Drops the hairline above the row, for a row right under a heading's own rule.
    pub fn first(mut self) -> Self {
        self.first = true;
        self
    }
}

impl RenderOnce for SettingRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(24.))
            .py(px(8.))
            .px(px(8.))
            .when(!self.first, |this| {
                this.border_t_1().border_color(Ink::InkHairline.color())
            })
            .when(self.disabled, |this| this.opacity(DISABLED))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().child(self.name))
                    .when_some(self.description, |this, description| {
                        this.child(
                            div()
                                .text_role(Role::Caption)
                                .ink(Ink::Subtle)
                                .child(description),
                        )
                    }),
            )
            .when_some(self.control, |this, control| {
                this.child(div().flex_none().child(control))
            })
    }
}

/// KeyValueSheet: uppercase muted labels and plain values in two columns.
///
/// ```ignore
/// KeyValueSheet::new()
///     .row("endpoint", "https://attic.example")
///     .row("public key", div().ink(Ink::Iris).child(key))
/// ```
#[derive(IntoElement, Default)]
pub struct KeyValueSheet {
    rows: Vec<(SharedString, AnyElement)>,
}

impl KeyValueSheet {
    /// An empty sheet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A label (one or two words) and its value.
    pub fn row(mut self, key: impl Into<SharedString>, value: impl IntoElement) -> Self {
        self.rows.push((key.into(), value.into_any_element()));
        self
    }
}

impl RenderOnce for KeyValueSheet {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // `auto 1fr`: the face is fixed-width, so the label column's width is known
        let widest = self
            .rows
            .iter()
            .map(|(key, _)| cells(key))
            .max()
            .unwrap_or(0);
        let column = crate::text::width(Role::Label, widest);
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(self.rows.into_iter().map(|(key, value)| {
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap(px(16.))
                    .child(div().flex_none().w(column).pt(px(3.)).child(label(key)))
                    // a column that starts its items at the left: a badge keeps its own width,
                    // a long value still wraps
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .flex_1()
                            .min_w_0()
                            .child(value),
                    )
            }))
    }
}

/// StatTile: one number in a hairline box: a label, a big Jacquard value with a small mono unit,
/// and a note line. Put several in a row with `flex_1`.
///
/// ```ignore
/// StatTile::new("stored", "41.8").unit("GiB").note("of 100 GiB, as of 04:00")
/// ```
#[derive(IntoElement)]
pub struct StatTile {
    base: Div,
    label: SharedString,
    value: SharedString,
    unit: Option<SharedString>,
    note: Option<SharedString>,
    off: bool,
}

impl StatTile {
    /// A tile for one fact.
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            base: div(),
            label: label.into(),
            value: value.into(),
            unit: None,
            note: None,
            off: false,
        }
    }

    /// The unit after the value, in the mono face.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The comparison or the as-of time.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// A figure with nothing yet: dashed border, muted.
    pub fn off(mut self, off: bool) -> Self {
        self.off = off;
        self
    }
}

impl Styled for StatTile {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for StatTile {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.base
            .flex()
            .flex_col()
            .gap(px(6.))
            .min_w_0()
            .p(px(16.))
            .border_1()
            .border_color(Ink::Text.color())
            .when(self.off, |this| this.border_dashed().ink(Ink::InkMuted))
            .child(label(self.label))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_end()
                    .child(div().display_face(32.).child(self.value))
                    .when_some(self.unit, |this, unit| {
                        this.child(div().ml(px(6.)).ink(Ink::Subtle).child(unit))
                    }),
            )
            .when_some(self.note, |this, note| {
                this.child(div().text_role(Role::Caption).ink(Ink::Subtle).child(note))
            })
    }
}

/// CodeBlock: commands, keys and tokens on base inside a window, at 14px. Lines wrap.
///
/// ```ignore
/// CodeBlock::new().line([seg("$ ", Ink::Muted), seg("attic login ci ", Ink::Text), seg(token, Ink::Iris)])
/// ```
#[derive(IntoElement, Default)]
pub struct CodeBlock {
    lines: Vec<Vec<Seg>>,
}

impl CodeBlock {
    /// An empty block.
    pub fn new() -> Self {
        Self::default()
    }

    /// A line, as segments.
    pub fn line(mut self, segs: impl IntoIterator<Item = impl Into<Seg>>) -> Self {
        self.lines.push(segs.into_iter().map(Into::into).collect());
        self
    }

    /// A line in text colour.
    pub fn plain(self, line: impl Into<SharedString>) -> Self {
        let line: SharedString = line.into();
        self.line([line])
    }
}

impl RenderOnce for CodeBlock {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .py(px(6.))
            .px(px(10.))
            .bg(Ink::Base.color())
            .text_role(Role::Code)
            .children(self.lines.into_iter().map(|line| div().child(rich(line))))
    }
}

/// Where the job a [`Progress`] follows is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProgressState {
    /// Not started: an empty track with a dashed border, the word in subtle.
    Waiting,
    /// Preparing, nothing sent yet: the fill is subtle.
    Preparing,
    /// Under way: the fill is text colour.
    #[default]
    Running,
    /// Finished: a full foam fill, the word in foam.
    Done,
    /// Failed: the fill stops where it failed and turns love with the track's border; the count
    /// is replaced by the reason.
    Failed,
}

/// Progress: a square bar, a 10px hairline track, with its word and a count above it. Stack
/// several with 10px between them. The fill moves in whole pixels; nothing eases or shimmers.
///
/// ```ignore
/// Progress::new("copying the system", 0.42).count("1.9 / 4.6 GiB")
/// Progress::new("failed", 0.42).state(ProgressState::Failed).count("the disk is full")
/// ```
#[derive(IntoElement)]
pub struct Progress {
    word: SharedString,
    count: Option<SharedString>,
    fraction: f32,
    state: ProgressState,
}

impl Progress {
    /// A running bar at `fraction` (0 to 1).
    pub fn new(word: impl Into<SharedString>, fraction: f32) -> Self {
        Self {
            word: word.into(),
            count: None,
            fraction,
            state: ProgressState::Running,
        }
    }

    /// The count on the right (`3 / 11`, `42%`), or the reason when it failed.
    pub fn count(mut self, count: impl Into<SharedString>) -> Self {
        self.count = Some(count.into());
        self
    }

    /// Where the job is.
    pub fn state(mut self, state: ProgressState) -> Self {
        self.state = state;
        self
    }
}

impl RenderOnce for Progress {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fraction = if self.fraction.is_finite() {
            self.fraction.clamp(0., 1.)
        } else {
            0.
        };
        let (word, count, border, fill, fraction) = match self.state {
            ProgressState::Waiting => (Ink::Subtle, Ink::InkMuted, Ink::Text, Ink::Text, 0.),
            ProgressState::Preparing => {
                (Ink::Text, Ink::InkMuted, Ink::Text, Ink::Subtle, fraction)
            }
            ProgressState::Running => (Ink::Text, Ink::InkMuted, Ink::Text, Ink::Text, fraction),
            ProgressState::Done => (Ink::Foam, Ink::InkMuted, Ink::Text, Ink::Foam, 1.),
            ProgressState::Failed => (Ink::Love, Ink::Love, Ink::Love, Ink::Love, fraction),
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_end()
                    .gap(px(16.))
                    .mb(px(4.))
                    .text_role(Role::Code)
                    .child(div().ink(word).child(self.word))
                    .when_some(self.count, |this, text| {
                        this.child(div().flex_none().ink(count).child(text))
                    }),
            )
            .child(
                div()
                    .h(px(12.))
                    .border_1()
                    .border_color(border.color())
                    .when(self.state == ProgressState::Waiting, |this| {
                        this.border_dashed()
                    })
                    .bg(Ink::InkTrack.color())
                    .child(div().h_full().w(relative(fraction)).bg(fill.color())),
            )
    }
}

/// DisplayTitle: one lowercase word in Jacquard 24 with the hard 8px base shadow, for the top of
/// a screen that sits on the blobs.
///
/// ```ignore
/// DisplayTitle::new("attic").size(96.)
/// ```
#[derive(IntoElement)]
pub struct DisplayTitle {
    word: SharedString,
    size: f32,
    ink: Ink,
    shadow: bool,
}

impl DisplayTitle {
    /// A 96px title in text colour.
    pub fn new(word: impl Into<SharedString>) -> Self {
        Self {
            word: word.into(),
            size: 96.,
            ink: Ink::Text,
            shadow: true,
        }
    }

    /// The size in pixels. Jacquard 24 is never set below 28px.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size.max(28.);
        self
    }

    /// The title's ink.
    pub fn ink(mut self, ink: Ink) -> Self {
        self.ink = ink;
        self
    }

    /// Without the shadow, for a title inside a window.
    pub fn flat(mut self) -> Self {
        self.shadow = false;
        self
    }
}

impl RenderOnce for DisplayTitle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .relative()
            .flex_none()
            .display_face(self.size)
            .whitespace_nowrap()
            .when(self.shadow, |this| {
                this.child(
                    div()
                        .absolute()
                        .top(SHADOW_TITLE)
                        .left(SHADOW_TITLE)
                        .ink(Ink::Base)
                        .child(self.word.clone()),
                )
            })
            .child(div().relative().ink(self.ink).child(self.word))
    }
}
