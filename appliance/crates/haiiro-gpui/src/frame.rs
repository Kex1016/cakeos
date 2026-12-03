//! The window frame: everything in haiiro sits in one.

use gpui::{
    AnyElement, App, Div, Pixels, SharedString, StyleRefinement, Window, div, prelude::*, px,
};

use crate::{
    chip::Keycap,
    prompt::PromptLine,
    text::{HaiiroStyled, Seg, rich, seg},
    tokens::{CH, Ink, LINE, Role},
};

/// The design system's Window: a surface with the 5px double frame, a label that sits on the
/// frame's top edge, the content, and an optional footer of key hints.
///
/// ```ignore
/// Frame::new()
///     .label("setup: storage")
///     .w(px(640.))
///     .child(heading("where the cache lives").first())
///     .child(PromptField::new(&self.bucket).label("bucket"))
///     .foot(hint("tab", "next"))
///     .foot(hint("enter", "continue"))
/// ```
///
/// Style calls (`w`, `h`, `flex_1`, margins) apply to the frame itself. The content is a column;
/// children go into it. The frame colour carries meaning: pine by default, [`Frame::love`] for
/// something destructive or failed, [`Frame::gold`] when the user is needed, [`Frame::foam`] for
/// something finished.
#[derive(IntoElement)]
pub struct Frame {
    base: Div,
    tone: Ink,
    label: Vec<Seg>,
    children: Vec<AnyElement>,
    foot: Vec<AnyElement>,
    foot_right: Vec<AnyElement>,
    pad: Pixels,
    gap: Pixels,
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl Frame {
    /// A pine frame with no label.
    pub fn new() -> Self {
        Self {
            base: div(),
            tone: Ink::Pine,
            label: Vec::new(),
            children: Vec::new(),
            foot: Vec::new(),
            foot_right: Vec::new(),
            pad: px(10.),
            gap: px(0.),
        }
    }

    /// The label on the top edge, in text colour: `setup: disk`, `cat attic.toml`.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = vec![seg(label, Ink::Text)];
        self
    }

    /// A label in several inks.
    pub fn label_segs(mut self, segs: impl IntoIterator<Item = impl Into<Seg>>) -> Self {
        self.label = segs.into_iter().map(Into::into).collect();
        self
    }

    /// A prompt as the label: `@ ~/attic » status`.
    pub fn prompt(mut self, line: PromptLine) -> Self {
        self.label = line.segments();
        self
    }

    /// The frame colour.
    pub fn tone(mut self, tone: Ink) -> Self {
        self.tone = tone;
        self
    }

    /// A love frame: destructive, critical, failed.
    pub fn love(self) -> Self {
        self.tone(Ink::Love)
    }

    /// A gold frame: the user is needed.
    pub fn gold(self) -> Self {
        self.tone(Ink::Gold)
    }

    /// A foam frame: finished.
    pub fn foam(self) -> Self {
        self.tone(Ink::Foam)
    }

    /// Space between the content's children (0 by default; the parts carry their own padding).
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = gap;
        self
    }

    /// The `.widget` spacing: 8px between the content's children.
    pub fn widget(self) -> Self {
        self.gap(px(8.))
    }

    /// Take every pointer event over the frame, so nothing painted beneath it (a modal's
    /// veil) sees a click meant for the frame's own buttons.
    pub fn occlude(mut self) -> Self {
        self.base = self.base.occlude();
        self
    }

    /// Padding of the content (10px by default).
    pub fn padding(mut self, pad: Pixels) -> Self {
        self.pad = pad;
        self
    }

    /// Adds something to the footer, usually a [`hint`].
    pub fn foot(mut self, child: impl IntoElement) -> Self {
        self.foot.push(child.into_any_element());
        self
    }

    /// Adds something to the right end of the footer.
    pub fn foot_right(mut self, child: impl IntoElement) -> Self {
        self.foot_right.push(child.into_any_element());
        self
    }
}

impl ParentElement for Frame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Frame {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Frame {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tone = self.tone.color();
        let surface = Ink::Surface.color();
        let has_foot = !self.foot.is_empty() || !self.foot_right.is_empty();
        let foot = div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .pt(px(6.))
            .px(px(10.))
            .pb(px(2.))
            .border_t_1()
            .border_color(Ink::InkHairline.color())
            .text_role(Role::Caption)
            .ink(Ink::InkMuted)
            .children(self.foot)
            .when(!self.foot_right.is_empty(), |this| {
                this.child(div().flex_1()).children(self.foot_right)
            });
        // 5px double: 2px of ink, 1px of surface, 2px of ink. gpui paints a border over the
        // element's children, so the label is a sibling of the bordered box, not a child of it.
        self.base
            .relative()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .bg(surface)
                    .border_2()
                    .border_color(tone)
                    .p(px(1.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .border_2()
                            .border_color(tone)
                            .p(px(5.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .p(self.pad)
                                    .gap(self.gap)
                                    .children(self.children),
                            )
                            .when(has_foot, |this| this.child(foot)),
                    ),
            )
            .when(!self.label.is_empty(), |this| {
                // centred on the frame's inner edge, 15px in from the padding
                this.child(
                    div()
                        .absolute()
                        .top(px(-4.))
                        .left(px(20.))
                        .h(LINE)
                        .px(CH)
                        .bg(surface)
                        .body_text()
                        .whitespace_nowrap()
                        .child(rich(self.label)),
                )
            })
    }
}

/// A key hint for a frame's footer: a keycap and what the key does.
pub fn hint(key: impl Into<SharedString>, does: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .child(Keycap::new(key))
        .child(does.into())
}
