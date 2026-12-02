//! A0 spike, gpui-ce 0.3.0 from crates.io: one window, two pages, a text field and a
//! 50-row scrolling list in haiiro colours. Nothing animates; it redraws only on change.

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Focusable, KeyBinding, MouseButton, SharedString,
    Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;
use gpui_ce_elements::editable_text::{
    EditableTextState, StringStorage, TextChanged,
    actions::{DEFAULT_INPUT_CONTEXT, default_bindings},
    text_input,
};
use spike_common::{haiiro, log, rows};

actions!(spike, [SwitchPage, Quit]);

struct Spike {
    page: usize,
    input: Entity<EditableTextState>,
    rows: Vec<(SharedString, SharedString, SharedString)>,
    focus_handle: FocusHandle,
}

impl Spike {
    fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| EditableTextState::new(StringStorage::default(), cx));
        cx.subscribe(&input, |_, _, _: &TextChanged, cx| cx.notify()).detach();
        Self {
            page: 0,
            input,
            rows: rows()
                .into_iter()
                .map(|(a, b, c)| (a.into(), b.into(), c.into()))
                .collect(),
            focus_handle: cx.focus_handle(),
        }
    }

    fn switch_page(&mut self, _: &SwitchPage, window: &mut Window, cx: &mut Context<Self>) {
        log("switch");
        window.on_next_frame(|_, _| log("switch-frame"));
        self.page ^= 1;
        if self.page == 0 {
            window.focus(&self.input.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    fn button(&self, label: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(label)
            .px(px(14.))
            .py(px(6.))
            .bg(rgb(haiiro::OVERLAY))
            .border_1()
            .border_color(rgb(haiiro::PINE))
            .text_color(rgb(haiiro::TEXT))
            .child(label)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.switch_page(&SwitchPage, window, cx)),
            )
    }

    fn setup_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.input.read(cx).as_str().to_string();
        let state_colour = |state: &str| match state {
            "pushing" => haiiro::GOLD,
            "queued" => haiiro::IRIS,
            _ => haiiro::FOAM,
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(12.))
            .child(div().text_color(rgb(haiiro::MUTED)).child("Cache name"))
            .child(
                text_input("cache")
                    .state(self.input.downgrade())
                    .placeholder("attic-cache")
                    .placeholder_color(rgb(haiiro::MUTED))
                    .caret_color(gpui::rgb_to_hsla(rgb(haiiro::ROSE)))
                    .w_full()
                    .whitespace_nowrap()
                    .px(px(10.))
                    .py(px(6.))
                    .line_height(px(24.))
                    .text_color(rgb(haiiro::TEXT))
                    .bg(rgb(haiiro::BASE))
                    .border_1()
                    .border_color(rgb(haiiro::HIGHLIGHT_HIGH)),
            )
            .child(
                div()
                    .text_color(rgb(haiiro::SUBTLE))
                    .child(format!("{} characters · {}", text.chars().count(), text)),
            )
            .child(div().text_color(rgb(haiiro::FOAM)).child("Store paths"))
            .child(
                div()
                    .id("rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .bg(rgb(haiiro::BASE))
                    .border_1()
                    .border_color(rgb(haiiro::HIGHLIGHT_MED))
                    .children(self.rows.iter().enumerate().map(|(i, (name, size, state))| {
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .px(px(12.))
                            .py(px(6.))
                            .when(i % 2 == 1, |d| d.bg(rgb(haiiro::HIGHLIGHT_LOW)))
                            .child(div().w(px(420.)).child(name.clone()))
                            .child(div().w(px(160.)).text_color(rgb(haiiro::SUBTLE)).child(size.clone()))
                            .child(
                                div()
                                    .w(px(120.))
                                    .text_color(rgb(state_colour(state)))
                                    .child(state.clone()),
                            )
                    })),
            )
    }

    fn status_page(&self) -> impl IntoElement {
        let tile = |label: &'static str, value: &'static str, colour: u32| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .w(px(360.))
                .p(px(16.))
                .bg(rgb(haiiro::OVERLAY))
                .border_1()
                .border_color(rgb(haiiro::HIGHLIGHT_MED))
                .child(div().text_color(rgb(haiiro::MUTED)).child(label))
                .child(div().text_size(px(28.)).text_color(rgb(colour)).child(value))
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(16.))
            .child(div().text_color(rgb(haiiro::FOAM)).child("Status"))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(16.))
                    .child(tile("Cache", "online", haiiro::FOAM))
                    .child(tile("Store size", "184.2 GiB", haiiro::TEXT))
                    .child(tile("Disk free", "61 %", haiiro::TEXT))
                    .child(tile("Last push", "4 min ago", haiiro::ROSE))
                    .child(tile("Pending update", "26.05.1", haiiro::GOLD))
                    .child(tile("Backups", "ok · 02:00", haiiro::IRIS)),
            )
            .child(
                div()
                    .text_color(rgb(haiiro::SUBTLE))
                    .child("Nothing on this page changes until something happens."),
            )
    }
}

impl Focusable for Spike {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Spike {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, button) = if self.page == 0 {
            ("Setup", self.button("Status  →", cx).into_any_element())
        } else {
            ("Status", self.button("←  Setup", cx).into_any_element())
        };
        let body = if self.page == 0 {
            self.setup_page(cx).into_any_element()
        } else {
            self.status_page().into_any_element()
        };
        div()
            .track_focus(&self.focus_handle)
            .key_context("Spike")
            .on_action(cx.listener(Self::switch_page))
            .size_full()
            .bg(rgb(haiiro::BASE))
            .p(px(24.))
            .text_size(px(16.))
            .text_color(rgb(haiiro::TEXT))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .p(px(20.))
                    .bg(rgb(haiiro::SURFACE))
                    .border_2()
                    .border_color(rgb(haiiro::PINE))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(12.))
                                    .child(div().text_color(rgb(haiiro::ROSE)).child("»"))
                                    .child("CakeOS Attic")
                                    .child(div().text_color(rgb(haiiro::MUTED)).child(title)),
                            )
                            .child(button),
                    )
                    .child(body),
            )
    }
}

fn main() {
    spike_common::init();
    application().run(|cx: &mut App| {
        cx.bind_keys(default_bindings().as_keybindings(Some(DEFAULT_INPUT_CONTEXT)));
        cx.bind_keys([
            KeyBinding::new("f2", SwitchPage, None),
            KeyBinding::new("ctrl-q", Quit, None),
        ]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    window.on_next_frame(|_, _| log("first-frame"));
                    cx.new(Spike::new)
                },
            )
            .unwrap();
        window
            .update(cx, |view, window, cx| {
                window.focus(&view.input.focus_handle(cx), cx);
                cx.activate(true);
            })
            .unwrap();
        cx.observe_keystrokes(|ev, window, _| {
            if ev.keystroke.key != "f2" {
                log("key");
                window.on_next_frame(|_, _| log("key-frame"));
            }
        })
        .detach();
    });
}
