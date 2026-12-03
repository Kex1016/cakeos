//! Choosing: Segmented, Spin, TabBar and Select.

use std::{rc::Rc, sync::Arc};

use gpui::{
    App, ElementId, FocusHandle, KeyDownEvent, Pixels, ScrollHandle, SharedString, Window,
    anchored, deferred, div, prelude::*, px, transparent_black,
};

use crate::{
    chip::Change,
    focus,
    frame::Frame,
    list::ListRow,
    text::{HaiiroStyled, cells},
    tokens::{CH, DISABLED, FOCUS_RING, Ink, LINE},
};

/// Segmented: two to four words, the current one on a pine band. Left and Right move it.
///
/// ```ignore
/// Segmented::new("channel", ["stable", "testing"]).selected(self.channel)
///     .on_change(cx.listener(|this, ix: &usize, _, cx| { this.channel = *ix; cx.notify(); }))
/// ```
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    options: Vec<SharedString>,
    selected: usize,
    disabled: bool,
    show_focus: bool,
    on_change: Option<Change<usize>>,
}

impl Segmented {
    /// A choice among `options`, the first one current.
    pub fn new(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected: 0,
            disabled: false,
            show_focus: false,
            on_change: None,
        }
    }

    /// The current option.
    pub fn selected(mut self, selected: usize) -> Self {
        self.selected = selected;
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

    /// Called with the new option's index.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let enabled = !self.disabled;
        let selected = self.selected;
        let count = self.options.len();
        let on_change = self.on_change.filter(|_| enabled);
        let keys = on_change.clone();
        focus::focusable(self.id, enabled, self.show_focus)
            .when(self.disabled, |this| this.opacity(DISABLED))
            .when_some(keys, |this, handler| {
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let next = match event.keystroke.key.as_str() {
                        "left" if selected > 0 => selected - 1,
                        "right" if selected + 1 < count => selected + 1,
                        _ => return,
                    };
                    cx.stop_propagation();
                    handler(&next, window, cx);
                })
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .children(self.options.into_iter().enumerate().map(|(index, option)| {
                        let handler = on_change.clone();
                        div()
                            .id(index)
                            .h(LINE)
                            .px(CH)
                            .whitespace_nowrap()
                            .map(|this| {
                                if index == selected {
                                    this.bg(Ink::Pine.color()).ink(Ink::Text)
                                } else {
                                    this.ink(Ink::Subtle).when(enabled, |this| {
                                        this.hover(|style| style.text_color(Ink::Text.color()))
                                    })
                                }
                            })
                            .when_some(handler, |this, handler| {
                                this.cursor_pointer()
                                    .on_click(move |_, window, cx| handler(&index, window, cx))
                            })
                            .child(option)
                    })),
            )
    }
}

/// Spin: a value between `‹ ›` that steps. Left and Right step it, as do clicks on the arrows.
///
/// The control only shows the value; the consumer owns the number and its limits.
///
/// ```ignore
/// Spin::new("keep", format!("{} days", self.keep))
///     .on_step(cx.listener(|this, by: &i32, _, cx| { this.keep = (this.keep + by).clamp(1, 90); cx.notify(); }))
/// ```
#[derive(IntoElement)]
pub struct Spin {
    id: ElementId,
    value: SharedString,
    cells: Option<usize>,
    disabled: bool,
    show_focus: bool,
    on_step: Option<Change<i32>>,
}

impl Spin {
    /// A spinner that reads `value`.
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            cells: None,
            disabled: false,
            show_focus: false,
            on_step: None,
        }
    }

    /// Width of the value in cells, so the arrows hold still while it changes.
    pub fn value_cells(mut self, cells: usize) -> Self {
        self.cells = Some(cells);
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

    /// Called with -1 or +1.
    pub fn on_step(mut self, handler: impl Fn(&i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_step = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Spin {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let enabled = !self.disabled;
        let on_step = self.on_step.filter(|_| enabled);
        let arrow = |id: &'static str, glyph: &'static str, by: i32| {
            let handler = on_step.clone();
            div()
                .id(id)
                .flex_none()
                .ink(Ink::Subtle)
                .when_some(handler, |this, handler| {
                    this.cursor_pointer()
                        .hover(|style| style.text_color(Ink::Text.color()))
                        .on_click(move |_, window, cx| handler(&by, window, cx))
                })
                .child(glyph)
        };
        let width = self.cells.map(|cells| CH * cells as f32);
        focus::focusable(self.id, enabled, self.show_focus)
            .when(self.disabled, |this| this.opacity(DISABLED))
            .when_some(on_step.clone(), |this, handler| {
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let by = match event.keystroke.key.as_str() {
                        "left" | "down" => -1,
                        "right" | "up" => 1,
                        _ => return,
                    };
                    cx.stop_propagation();
                    handler(&by, window, cx);
                })
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(CH)
                    .h(LINE)
                    .whitespace_nowrap()
                    .child(arrow("less", "‹", -1))
                    .child(
                        div()
                            .flex()
                            .justify_center()
                            .when_some(width, |this, width| this.w(width))
                            .child(self.value),
                    )
                    .child(arrow("more", "›", 1)),
            )
    }
}

/// TabBar: a row of page words that wraps instead of scrolling. The current word sits on a pine
/// band; a hairline runs under the row. Each word is a tab stop; Enter picks it.
///
/// ```ignore
/// TabBar::new("pages", ["status", "settings", "tokens", "backups", "updates", "power"])
///     .current(self.page)
///     .on_change(cx.listener(|this, ix: &usize, _, cx| { this.page = *ix; cx.notify(); }))
/// ```
#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    tabs: Vec<SharedString>,
    current: usize,
    show_focus: Option<usize>,
    on_change: Option<Change<usize>>,
}

impl TabBar {
    /// A bar of lowercase single words, the first one current.
    pub fn new(
        id: impl Into<ElementId>,
        tabs: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            tabs: tabs.into_iter().map(Into::into).collect(),
            current: 0,
            show_focus: None,
            on_change: None,
        }
    }

    /// The current page.
    pub fn current(mut self, current: usize) -> Self {
        self.current = current;
        self
    }

    /// Draws the focus outline on one word, for galleries.
    pub fn show_focus(mut self, tab: usize) -> Self {
        self.show_focus = Some(tab);
        self
    }

    /// Called with the picked page's index.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TabBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let current = self.current;
        let on_change = self.on_change;
        let count = self.tabs.len();
        let keys = on_change.clone();
        // the band is 1ch of padding either side, pulled back so the words keep their 2ch gap
        let pull = -(CH + FOCUS_RING + FOCUS_RING);
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_x(CH * 2.)
            .pb(px(6.))
            .border_b_1()
            .border_color(Ink::InkHairline.color())
            .when_some(keys, |this, handler| {
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let next = match event.keystroke.key.as_str() {
                        "left" if current > 0 => current - 1,
                        "right" if current + 1 < count => current + 1,
                        _ => return,
                    };
                    cx.stop_propagation();
                    handler(&next, window, cx);
                    if event.keystroke.key == "left" {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                })
            })
            .children(self.tabs.into_iter().enumerate().map(|(index, tab)| {
                let handler = on_change.clone();
                focus::focusable(index, true, self.show_focus == Some(index))
                    .mx(pull)
                    .when_some(handler, |this, handler| {
                        this.on_click(move |_, window, cx| handler(&index, window, cx))
                    })
                    .child(
                        div()
                            .h(LINE)
                            .px(CH)
                            .whitespace_nowrap()
                            .map(|this| {
                                if index == current {
                                    this.bg(Ink::Pine.color()).ink(Ink::Text)
                                } else {
                                    this.ink(Ink::Subtle)
                                        .hover(|style| style.text_color(Ink::Text.color()))
                                }
                            })
                            .child(tab),
                    )
            }))
    }
}

/// One choice of a [`Select`].
#[derive(Clone, Debug, PartialEq)]
pub struct SelectOption {
    /// What the row and the closed control read.
    pub label: SharedString,
    /// The row's muted right column: a count, a note, `default`.
    pub meta: Option<SharedString>,
    /// Shown at 55% and skipped.
    pub disabled: bool,
}

impl SelectOption {
    /// An option that reads `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            meta: None,
            disabled: false,
        }
    }

    /// The muted right column.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// Shown at 55% and skipped.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&'static str> for SelectOption {
    fn from(label: &'static str) -> Self {
        Self::new(label)
    }
}

impl From<String> for SelectOption {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

impl From<SharedString> for SelectOption {
    fn from(label: SharedString) -> Self {
        Self::new(label)
    }
}

/// What a [`Select`] keeps between frames.
struct SelectState {
    open: bool,
    /// The row the keyboard is on while the list is open.
    active: usize,
    pick: FocusHandle,
    list: FocusHandle,
    scroll: ScrollHandle,
}

/// Select: a choice from a list of five or more, or any list that is not fixed. Closed it is a
/// `‹ value ›` box; open it is a window of rows under it, the current one on the overlay band.
///
/// Closed: Left and Right step through the choices, Enter, Space or Down open the list. Open:
/// Up, Down, Home and End move, Enter picks, Esc closes, a letter jumps to the next row that
/// starts with it. Focus returns to the box when the list closes.
///
/// ```ignore
/// Select::new("region", HetznerRegion::ALL.map(|r| SelectOption::new(r.to_string())))
///     .selected(self.region)
///     .on_change(cx.listener(|this, ix: &usize, _, cx| { this.region = Some(*ix); cx.notify(); }))
/// ```
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    options: Vec<SelectOption>,
    selected: Option<usize>,
    placeholder: SharedString,
    disabled: bool,
    bad: bool,
    show_focus: bool,
    show_open: bool,
    on_change: Option<Change<usize>>,
}

impl Select {
    /// A select with nothing chosen.
    pub fn new(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = impl Into<SelectOption>>,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected: None,
            placeholder: "pick one…".into(),
            disabled: false,
            bad: false,
            show_focus: false,
            show_open: false,
            on_change: None,
        }
    }

    /// The chosen option, if any.
    pub fn selected(mut self, selected: impl Into<Option<usize>>) -> Self {
        self.selected = selected.into();
        self
    }

    /// What the box reads, in subtle, while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// 55% and not clickable.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A love border: the choice is wrong or missing. Say why in a line under it.
    pub fn bad(mut self, bad: bool) -> Self {
        self.bad = bad;
        self
    }

    /// Draws the focus outline whether or not it has focus, for galleries.
    pub fn show_focus(mut self, show: bool) -> Self {
        self.show_focus = show;
        self
    }

    /// Draws the list open, for galleries.
    pub fn show_open(mut self, show: bool) -> Self {
        self.show_open = show;
        self
    }

    /// Called with the picked option's index.
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// The next enabled option from `from` in direction `by`, staying put at the ends.
fn step_option(options: &[SelectOption], from: Option<usize>, by: isize) -> Option<usize> {
    let count = options.len() as isize;
    let mut at = match from {
        Some(from) => from as isize + by,
        None if by > 0 => 0,
        None => count - 1,
    };
    while (0..count).contains(&at) {
        if !options[at as usize].disabled {
            return Some(at as usize);
        }
        at += by;
    }
    None
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::NamedChild(Arc::new(self.id.clone()), "state".into());
        let state = window.use_keyed_state(key, cx, |_, cx| SelectState {
            open: false,
            active: 0,
            pick: cx.focus_handle().tab_index(0).tab_stop(true),
            list: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        });
        let (open, active, pick, list, scroll) = {
            let state = state.read(cx);
            (
                state.open,
                state.active,
                state.pick.clone(),
                state.list.clone(),
                state.scroll.clone(),
            )
        };
        let enabled = !self.disabled;
        let open = (open || self.show_open) && enabled;
        let options: Rc<[SelectOption]> = self.options.into();
        let selected = self.selected.filter(|index| *index < options.len());
        let on_change = self.on_change.filter(|_| enabled);

        let widest = options
            .iter()
            .map(|option| cells(&option.label))
            .max()
            .unwrap_or(0)
            .max(cells(&self.placeholder));
        let value_width: Pixels = CH * widest as f32;
        let border = if self.bad {
            Ink::Love
        } else if open {
            Ink::Text
        } else {
            Ink::InkMuted
        };

        let open_list = {
            let state = state.clone();
            let list = list.clone();
            let options = options.clone();
            move |window: &mut Window, cx: &mut App| {
                let start = selected
                    .or_else(|| step_option(&options, None, 1))
                    .unwrap_or(0);
                state.update(cx, |state, cx| {
                    state.open = true;
                    state.active = start;
                    state.scroll.scroll_to_item(start);
                    cx.notify();
                });
                window.focus(&list, cx);
            }
        };
        let close_list = {
            let state = state.clone();
            let pick = pick.clone();
            move |refocus: bool, window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.open = false;
                    cx.notify();
                });
                if refocus {
                    window.focus(&pick, cx);
                }
            }
        };

        let closed = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(CH)
            .px(CH)
            .h(LINE + px(2.))
            .border_1()
            .border_color(border.color())
            .when(enabled && !self.bad, |this| {
                this.hover(|style| style.border_color(Ink::Text.color()))
            })
            .whitespace_nowrap()
            .child(div().flex_none().ink(Ink::Subtle).child("‹"))
            .child(div().w(value_width).truncate().map(|this| match selected {
                Some(index) => this.child(options[index].label.clone()),
                None => this.ink(Ink::Subtle).child(self.placeholder.clone()),
            }))
            .child(div().flex_none().ink(Ink::Subtle).child("›"));

        let popup = open.then(|| {
            let rows = options.iter().enumerate().map(|(index, option)| {
                let handler = on_change.clone();
                let close = close_list.clone();
                ListRow::new(index, option.label.clone())
                    .selected(Some(index) == selected)
                    .active(index == active && !self.show_open)
                    .disabled(option.disabled)
                    .tab_stop(false)
                    .when_some(option.meta.clone(), |row, meta| row.meta(meta))
                    .on_click(move |_, window, cx| {
                        close(true, window, cx);
                        if let Some(handler) = handler.as_ref() {
                            handler(&index, window, cx);
                        }
                    })
            });
            let keys = {
                let state = state.clone();
                let options = options.clone();
                let handler = on_change.clone();
                let close = close_list.clone();
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    let key = event.keystroke.key.as_str();
                    let target = match key {
                        "up" => step_option(&options, Some(active), -1),
                        "down" => step_option(&options, Some(active), 1),
                        "home" | "pageup" => step_option(&options, None, 1),
                        "end" | "pagedown" => step_option(&options, None, -1),
                        "escape" | "tab" => {
                            cx.stop_propagation();
                            close(true, window, cx);
                            return;
                        }
                        "enter" | "space" => {
                            cx.stop_propagation();
                            close(true, window, cx);
                            if let Some(handler) = handler.as_ref()
                                && options.get(active).is_some_and(|option| !option.disabled)
                            {
                                handler(&active, window, cx);
                            }
                            return;
                        }
                        _ => {
                            // a letter jumps to the next row that starts with it
                            let Some(typed) = event
                                .keystroke
                                .key_char
                                .as_ref()
                                .filter(|typed| !typed.trim().is_empty())
                                .map(|typed| typed.to_lowercase())
                            else {
                                return;
                            };
                            let count = options.len();
                            (1..=count)
                                .map(|offset| (active + offset) % count)
                                .find(|index| {
                                    !options[*index].disabled
                                        && options[*index].label.to_lowercase().starts_with(&typed)
                                })
                        }
                    };
                    cx.stop_propagation();
                    if let Some(target) = target {
                        state.update(cx, |state, cx| {
                            state.active = target;
                            state.scroll.scroll_to_item(target);
                            cx.notify();
                        });
                    }
                }
            };
            let dismiss = close_list.clone();
            // .pick-pop: 4px under the box, at least as wide, 320px before it scrolls
            div().absolute().top(LINE + px(8.)).left(px(2.)).child(
                deferred(
                    anchored().snap_to_window_with_margin(px(8.)).child(
                        Frame::new()
                            .padding(px(0.))
                            .min_w(value_width + CH * 6. + px(2.))
                            .child(
                                div()
                                    .id("rows")
                                    .track_focus(&list)
                                    .track_scroll(&scroll)
                                    .overflow_y_scroll()
                                    .max_h(px(320.))
                                    .flex()
                                    .flex_col()
                                    .py(px(4.))
                                    .occlude()
                                    .on_key_down(keys)
                                    .on_mouse_down_out(move |_, window, cx| {
                                        dismiss(false, window, cx)
                                    })
                                    .children(rows),
                            ),
                    ),
                )
                .with_priority(1),
            )
        });

        let step_keys = {
            let options = options.clone();
            let handler = on_change.clone();
            let open_list = open_list.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let by = match event.keystroke.key.as_str() {
                    "left" => -1,
                    "right" => 1,
                    "down" | "up" => {
                        cx.stop_propagation();
                        open_list(window, cx);
                        return;
                    }
                    _ => return,
                };
                cx.stop_propagation();
                if let (Some(handler), Some(next)) =
                    (handler.as_ref(), step_option(&options, selected, by))
                {
                    handler(&next, window, cx);
                }
            }
        };

        let reach = FOCUS_RING + FOCUS_RING;
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .m(-reach)
            .p(FOCUS_RING)
            .border_2()
            .border_color(if self.show_focus {
                Ink::Foam.color()
            } else {
                transparent_black()
            })
            .when(self.disabled, |this| this.opacity(DISABLED))
            .when(enabled, |this| {
                this.track_focus(&pick)
                    .cursor_pointer()
                    .focus_visible(|style| style.border_color(Ink::Foam.color()))
                    .on_key_down(step_keys)
                    .on_click(move |_, window, cx| {
                        if open {
                            close_list(true, window, cx);
                        } else {
                            open_list(window, cx);
                        }
                    })
            })
            .child(closed)
            .children(popup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_skips_disabled_options_and_stops_at_the_ends() {
        let options = vec![
            SelectOption::new("a"),
            SelectOption::new("b").disabled(true),
            SelectOption::new("c"),
        ];
        assert_eq!(step_option(&options, Some(0), 1), Some(2));
        assert_eq!(step_option(&options, Some(2), 1), None);
        assert_eq!(step_option(&options, None, 1), Some(0));
        assert_eq!(step_option(&options, None, -1), Some(2));
        assert_eq!(step_option(&options, Some(2), -1), Some(0));
    }
}
