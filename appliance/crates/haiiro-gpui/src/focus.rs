//! Keyboard focus: the Tab order, the foam outline, and the root every screen starts from.

use gpui::{
    App, Div, ElementId, FocusHandle, KeyBinding, Stateful, Window, actions, div, prelude::*,
    transparent_black,
};

use crate::{
    text::HaiiroStyled,
    tokens::{FOCUS_RING, Ink},
};

actions!(
    haiiro,
    [
        /// Move focus to the next control (Tab).
        FocusNext,
        /// Move focus to the previous control (Shift+Tab).
        FocusPrev,
    ]
);

pub(crate) fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrev, None),
    ]
}

/// The root of a screen: fills the window, sets the mono face, body size and text colour, and
/// makes Tab and Shift+Tab walk the controls.
///
/// Give it a focus handle the view keeps and focus that handle when the window opens, so keys
/// reach the screen before anything has been clicked. It has no background: put [`crate::Blobs`]
/// or a base fill under the content.
pub fn root(focus: &FocusHandle) -> Stateful<Div> {
    div()
        .id("haiiro-root")
        .track_focus(focus)
        .on_action(|_: &FocusNext, window: &mut Window, cx: &mut App| window.focus_next(cx))
        .on_action(|_: &FocusPrev, window: &mut Window, cx: &mut App| window.focus_prev(cx))
        .relative()
        .size_full()
        .body_text()
}

/// The wrapper every clickable control sits in: a tab stop that shows the 2px foam outline, 2px
/// out, when it was reached with the keyboard. The outline takes no room (it is cancelled with a
/// negative margin), as a CSS outline would not.
///
/// `forced` draws the outline regardless, for galleries.
pub(crate) fn focusable(id: impl Into<ElementId>, enabled: bool, forced: bool) -> Stateful<Div> {
    let ring = FOCUS_RING;
    let reach = ring + ring;
    div()
        .id(id)
        .flex_none()
        .m(-reach)
        .p(ring)
        .border_color(transparent_black())
        .border_2()
        .when(enabled, |this| {
            this.tab_index(0)
                .cursor_pointer()
                .focus_visible(|style| style.border_color(Ink::Foam.color()))
        })
        .when(forced, |this| this.border_color(Ink::Foam.color()))
}

/// The foam outline as an overlay child, for controls that know their own focus state (fields).
/// The parent must be `relative()`.
pub(crate) fn ring() -> Div {
    let reach = FOCUS_RING + FOCUS_RING;
    div()
        .absolute()
        .top(-reach)
        .left(-reach)
        .right(-reach)
        .bottom(-reach)
        .border_2()
        .border_color(Ink::Foam.color())
}
