# Plan: a native hecate shell (no QML, no Quickshell)

Status: **approved to start** (2026-12-07). Written 2026-12-04, David's answers folded in on
2026-12-07. Progress is tracked in [native-shell/](native-shell/README.md): the status of every
task, the decisions log, hand-backs and reviews.
If David goes ahead, this file becomes `docs/plans/native-shell.md` next to
[faster updates](faster-updates.md) and [the Attic appliance](attic-appliance.md).

## What David asked for

- Weigh moving the desktop shell **completely to native code**: no QML and no Quickshell.
- Any toolkit is fine as long as it speaks **wlr-layer-shell**: gpui, iced, or anything else
  (smithay-client-toolkit, gtk4-layer-shell, ...).
- A plan doc, not code, with a recommendation and the open questions.
- (2026-12-04) Gamepad support for Xbox 360/One pads: a small set of system functions with
  remappable controls, drawn as haiiro overlays.
- (2026-12-07) After gamepad input the **whole shell switches into a gamepad mode**: most
  overlays simplified, new ones added, but **only while no game is running**. Detect programs
  that use the pad if possible; fullscreen only as the fallback.

## Decided (David, 2026-12-07)

- **Goal**: all of it: speed, memory and maintainability.
- **Scope**: "no QML" covers **hecate-greetd** and the **CakeOS GUI installer** too.
- **CI cost**: 8 to 10 more minutes in the hecate desktop job on a rustc bump is fine.
- **Python helpers**: kept as subprocesses unless they carry a real drawback. Here, two of them
  do: the image scripts (`thumbgen.py`, `find_regions.py`, `text_color.py`) are what pull numpy
  and opencv into the closure (hundreds of MB) and pay Python's start-up per call, so they move
  to Rust (`image` crate). The Claude hook and bridge (run by Claude Code itself), CalDAV, the
  lyrics fetcher and the iCloud token helper stay Python.
- **Alt+Tab**: either is fine, so it moves into hecate, next to the Mod+W overview: the previews
  are already there and the shell needs no screencopy for it.
- **Gamepad (later the same day)**: game sources are Steam and desktop entries only (no Heroic
  or Lutris). No on-screen keyboard: in gamepad mode a shell text field takes the real keyboard
  and the shell stays in gamepad mode. Cover art: only the focused cover keeps its colours.
- **Steam in gamescope**: a small app runs Steam's big-screen UI fullscreen in gamescope using
  hecate's IPC; the mouse is captured but not locked to the window. Every Steam game started
  from the controller home runs in that session's Steam (desktop Steam is closed first). It
  always starts Steam's SteamOS mode, with shims for the SteamOS helpers; Decky Loader is an
  option.
- **N1's bar**: as proposed. **Shell menu and chords**: the proposed defaults (part 8).
  **Mouse-look in gamescope**: keep the lock, with Mod+Escape to release it.
  **Mouse-only game focused**: a pad press stays out of gamepad mode; View + Menu still opens
  the shell menu.
- **Shell button**: View + Menu pressed together (tap = home or the shell menu over a game, hold =
  square menu). The Guide/Xbox button stays Steam's.
- **Toolkit**: David leans to iced ("way more fleshed out") but sees gpui's head start. N1
  decides by the numbers; see the recommendation below for the tie-break.

## Summary

- **The case for going native is about the running desktop, not about faster updates.** The shell
  today costs almost nothing to build: it is QML files copied into the store, and Quickshell
  and Qt come prebuilt from cache.nixos.org. A native shell adds a Rust build of about
  **8 to 10 minutes on a 4-core CI runner** for every nixpkgs bump (measured below). Machines
  still only download it from the cakeos Attic cache, so updates on the PC don't get slower,
  but CI does.
- What native buys: no QML compile on every start (Quickshell can't use Qt's disk cache), one
  typed program instead of 43,000 lines of QML/JS plus 150 shell-outs, the compositor's
  IPC types (`hecate-ipc`) used directly instead of parsing `hecate msg -j`, real unit
  tests, and very likely lower memory and faster start. The start-up and memory gains are
  **not measured yet**; task N0 measures them before anything else is built.
- What it costs: a rewrite of about 43k lines of QML/JS into something like 30 to 40k lines of
  Rust (the Attic appliance was 28k lines in 13 tasks), slower iteration (no hot reload),
  and some features need work that Qt gives for free today: popups, the session lock, custom
  shaders, live window previews, input methods, accessibility.
- **Recommendation (updated 2026-12-07): go native, toolkit decided by a two-toolkit spike (N1)
  on hecate itself, and if neither clearly wins, iced.** The scope grew since the first draft:
  the greeter, the installer and a gamepad mode are in. That needs the session lock, popups,
  shaders and a mature focus model in many more places, which iced (with `iced_layershell` and
  `iced_sessionlock`, proven by COSMIC's whole desktop) already has and gpui would need patched
  for the session lock (N1: gpui v1.30.2 already has popups and per-display handling).
  Against that, gpui's head start is the 7,000-line kit: about one Fable task to redo in iced,
  small next to a 30 to 40k-line shell. gpui wins only if N1 shows its patches stay small and
  its speed edge is real on hecate. Either way the shell moves one surface at a time while the
  Quickshell shell keeps running the rest.
- If iced wins, the Attic appliance stays on gpui for now (it works and is done); moving it to
  the iced kit later is a separate, optional step, so we don't keep two kits forever.

## What the shell is today

The shell is end4-pC (illogical-impulse) rebuilt in haiiro, run by Quickshell, in
`hecate/shell/end4-pC/`. Counted 2026-12-04 on hecate `master` (62d5fcd):

| Part | Files | Lines (QML + JS) | What it is |
| --- | --- | --- | --- |
| `modules/common/` | 98 | 11,187 | config, appearance tokens, the haiiro QML kit (49 parts), panels, utils |
| `services/` | 60 | 10,825 | everything that isn't drawn: audio, network, MPRIS, notifications, weather, iCloud, Claude, the hecate backend, ... |
| `modules/ii/background/` | 64 | 6,179 | desktop widgets (free and windowed) |
| `modules/ii/settings/` | 46 | 4,064 | the settings app |
| `modules/ii/claude/` | 25 | 3,711 | Claude sessions, ask panel, briefs |
| sidebar, regionSelector, bar, equalizer, overview, mediaControls, lock, session screen, cakeosUpdater, ... | 69 | ~11,800 | the rest of the surfaces |
| **Total** | **366** | **~43,300** (+ 4,961 JS) | plus 19 Python scripts and ~6,800 lines of Python/shell |

Elsewhere on Quickshell: hecate-greetd's greeter (1,309 lines of QML, which runs the shell's
lock screen) and the CakeOS GUI installer (`systems/installer/gui/`, 2,154 lines).

What it leans on in Qt/Quickshell (number of uses):

- **Surfaces**: `WlrLayershell` 64, `PanelWindow` 25, one `PopupWindow`, one `FloatingWindow`,
  `WlSessionLock` (lock screen), `ScreencopyView` 3 (Alt+Tab, share picker, screen
  translator: live window and screen previews).
- **Services Quickshell provides**: Pipewire 14, Bluetooth 14, UPower 13, MPRIS 12, system tray
  5, notifications server, polkit agent, PAM (lock), idle monitor + inhibitor, desktop entries,
  toplevel manager.
- **Process plumbing**: 151 `Process` blocks (41 `bash`, 19 `sh`, `hecate msg`, `nmcli`,
  `python3`, ...), 93 `StdioCollector`, 42 `FileView`, 27 `IpcHandler` targets (what the
  keybinds call through `qs ipc call`).
- **Shaders**: the haiiro dither checker, `PixelTransition` (the pixelate open/close every panel
  uses), `PixelChecker`, `FreeWidget` (clearing the background around free widgets),
  `DitherArt`, and Canvas drawing.
- **Accessibility**: zero `Accessible.*` annotations. Qt would expose a tree to AT-SPI, but the
  shell has never labelled anything, so today's accessibility is roughly nothing.

Packaging (`hecate/nix/shell-package.nix`): the QML tree, a wrapped `qs`, 16 Qt modules
(qtbase, declarative, multimedia, positioning, virtualkeyboard, kirigami, syntax-highlighting,
...), a Python env (numpy, opencv, pygobject, google-auth, ...) and about 60 runtime tools on
PATH. Known start-up cost: nixpkgs' Qt has the QML disk cache off, and Quickshell's
`qsintercept:` URLs can't be cached anyway, so **the whole config compiles on every start**
(see `hecate/docs/shell.md`, "startup").

Already on the compositor side, which a native shell gets for free: the blob background, the
haiiro double frames, the pixelate motion for windows **and layers**, the Mod+W overview, the
login splash, border tints.

## Survey

### What we already learned building the Attic appliance

- **A0** (gpui on a GPU-less VM, lavapipe, 1280x800, 4 vCPU): Zed's gpui at v1.30.2 typed at
  6 ms a frame, switched pages in 7 ms, cold-started in 0.63 s, drew **nothing at idle**, and
  used 154 MB RSS. gpui-ce was 2 to 3 times slower and 65 MB bigger. On a real GPU (David's RX
  7600) these only get better.
- **A2** built `haiiro-gpui` (`cakeos/appliance/crates/haiiro-gpui`, about 7,000 lines): haiiro
  tokens generated from `theme/haiiro.nix`, the fonts from hecate's `haiiro-fonts`, window
  frame, buttons, text and secret inputs with keyboard selection, toggles, selects, segmented,
  spin, lists, badges, toasts, modal with the dither veil, progress, tabs, setting rows, code
  blocks, blobs as a still. It is not yet built: TextArea, Slider, DataTable, OSD and the
  shell's widgets.
- gpui facts learned the hard way: no letter-spacing, no CSS outline, borders paint over
  children, no stock text input (A2 wrote one), `.SystemUIFont` doesn't resolve on Linux, and
  **Zed tags need a newer rustc than nixpkgs at times** (v1.31 needs Rust 1.100; nixpkgs had
  1.99.1), so the pin follows nixpkgs' compiler.
- **Build time, measured**: the dashboard (`cakeos-attic-dash`, gpui + the kit) built from
  scratch in CI in **8 min 22 s** of cargo (GitHub runner, 4 vCPU), about half of it gpui and
  its dependencies (flake-update run 47123568933, appliance job, 2026-12-03).

### Toolkits

| | **gpui** (Zed, pinned git rev) | **iced** 0.14 + waycrate crates | **gtk4 + gtk4-layer-shell** | **Slint + layer-shika** | **sctk + own renderer** | **stay on Quickshell** |
| --- | --- | --- | --- | --- | --- | --- |
| Layer shell | upstream since 2025 (`WindowKind::LayerShell`, [#35610](https://git.secluded.site/zed/commit/b92664c52d7c49bb49acd06d2d40eb23b4e8c601)); per-monitor placement added later ([#50520](https://git.secluded.site/zed/commit/50ca710f515ada2d00803ccc9a8900981ed5eb50)); options fixed at creation | [`iced_layershell`](https://docs.rs/crate/iced_layershell/latest) 0.19 (July 2026, iced 0.14): layer surfaces, popups, per-screen | mature, used by most GTK bars | [`layer-shika`](https://docs.rs/crate/layer-shika/latest), young | full control, we write it | works today |
| Popups (menus, tooltips outside the bar) | yes, `xdg_popup` in v1.30.2 (N1; the survey missed it) | yes | yes | ? | we write it | yes |
| Session lock (lock screen) | **no**; needs a patch or a separate program | [`iced_sessionlock`](https://docs.rs/iced_sessionlock) | gtk4-session-lock | no | we write it | yes |
| Custom shaders (dither, pixelate per item) | **no**; paint quads or images on the CPU | `shader` widget (wgpu) | GSK, limited | limited | yes | yes |
| Idle | 0 redraws (A0) | reactive rendering since 0.14 | good | good | ours | Qt scene graph, ok |
| CPU fallback (no GPU: VMs) | lavapipe (A0: fine) | tiny-skia built in | cairo | built in | tiny-skia | Qt software |
| Text input / IME | text-input-v3 since 2024 ([#11712](https://git.secluded.site/zed/commit/5596a343114231faf79fbdb924984d34b83b0e34)), our own field (A2) | IME in 0.14 | full | yes | we write it | Qt, full |
| Accessibility | none on Linux upstream (forks only) | none upstream; libcosmic's is "experimental" | **full** (AT-SPI) | AccessKit | none | Qt, but unused |
| haiiro look | **kit exists** (A2) | kit to write | CSS; bitmap font and square frames are easy, dither isn't | kit to write | kit to write | kit exists (QML) |
| Proof as a desktop shell | Zed's own panels only | **COSMIC** (panel, applets, launcher, lock, greeter on an iced fork) | waybar, many GTK bars | small projects | — | many end-4 users |
| Build cost | ~8 min cold (measured) | similar order (wgpu) | small (C libs from cache) | moderate | small | ~0 |
| API stability | git pin, breaks between tags | breaks each minor release | stable | stable | ours | stable |

Notes:

- **gtk4** is the strongest on accessibility and input, and cheap to build, but it is a C/GObject
  toolkit with its own widgets and CSS: getting haiiro's look (bitmap font on whole pixels,
  dither, pixelate) means fighting it, and it pulls GTK into the shell in place of Qt.
- **Slint** compiles its `.slint` markup to Rust. It is native, but it is another declarative
  language, which is close to what David wants to leave behind with QML.
- **Raw sctk + tiny-skia/vello** gives total control and the smallest binary, but means writing
  text layout, input, focus and widgets ourselves: years of toolkit work for one shell.
- **Staying on Quickshell** keeps hot reload and everything working. It keeps the compile on every
  start, the Qt closure, and the shell-out-heavy JS.

### Things every native option has to solve

| Feature | Today | Native plan |
| --- | --- | --- |
| Per-surface open/close pixelate | `PixelTransition` shader in QML | **hecate already pixelates layers**; give the native shell layer rules for it. Staggered per-row pixelation inside a surface: drawn by the kit at the four step sizes (CPU, only during the 500 ms) |
| Dither checker, veil | shader | pre-rendered tile images (A2's approach) |
| Live previews (Alt+Tab, share picker) | `ScreencopyView` (GPU textures) | **move Alt+Tab into hecate like the Mod+W overview**; the share picker takes small screencopy frames into images |
| Global shortcuts | `qs ipc call ...` from `nix/shell-binds.nix` | `hecate-shell msg ...` over the shell's own socket; or hecate signals on its event stream, which the shell reads with `hecate-ipc` |
| Compositor state | `hecate msg -j` + JSON parsing in QML | `hecate-ipc` crate, typed, one event-stream connection |
| D-Bus services (notifications, MPRIS, UPower, tray, polkit, BlueZ, NetworkManager, portal) | Quickshell modules + `nmcli` | `zbus`-based crates; NetworkManager over D-Bus instead of `nmcli` |
| Audio | Quickshell Pipewire | `pipewire-rs`, or wireplumber's `wpctl` to start with |
| PAM (lock) | Quickshell PAM | `pam-client` crate |
| Python helpers (Claude bridge, CalDAV, lyrics, thumbnails) | subprocesses | stay subprocesses at first (they aren't QML); porting them is a later choice |
| Config | `Config.qml` JSON file | the **same JSON file and keys**, read with serde, so a user's settings survive the switch |

## Design

### Shape

- One process, `hecate-shell`, in hecate's Cargo workspace (`crates/hecate-shell`), with one
  layer surface per panel per output, like Quickshell does now. Panels that are rarely open
  (settings, share picker) can be their own windows in the same process.
- `crates/haiiro-gpui` moves from cakeos to hecate (where `haiiro-fonts` already lives). The
  Attic appliance takes it from the hecate input, as it already does the fonts.
- Services are plain Rust modules feeding state into the UI; nothing shells out where a crate or
  D-Bus call does the job.
- The shell's IPC (`hecate-shell msg <target> <fn>`) keeps the 27 Quickshell IPC target names,
  so `nix/shell-binds.nix`, `hecate-share-picker` and hecate-greetd change only the command.

### Running both during the move

*This is how the move went. It is over: the QML shell, Quickshell and `native.panels` are gone
(N15).*

The native shell grows **one surface at a time**. A per-panel switch in the config
(`native.panels = [ "bar", "osd", ... ]`) makes the QML shell skip a panel and the native shell
draw it. Both read the same config JSON. Layer rules in `shell-layer-rules.nix` get entries for
the new namespace (`hecate-shell:<name>`) alongside `quickshell:<name>`. When every panel is
native, the QML shell, Quickshell and the Qt modules it needs are deleted.

### Nix and CI (David's priority: faster updates)

- Build with crane: one dependencies-only derivation (gpui and the rest) keyed on `Cargo.lock`
  and rustc, and the shell itself on top. A shell-only commit rebuilds only the shell crate
  (about 1 to 2 minutes); a nixpkgs bump that moves rustc rebuilds everything (about 8 to
  10 minutes).
- The cakeos `desktops (hecate)` job already builds hecate from source on every run and pushes it
  to Attic (it took 23 minutes on 2026-12-03). The shell adds to that job only, and the three
  presets run in parallel, so the whole flake-update run gets roughly that much longer, not
  three times that.
- On machines: a download from the cakeos cache, as now. The closure loses Quickshell, the
  shell's Qt modules (virtualkeyboard, positioning, multimedia, ...) and the Python image stack
  (numpy, opencv); Qt itself stays as long as Dolphin, Okular and Gwenview are the hecate apps.
- Rust pin rule from A0 stays: the gpui rev follows the newest Zed tag that nixpkgs' rustc can
  build.

### Development loop

Quickshell reloads QML on save. Rust doesn't. To keep iteration quick:

- every panel has a **demo mode** with fixture data (as `cakeos-attic-dash` has), runnable in a
  window without hecate;
- a **gallery** binary per kit part and per panel (`haiiro-gallery` already exists);
- the headless screenshot harness from A2 (cage + pixman + lavapipe + grim), extended to run
  inside headless hecate so layer rules and pixelation are in the shots.

### Gamepad (David, 2026-12-04 and 2026-12-07)

Xbox 360 and Xbox One pads, in two layers: **gamepad mode** for the desktop when nothing is
playing, and **shell actions** that also work over a game. Neither is tied to the toolkit.

**Input.** Wayland has no gamepad protocol, so the shell reads the pads from evdev itself with
the `gilrs` crate (SDL's mapping database, 360 and One pads wired or over Bluetooth through
`xpad`/`xpadneo`, rumble). systemd's `uaccess` already gives the logged-in user the joystick
devices: no extra group, no root.

**Is a game using the pad? (detection, before fullscreen).** Linux can answer this directly: a
program that reads a pad holds its device node open. The shell knows each pad's nodes
(`/dev/input/eventN`, `/dev/input/jsN`, `/dev/hidrawN`, from udev) and looks through
`/proc/<pid>/fd` of the user's processes for them, re-checked when a pad connects, when the
focused window changes (from hecate's event stream) and every few seconds while a pad is
connected (an inotify watch can't see opens). Rules:

- A process other than the shell holding a **pad node** open, whose window is **focused**: a game
  is using the pad. The shell steps back (see below). A pad node is one whose capabilities have
  `BTN_GAMEPAD` (0x130) and sticks (`ABS`), read from sysfs; udev's joystick tag is not used (on
  David's PC it also tags a dongle's keyboard-style node, which Wine and Zen hold). Virtual
  nodes under `/devices/virtual/` count only when they are Steam's (vendor `28de`).
- **Steam** keeps every pad it manages open all the time, so Steam's own client process never
  counts. It makes a virtual pad (`28de:11ff`, "Microsoft X-Box 360 pad 0") **only for some
  games** (Proton, Big Picture); a native game opens the real pad next to Steam. So the rule is:
  any holder of a pad node, real or Steam's virtual, other than the Steam client. For Proton the
  holder is `winedevice.exe` (the Wine service of that prefix), which carries the game's
  `SteamAppId`/`STEAM_COMPAT_APP_ID` in its environment.
- **Big Picture** counts as a game but has no holder of its own (the client is excluded), so it is
  matched by its gamescope window and `-tenfoot` on the client's command line.
- **gamescope** windows (Proton games, Big Picture) are app id `gamescope`, not the game's
  process: a holder belongs to the focused window when it is a **descendant of the window's
  process** (walk `ppid`) or shares its Steam app id; otherwise the fallback applies.
- **Browsers** open a pad once a page has used the Gamepad API and keep it until restarted, and
  a normal browser doesn't (G0, David's PC). A browser never counts by holding alone: browsers are
  in `gamepad.ignore` by default, and `gamepad.games` opts one in.
- Programs listed in the config (`gamepad.ignore`, e.g. input remappers, `antimicrox`) never
  count; programs in `gamepad.games` always count while focused, for anything the check misses.
- **Fallback**: if no process can be matched (a sandbox hiding `/proc`, Flatpak games), a
  focused fullscreen window counts as a game, as David described.

G0 checked this detection on David's PC (Steam, a Proton game, a native SDL game, a browser
game; results in `docs/plans/native-shell/results/G0/`) and the rules above follow it.

**Gamepad mode (no game using the pad).**

- **Enter** on any pad input while no game window is focused. A focused game that doesn't use
  the pad (a mouse-only game) keeps the desktop out of gamepad mode: pad presses do nothing
  there except View + Menu, which still opens the shell menu over it. The next pad press after
  the game loses focus enters gamepad mode (David, 2026-12-07). A "game window" is one the
  owner check would count (a known game process, `gamepad.games`, or the fullscreen fallback).
- **Leave** on mouse input or a key press outside the shell's own
  text fields (as consoles and Steam's Big Picture do), or when a game starts using the pad.
  Typing on the keyboard into a shell text field (launcher search, Wi-Fi password, games
  filter) keeps gamepad mode: there is no on-screen keyboard (David, 2026-12-07).
- The whole shell switches: bar, launcher, quick panel, notifications, media, session menu and
  the settings pages that matter switch to **simplified pad layouts**: bigger targets, one
  column, focus always visible, button glyph hints (A select, B back, LB/RB tabs, Y search) in
  the corner. Drag, hover and right-click-only things are hidden or get a button.
- **New overlays only for this mode**: a controller home (games, recent apps, quick toggles,
  battery of each pad) and a pad picker for windows (Alt+Tab-like, drawn by hecate).
- **Game art on the controller home** (David, 2026-12-07): the "continue" row and the games page
  show cover art. Steam's comes from `~/.local/share/Steam/appcache/librarycache/<appid>/`
  (600x900 cover, wide hero, logo), the game list and last played time from
  `steamapps/appmanifest_<appid>.acf` and `userdata/<id>/config/localconfig.vdf`, and A launches
  with `steam steam://rungameid/<appid>`. Only
  the **focused** cover keeps its own colours; every other cover is dithered to the haiiro
  palette (ordered Bayer), and the focused game's wide hero art fills the band above the row.
  Interactive mockup with placeholder games: the "controller home, interactive" board.
- The pad drives focus in the kit: D-pad and left stick move focus, A activates, B goes back,
  triggers move sliders, right stick scrolls. This is one input layer in the kit, so every
  panel gets it, and each panel says only which parts it shows in pad layout.
- **The shell button is View + Menu pressed together** (David, 2026-12-07, instead of the
  Guide/Xbox button, which stays Steam's). Tap both = controller home (over a game: the shell
  menu); hold both = the square menu. View and Menu pressed alone keep their usual meanings
  (in gamepad mode Menu is the panel's options), so games still get their pause button.
- **Square menu** (David, 2026-12-07; the radial menu, made square for haiiro): hold View + Menu
  and a 3x3 grid appears in the middle of the screen; a stick or the D-pad points at one of eight
  cells, releasing the buttons opens it, the centre cancels. Cells are set in Settings › gamepad
  (any panel or action).
- When a game starts using the pad the shell leaves gamepad mode and drops any pad overlay.

**Shell actions (always, games included).** A small, remappable set over a game, as asked on
2026-12-04:

- A `gamepad.binds` table in the shell config maps the shell button and chords to actions, e.g.
  `"View+Menu" = "menu"`, `"View+Menu+RB" = "screenshot"`, `"View+Menu+Up" = "volume +5"`; every
  action is a shell IPC call or a `hecate msg action` that keybinds already use (volume, media,
  screenshot, recording, Game Mode, mic mute, session menu). Settings has a page to remap by
  pressing the buttons; the HM module can set the same table in Nix.
- Over a game, View + Menu opens only the small **shell menu** with the actions you picked.
  While it's open the shell takes the pad with `EVIOCGRAB`, so the game sees no presses, and
  gives it back on close.
- **What the game still sees**: the shell can only grab the pad once it knows both buttons are
  down, so the game gets the View and Menu presses that start the chord (and the third button
  of a chord like View+Menu+RB). Pressing both at once means nothing in almost every game, but
  a game that reacts to Menu alone may open its pause menu under ours; the shell waits up to
  100 ms for the second button before letting a lone press count. G0 checks this on David's
  games.
- The Guide (Xbox) button is left to Steam. `gamepad.button = "guide"` switches the shell to
  Guide instead, for machines without Steam.

**Drawing.** Pad overlays are layer surfaces on the `overlay` layer with exclusive keyboard
focus, opened and closed with hecate's pixelate motion. Over a fullscreen game this stops direct
scanout while the menu is open, as any overlay does.

**Design.** Gamepad mode is a second layout for most of the shell, so the haiiro design system
gets a "pad" board set (simplified panels, controller home, glyph hints,
controller menu) before anything is built: task N20. First mockups (2026-12-07), six boards in
the "Gamepad mode" row of the haiiro shell mockups canvas:
https://claude.ai/artifact/JhLjPHf6N7PTanp8mfus2t (controller home, square menu, quick panel, launcher (its on-screen
keyboard since dropped), session menu and notifications, entering the mode and the window picker,
the shell menu over a game (drawn as the Guide menu; View + Menu opens it), the gamepad bar, and a 16x16 pixel icon set for gamepad mode).
The pad bar is 64px with icons: where you are (crumb) on the left, the clock in the middle
(notifications replace it for 4 s), status icons and each pad's battery on the right;
workspaces, window title, tray and layout are dropped. Pad icons (v2, 2026-12-07) are 24x24: outlines from
pixelarticons (MIT, Gerrit Halfmann; keep its notice) plus a haiiro dithered shade in one accent
ink, shown only at 24, 48 or 72 px; the kit ships them as bitmaps generated from
[`native-shell/mockup-src/icons.py`](native-shell/mockup-src/icons.py).

### Controller parts in detail (2026-12-07)

This turns the mockups into the parts to build. Everything here is in the shell (and two small
pieces in hecate), and none of it depends on gpui or iced: the kit gets one pad layer, and the
panels reuse their own code with a pad layout.

**1. Pad service** (`src/services/gamepad/pads.rs`). One thread runs `gilrs` and publishes pad
events on the shell's event bus. For each pad it keeps: kind (360 or One, from the USB/BT ids),
connection (wired, Bluetooth, wireless adapter), player number, battery (UPower's gaming-input
devices, which `xpadneo` and `xpad` feed; a wired 360 has none and shows "wired"), and the
device nodes it owns (event, js, hidraw, from udev). It also sets the 360's ring LED to the
player number (the `xpad` LED class) and plays a short rumble as confirmation when a held A
finishes (reboot, quit game). Hotplug comes from gilrs.

**2. Who holds the pad** (`src/services/gamepad/owner.rs`). The detection described above, as one
function with one answer: `Free`, `Game { pid, app_id }` or `Fullscreen { window }` (the
fallback). Details settled now:

- Steam's virtual pad is a uinput device with Valve's vendor id (28de, product 11ff), made only
  for some games; the check takes any holder of a pad node (see the rules above) except the Steam
  client, and for Proton that holder is `winedevice.exe`. G0 measured this on David's PC.
- The scan reads `/proc/<pid>/fd` of the user's processes only, about a few hundred symlinks,
  every 3 s while a pad is connected and right away on a pad hotplug or a focus change. That is
  a millisecond of work; no scan runs with no pad connected.
- A process counts only while one of its windows is focused (hecate's window list maps pid to
  window; a gamescope window is matched through the process tree), so a game left in the background doesn't block the desktop.
- `gamepad.ignore` and `gamepad.games` (config) override the answer, as above.

**3. Mode switch** (`src/services/gamepad/mode.rs`). Three states, one place that decides them:

| From | Event | To |
| --- | --- | --- |
| desktop | pad button or stick past the dead zone, owner is `Free` | pad mode |
| pad mode | pointer motion over 8 px, touch, scroll | desktop |
| pad mode | key press while no shell text field has focus | desktop |
| pad mode | key press into a focused shell text field | stays in pad mode |
| pad mode or desktop | owner becomes `Game` or `Fullscreen` | game (no pad mode; shell actions only) |
| game | owner becomes `Free` | desktop (the next pad press enters pad mode) |

The shell can't see keyboard or mouse input that goes to other windows, so **hecate sends it**:
a new `input-activity` event on hecate's IPC (`keyboard`, `pointer` or `touch`, at most one per
100 ms, no key codes). hecate also hides the pointer while pad mode is on and shows it again on
the first motion. Both are small compositor changes (task G2). Entering pad mode opens the
controller home only when nothing else of the shell is open; otherwise the open panel switches
to its pad layout in place.

**4. Pad layer in the kit** (`crates/haiiro-*/src/pad/`). What every panel gets for free:

- Focus moves by direction (nearest element in that direction, then the next row), never by
  tab order. D-pad and left stick: 350 ms repeat delay, then every 90 ms; stick dead zone 0.35.
  Right stick scrolls, LT/RT step sliders by 5%, LB/RB switch tabs.
- Focus is the rose frame with `»` (pad.css's `.tile.focus`), always visible in pad mode.
- A select, B back (closes the panel at the top level), Y the panel's search or details, X the
  panel's second action, Menu the panel's options. A panel declares which of these it uses and
  the hint line is built from that, never written by hand.
- Glyph hints use the controller glyphs from the mockups ([`mockup-src/controller.py`](native-shell/mockup-src/controller.py)), drawn for
  the **pad in use**: a 360 has Back/Start where a One has View/Menu, so the kit needs 360
  versions of those two glyphs (the View+Menu pair gets its own combined glyph for hints; the Guide glyph stays our ring
  and diamond, no Xbox logo, used only when `gamepad.button = "guide"`).
- Pad icons ship as 24x24 bitmaps generated from [`mockup-src/icons.py`](native-shell/mockup-src/icons.py), drawn at 24, 48 or 72 px.
- Held-A confirm: a ring of pixels fills over 1 s around the button, then rumble.

**5. Pad layouts of the existing panels.** Not new panels: each panel gets `Layout::Pad` beside its
desktop layout, picked by the mode. From the boards: bar (64 px, crumb, clock, status, pad
batteries), quick panel (one column of big toggles and sliders), launcher (search typed on the
keyboard, results as 64 px rows), notifications (list with A to open, X to dismiss),
media, session menu (held A for reboot and shut down), window picker. Settings, widgets, region
tools and the Claude panels have no pad layout: in pad mode the home doesn't offer them.

**6. Controller home and the games library** (`src/services/games/`, `src/panels/gamepad/home`).

- *Sources*, behind one `GameSource` trait, each optional and found at runtime:
  - **Steam**: library folders from `steamapps/libraryfolders.vdf`, installed games from each
    folder's `appmanifest_<appid>.acf` (name, size, install state), last played and play time
    from `userdata/<id>/config/localconfig.vdf`, non-Steam shortcuts from `shortcuts.vdf`
    (binary VDF). Art from `appcache/librarycache/<appid>/` (cover 600x900, hero, logo); Steam
    changed that folder's layout in 2024, so G4 reads whatever names it finds and falls back to
    the header image, then to a generated tile. Custom art from `userdata/<id>/config/grid/` wins.
  - **Desktop entries** in the `Game` category, as the catch-all.
- *Launch*: Steam games (and Steam shortcuts) always go through **Steam in gamescope** (part 13,
  David 2026-12-07): `hecate-steam --run <appid>`. Desktop-entry games start as usual. The tile says "starting…" until the owner check sees the game hold the pad or a new
  window from it appears (60 s timeout, then "didn't start"). A running game shows "resume",
  which focuses its window (and the shell leaves pad mode as soon as the game holds the pad).
- *Art*: decoded and scaled off the UI thread to the tile size at whole multiples, then cached
  twice in `~/.cache/hecate/pad-art/`: the original and a haiiro version (ordered 4x4 Bayer to
  the Rosé Pine palette, the same code as N6a's image helpers and the wallpaper picker). **Only
  the focused tile shows the original**; the rest show the dithered copy; the focused game's
  wide hero fills the band above the row. A setting turns the dither off (the board's "all in
  colour"). Cache key is source, id and the art file's mtime; at most the visible tiles plus
  one row each way are in memory.
- *Pages* (LB/RB): home (continue row of the six most recent, quick toggles, now playing,
  controllers), games (the whole library, rows of six, filter by source, X sorts), apps
  (pad launcher), toggles (pad quick panel), media.

**7. The shell button and the square menu** (`src/panels/gamepad/{button,square}`). View and
Menu within 100 ms of each other count as the shell button. Released within 250 ms: controller
home (in a game: the shell menu). Held 250 ms: the 3x3 grid opens in the middle of the focused
output; a stick or the D-pad points at one of the eight outer cells, releasing opens it, the
centre cancels. The eight cells are `gamepad.square` in the config (any panel or action),
defaults: home, launcher, quick panel, notifications, media, window picker, screenshot, session.

**8. Over a game: shell menu and chords.** Unchanged from above: `gamepad.binds` maps the shell
button and chords to actions; the shell menu takes the pad with `EVIOCGRAB` while open.
Defaults (David, 2026-12-07), all remappable: the shell menu has screenshot, record a clip,
volume, mic mute, Game Mode, notifications, quit game (hold A) and session; the chords are
View+Menu+RB screenshot, View+Menu+LB record, View+Menu+Up/Down volume, View+Menu+Y mic mute. Guide is
Steam's unless `gamepad.button = "guide"`.

**9. Text input in pad mode: the keyboard, no on-screen keyboard** (David, 2026-12-07). A
shell text field takes focus with A; the user types on the real keyboard, and the shell stays
in pad mode because the keys go to its own surface (the `input-activity` event for keys the
shell itself received is ignored). Enter submits, Escape or B leaves the field; the pad keeps
moving focus once the field is left. A field with focus shows a hint "type on your keyboard".
Text entry in other apps is out of scope.

**10. Settings › gamepad** (a page in N12's settings app; mouse and keyboard, not a pad layout):
on/off, shell button (View+Menu or Guide), binds with remap by pressing, square menu cells, `ignore`/`games` lists,
dither the art or not, stick dead zone, rumble on/off, and a live tester showing each pad's
buttons and which program holds it right now (handy when detection guesses wrong).

**11. Config** (the shell's JSON, one block, all optional; the HM module can set it):

```json
"gamepad": {
  "enable": true,
  "button": "view+menu",
  "binds": { "View+Menu": "menu", "View+Menu+RB": "screenshot", "View+Menu+LB": "record",
             "View+Menu+Up": "volume +5", "View+Menu+Down": "volume -5", "View+Menu+Y": "mic-mute" },
  "menu": ["screenshot", "record", "volume", "mic-mute", "gamemode", "notifications", "quit-game", "session"],
  "square": ["home", "launcher", "quick", "notifications", "media", "windows", "screenshot", "session"],
  "games": ["retroarch"], "ignore": ["antimicrox"],
  "art": { "dither": true },
  "deadzone": 0.35, "rumble": true
}
```

**12. Testing without a person holding a pad.** A uinput virtual 360 pad (045e:028e) and a fake
Steam virtual pad (28de:...) driven by a script; a fake "game" process that opens the pad node
and maps a window; Steam data from a fixture folder (VDF files plus placeholder art like the
mockup's). The VM test drives: enter pad mode, move, open a game, owner switches to `Game`,
shell menu over it, game exits, keyboard press leaves pad mode; and screenshots every pad layout.
Budgets: pad press to frame ≤ 50 ms; owner scan ≤ 5 ms; home opens ≤ 150 ms with art cached.

**13. Steam in gamescope, as one small app** (David, 2026-12-07). A desktop entry "Steam
(gamescope)" that runs Steam's big-screen UI fullscreen inside gamescope on the output you're
on. It doesn't need the native shell, so it can ship before any of the waves (G9, G10).

- *What it is*: `hecate-steam`, a short script in hecate's package (with its desktop entry and an
  HM switch, `gaming.steamSession.enable`), launched from the launcher or the controller home.
- *Uses hecate for the details*: `hecate msg focused-window`/`outputs` give the output it should
  open on and its size, refresh, VRR and HDR state; it runs as a transient user unit
  (`systemd-run --user --unit=hecate-steam --collect`), so it has a name, its logs are in the
  journal, and stopping the unit ends gamescope and everything in it; a shipped window rule for
  gamescope's window makes it fullscreen with no border, no open animation, tearing allowed.
- *The command*: `gamescope --backend wayland -f -W <w> -H <h> -r <hz> [--adaptive-sync] -e --
  steam -gamepadui` (`-e` gives Steam its gamescope integration).
- *Steam already running on the desktop*: `steam -gamepadui` would only poke the running Steam,
  which then opens outside gamescope. So the script asks Steam to shut down first
  (`steam -shutdown`, waits for it to exit), or with `--keep` refuses and says why.
- *Always Steam's SteamOS mode* (David, 2026-12-07): Steam starts as `steam -gamepadui -steamos3
  -steampal -steamdeck`, which turns on the Deck-only parts (quick access menu with the
  performance overlay, system settings pages, "Switch to Desktop", OS updates). Those call
  SteamOS helper programs that NixOS doesn't have, so `hecate-steam` puts **shims** first on
  Steam's PATH: `steamos-session-select` ("Switch to Desktop") stops the gamescope session,
  `steamos-update` and `steamos-update-os` report "up to date" and point to the CakeOS updater
  (G9 checks the exit codes Steam expects), and the polkit helpers it calls (`steamos-polkit-
  helpers/*`: timezone, hostname, format SD card, ...) do the safe ones and refuse the rest.
  Steam calls those polkit helpers by absolute path (`/usr/bin/steamos-polkit-helpers/...`,
  G9's PC run), so they are also put inside Steam's FHS sandbox through
  `programs.steam.extraPackages` (David, 2026-12-09); `jupiter-biosupdate` and
  `jupiter-dock-updater` report "no update" (exit 0) there instead of refusing.
  Jovian-NixOS is not used: it is a whole login session that also changes system settings and
  pins its own Steam. G9 tries every Deck-only menu on David's PC and lists what works.
- *Decky Loader* (David asked, 2026-12-07): possible. Decky is a root service (PluginLoader) that
  injects its menu into Steam's UI through Steam's CEF remote debugging, which Steam turns on
  when `~/.local/share/Steam/.cef-enable-remote-debugging` exists. Its installer script doesn't
  work on NixOS (it writes units into /etc and downloads a binary), so it comes as a NixOS
  option, `programs.hecate.gaming.decky.enable`, using Jovian's `decky-loader` package (just the
  package, not Jovian's modules), with plugins kept in `/var/lib/decky-loader`. CakeOS turns it on by default on the hecate
  desktop with the gaming group, plugins running as the primary user (David, 2026-12-10, after
  G11's PC run). Plugins that are
  only UI and CSS (themes, SteamGridDB art, ProtonDB badges) should work; plugins with native
  backends or Deck hardware controls (TDP, fan, battery) may not. Two costs to accept: plugins
  run with root's power, and the debugging port lets any local program drive Steam's UI.
- *Mouse: captured, not locked*: no `--force-grab-cursor`. Inside gamescope the mouse works
  normally, and because Steam's UI shows its cursor, gamescope doesn't lock the pointer: it moves
  out of the window and onto another output freely. gamescope locks the pointer only while a
  game inside hides its cursor (mouse-look). For that case hecate gets a window rule field,
  `pointer_lock = "allow" | "deny"`, and a bind (default Mod+Escape) that releases an active
  lock until you click back in. The shipped rule keeps `allow`, so mouse-look works (David,
  2026-12-07).
- *Games started from the controller home* (David, 2026-12-07) always run in this session's
  Steam, via `hecate-steam --run <appid>`:
  - gamescope session already up: hand the game to its Steam (`steam steam://rungameid/<appid>`
    reaches the running Steam, which is the one inside gamescope) and focus its window;
  - desktop Steam running: shut it down (`steam -shutdown`, wait for it to exit), then start the
    session with `steam -gamepadui steam://rungameid/<appid>`;
  - nothing running: start the session with the game.
  - A game already running in **desktop** Steam is never killed for this: the home shows it as
    "running" and A resumes it where it is.
- *With the gamepad parts*: Steam inside gamescope holds the pads, so the owner check reports a
  game and the shell stays out of gamepad mode; the controller home gets a "Steam (gamescope)"
  tile, and it can be a square menu cell.

## Migration order

Leaves first, where the gain is visible and the risk is small; the security-sensitive parts
(lock, greeter) late; QML deleted last.

1. **OSD, notification popups, bar.** Shown all the time, simple input, exercise layer shell on
   every output, D-Bus services, and the IPC.
2. **Launcher, Alt+Tab (into hecate), session screen, polkit dialog, share picker, region
   selector.** Text input, IME, focus grabs.
3. **Quick panel/sidebar, media and equalizer, notifications list, updater.**
4. **Desktop widgets** (free and windowed), **Claude panels**, **settings app.** The largest
   part (about 14,000 lines of QML).
5. **Lock screen, idle, and the hecate-greetd greeter.** PAM and ext-session-lock; tested hardest.
6. **Remove Quickshell**, end4-pC's leftovers, the Qt modules and Python packages only it used.
   Optionally the CakeOS GUI installer, reusing what the Attic setup app proved (gpui in cage).

**The final merge, into the default branches (N18 #4)**: cakeos and hecate-greetd follow
`github:Kex1016/hecate` (master) and cakeos follows `github:Kex1016/hecate-greetd` (main); only
their locks point at `feat/native-shell`. cakeos's `flake-update` relocks to those default
branches on its next run, so merging in any other order leaves CakeOS on the QML hecate (no
`hecate-shell-native`) and stalls every lock update, nixpkgs included. So, with David's go:
(1) hecate `feat/native-shell` into `master`; (2) hecate-greetd `feat/native-shell` into `main`,
relocked to that hecate master; (3) cakeos `feat/native-shell` into `main`, relocked to both. Each
step's CI is green before the next.

## Tasks

Same way of working as the Attic plan: a central branch `feat/native-shell` in hecate (and in
hecate-greetd and cakeos when a wave touches them), task branches `native/<short-description>`,
merged with `--no-ff` a wave at a time after `nix flake check` passes; each task edits only the
paths it owns; every UI task ships screenshots. Progress lives in git, in this repo:
each task's hand-back is `docs/plans/native-shell/handbacks/<task-id>.md` (from the template
there), its row in `docs/plans/native-shell/README.md` is updated when it starts, hands back and
merges, and David's decisions go into `docs/plans/native-shell/decisions.md` the day they are
made. Screenshots are not committed (they would grow every clone); they go to the project
files under `native-shell/<task-id>/` and the hand-back lists them. Agent type is general-purpose throughout.

**Reviews** (R0 to R4, RG1, RG2, N18): each is a fresh agent that wrote none of the code it
reads, changes nothing, and writes `docs/plans/native-shell/reviews/<review-id>.md` with findings marked
blocking or not. A wave merges into `feat/native-shell` only when its review has no open
blocking finding; fixes go back to the task that owns the path, and the review re-checks just
those. David gets a short summary of each review.

| ID | Task | Owns | Needs | Model | Effort | Why this model |
| --- | --- | --- | --- | --- | --- | --- |
| **Wave 0** | | | | | | |
| N0 | **Baseline of today's shell**: cold start to bar shown, RSS and CPU at idle and after an hour, launcher open and typing latency, closure size; in headless hecate on lavapipe, plus a short script David can run on his PC for real-GPU numbers | `docs/plans/native-shell/` (results) | — | Sonnet | high | Measuring with A0's harness; no design calls |
| N1 | **Two-toolkit spike on hecate**: a bar on two outputs, a launcher with text input and IME (fcitx5), a popup menu, a lock surface, idle check; in gpui (with the smallest patches for popups and session lock) and in iced + `iced_layershell`/`iced_sessionlock`. Measured against N1's bar below; reports patch size for gpui | `spike/native-shell/` (deleted after) | — | Opus | high | Unknowns across toolkits and protocols |
| R0 | **Review of the spike**: re-run N1's measurements from its scripts, check the numbers and the gpui patch size, list what the report leaves out; David decides with both in hand | none | N0, N1 | Opus | high | Independent check before the biggest choice |
| **Decision**: David picks the toolkit from N0 + N1 | | | | | | |
| **Wave 1** | | | | | | |
| N2 | **Kit**: move `haiiro-gpui` to hecate (or, if iced wins, write `haiiro-iced` from it with the same parts), add Slider, TextArea, DataTable, OSD, notification card, bar parts, the shell widgets from the design system, the staggered pixelate; gallery + screenshots against the design system | `crates/haiiro-gpui` | N1 | **Fable** | high | Visual fidelity to the design system; the one Fable task |
| N3 | **Shell core**: process, surfaces per output, config (same JSON, serde schema), `hecate-ipc` client, shell IPC with the old target names, the per-panel native switch on both sides | `crates/hecate-shell/src/{core,ipc,config}` | N1 | Opus | high | The skeleton everything hangs on |
| N4 | **Services I**: notifications server, MPRIS, UPower, tray, BlueZ, NetworkManager, audio, brightness, idle, polkit agent | `crates/hecate-shell/src/services/` | N3 skeleton | Opus | high | Many D-Bus protocols, edge cases |
| N5 | **Nix + CI**: crane split, package, HM/NixOS module switches, layer rules for the new namespaces, hecate CI, build time report | `nix/`, `flake.nix`, `.github/` | N3 | Sonnet | high | Plumbing with care |
| R1 | **Wave 1 review**: kit screenshots against the design system boards (spacing, inks, fonts, focus), core and IPC (old target names still answer), config schema compatible with today's JSON, CI build time | none | N2 to N5 | Opus | high | Everything later builds on this wave |
| **Wave 2** | | | | | | |
| N6a | Image helpers to Rust (thumbnails, region finding, text colour), dropping numpy and opencv | `src/services/images` | N3 | Sonnet | medium | Small, well-specified ports |
| N6 | Bar, OSD, notification popups | `src/panels/{bar,osd,notify}` | N2, N4 | Opus | medium | Assembly on the kit |
| N7 | Launcher, session screen, polkit dialog, share picker, region selector | `src/panels/{launcher,session,polkit,share,region}` | N2, N4 | Opus | high | Text input, focus, IME |
| N8 | **Alt+Tab in hecate** (compositor-side, like the overview) | `crates/hecate/src/alttab/` | — | Opus | high | Compositor rendering |
| R2 | **Wave 2 review**: each new panel next to its QML original (screenshots, binds, IPC calls, IME), the per-panel switch both ways, Alt+Tab compositor code (damage, scanout, no frame-time regressions in `msg frames`) | none | N6 to N8 | Opus | high | First user-visible panels |
| **Wave 3** | | | | | | |
| N9 | Quick panel, media, equalizer, notifications list, updater | `src/panels/{quick,media,eq,updater}` | N6 | Sonnet | high | Repeats Wave 2's patterns |
| N10 | Desktop widgets, free and windowed, drag, per-monitor lock | `src/panels/widgets` | N6 | Opus | high | Largest surface, layout rules |
| N11 | Claude panels and services (Python bridge kept); the Claude and Apple desktop widgets (AirPods, iCloud Drive, Lyrics, Up next) and the Apple services they need, added to N10's `background` panel | `src/panels/claude`, `src/services/claude`, `src/services/apple`, new arms in `src/panels/widgets/views.rs` + `PORTED` | N6, N10 | Sonnet | high | Clear existing behaviour to port |
| N12 | Settings app | `src/panels/settings` | N6 | Sonnet | high | Many pages, mostly forms |
| R3 | **Wave 3 review**: parity of the remaining panels, an hour-long run for memory growth and steady redraws against N0, settings pages write the same config keys as before | none | N9 to N12 | Sonnet | high | Mostly parity checks with a clear list |
| **Wave 4** | | | | | | |
| N13 | Lock screen + PAM + idle lock | `src/panels/lock` | N7 | Opus | high | Security-sensitive |
| N14 | hecate-greetd greeter on the native lock screen | hecate-greetd | N13 | Opus | high | Login handover pitfalls (see greetd notes) |
| R4 | **Security review, lock and login**: PAM conversation, lock on every output and after an output unplug, a crashed lock stays locked, greetd handover, polkit dialog cannot be spoofed by another layer surface; tries to break each one | none | N13, N14 (and N7's polkit dialog) | Opus | xhigh | Security-sensitive; must pass before Wave 5 |
| **Wave 5** | | | | | | |
| N15 | Remove Quickshell, end4-pC, unused Qt modules and Python packages | `shell/`, `nix/shell-package.nix` | all | Sonnet | medium | Deletion with checks |
| N16 | End-to-end VM test in hecate: every panel screenshotted, perf vs N0 | `nix/tests/` | all | Opus | high | Integration |
| N17 | Docs: `docs/shell.md`, cakeos CLAUDE.md | docs | all | Haiku | low | Text only |
| N22 | **Port the QML leftovers N15 found** (David, 2026-12-09): wallpaper selector (picking, random, dithered previews, its binds and IPC), screen translator, the launcher's Apple cards and Contacts search, iCloud Photos (album rotation, Photos widget), Cider library, the `airpods`/`icloudDrive`/`cliphistService`/`cider`/`icloudPhotos`/`wallpapers` IPC targets, and greeter sync (`hecate-greetd sync`, `greeter.share`); plus N16's shell bugs: blob desk draws no widgets (N10), focus race in the Claude ask and polkit fields (N11, N7) | `src/panels/wallpapers`, `src/services/{wallpapers,greeter_sync,photos}`, new arms in launcher, widgets, `ipc/targets.rs`, plus the N16 bug lines | N15, N16 | Opus | high | Ports across several panels, one touches the login handover |
| R5 | **Review of N22 and Wave 5**: each port next to its QML original (from `ec979dc`), greeter sync writes only what hecate-greetd reads, nothing of the QML shell left, the VM test passes on the merged tree | none | N15, N16, N17, N22 | Opus | high | New code after the parity reviews |
| **Gamepad** (after Wave 3; G0 runs with Wave 0) | | | | | | |
| G0 | **Who holds the pad, on David's PC**: a script David runs that lists every pad node, its ids and the processes holding it, while he plays a Steam game, a Proton game, a non-Steam SDL game and a browser game; report confirms or corrects part 2 | `docs/plans/native-shell/` (script and results) | — | Sonnet | medium | A script and a short report |
| G1 | **Pad service, owner check, mode switch** (parts 1 to 3), with the uinput test pads and fake games | `src/services/gamepad` | N3, N4, G0 | Opus | high | Input ownership between shell, games and Steam; rules per G0's results: `BTN_GAMEPAD` nodes, any holder but the Steam client, `winedevice.exe` for Proton, gamescope by process tree, Big Picture by command line, browsers ignored |
| G2 | **hecate side**: `input-activity` IPC event, hide the pointer in pad mode | `crates/hecate/src/ipc`, pointer code | — | Opus | medium | Small compositor change, must not leak keys |
| G3 | **Kit pad layer** (part 4): directional focus, repeat, hints from declared actions, glyphs for 360 and One, pad icons as bitmaps, held-A ring; gallery page + screenshots | `crates/haiiro-*/src/pad` | N2, N20 | Opus | high | Shared by every panel; visual fidelity |
| G4 | **Games library and art** (part 6 sources and art cache): Steam VDF and binary VDF, desktop entries; dither pipeline shared with N6a; fixture-based tests | `src/services/games` | N3, N6a | Sonnet | high | Well-specified parsing |
| G5 | **Controller home, games page, launch flow, square menu** (parts 6 and 7) | `src/panels/gamepad/{home,square}` | G1, G3, G4 | Opus | medium | Assembly on the kit, timing of launch states |
| G6 | **Pad layouts of the panels** (part 5) and keyboard typing in pad mode (part 9) | `src/panels/*/pad.rs` | G3, N6, N7, N9 | Sonnet | high | Repeats one pattern across panels |
| G7 | **Over a game**: shell button timing, binds, chords, shell menu with `EVIOCGRAB`, the `gamepad.button` setting, the settings page (part 10) | `src/panels/gamepad/menu`, settings page | G1, G3, N12 | Opus | high | Grab and release must never strand a pad |
| RG1 | **Gamepad input review**: `EVIOCGRAB` is always released (shell crash, pad unplug, game exit), the `input-activity` event never carries key codes, owner check against G0's real data (false "game" and false "free"), the 100 ms View+Menu wait doesn't eat lone presses | none | G1, G2, G7 | Opus | high | Input ownership bugs strand pads or leak keys |
| G8 | **Gamepad VM test and budgets** (part 12) | `nix/tests/gamepad*` | G1 to G7 | Opus | high | Integration |
| G9 | **Steam in gamescope** (part 13): `hecate-steam` script with `--run <appid>`, always SteamOS mode with the shims, desktop entry, HM switch, window rule, shutting down a running desktop Steam first, handing games to the session's Steam; VM test with a stub `steam` and gamescope's headless backend. Can ship any time, before the waves | `nix/steam-session/`, `nix/hm-module.nix` | — (G10 for the lock release) | Sonnet | medium | A script and Nix plumbing |
| G10 | **hecate pointer-lock rule**: `pointer_lock = "allow" \| "deny"` window rule field and a bind that releases an active lock until the next click in the window; shown in `msg gaming` and `msg rules` | `crates/hecate/src/{config,handlers,input}` | — | Opus | medium | Input code in the compositor |
| G11 | **Decky Loader** (part 13): `programs.hecate.gaming.decky.enable`, Jovian's package pinned, the CEF debugging file, the service and its state dir; try a UI-only plugin and one with a backend on David's PC | `nix/nixos-module.nix`, `nix/decky/` | G9 | Sonnet | medium | Packaging and a service |
| RG2 | **Steam and Decky review**: what each SteamOS shim really does (nothing destructive, refuses what it should), closing desktop Steam never kills a running game, Decky service hardening (its user, state dir permissions, what reaches the CEF port), the pointer-lock release bind | none | G9 to G11 | Opus | high | Root plugins and shims that act for Steam |
| N21 | **CakeOS GUI installer** in the native kit, in cage, like the Attic setup app; the TUI stays as the fallback | cakeos `systems/installer/gui*` | N2 | Opus | high | Same pattern as A6, offline ISO |
| N20 | **Pad designs** in the haiiro design system. Done as mockups: home (static and interactive), quick panel, launcher (its on-screen keyboard is dropped), session and notifications, entering the mode and window picker, shell menu over a game (drawn as the Guide menu), square menu, bar, icons, controller glyphs. Still to draw: games page, settings › gamepad page with the live tester, 360 Back/Start glyphs, the View+Menu glyph (and redraw the hints that show Guide), held-A ring, "didn't start" and empty-library states; then move the approved parts into the design system | design system artifact | — | Opus | high | Design work in the existing system; screenshots for David |
| N18 | **Final review**: fresh agent, everything merged against this plan (what was built, dropped, or changed and why), open findings from R0 to RG2, CakeOS still evaluates for every preset | none | all | Opus | xhigh | Independent read |

Fable is used once (N2). Haiku only for docs (N17).

### N1's bar (agreed by David, 2026-12-07)

On headless hecate with lavapipe at 1920x1080, release build; David's PC numbers from N0's
script where we have them.

| Measure | Pass | Fail |
| --- | --- | --- |
| Start to bar drawn on every output | ≤ 0.5 s, and faster than N0 | slower than N0 |
| Launcher: key to frame | ≤ 16 ms | > 33 ms |
| Idle (nothing changing) | 0 redraws | any steady redraw |
| RSS, bar + launcher | ≤ 150 MB, and below N0 | above N0 |
| IME | fcitx5 commits CJK text into the launcher | doesn't |
| Lock surface | locks both outputs, survives an output unplug | either fails |
| gpui patches needed | ≤ ~500 lines, upstreamable | a fork we'd carry forever |

## Risks

- **Size.** It is the biggest single change the shell has seen; a half-migrated shell is worse
  than either end. The per-panel switch keeps every intermediate state usable.
- **gpui churn.** Zed changes gpui freely; our patch (the lock) would have to be rebased on every
  pin bump. Mitigation: upstream them, keep them small, or choose iced at the decision.
- **Accessibility** stays poor with gpui or iced. It is poor today too (no labels), so this is
  not a regression in practice, but it closes the easy path Qt would have offered.
- **Build cost** goes up in CI (about 8 to 10 minutes per rustc bump), even though machines only
  download.
- **Behaviour drift.** 150 shell-outs encode many small behaviours; porting each to a crate will
  change some of them. N16 compares screenshots and N0's numbers.

## Open questions for David

All answered 2026-12-07 (see Decided). None open.

## Checklist

- [x] David decides whether to go ahead (2026-12-07)
- [x] N0 baseline
- [x] N1 two-toolkit spike, toolkit chosen
- [x] N2 kit in hecate
- [x] N3 shell core
- [x] N4 services
- [x] N5 Nix + CI
- [x] N6 bar, OSD, notification popups
- [x] N7 launcher, session, polkit, share picker, region selector
- [x] N8 Alt+Tab in hecate
- [x] N9 quick panel, media, equalizer, notifications, updater
- [x] N10 desktop widgets
- [x] N11 Claude
- [x] N12 settings
- [x] N13 lock screen
- [x] N14 greeter
- [x] N15 Quickshell removed
- [x] N16 end-to-end test
- [x] N17 docs
- [x] N22 QML leftovers ported
- [x] R5 Wave 5 review
- [x] R0 spike review
- [x] R1 Wave 1 review
- [x] R2 Wave 2 review
- [x] R3 Wave 3 review
- [x] R4 lock and login security review
- [x] RG1 gamepad input review
- [x] RG2 Steam and Decky review
- [x] N18 final review
- [x] N6a image helpers in Rust
- [x] G0 pad holders measured on David's PC
- [x] G1 pad service, owner check, mode switch
- [x] G2 hecate input-activity event and pointer hiding
- [x] G3 kit pad layer
- [x] G4 games library and art
- [x] G5 controller home, games page, square menu
- [x] G6 pad layouts and keyboard typing in pad mode
- [x] G7 shell button, shell menu, binds, settings page
- [x] G8 gamepad VM test
- [x] G9 Steam in gamescope
- [x] G10 hecate pointer-lock rule and release bind
- [x] G11 Decky Loader
- [x] N20 pad designs
- [x] N21 GUI installer
