//! Starting a haiiro app.

use gpui::{
    App, Bounds, TextRenderingMode, WindowBounds, WindowDecorations, WindowOptions, px, size,
};

use crate::{focus, fonts, input, tokens::SCREEN};

/// Sets gpui up for haiiro: loads the fonts, turns off LCD subpixel text (colour fringes on a
/// bitmap face) and binds the kit's keys (Tab, the text field's editing keys, the lists' arrows).
///
/// Call it once, first thing in `Application::run`. [`run`] does.
pub fn init(cx: &mut App) -> fonts::Loaded {
    cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
    cx.bind_keys(focus::bindings());
    cx.bind_keys(input::bindings());
    fonts::load(cx)
}

/// Runs a gpui application on Wayland with the kit initialised. `build` opens the window.
pub fn run(build: impl FnOnce(&mut App) + 'static) {
    gpui_platform::application().run(move |cx: &mut App| {
        init(cx);
        build(cx);
    });
}

/// Options for the one window of an appliance app: 1280x800, no title bar. In cage the window
/// gets the output's size whatever is asked for.
pub fn window_options(app_id: &str, cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(SCREEN.0), px(SCREEN.1)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        app_id: Some(app_id.to_string()),
        window_decorations: Some(WindowDecorations::Server),
        ..WindowOptions::default()
    }
}
