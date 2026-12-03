//! A scrolling column with haiiro's thin scrollbar.

use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Div, ElementId, ScrollHandle, StyleRefinement, Window, canvas, div,
    fill, point, prelude::*, px, size,
};

use crate::tokens::Ink;

/// Width of the scrollbar: the design system's `scrollbar-width: thin`.
const BAR: f32 = 6.;

/// Scroll: a column that scrolls when its content is taller than it is, with a thin foam thumb
/// on a muted track down the right edge. The bar only shows the position: it scrolls with the
/// wheel, and focus moving to a control outside the view brings that control in.
///
/// Give it a height (`h`, `max_h` or `flex_1().min_h_0()`); style calls apply to the outer box.
///
/// ```ignore
/// Scroll::new("tokens").max_h(px(320.)).children(rows)
/// ```
#[derive(IntoElement)]
pub struct Scroll {
    id: ElementId,
    base: Div,
    children: Vec<AnyElement>,
}

impl Scroll {
    /// An empty scrolling column.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            base: div(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for Scroll {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Scroll {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Scroll {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::NamedChild(Arc::new(self.id.clone()), "scroll".into());
        let handle = window
            .use_keyed_state(key, cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let bar = handle.clone();
        self.base
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .id(self.id)
                    .track_scroll(&handle)
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .pr(px(BAR + 6.))
                    .children(self.children),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds: Bounds<gpui::Pixels>, (), window, _| {
                        let overflow = f32::from(bar.max_offset().y);
                        if overflow <= 0.5 {
                            return;
                        }
                        let view = f32::from(bounds.size.height);
                        let content = view + overflow;
                        let scrolled = (-f32::from(bar.offset().y)).clamp(0., overflow);
                        let thumb = (view * view / content).max(12.).round();
                        let top = ((view - thumb) * scrolled / overflow).round();
                        window.paint_quad(fill(bounds, Ink::Muted.color()));
                        window.paint_quad(fill(
                            Bounds::new(
                                point(bounds.left(), bounds.top() + px(top)),
                                size(bounds.size.width, px(thumb)),
                            ),
                            Ink::Foam.color(),
                        ));
                    },
                )
                .absolute()
                .top_0()
                .right_0()
                .h_full()
                .w(px(BAR)),
            )
    }
}
