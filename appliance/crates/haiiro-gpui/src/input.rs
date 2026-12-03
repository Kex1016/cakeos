//! The text field: one line of editable text with a block caret that does not blink.
//!
//! gpui ships no text input, so this one is built on gpui's own `examples/input.rs`
//! (`EntityInputHandler` plus a custom element), with what a setup form needs on top: a secret
//! mode, input filters, a length limit, horizontal scrolling, word movement and change/submit
//! events. [`TextInput`] is the state; [`PromptField`] and [`BoxField`] are its two looks.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, Div, ElementId,
    ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, InspectorElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Style,
    StyleRefinement, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, actions, div,
    fill, point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    focus,
    prompt::PromptLine,
    text::{HaiiroStyled, cells},
    tokens::{CH, DISABLED, Ink, LINE, Role},
};

actions!(
    haiiro_input,
    [
        /// Delete the character before the caret.
        Backspace,
        /// Delete the character under the caret.
        Delete,
        /// Delete back to the start of the word.
        DeleteWordLeft,
        /// Move one character left.
        Left,
        /// Move one character right.
        Right,
        /// Move to the start of the word.
        WordLeft,
        /// Move to the end of the word.
        WordRight,
        /// Extend the selection one character left.
        SelectLeft,
        /// Extend the selection one character right.
        SelectRight,
        /// Extend the selection to the start.
        SelectHome,
        /// Extend the selection to the end.
        SelectEnd,
        /// Select everything.
        SelectAll,
        /// Move to the start.
        Home,
        /// Move to the end.
        End,
        /// Paste the clipboard's text.
        Paste,
        /// Cut the selection.
        Cut,
        /// Copy the selection.
        Copy,
        /// Enter: the field is done.
        Submit,
    ]
);

const CONTEXT: &str = "HaiiroInput";
/// Extra space after each bullet of a secret (`.fld input.pw { letter-spacing: 2px }`).
const SECRET_TRACKING: Pixels = px(2.);
const BULLET: &str = "•";

pub(crate) fn bindings() -> Vec<KeyBinding> {
    let cx = Some(CONTEXT);
    vec![
        KeyBinding::new("backspace", Backspace, cx),
        KeyBinding::new("delete", Delete, cx),
        KeyBinding::new("ctrl-backspace", DeleteWordLeft, cx),
        KeyBinding::new("ctrl-w", DeleteWordLeft, cx),
        KeyBinding::new("left", Left, cx),
        KeyBinding::new("right", Right, cx),
        KeyBinding::new("ctrl-left", WordLeft, cx),
        KeyBinding::new("ctrl-right", WordRight, cx),
        KeyBinding::new("shift-left", SelectLeft, cx),
        KeyBinding::new("shift-right", SelectRight, cx),
        KeyBinding::new("shift-home", SelectHome, cx),
        KeyBinding::new("shift-end", SelectEnd, cx),
        KeyBinding::new("ctrl-a", SelectAll, cx),
        KeyBinding::new("home", Home, cx),
        KeyBinding::new("end", End, cx),
        KeyBinding::new("ctrl-v", Paste, cx),
        KeyBinding::new("shift-insert", Paste, cx),
        KeyBinding::new("ctrl-x", Cut, cx),
        KeyBinding::new("ctrl-c", Copy, cx),
        KeyBinding::new("enter", Submit, cx),
    ]
}

/// What a field lets through. Anything else typed or pasted is dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    /// Any printable character.
    #[default]
    Any,
    /// `0` to `9` (a PIN, a port, a prefix length).
    Digits,
    /// Anything but whitespace (a key, a bucket name, a URL).
    NoSpaces,
}

impl Filter {
    fn allows(self, c: char) -> bool {
        if c.is_control() {
            return false;
        }
        match self {
            Filter::Any => true,
            Filter::Digits => c.is_ascii_digit(),
            Filter::NoSpaces => !c.is_whitespace(),
        }
    }
}

/// What a [`TextInput`] tells its subscribers (`cx.subscribe(&input, …)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputEvent {
    /// The text changed.
    Change,
    /// Enter was pressed.
    Submit,
}

/// One line of editable text. Make it with `cx.new(|cx| TextInput::new(cx).placeholder("…"))`
/// and show it in a [`PromptField`] or a [`BoxField`].
pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    secret: bool,
    filter: Filter,
    max_len: Option<usize>,
    disabled: bool,
    read_only: bool,
    align_right: bool,
    /// How far the text is scrolled to the left, so the caret stays in view.
    scroll: Pixels,
    /// The cell of the last paint (a secret's bullet plus its tracking).
    cell: Pixels,
}

impl EventEmitter<InputEvent> for TextInput {}

impl TextInput {
    /// An empty field.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_index(0).tab_stop(true),
            content: SharedString::default(),
            placeholder: SharedString::default(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            secret: false,
            filter: Filter::Any,
            max_len: None,
            disabled: false,
            read_only: false,
            align_right: false,
            scroll: px(0.),
            cell: CH,
        }
    }

    /// Starts with this text, the caret after it.
    pub fn with_text(mut self, text: impl Into<SharedString>) -> Self {
        self.content = text.into();
        self.selected_range = self.content.len()..self.content.len();
        self
    }

    /// What an empty field shows, in muted.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// A secret: drawn as iris bullets, never copied or cut.
    pub fn secret(mut self) -> Self {
        self.secret = true;
        self
    }

    /// Limits what can be typed or pasted.
    pub fn filter(mut self, filter: Filter) -> Self {
        self.filter = filter;
        self
    }

    /// At most `max` characters.
    pub fn max_len(mut self, max: usize) -> Self {
        self.max_len = Some(max);
        self
    }

    /// Right-aligns the text, for numbers in a [`BoxField`].
    pub fn align_right(mut self) -> Self {
        self.align_right = true;
        self
    }

    /// Starts disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.focus_handle = self.focus_handle.clone().tab_stop(!disabled);
        self
    }

    /// Starts read-only: it can be focused and copied from, not changed.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// The text.
    pub fn text(&self) -> &str {
        &self.content
    }

    /// The text, cheaply cloned.
    pub fn value(&self) -> SharedString {
        self.content.clone()
    }

    /// Whether nothing has been typed.
    pub fn is_empty(&self) -> bool {
        self.content.is_empty()
    }

    /// Whether it is drawn as bullets.
    pub fn is_secret(&self) -> bool {
        self.secret
    }

    /// Whether it takes no input at all.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Whether it can be read but not changed.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Whether it is right-aligned.
    pub fn is_right_aligned(&self) -> bool {
        self.align_right
    }

    /// Replaces the text (filter and limit apply) and puts the caret at its end.
    pub fn set_text(&mut self, text: impl AsRef<str>, cx: &mut Context<Self>) {
        let text = self.sanitize(text.as_ref(), 0);
        if text != self.content.as_ref() {
            self.content = text.into();
            cx.emit(InputEvent::Change);
        }
        self.selected_range = self.content.len()..self.content.len();
        self.selection_reversed = false;
        self.marked_range = None;
        self.scroll = px(0.);
        cx.notify();
    }

    /// Empties the field.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text("", cx);
    }

    /// Disables or enables the field. A disabled field is skipped by Tab.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        self.focus_handle = self.focus_handle.clone().tab_stop(!disabled);
        cx.notify();
    }

    /// Makes the field read-only or editable.
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        self.read_only = read_only;
        cx.notify();
    }

    /// Moves keyboard focus here.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }

    fn editable(&self) -> bool {
        !self.disabled && !self.read_only
    }

    /// Drops what the filter refuses and cuts to the room left under the limit.
    fn sanitize(&self, text: &str, kept: usize) -> String {
        let cleaned: String = text
            .chars()
            .map(|c| if c == '\n' || c == '\t' { ' ' } else { c })
            .filter(|c| self.filter.allows(*c))
            .collect();
        match self.max_len {
            Some(max) => cleaned
                .graphemes(true)
                .take(max.saturating_sub(kept))
                .collect(),
            None => cleaned,
        }
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.previous_word(self.cursor_offset()), window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.next_word(self.cursor_offset()), window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_home(&mut self, _: &SelectHome, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.content.len(), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() {
            return;
        }
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() {
            return;
        }
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        if self.selected_range.is_empty() {
            let prev = self.previous_word(self.cursor_offset());
            if self.cursor_offset() == prev {
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn submit(&mut self, _: &Submit, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.disabled {
            cx.emit(InputEvent::Submit);
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        self.is_selecting = true;
        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editable() {
            return;
        }
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, text.trim_matches(['\n', '\r']), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.secret && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.secret && self.editable() && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    /// Where a byte offset is drawn, from the start of the text.
    fn x_for_offset(&self, line: &ShapedLine, offset: usize) -> Pixels {
        if self.secret {
            self.cell * cells(&self.content[..offset]) as f32
        } else {
            line.x_for_index(offset)
        }
    }

    /// The byte offset drawn closest to `x` (from the start of the text).
    fn offset_for_x(&self, line: &ShapedLine, x: Pixels) -> usize {
        if self.secret {
            let nth = (f32::from(x) / f32::from(self.cell)).round().max(0.) as usize;
            self.content
                .grapheme_indices(true)
                .nth(nth)
                .map_or(self.content.len(), |(ix, _)| ix)
        } else {
            line.closest_index_for_x(x)
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        self.offset_for_x(line, position.x - bounds.left())
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    /// The start of the word before `offset`. A secret has no words to find.
    fn previous_word(&self, offset: usize) -> usize {
        if self.secret {
            return 0;
        }
        self.content
            .unicode_word_indices()
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    /// The end of the word after `offset`.
    fn next_word(&self, offset: usize) -> usize {
        if self.secret {
            return self.content.len();
        }
        self.content
            .unicode_word_indices()
            .find_map(|(idx, word)| (idx + word.len() > offset).then_some(idx + word.len()))
            .unwrap_or(self.content.len())
    }

    /// Replaces `range` with `new_text` as typed text: the filter and the limit apply.
    /// Returns the range the new text now takes.
    fn splice(&mut self, range: Range<usize>, new_text: &str) -> Range<usize> {
        let kept = cells(&self.content) - cells(&self.content[range.clone()]);
        let new_text = self.sanitize(new_text, kept);
        self.content =
            (self.content[..range.start].to_owned() + &new_text + &self.content[range.end..])
                .into();
        range.start..range.start + new_text.len()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        if self.secret {
            // An input method has no business reading a secret back.
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let before = self.content.clone();
        let written = self.splice(range, new_text);
        self.selected_range = written.end..written.end;
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        if before != self.content {
            cx.emit(InputEvent::Change);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let before = self.content.clone();
        let written = self.splice(range, new_text);
        self.marked_range = (!written.is_empty()).then(|| written.clone());
        let insertion_start_utf16 = self.offset_to_utf16(written.start);
        let inserted_length_utf16 = self.content[written.clone()].encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or(written.end..written.end);
        self.selection_reversed = false;

        window.notify_text_input_changed(&self.focus_handle);
        if before != self.content {
            cx.emit(InputEvent::Change);
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let last_layout = self.last_layout.as_ref()?;
        if !self.secret && last_layout.text != self.content {
            return None;
        }
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() + self.x_for_offset(last_layout, range.start),
                bounds.top(),
            ),
            point(
                bounds.left() + self.x_for_offset(last_layout, range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range_utf16, bounds, window, cx)
            .into_iter()
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;
        if !self.secret && last_layout.text != self.content {
            return None;
        }
        let utf8_index = self.offset_for_x(last_layout, line_point.x);
        Some(self.offset_to_utf16(utf8_index))
    }
}

/// The editable line itself: text, selection band and the block caret.
struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    /// The shaped text; for a secret, one shaped bullet.
    line: ShapedLine,
    /// The glyph the caret sits on, in base, so it stays readable inside the block.
    under: Option<(ShapedLine, Pixels)>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    /// Where the text starts: the element's left edge, less the scroll.
    origin_x: Pixels,
    /// Cells of a secret that are in view.
    cells: Range<usize>,
    cell: Pixels,
    scroll: Pixels,
    mask: Bounds<Pixels>,
    secret: bool,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let focused = input.focus_handle.is_focused(window) && !input.disabled;
        let secret = input.secret && !input.content.is_empty();
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let ch = font_size / 2.;

        let (display_text, text_color) = if content.is_empty() {
            (input.placeholder.clone(), Ink::Muted.color())
        } else if secret {
            (SharedString::from(BULLET), style.color)
        } else {
            (content.clone(), style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = match input.marked_range.as_ref() {
            Some(marked) if !secret && !content.is_empty() => vec![
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked.end,
                    ..run.clone()
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect(),
            _ => vec![run.clone()],
        };
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);

        let count = cells(&content);
        let cell = if secret { ch + SECRET_TRACKING } else { ch };
        let x_for = |offset: usize| -> Pixels {
            if content.is_empty() {
                px(0.)
            } else if secret {
                cell * cells(&content[..offset]) as f32
            } else {
                line.x_for_index(offset)
            }
        };
        let text_width = if content.is_empty() {
            px(0.)
        } else if secret {
            cell * count as f32
        } else {
            line.width
        };

        // The caret is as wide as the glyph it sits on, one cell at the end of the text.
        let cursor_x = x_for(cursor);
        let next = content[cursor..]
            .graphemes(true)
            .next()
            .map(|g| cursor + g.len());
        let caret_width = match next {
            Some(next) if !secret => (x_for(next) - cursor_x).max(ch),
            _ => ch,
        };

        // Keep the caret in view; a right-aligned field keeps its text against the right edge.
        let visible = bounds.size.width;
        let mut scroll = input.scroll;
        let max_scroll = (text_width + ch - visible).max(px(0.));
        if cursor_x < scroll {
            scroll = cursor_x;
        }
        if cursor_x + caret_width > scroll + visible {
            scroll = cursor_x + caret_width - visible;
        }
        scroll = scroll.min(max_scroll).max(px(0.));
        let shift = if input.align_right && text_width <= visible {
            visible - text_width
        } else {
            px(0.)
        };
        let origin_x = bounds.left() + shift - scroll;
        // A right-aligned caret at the end of the text sits in the box's padding.
        let mask = Bounds::new(
            bounds.origin,
            size(
                bounds.size.width + if input.align_right { ch } else { px(0.) },
                bounds.size.height,
            ),
        );

        let (selection, cursor_quad, under) = if !selected_range.is_empty() {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(origin_x + x_for(selected_range.start), bounds.top()),
                        point(origin_x + x_for(selected_range.end), bounds.bottom()),
                    ),
                    Ink::HighlightMed.color(),
                )),
                None,
                None,
            )
        } else if focused {
            let quad = fill(
                Bounds::new(
                    point(origin_x + cursor_x, bounds.top()),
                    size(caret_width, bounds.size.height),
                ),
                Ink::Text.color(),
            );
            let under = next.map(|next| {
                let glyph: SharedString = if secret {
                    BULLET.into()
                } else {
                    content[cursor..next].to_string().into()
                };
                let knocked_out = TextRun {
                    len: glyph.len(),
                    color: Ink::Base.color(),
                    ..run.clone()
                };
                (
                    window
                        .text_system()
                        .shape_line(glyph, font_size, &[knocked_out], None),
                    origin_x + cursor_x,
                )
            });
            (None, Some(quad), under)
        } else {
            (None, None, None)
        };

        let first = (f32::from(scroll) / f32::from(cell)).floor().max(0.) as usize;
        let last = ((f32::from(scroll + visible) / f32::from(cell)).ceil() as usize).min(count);
        PrepaintState {
            line,
            under,
            cursor: cursor_quad,
            selection,
            origin_x,
            cells: first.min(last)..last,
            cell,
            scroll,
            mask,
            secret,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        if !self.input.read(cx).disabled {
            window.handle_input(
                &focus_handle,
                ElementInputHandler::new(bounds, self.input.clone()),
                cx,
            );
        }
        let line_height = window.line_height();
        let line = prepaint.line.clone();
        let origin_x = prepaint.origin_x;
        window.with_content_mask(
            Some(ContentMask {
                bounds: prepaint.mask,
            }),
            |window| {
                if let Some(selection) = prepaint.selection.take() {
                    window.paint_quad(selection)
                }
                if prepaint.secret {
                    for cell in prepaint.cells.clone() {
                        let x = origin_x + prepaint.cell * cell as f32;
                        let _ = line.paint(
                            point(x, bounds.top()),
                            line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                } else {
                    let _ = line.paint(
                        point(origin_x, bounds.top()),
                        line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                if let Some(cursor) = prepaint.cursor.take() {
                    window.paint_quad(cursor);
                    if let Some((glyph, x)) = prepaint.under.take() {
                        let _ = glyph.paint(
                            point(x, bounds.top()),
                            line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                }
            },
        );

        let (scroll, cell) = (prepaint.scroll, prepaint.cell);
        // Mouse positions are worked out against where the text starts, not the element.
        let text_bounds = Bounds::new(point(origin_x, bounds.top()), bounds.size);
        self.input.update(cx, |input, _cx| {
            input.last_layout = Some(line);
            input.last_bounds = Some(text_bounds);
            input.scroll = scroll;
            input.cell = cell;
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .when(!self.disabled, |this| this.cursor(CursorStyle::IBeam))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word_left))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::submit))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .child(TextElement { input: cx.entity() })
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// What the wrapper needs to know about its field this frame.
struct FieldState {
    focus: FocusHandle,
    focused: bool,
    secret: bool,
    disabled: bool,
    read_only: bool,
}

fn field_state(input: &Entity<TextInput>, window: &Window, cx: &App) -> FieldState {
    let input = input.read(cx);
    FieldState {
        focus: input.focus_handle.clone(),
        focused: input.focus_handle.is_focused(window),
        secret: input.secret,
        disabled: input.disabled,
        read_only: input.read_only,
    }
}

/// The line under a field: the error in love when there is one, else the hint in subtle.
fn note(hint: Option<SharedString>, error: Option<SharedString>) -> Option<Div> {
    let (text, ink) = match (error, hint) {
        (Some(error), _) => (error, Ink::Love),
        (None, Some(hint)) => (hint, Ink::Subtle),
        (None, None) => return None,
    };
    Some(div().text_role(Role::Caption).ink(ink).child(text))
}

/// PromptField: a field asked like a shell. The label is a prompt (`@ attic » bucket:`) and the
/// value is typed after it. Text, numbers, URLs and secrets all use it.
///
/// ```ignore
/// PromptField::new(&self.bucket).user("attic").label("bucket").hint("3 to 63 characters.")
/// ```
///
/// Give the fields of one window the same `prompt_cells` so their values line up.
#[derive(IntoElement)]
pub struct PromptField {
    input: Entity<TextInput>,
    user: SharedString,
    label: SharedString,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    prompt_cells: Option<usize>,
    show_focus: bool,
}

impl PromptField {
    /// A prompt for `input`.
    pub fn new(input: &Entity<TextInput>) -> Self {
        Self {
            input: input.clone(),
            user: "attic".into(),
            label: SharedString::default(),
            hint: None,
            error: None,
            prompt_cells: None,
            show_focus: false,
        }
    }

    /// Who is asking: the foam word after the `@`.
    pub fn user(mut self, user: impl Into<SharedString>) -> Self {
        self.user = user.into();
        self
    }

    /// What is asked, without the colon.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// A subtle line under the field: the format, the range.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// What is wrong, in love; the value turns love too. `None` clears it.
    pub fn error(mut self, error: Option<impl Into<SharedString>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    /// Width of the prompt in cells, so the values of a group line up.
    pub fn prompt_cells(mut self, cells: usize) -> Self {
        self.prompt_cells = Some(cells);
        self
    }

    /// How many cells this field's prompt takes: use the largest of a group for
    /// [`Self::prompt_cells`].
    pub fn natural_prompt_cells(user: &str, label: &str) -> usize {
        // "@ user » label:"
        2 + cells(user) + 3 + cells(label) + 1
    }

    /// Draws the focused look whether or not it has focus, for galleries.
    pub fn show_focus(mut self, show: bool) -> Self {
        self.show_focus = show;
        self
    }
}

impl RenderOnce for PromptField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = field_state(&self.input, window, cx);
        let focused = (state.focused || self.show_focus) && !state.disabled;
        let bad = self.error.is_some();
        let value_ink = if bad {
            Ink::Love
        } else if state.secret {
            Ink::Iris
        } else {
            Ink::Text
        };
        let prompt = PromptLine::new()
            .at()
            .path(self.user)
            .arrow()
            .cmd(format!("{}:", self.label));
        let focus = state.focus.clone();
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(CH)
                    .px(px(8.))
                    .py(px(4.))
                    .min_h(px(24.))
                    .when(focused, |this| this.bg(Ink::HighlightLow.color()))
                    .when(state.disabled, |this| this.opacity(DISABLED))
                    .when(!state.disabled, |this| {
                        this.cursor(CursorStyle::IBeam)
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                window.focus(&focus, cx)
                            })
                    })
                    .child(
                        div()
                            .flex_none()
                            .when_some(self.prompt_cells, |this, cells| {
                                this.min_w(CH * cells as f32)
                            })
                            .child(prompt),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .ink(value_ink)
                            .child(self.input.clone()),
                    )
                    .when(focused, |this| this.child(focus::ring())),
            )
            .when_some(note(self.hint, self.error), |this, note| {
                // 4px above as well as below: the focus outline reaches 4px out of the field
                this.child(note.pl(px(8.) + CH).mt(px(4.)).mb(px(4.)))
            })
    }
}

/// BoxField: a one-line input as a hairline box on base, for a value inside a SettingRow or
/// anywhere a prompt does not fit. PromptField stays the first choice.
///
/// It is 24 cells wide unless sized (`.w(..)`, `.w_full()`); [`Self::num`] makes it 9.
#[derive(IntoElement)]
pub struct BoxField {
    base: Div,
    input: Entity<TextInput>,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    show_focus: bool,
}

impl BoxField {
    /// A box for `input`.
    pub fn new(input: &Entity<TextInput>) -> Self {
        Self {
            base: div().w(CH * 24. + px(18.)),
            input: input.clone(),
            hint: None,
            error: None,
            show_focus: false,
        }
    }

    /// A number box: 9 cells wide. Make the input with `.align_right()` and a digits filter.
    pub fn num(mut self) -> Self {
        self.base = self.base.w(CH * 9.);
        self
    }

    /// A subtle line under the box.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// What is wrong: the border and the value turn love, the line under it says why.
    pub fn error(mut self, error: Option<impl Into<SharedString>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    /// Draws the focused look whether or not it has focus, for galleries.
    pub fn show_focus(mut self, show: bool) -> Self {
        self.show_focus = show;
        self
    }
}

impl Styled for BoxField {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for BoxField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = field_state(&self.input, window, cx);
        let focused = (state.focused || self.show_focus) && !state.disabled;
        let bad = self.error.is_some();
        let border = if bad {
            Ink::Love
        } else if focused {
            Ink::Text
        } else {
            Ink::InkMuted
        };
        let value_ink = if bad {
            Ink::Love
        } else if state.read_only {
            Ink::Subtle
        } else if state.secret {
            Ink::Iris
        } else {
            Ink::Text
        };
        let focus = state.focus.clone();
        let hoverable = !state.disabled && !bad && !focused;
        self.base
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(2.))
            .child(
                div()
                    .id(ElementId::from(("haiiro-box", self.input.entity_id())))
                    .relative()
                    .flex()
                    .flex_row()
                    .items_center()
                    .h(LINE + px(10.))
                    .px(px(8.))
                    .bg(Ink::Base.color())
                    .border_1()
                    .border_color(border.color())
                    .when(state.read_only, |this| this.border_dashed())
                    .when(hoverable, |this| {
                        this.hover(|style| style.border_color(Ink::Text.color()))
                    })
                    .when(state.disabled, |this| this.opacity(DISABLED))
                    .when(!state.disabled, |this| {
                        this.cursor(CursorStyle::IBeam)
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                window.focus(&focus, cx)
                            })
                    })
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .ink(value_ink)
                            .child(self.input.clone()),
                    )
                    .when(focused, |this| this.child(focus::ring().m(px(-1.)))),
            )
            .when_some(note(self.hint, self.error), |this, note| this.child(note))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_let_through_what_they_say() {
        assert!(Filter::Any.allows(' ') && Filter::Any.allows('ő'));
        assert!(!Filter::Any.allows('\u{7}'));
        assert!(Filter::Digits.allows('7'));
        assert!(!Filter::Digits.allows('a') && !Filter::Digits.allows('٣'));
        assert!(Filter::NoSpaces.allows('-'));
        assert!(!Filter::NoSpaces.allows(' ') && !Filter::NoSpaces.allows('\u{a0}'));
    }
}
