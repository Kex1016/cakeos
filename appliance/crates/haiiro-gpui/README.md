# haiiro-gpui

haiiro, CakeOS's design system, as a [gpui](https://www.gpui.rs) component kit. The Attic
appliance's setup app and dashboard are built from it (`docs/plans/attic-appliance.md`).

It is a library plus one binary, `haiiro-gallery`, which shows every part in every state.

## What is in it

| Part | Type | Notes |
| --- | --- | --- |
| Tokens | `tokens::palette`, `Ink`, `Role`, `tokens::*` | Colours are generated from `theme/haiiro.nix` at build time. Type, space, borders and fixed sizes follow the design system's `tokens.json`. |
| Fonts | `fonts` | Cantrip 8x16 in regular, bold, italic and bold italic, Jacquard 24, Unifont as fallback, read from hecate's `haiiro-fonts`. |
| Text | `text`, `label`, `caption`, `rich`, `seg`, `HaiiroStyled` | Roles, inks, coloured segments, capitals with tracking. |
| Window frame | `Frame`, `hint` | 5px double frame in pine, love, gold or foam, a label on the top edge, content, footer of key hints. |
| Buttons | `InkButton`, `button_row` | Every ink, flat, on, disabled. |
| Text and secret inputs | `TextInput`, `PromptField`, `BoxField` | One line, block caret that does not blink, selection, clipboard, word movement, filters, length limit, secret mode, hint and error lines. |
| Toggles | `Toggle`, `Chip` | The chip used as a switch, state in words. |
| Selects | `Select`, `Segmented`, `Spin`, `TabBar` | Select opens a list in a window under it; all four work from the keyboard. |
| Lists | `ListRow`, `list`, `hr`, `Scroll` | Selected band with the rose `»`, meta column, thin scrollbar. |
| Status badges | `StatusBadge`, `Badge`, `Keycap` | Status as a glyph, a word and a colour. |
| Toasts | `Toast`, `toast_stack` | Stacked top right, frame colour for urgency. |
| Stepper | `Stepper`, `StageList` | A flow's steps as a rail; a job's stages with their state. |
| Progress | `Progress` | Waiting, preparing, running, done, failed. |
| Modal | `Modal`, `Veil` | A frame over the dither veil; Tab stays inside, Esc dismisses. |
| Content | `heading`, `narration`, `SettingRow`, `KeyValueSheet`, `StatTile`, `CodeBlock`, `PromptLine`, `DisplayTitle`, `tip` | What a window's content is made of. |
| Background | `Blobs` | The blob background as one still frame. |

The module and type docs carry a usage example for each.

## Using it

```rust
use haiiro_gpui::{
    Blobs, Frame, InkButton, PromptField, TextInput, button_row,
    gpui::{Context, Entity, FocusHandle, Window, prelude::*, px},
    heading, hint, root,
};

struct Storage {
    focus: FocusHandle,
    bucket: Entity<TextInput>,
}

impl Render for Storage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        root(&self.focus).child(Blobs::new()).child(
            Frame::new()
                .label("setup: storage")
                .w(px(640.))
                .m(px(48.))
                .child(heading("where the cache lives").first())
                .child(PromptField::new(&self.bucket).label("bucket"))
                .child(button_row().child(
                    InkButton::new("next", "continue").gold().on_click(cx.listener(Self::next)),
                ))
                .foot(hint("tab", "next")),
        )
    }
}

fn main() {
    haiiro_gpui::run(|cx| {
        let options = haiiro_gpui::window_options("cakeos-attic-setup", cx);
        cx.open_window(options, |window, cx| cx.new(|cx| Storage::new(window, cx)))
            .expect("the window opens");
    });
}
```

- Take gpui from this crate (`haiiro_gpui::gpui`). The pin (Zed v1.30.2) then lives in one
  `Cargo.toml`.
- Parts that hold a value are controlled: the app keeps the value and gets the new one in
  `on_click`, `on_change` or `on_step`, which `cx.listener(..)` fits. `TextInput` is the one
  entity: create it with `cx.new(|cx| TextInput::new(cx))`, keep it, read `input.read(cx).text()`,
  and `cx.subscribe` to it for `InputEvent::Change` and `InputEvent::Submit` (Enter).
- Tab and Shift+Tab walk the controls in the order they are drawn. Enter and Space press the
  focused one. The foam outline shows only after the keyboard moved the focus.
- Nothing animates or runs a timer. A screen at rest draws no frames; keep it that way (remove
  a toast from your own state with your own timer, never poll in `render`).
- Screens are laid out for 1280x800. Text widths are known without measuring: one cell is half
  the font size (`cells`, `text::width`).

## Fonts

The font files are not in this repository; they are hecate's `haiiro-fonts` package. The kit
reads them from `$HAIIRO_FONTS_DIR` at run time, else from `HAIIRO_FONTS_DIR` as it was at build
time (the Nix build sets it), else it relies on the system's fonts. `fonts::load` reports the
families it could not find and logs a warning for each.

## Building

The pinned gpui needs rustc 1.98 or later, and the workspace's `Cargo.lock`.

```sh
# a shell with the toolchain, the libraries gpui loads, and the headless tools
nix-shell appliance/crates/haiiro-gpui/harness/shell.nix

cd appliance
cargo test -p haiiro-gpui
cargo clippy -p haiiro-gpui --all-targets -- -D warnings
HAIIRO_FONTS_DIR=/path/to/haiiro/fonts cargo run -p haiiro-gpui --bin haiiro-gallery
```

`nix/package.nix` builds the gallery the way the appliance's apps are built: the workspace
source, `theme/haiiro.nix` for the palette, `nix/git-hashes.nix` for gpui's git dependencies,
and a wrapper that puts the libraries gpui dlopens on `LD_LIBRARY_PATH`.

`build.rs` reads the palette from `../../../theme/haiiro.nix`; `HAIIRO_NIX` points it elsewhere.

## The gallery and its screenshots

```sh
haiiro-gallery                  # the words at the top switch pages
haiiro-gallery --page fields
haiiro-gallery --list-pages
```

`harness/shot.sh <binary> <out dir> [scale ...]` runs every page in a headless cage on pixman
with lavapipe (the appliance's renderer) and writes `<page>@<scale>x.png`. With `SHOT_IDLE_S=5`
it also counts the frames each page draws while nothing happens, into `idle.txt`; that count
must be 0.

## Where it differs from the design system

- gpui has no letter-spacing: capital roles are laid out one glyph at a time with 1px between
  them, and a secret's bullets are painted cell by cell.
- gpui has no CSS outline: the focus outline is a 2px border 2px outside the control, made
  room for with a negative margin, so it takes no space, as an outline would not.
- A running stage is the fixed `>` and the caret is a still block: the reduced-motion forms,
  always.
- `Blobs` runs the design system's simulation with its own random numbers, so a seed does not
  give the picture `theme/blobs.py` draws for it.
- The line under a prompt field has 4px above it as well as below, so the focus outline does
  not touch it.
- `StatusBadge` is new: the design system's `.badge` taking a status ink, with the StageList
  glyphs in front.
- Not built, because neither app needs them yet: TextArea, Slider, DataTable, StepBank, OSD,
  the shell's widgets.
