//! Things that sit over the screen: Modal and its veil, toasts, the tooltip.

use std::sync::Arc;

use gpui::{
    AnyElement, AnyView, App, Bounds, Context, Div, FocusHandle, KeyDownEvent, MouseButton,
    RenderImage, SharedString, Window, canvas, div, point, prelude::*, px, size,
};
use image::{Frame as ImageFrame, RgbaImage};

use crate::{
    focus::{FocusNext, FocusPrev},
    frame::Frame,
    text::HaiiroStyled,
    tokens::{self, DITHER_TILE, Ink, MODAL_WIDTH, TOAST_GAP, TOAST_WIDTH},
};

/// Device pixels per side of the tile the veil is painted with.
const VEIL_TILE: u32 = 256;

struct VeilCache {
    /// Device pixels per checker cell the tile was drawn for.
    cell: u32,
    image: Arc<RenderImage>,
}

/// The checker of base and nothing, `cell` device pixels per square, as one tile.
fn veil_tile(cell: u32) -> Arc<RenderImage> {
    let base = tokens::palette::BASE;
    let (r, g, b) = ((base >> 16) as u8, (base >> 8) as u8, base as u8);
    let cell = cell.max(1);
    // gpui wants BGRA
    let image = RgbaImage::from_fn(VEIL_TILE, VEIL_TILE, |x, y| {
        if ((x / cell) + (y / cell)) % 2 == 1 {
            image::Rgba([b, g, r, 255])
        } else {
            image::Rgba([0, 0, 0, 0])
        }
    });
    Arc::new(RenderImage::new([ImageFrame::new(image)]))
}

/// Veil: the 2x2 checker of base that dims what is behind a modal. Never a blur or a fade.
/// It fills its parent, which must be `relative()`.
#[derive(IntoElement, Default)]
pub struct Veil {
    heavy: bool,
}

impl Veil {
    /// The plain checker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds base at 55% under the checker, for a panel that covers the whole screen.
    pub fn heavy(mut self) -> Self {
        self.heavy = true;
        self
    }
}

impl RenderOnce for Veil {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cache = window.use_keyed_state("haiiro-veil", cx, |_, _| None::<VeilCache>);
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .when(self.heavy, |this| this.bg(tokens::veil_heavy()))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, cx| {
                        let scale = window.scale_factor();
                        let cell = ((f32::from(DITHER_TILE) / 2.) * scale).round().max(1.) as u32;
                        let image = cache.update(cx, |cache, _| match cache {
                            Some(cache) if cache.cell == cell => cache.image.clone(),
                            _ => {
                                let image = veil_tile(cell);
                                *cache = Some(VeilCache {
                                    cell,
                                    image: image.clone(),
                                });
                                image
                            }
                        });
                        let tile = px(VEIL_TILE as f32 / scale);
                        let mut y = bounds.top();
                        while y < bounds.bottom() {
                            let mut x = bounds.left();
                            while x < bounds.right() {
                                let _ = window.paint_image(
                                    bounds,
                                    Bounds::new(point(x, y), size(tile, tile)),
                                    Default::default(),
                                    image.clone(),
                                    0,
                                    false,
                                );
                                x += tile;
                            }
                            y += tile;
                        }
                    },
                )
                .size_full(),
            )
    }
}

type Dismiss = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// Modal: a [`Frame`] over the veil. Put it last in the screen's root, only while it is open.
///
/// ```ignore
/// root(&self.focus)
///     .child(page)
///     .when(self.confirming, |this| {
///         this.child(
///             Modal::new(
///                 Frame::new().love().label("confirm: ~/attic/wipe")
///                     .child(narration("Every cached path is deleted. The tokens stay."))
///                     .child(button_row()
///                         .child(InkButton::new("wipe", "wipe").love().on_click(...))
///                         .child(InkButton::new("cancel", "cancel").muted().on_click(...)))
///                     .foot(hint("esc", "cancel")),
///             )
///             .on_dismiss(cx.listener(|this, _, _, cx| { this.confirming = false; cx.notify(); })),
///         )
///     })
/// ```
///
/// Esc and a click on the veil dismiss it. Tab stays inside it. When it opens, focus moves into
/// it: focus a field or the safe button yourself in the handler that opens it, otherwise the
/// first Tab lands on its first control. Give focus back to the opener when it closes.
#[derive(IntoElement)]
pub struct Modal {
    frame: Frame,
    wide: bool,
    heavy: bool,
    on_dismiss: Option<Dismiss>,
}

impl Modal {
    /// A modal showing `frame`, 520px wide.
    pub fn new(frame: Frame) -> Self {
        Self {
            frame,
            wide: false,
            heavy: false,
            on_dismiss: None,
        }
    }

    /// 896px wide, for a two-column editor.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// The heavy veil: base at 55% under the checker.
    pub fn heavy(mut self) -> Self {
        self.heavy = true;
        self
    }

    /// Called on Esc and on a click on the veil. Without it the modal cannot be dismissed.
    pub fn on_dismiss(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

/// Moves focus one tab stop at a time until it lands inside `scope` again.
fn step_inside(scope: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
    for _ in 0..512 {
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        match window.focused(cx) {
            Some(focused) if focused != *scope && scope.contains(&focused, window) => return,
            Some(_) => {}
            None => return,
        }
    }
    window.focus(scope, cx);
}

impl RenderOnce for Modal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scope = window
            .use_keyed_state("haiiro-modal", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        if !scope.contains_focused(window, cx) {
            window.focus(&scope, cx);
        }
        let dismiss = self.on_dismiss.map(std::rc::Rc::new);
        let on_veil = dismiss.clone();
        let on_escape = dismiss;
        let next = scope.clone();
        let prev = scope.clone();
        div()
            .id("haiiro-modal")
            .track_focus(&scope)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .on_action(move |_: &FocusNext, window: &mut Window, cx: &mut App| {
                step_inside(&next, true, window, cx)
            })
            .on_action(move |_: &FocusPrev, window: &mut Window, cx: &mut App| {
                step_inside(&prev, false, window, cx)
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    if let Some(dismiss) = on_escape.as_ref() {
                        dismiss(window, cx);
                    }
                }
            })
            .child(
                div()
                    .id("veil")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .child(if self.heavy {
                        Veil::new().heavy()
                    } else {
                        Veil::new()
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        if let Some(dismiss) = on_veil.as_ref() {
                            dismiss(window, cx);
                        }
                    }),
            )
            .child(
                // Occluding: without it a click on the frame's buttons also reached the veil
                // beneath, which dismissed the modal before the button saw the click.
                self.frame
                    .occlude()
                    .mt(px(44.))
                    .w(if self.wide {
                        tokens::MODAL_WIDTH_WIDE
                    } else {
                        MODAL_WIDTH
                    })
                    .max_h(gpui::relative(0.85)),
            )
    }
}

/// Toast: a notification, a [`Frame`] 420px wide labelled `notify: <app>`. The frame colour
/// carries the urgency: pine ordinary, love critical (stays until dismissed), gold when the user
/// is needed, foam for something finished. Nothing slides: a toast is there on the next frame
/// and gone the same way. Remove it from your state with a timer (`cx.spawn` and
/// `cx.background_executor().timer(..)`); the kit never runs one.
///
/// ```ignore
/// toast_stack().child(Toast::new("attic").foam().child("copied the push token."))
/// ```
#[derive(IntoElement)]
pub struct Toast {
    frame: Frame,
}

impl Toast {
    /// An ordinary toast from `app`.
    pub fn new(app: impl Into<SharedString>) -> Self {
        let app: SharedString = app.into();
        Self {
            frame: Frame::new().label(format!("notify: {app}")).widget(),
        }
    }

    /// Critical.
    pub fn love(mut self) -> Self {
        self.frame = self.frame.love();
        self
    }

    /// The user is needed.
    pub fn gold(mut self) -> Self {
        self.frame = self.frame.gold();
        self
    }

    /// Something finished.
    pub fn foam(mut self) -> Self {
        self.frame = self.frame.foam();
        self
    }
}

impl ParentElement for Toast {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.frame.extend(elements);
    }
}

impl RenderOnce for Toast {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.frame.w(TOAST_WIDTH).flex_none()
    }
}

/// Where toasts stack: the top right of the screen, 22px apart so the labels clear. Put it last
/// in the root (before a modal) and give it the toasts, newest first.
pub fn toast_stack() -> Div {
    div()
        .absolute()
        .top(px(24.))
        .right(px(24.))
        .flex()
        .flex_col()
        .gap(TOAST_GAP)
}

struct TipView {
    words: SharedString,
}

impl Render for TipView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // gpui places a tooltip at the pointer; the margin keeps it off the control
        div().pt(px(8.)).pl(px(8.)).child(
            div()
                .max_w(px(46. * 8.))
                .py(px(8.))
                .px(px(12.))
                .bg(Ink::Overlay.color())
                .border_1()
                .border_color(Ink::InkMuted.color())
                .body_text()
                .line_height(px(22.))
                .child(self.words.clone()),
        )
    }
}

/// Tooltip: a few words about the control under the pointer, an overlay card with a hairline.
/// Pass it to gpui's `.tooltip(..)`:
///
/// ```ignore
/// div().id("grid").tooltip(tip("toggle grid view"))
/// ```
///
/// It never holds anything that must be clicked or read to use the control.
pub fn tip(words: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let words: SharedString = words.into();
    move |_, cx| {
        let words = words.clone();
        cx.new(|_| TipView { words }).into()
    }
}
