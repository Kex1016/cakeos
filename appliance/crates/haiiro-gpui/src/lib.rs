//! haiiro as a gpui component kit, for the CakeOS Attic appliance's setup app and dashboard.
//!
//! haiiro is CakeOS's design system: Rosé Pine inks, the IBM VGA 8x16 face, square corners, a
//! 5px double pine frame around every window, and no motion at rest. This crate is that system
//! for [gpui]: the tokens (colours generated from `theme/haiiro.nix`), the fonts, and every
//! part the two apps are built from.
//!
//! # Starting an app
//!
//! ```ignore
//! use haiiro_gpui::{gpui::{self, prelude::*}, Blobs, Frame, root};
//!
//! fn main() {
//!     haiiro_gpui::run(|cx| {
//!         let options = haiiro_gpui::window_options("cakeos-attic-setup", cx);
//!         cx.open_window(options, |window, cx| cx.new(|cx| Setup::new(window, cx))).unwrap();
//!     });
//! }
//!
//! impl Render for Setup {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         root(&self.focus).child(Blobs::new()).child(/* frames */)
//!     }
//! }
//! ```
//!
//! Take gpui from here (`haiiro_gpui::gpui`), so its pin lives in one place.
//!
//! # How the parts work
//!
//! Every part is a builder that turns into an element. The ones that hold a value are
//! controlled: the app keeps the value, passes it in, and gets the new one in a callback
//! (`on_click`, `on_change`, `on_step`), which `cx.listener(..)` fits. Only [`TextInput`] is an
//! entity the app creates and keeps, because it owns its text, caret and selection.
//!
//! Keyboard: Tab and Shift+Tab walk the controls in the order they are drawn. Enter and Space
//! press the focused one. The foam outline shows only when focus was moved with the keyboard.
//!
//! # No motion
//!
//! Nothing in the kit animates, blinks or runs a timer: the caret is a still block, a running
//! stage is a fixed `>`, toasts and modals cut in and out, and the blobs are one still frame. A
//! screen that is not being used draws no frames.

pub use gpui;

pub mod app;
pub mod blobs;
pub mod button;
pub mod chip;
pub mod choice;
pub mod focus;
pub mod fonts;
pub mod frame;
pub mod input;
pub mod list;
pub mod overlay;
pub mod parts;
pub mod prompt;
pub mod scroll;
pub mod text;
pub mod tokens;

pub use app::{init, run, window_options};
pub use blobs::Blobs;
pub use button::{InkButton, button_row};
pub use chip::{Badge, Chip, Keycap, Status, StatusBadge, Toggle};
pub use choice::{Segmented, Select, SelectOption, Spin, TabBar};
pub use focus::root;
pub use frame::{Frame, hint};
pub use input::{BoxField, Filter, InputEvent, PromptField, TextInput};
pub use list::{ListRow, Stage, StageList, StageState, Stepper, hr, list};
pub use overlay::{Modal, Toast, Veil, tip, toast_stack};
pub use parts::{
    CodeBlock, DisplayTitle, Heading, KeyValueSheet, Progress, ProgressState, SettingRow, StatTile,
    heading, narration,
};
pub use prompt::PromptLine;
pub use scroll::Scroll;
pub use text::{HaiiroStyled, Seg, caption, cells, label, rich, seg, text};
pub use tokens::{Ink, Role};
