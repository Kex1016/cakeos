//! Small tags: Chip, Toggle, Badge, StatusBadge, Keycap.

use std::rc::Rc;

use gpui::{App, Div, ElementId, SharedString, Window, div, prelude::*, px};

use crate::{
    focus,
    text::{HaiiroStyled, text},
    tokens::{DISABLED, Ink, Role},
};

pub(crate) type Change<T> = Rc<dyn Fn(&T, &mut Window, &mut App) + 'static>;

fn chip_box(on: bool) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .border_1()
        .text_size(px(12.))
        .line_height(px(19.))
        .whitespace_nowrap()
        .map(|this| {
            if on {
                this.border_color(Ink::Text.color()).ink(Ink::Text)
            } else {
                this.border_dashed()
                    .border_color(Ink::InkMuted.color())
                    .ink(Ink::InkMuted)
            }
        })
}

fn chip_label(label: &SharedString, on: bool) -> SharedString {
    if on {
        format!("✓ {label}").into()
    } else {
        label.clone()
    }
}

/// Chip: a small square tag. Dashed and muted when off, solid with a check when on.
#[derive(IntoElement)]
pub struct Chip {
    label: SharedString,
    on: bool,
}

impl Chip {
    /// A chip that is off.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            on: false,
        }
    }

    /// Solid, with a check.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        chip_box(self.on).child(chip_label(&self.label, self.on))
    }
}

/// Toggle: an on/off setting, a chip used as a switch. The state is written in words; there is
/// no sliding thumb. Click, Enter or Space flips it.
///
/// ```ignore
/// Toggle::new("auto-update", self.auto).on_change(cx.listener(|this, on: &bool, _, cx| {
///     this.auto = *on;
///     cx.notify();
/// }))
/// ```
#[derive(IntoElement)]
pub struct Toggle {
    id: ElementId,
    checked: bool,
    words: (SharedString, SharedString),
    disabled: bool,
    show_focus: bool,
    on_change: Option<Change<bool>>,
}

impl Toggle {
    /// A switch that reads `on` or `off`.
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            id: id.into(),
            checked,
            words: ("on".into(), "off".into()),
            disabled: false,
            show_focus: false,
            on_change: None,
        }
    }

    /// Other words for the two states. For one item of a grid of chips give both the same word.
    pub fn words(mut self, on: impl Into<SharedString>, off: impl Into<SharedString>) -> Self {
        self.words = (on.into(), off.into());
        self
    }

    /// 55% and not clickable.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the focus outline whether or not it has focus, for galleries.
    pub fn show_focus(mut self, show: bool) -> Self {
        self.show_focus = show;
        self
    }

    /// Called with the new state.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let enabled = !self.disabled;
        let checked = self.checked;
        let word = if checked {
            &self.words.0
        } else {
            &self.words.1
        };
        let chip =
            chip_box(checked)
                .child(chip_label(word, checked))
                .when(enabled && !checked, |this| {
                    this.hover(|style| {
                        style
                            .border_color(Ink::Text.color())
                            .text_color(Ink::Text.color())
                    })
                });
        focus::focusable(self.id, enabled, self.show_focus)
            .when(self.disabled, |this| this.opacity(DISABLED))
            .when_some(self.on_change.filter(|_| enabled), |this, handler| {
                this.on_click(move |_, window, cx| handler(&!checked, window, cx))
            })
            .child(chip)
    }
}

/// Badge: a solid-bordered uppercase tag after a heading or a name.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    ink: Ink,
}

impl Badge {
    /// A badge in text colour.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            ink: Ink::Text,
        }
    }

    /// The colour of the border and the word.
    pub fn ink(mut self, ink: Ink) -> Self {
        self.ink = ink;
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .px(px(6.))
            .border_1()
            .border_color(self.ink.color())
            .ink(self.ink)
            .child(text(Role::Badge, self.label))
    }
}

/// What a service, a job or a disk is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// Working as it should, or done. Foam, `✓`.
    Ok,
    /// In progress. Text colour, `>`.
    Busy,
    /// Needs the user. Gold, `!`.
    Warn,
    /// Failed or down. Love, `×`.
    Bad,
    /// Not running, not set up. Dashed and muted, `·`.
    Off,
}

impl Status {
    /// The status as one glyph. The glyph is the state; the colour only backs it up.
    pub fn glyph(self) -> &'static str {
        match self {
            Status::Ok => "✓",
            Status::Busy => ">",
            Status::Warn => "!",
            Status::Bad => "×",
            Status::Off => "·",
        }
    }

    /// The status's ink.
    pub fn ink(self) -> Ink {
        match self {
            Status::Ok => Ink::Foam,
            Status::Busy => Ink::Text,
            Status::Warn => Ink::Gold,
            Status::Bad => Ink::Love,
            Status::Off => Ink::InkMuted,
        }
    }
}

/// StatusBadge: a [`Badge`] that says a state, as a glyph, a word and a colour.
///
/// ```ignore
/// StatusBadge::new(Status::Ok, "serving")
/// ```
#[derive(IntoElement)]
pub struct StatusBadge {
    status: Status,
    word: SharedString,
}

impl StatusBadge {
    /// A badge for `status` that reads `word`.
    pub fn new(status: Status, word: impl Into<SharedString>) -> Self {
        Self {
            status,
            word: word.into(),
        }
    }
}

impl RenderOnce for StatusBadge {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let ink = self.status.ink();
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(6.))
            .border_1()
            .border_color(ink.color())
            .when(self.status == Status::Off, |this| this.border_dashed())
            .ink(ink)
            .child(text(Role::Badge, self.status.glyph()))
            .child(text(Role::Badge, self.word))
    }
}

/// Keycap: a key's name in a hairline box, for footers and hints.
#[derive(IntoElement)]
pub struct Keycap {
    key: SharedString,
}

impl Keycap {
    /// A keycap. Write keys lowercase: `tab`, `enter`, `esc`.
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self { key: key.into() }
    }
}

impl RenderOnce for Keycap {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .px(px(4.))
            .border_1()
            .border_color(Ink::InkMuted.color())
            .text_size(px(12.))
            .line_height(px(16.))
            .ink(Ink::Subtle)
            .whitespace_nowrap()
            .child(self.key)
    }
}
