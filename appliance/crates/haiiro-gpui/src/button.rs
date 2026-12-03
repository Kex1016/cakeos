//! InkButton and the row buttons sit in.

use gpui::{App, ClickEvent, Div, ElementId, SharedString, Window, div, prelude::*, px};

use crate::{
    focus,
    overlay::tip,
    text::HaiiroStyled,
    tokens::{CH, DISABLED, Ink, LINE, Role},
};

pub(crate) type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// InkButton: a word on a block of ink. Lowercase labels.
///
/// ```ignore
/// InkButton::new("install", "install").gold().on_click(cx.listener(Self::install))
/// ```
///
/// The colour says what the button does: gold acts (one per window), love refuses or deletes,
/// muted dismisses, pine is a lasting choice, plain (text) is everything else. Enter and Space
/// press the focused button.
#[derive(IntoElement)]
pub struct InkButton {
    id: ElementId,
    label: SharedString,
    ink: Ink,
    flat: bool,
    on: bool,
    disabled: bool,
    show_focus: bool,
    tooltip: Option<SharedString>,
    on_click: Option<Click>,
}

impl InkButton {
    /// A plain button: surface on text.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ink: Ink::Text,
            flat: false,
            on: false,
            disabled: false,
            show_focus: false,
            tooltip: None,
            on_click: None,
        }
    }

    /// The block's ink. The label takes the ink that reads on it.
    pub fn ink(mut self, ink: Ink) -> Self {
        self.ink = ink;
        self
    }

    /// Gold: the one button that acts.
    pub fn gold(self) -> Self {
        self.ink(Ink::Gold)
    }

    /// Love: refuses or deletes.
    pub fn love(self) -> Self {
        self.ink(Ink::Love)
    }

    /// Muted: dismisses, cancels, goes back.
    pub fn muted(self) -> Self {
        self.ink(Ink::Muted)
    }

    /// Pine: a lasting choice.
    pub fn pine(self) -> Self {
        self.ink(Ink::Pine)
    }

    /// Foam: finished, carry on.
    pub fn foam(self) -> Self {
        self.ink(Ink::Foam)
    }

    /// No block: a subtle word, for tools in a row.
    pub fn flat(mut self) -> Self {
        self.flat = true;
        self
    }

    /// A flat button whose tool is on: its word in text colour.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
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

    /// A few words shown when the pointer rests on the button.
    pub fn tooltip(mut self, words: impl Into<SharedString>) -> Self {
        self.tooltip = Some(words.into());
        self
    }

    /// What a click, Enter or Space does.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for InkButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let enabled = !self.disabled;
        let block = div()
            .h(LINE)
            .px(CH)
            .text_role(Role::Body)
            .whitespace_nowrap()
            .map(|this| {
                if self.flat {
                    this.ink(if self.on { Ink::Text } else { Ink::Subtle })
                        .when(enabled, |this| {
                            this.hover(|style| style.text_color(Ink::Text.color()))
                        })
                } else {
                    this.bg(self.ink.color()).ink(self.ink.on())
                }
            })
            .child(self.label);
        focus::focusable(self.id, enabled, self.show_focus)
            .when(self.disabled, |this| this.opacity(DISABLED))
            .when_some(self.on_click.filter(|_| enabled), |this, handler| {
                this.on_click(handler)
            })
            .when_some(self.tooltip, |this, words| this.tooltip(tip(words)))
            .child(block)
    }
}

/// The `.btns` row: buttons 8px apart under a form or a narration line.
pub fn button_row() -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .pt(px(10.))
        .px(px(8.))
        .pb(px(4.))
}
