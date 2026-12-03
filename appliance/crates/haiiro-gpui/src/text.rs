//! Text in the haiiro faces: type roles, inks, coloured segments.

use std::ops::Range;

use gpui::{
    Div, FontWeight, HighlightStyle, SharedString, Styled, StyledText, div, prelude::*, px,
};

use crate::{
    fonts,
    tokens::{Ink, Role},
};

/// Styling shortcuts on any gpui element.
pub trait HaiiroStyled: Styled + Sized {
    /// Colours the text with an ink.
    fn ink(self, ink: Ink) -> Self {
        self.text_color(ink.color())
    }

    /// Sets the size and the whole-pixel line box of a type role. Capitals and tracking are
    /// [`text`]'s job: gpui has neither.
    fn text_role(self, role: Role) -> Self {
        self.text_size(px(role.size())).line_height(role.line_box())
    }

    /// The 2x face (the family's weight 700). It is twice as wide as the regular face.
    fn bold(self) -> Self {
        self.font_weight(FontWeight::BOLD)
    }

    /// Jacquard 24 at `size` pixels, line height 1. Never below 28px, never for labels or body.
    fn display_face(self, size: f32) -> Self {
        self.font(fonts::display())
            .text_size(px(size))
            .line_height(px(size))
    }

    /// The mono stack at the body size, in text colour: what a root element sets once.
    fn body_text(self) -> Self {
        self.font(fonts::mono())
            .text_role(Role::Body)
            .ink(Ink::Text)
    }
}

impl<T: Styled + Sized> HaiiroStyled for T {}

/// One line of text in a type role. Roles written in capitals (label, heading, badge) come out
/// uppercase with their tracking.
pub fn text(role: Role, content: impl Into<SharedString>) -> Div {
    let content: SharedString = content.into();
    let base = div().text_role(role).flex_none().whitespace_nowrap();
    if !role.caps() {
        return base.child(content);
    }
    // gpui has no letter-spacing, so a tracked line is one element per glyph with the tracking
    // as the gap. These lines are a word or two long.
    let ch = role.ch();
    base.flex()
        .flex_row()
        .gap(px(role.tracking()))
        .children(content.to_uppercase().chars().map(|c| {
            if c == ' ' {
                div().w(ch).h(role.line_box())
            } else {
                div().child(SharedString::from(c.to_string()))
            }
        }))
}

/// A `.lab` heading: 12px capitals in ink-muted, over a group of rows or a value.
pub fn label(content: impl Into<SharedString>) -> Div {
    text(Role::Label, content).ink(Ink::InkMuted)
}

/// A caption: 12px, subtle. Hints, descriptions, notes.
pub fn caption(content: impl Into<SharedString>) -> Div {
    div()
        .text_role(Role::Caption)
        .ink(Ink::Subtle)
        .child(content.into())
}

/// A piece of text in one ink.
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    /// The words.
    pub text: SharedString,
    /// Their colour.
    pub ink: Ink,
}

/// A piece of text in an ink: `seg("~/about", Ink::Foam)`.
pub fn seg(text: impl Into<SharedString>, ink: Ink) -> Seg {
    Seg {
        text: text.into(),
        ink,
    }
}

impl From<&'static str> for Seg {
    fn from(text: &'static str) -> Self {
        seg(text, Ink::Text)
    }
}

impl From<String> for Seg {
    fn from(text: String) -> Self {
        seg(text, Ink::Text)
    }
}

impl From<SharedString> for Seg {
    fn from(text: SharedString) -> Self {
        seg(text, Ink::Text)
    }
}

/// Segments as one run of text that wraps like a paragraph. Write the spaces yourself.
pub fn rich(segs: impl IntoIterator<Item = impl Into<Seg>>) -> StyledText {
    let mut all = String::new();
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for seg in segs {
        let seg = seg.into();
        let start = all.len();
        all.push_str(&seg.text);
        if seg.ink != Ink::Text && all.len() > start {
            highlights.push((
                start..all.len(),
                HighlightStyle {
                    color: Some(seg.ink.color()),
                    ..HighlightStyle::default()
                },
            ));
        }
    }
    StyledText::new(all).with_highlights(highlights)
}

/// How many cells of the VGA face a string takes. The face is fixed-width, so widths can be
/// worked out without measuring (wide Unifont glyphs count as one here; keep them out of
/// aligned columns).
pub fn cells(text: &str) -> usize {
    use unicode_segmentation::UnicodeSegmentation;
    text.graphemes(true).count()
}

/// The width of `n` cells at a role's size.
pub fn width(role: Role, n: usize) -> gpui::Pixels {
    px((role.size() / 2. + role.tracking()) * n as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_count_graphemes() {
        assert_eq!(cells("attic"), 5);
        assert_eq!(cells("»"), 1);
        assert_eq!(cells("őű"), 2);
    }

    #[test]
    fn widths_follow_the_grid() {
        assert_eq!(width(Role::Body, 10), px(80.));
        assert_eq!(width(Role::Label, 4), px(28.));
    }
}
