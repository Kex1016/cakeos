//! Rows: ListRow and the lists made of it (StageList, Stepper).

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, SharedString, Window, div, prelude::*, px,
    transparent_black,
};

use crate::{
    button::Click,
    text::HaiiroStyled,
    tokens::{CH, DISABLED, Ink, Role},
};

/// A column of rows.
pub fn list() -> Div {
    div().flex().flex_col()
}

/// The `.hr` hairline between groups of rows.
pub fn hr() -> Div {
    div()
        .flex_none()
        .h(px(1.))
        .my(px(6.))
        .bg(Ink::InkHairline.color())
}

/// ListRow: a row of a list. The selected row is an overlay band with a rose `»` in front; the
/// others leave the marker's space empty.
///
/// ```ignore
/// ListRow::new(("disk", ix), "nvme0n1").meta("476 GiB").selected(ix == self.disk)
///     .on_click(cx.listener(move |this, _, _, cx| { this.disk = ix; cx.notify(); }))
/// ```
///
/// A row with `on_click` is a tab stop: Enter and Space press it. Children are added after the
/// meta column (chips, a badge).
#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    label: SharedString,
    label_ink: Ink,
    meta: Option<SharedString>,
    marker: Option<(SharedString, Ink)>,
    selected: bool,
    active: bool,
    disabled: bool,
    tab_stop: bool,
    children: Vec<AnyElement>,
    on_click: Option<Click>,
}

impl ListRow {
    /// A row that reads `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_ink: Ink::Text,
            meta: None,
            marker: None,
            selected: false,
            active: false,
            disabled: false,
            tab_stop: true,
            children: Vec::new(),
            on_click: None,
        }
    }

    /// The label's ink.
    pub fn label_ink(mut self, ink: Ink) -> Self {
        self.label_ink = ink;
        self
    }

    /// The small muted column on the right: a size, a count, a note.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// A glyph in the marker column instead of the selection's `»`.
    pub fn marker(mut self, glyph: impl Into<SharedString>, ink: Ink) -> Self {
        self.marker = Some((glyph.into(), ink));
        self
    }

    /// The overlay band and the rose `»`.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The foam outline inside the row: where the keyboard is in a list that moves with the
    /// arrow keys, or a forced focus look for galleries.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// 55% and not clickable.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether Tab stops on the row (it does when the row has `on_click`). Turn it off for the
    /// rows of a list that owns the arrow keys itself.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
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

impl ParentElement for ListRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ListRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let interactive = self.on_click.is_some() && !self.disabled;
        let (glyph, glyph_ink) = match self.marker {
            Some(marker) => marker,
            None if self.selected => ("»".into(), Ink::Rose),
            None => (SharedString::default(), Ink::Rose),
        };
        // the padding is 4px 8px; 2px of it is the (usually invisible) focus outline
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .px(px(6.))
            .py(px(2.))
            .min_h(px(28.))
            .border_2()
            .border_color(if self.active {
                Ink::Foam.color()
            } else {
                transparent_black()
            })
            .when(self.selected, |this| this.bg(Ink::Overlay.color()))
            .when(self.disabled, |this| this.opacity(DISABLED))
            .when(interactive, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(Ink::HighlightMed.color()))
            })
            .when(interactive && self.tab_stop, |this| {
                this.tab_index(0)
                    .focus_visible(|style| style.border_color(Ink::Foam.color()))
            })
            .when_some(self.on_click.filter(|_| interactive), |this, handler| {
                this.on_click(handler)
            })
            .child(div().flex_none().w(CH).ink(glyph_ink).child(glyph))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .ink(self.label_ink)
                    .child(self.label),
            )
            .when_some(self.meta, |this, meta| {
                this.child(
                    div()
                        .flex_none()
                        .text_role(Role::Caption)
                        .ink(Ink::InkMuted)
                        .whitespace_nowrap()
                        .child(meta),
                )
            })
            .children(self.children)
    }
}

/// Where a stage of a job is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StageState {
    /// Not started: `·`, muted.
    Waiting,
    /// Under way: `>`, rose.
    Running,
    /// Finished: `✓`, foam.
    Done,
    /// Stopped with an error: `×`, love.
    Failed,
}

/// One stage of a [`StageList`].
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    /// What the stage does, in a few lowercase words.
    pub label: SharedString,
    /// Where it is.
    pub state: StageState,
}

impl Stage {
    /// A stage in a state.
    pub fn new(label: impl Into<SharedString>, state: StageState) -> Self {
        Self {
            label: label.into(),
            state,
        }
    }
}

/// StageList: the steps of a job that runs in order, each with its state as a glyph.
///
/// The running stage shows a fixed `>`: the design system's stepped spinner is what it becomes
/// under reduced motion, and the appliance never animates at rest. Under a failed stage put a
/// [`crate::narration`] line in love with the cause and a [`crate::button_row`].
///
/// ```ignore
/// StageList::new([
///     Stage::new("partition the disk", StageState::Done),
///     Stage::new("copy the system", StageState::Running),
///     Stage::new("install the boot loader", StageState::Waiting),
/// ])
/// ```
#[derive(IntoElement)]
pub struct StageList {
    stages: Vec<Stage>,
}

impl StageList {
    /// The stages, first to last.
    pub fn new(stages: impl IntoIterator<Item = Stage>) -> Self {
        Self {
            stages: stages.into_iter().collect(),
        }
    }
}

impl RenderOnce for StageList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        list().children(self.stages.into_iter().map(|stage| {
            let (glyph, glyph_ink, label_ink) = match stage.state {
                StageState::Waiting => ("·", Ink::Muted, Ink::Muted),
                StageState::Running => (">", Ink::Rose, Ink::Text),
                StageState::Done => ("✓", Ink::Foam, Ink::Text),
                StageState::Failed => ("×", Ink::Love, Ink::Love),
            };
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .h(px(28.))
                .px(px(8.))
                .child(div().flex_none().w(CH * 2.).ink(glyph_ink).child(glyph))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .ink(label_ink)
                        .child(stage.label),
                )
        }))
    }
}

/// Stepper: the steps of a flow as a rail of rows. Steps behind the current one carry a foam
/// `✓`, the current one is the overlay band with the rose `»`, the ones ahead sit at 55%.
///
/// ```ignore
/// Stepper::new(["welcome", "disk", "network", "storage"]).current(self.step)
///     .on_select(cx.listener(|this, step: &usize, _, cx| { this.step = *step; cx.notify(); }))
/// ```
///
/// With `on_select`, the steps already done can be clicked to go back; the ones ahead cannot.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    steps: Vec<SharedString>,
    current: usize,
    numbered: bool,
    on_select: Option<crate::chip::Change<usize>>,
}

impl Stepper {
    /// A rail of steps, the first one current.
    pub fn new(
        id: impl Into<ElementId>,
        steps: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().map(Into::into).collect(),
            current: 0,
            numbered: true,
            on_select: None,
        }
    }

    /// The step the flow is on.
    pub fn current(mut self, current: usize) -> Self {
        self.current = current;
        self
    }

    /// Whether each row ends with its number (`3/11`). On by default.
    pub fn numbered(mut self, numbered: bool) -> Self {
        self.numbered = numbered;
        self
    }

    /// Called with a step's index when a step already done is picked.
    pub fn on_select(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let total = self.steps.len();
        let current = self.current;
        let on_select = self.on_select;
        list()
            .id(self.id)
            .children(self.steps.into_iter().enumerate().map(|(index, step)| {
                let row = ListRow::new(index, step)
                    .selected(index == current)
                    .disabled(index > current)
                    .when(index < current, |row| row.marker("✓", Ink::Foam))
                    .when(self.numbered, |row| {
                        row.meta(format!("{}/{}", index + 1, total))
                    });
                match on_select.clone() {
                    Some(handler) if index < current => {
                        row.on_click(move |_, window, cx| handler(&index, window, cx))
                    }
                    _ => row,
                }
            }))
    }
}
