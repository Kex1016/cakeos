# Portal and system services: decisions

David's decisions, newest last. Add an entry the day a decision is made, and change the plan in
the same commit when it moves the plan.

## 2026-12-11

- Asked for a plan (not code): a hecate portal backend (file picker, screen cast, screenshot,
  open URI, settings, inhibit, global shortcuts and more), idle and lock rules, clipboard
  history, auto-mounting removable drives, screen recording, display management, a native file
  manager after yazi, and "the screencast program".
- Carried over from the native shell: iced + haiiro-iced, the haiiro design system, no QML, Rust
  in hecate's workspace.
- Added four native iced apps to this plan (part 10, tasks V0-V2, M1-M2, W1-W2, E1, X4): a text
  editor with the file manager's keys, a btop-like process monitor with a Game Mode view, a
  network and Bluetooth manager usable from the pad, and an image and media viewer sharing
  preview code with the file manager.
- The viewer may use libmpv ("Image viewer can use mpv after all"), but "should not draw
  everything with mpv": stills are drawn natively in iced; libmpv draws video, audio, animated
  and HDR images, and formats the native decoder can't read.
- The viewer and the text editor are embeddable widgets (E1, V2) with apps around them (E2,
  V3), so the file manager previews images and media with the viewer and text with the editor
  (read-only, open question 19). The editor has syntax highlighting.
- The embedded editor in the file manager's preview is read-only (open question 19).
- The file manager replaces Dolphin for David, so it must be polished, but it is not a Dolphin
  clone: it feels like yazi. Part 8 was rewritten around that: yazi decides the feel, Dolphin's
  capabilities are the checklist (a parity table), and F1/F2 were split into F1a/F1b/F2a/F2b with
  a Dolphin-replacement review (XF) and a trial on David's PC (H1) before it becomes the default.

## 2026-12-12

- Names: the portal backend is **Crossroads**, the capture library and capture panel **Lens**,
  the screen recorder **Memento**, display management **Orrery**, the file manager **Satchel**,
  the text editor **Scribe**, the image and media viewer **Scry**, the network and Bluetooth pages
  **Ley**. Crates are `hecate-<name>`; the old names are mapped in the plan's Names table. The
  process monitor (Familiar and Cauldron turned down) and the clipboard history are not named yet
  (open question 13).
- The last two names: the process monitor is **Wisp** (`hecate-wisp`, was `hecate-top`) and the
  clipboard history is **Reliquary** (panel `panels/reliquary`). Open question 13 is closed.
- Answers to the open questions:
  - (1) "The screencast program" is (a), the capture control panel (Lens): no streaming, no TV
    casting.
  - (2) Dolphin stays installed for now, after Satchel becomes the default.
  - (3) yazi Lua plugins: a later task (L1); leave a stub ready in F1b.
  - (5) Game Mode holds lock and screen off; audio alone doesn't hold idle; a screen cast or
    recording keeps the screen on and must not lock.
  - (6) Reliquary keeps images and starts empty (no cliphist import).
  - (7) Drives mount automatically, with a toast that says what to open.
  - (8) Memento: AV1 is a setting; the replay buffer's length is adjustable.
  - (9) Orrery: the Nix values are only defaults; mirroring is needed (new task P1c in hecate).
  - (11) haiiro is dark only.
  - (12) Portal requests that need the shell are refused when it isn't running (no GTK fallback).
  - (14) Scribe is modal by default, nvim stays the default editor, save as root through polkit
    stays. `$EDITOR` is `nano` today (Home Manager session variables don't reach nushell): new
    cakeos task T4.
  - (15) Wisp may kill and renice other users' and root's processes through polkit.
  - (16) Ley: settings pages reusing the shell's services ("reuse as much as possible" goes for
    every app); VPNs: Tailscale (David uses it), WireGuard, OpenVPN; no hotspot.
  - (17) Scry becomes the default for images, video and audio; Gwenview and mpv stay installed;
    rotations are written only on request.
  - (18) Pad text entry: our own keyboard on the dual-stick model of the app David uses (each
    stick picks a key in one half of the keyboard, the trigger on that side types it, other
    buttons for layers, backspace, enter, ...), not Steam's keyboard.
  - (20) No split view: tabs do it.
  - (21) Satchel gets admin operations through a polkit helper that asks for the password.
  - (23) No terminal panel: "terminal here" with the default terminal.
  - Still open (David asked for explanations): (4) the DnD route, (10) RemoteDesktop /
    InputCapture, (22) KDE service menus; and (15b) what Wisp's Game Mode view would look like.
- The last answers:
  - (4) DnD route: wait for F0. David asked whether libcosmic's iced could be used for
    everything instead of a second copy for Satchel; F0 now also reports what moving the kit,
    the shell and every app to the fork would cost, so he can choose one iced or two.
  - (10) RemoteDesktop / InputCapture (P5): dropped from this plan; the planned Sunshine update
    to the desktop already covers it.
  - (15b) Wisp's Game Mode view: approved as a compact overlay over the game (CPU and GPU load,
    temperatures, RAM, frame rate when available, the top few processes), pad-usable, off by
    default.
  - (22) KDE service menus are not read: Satchel's context-menu entries are its own builtins in
    its code, and Satchel moves away from external apps inside the file manager in favour of
    builtins. Satchel also gets a builtin archive explorer like yazi's (browse, extract, create),
    with no Ark: new task F1c.
- P5 checked against the Sunshine / wake-on-LAN work at David's request, and **restored**: that
  work streams to Moonlight with Sunshine capturing through wlr-screencopy and injecting input
  through its own uinput devices (wake-on-LAN plan §8a.9 and §8b.2, cakeos PR #16, hecate PR #15);
  it has no RemoteDesktop or InputCapture portal, no EIS, no shared clipboard and no consent
  dialog. So RustDesk, KDE Connect input, RDP servers and Deskflow / Input Leap would still not
  work on hecate. P5 is back in Wave 3, scoped to those, and leaves Sunshine's path alone.
- (18b) The pad keyboard follows the twin-stick keyboard of CakeTV, David's own browser (source
  uploaded, reference copy in project files `hecate-portal/osk-reference/`; no licence file, so
  only the design and mapping are taken and the kit's keyboard is written anew): two 4×5 halves,
  each stick pointing absolutely at a key, LT/LB and RT/RB/A type, B backspace, X space, Y cycles
  abc → ABC (one-shot) → #+=, Menu enter and close, View close, d-pad caret, auto-open on text
  focus. Part 10c's earlier guessed button table is replaced.
- CakeTV is David's own code: any of it may be used, including porting code (not only the
  design) into the kit's keyboard.

- H0 (David's PC run, 2026-12-12) changed the plan in one place: the idle service also owns `org.freedesktop.ScreenSaver` (and may serve `org.gnome.Mutter.IdleMonitor`), because Steam, SDL games and Zen call them and get `ServiceUnknown` today (part 3, S3). Details in `results/H0.md`.
- **D0's boards are approved** (2026-12-12): the 48 boards in the "Portal and services" rows of
  the canvas are the reference for Waves 1 to 4, and their new parts go into the design system.
  One change came with the approval: the two-stick keyboard **rests on the home row** (`d` and
  `k`), not on `c` and `,` as CakeTV does; the kit's model rounds the 4-row centre down (part
  10c). The two keyboard boards were redrawn. Pad boards for Ley's pages, Orrery, the drives
  list, Lens, the share picker, the portal dialogs and the file chooser were offered and not
  picked: those follow the existing gamepad patterns unless David asks for boards later.
- **Drag and drop route (question 4)** (2026-12-12, after X0): **route (b)**, one iced (stock
  0.14) for the kit, the shell, the installer and every app; no libcosmic fork. Satchel's own
  data-device module sits beside winit on winit's Wayland connection (F2a) and is dropped when
  iced moves to a winit release with `DataTransfer`. X0's review (`reviews/X0.md`, findings 1 to
  4) lists what that module must handle.
- **mpv embedding route** (2026-12-12, after V0's two PC runs and X0): **Wayland subsurface**
  under the iced window, with **mpv's software render as the fallback** without a GPU; dmabuf
  and readback are dropped. On David's RX 7600 the subsurface kept 1,151 resizes and scrolls in
  step with no late frame, played 4K60 HEVC with VA-API with no dropped frame at 11% of a core,
  and never slowed iced (dmabuf held it at 43 fps under resizes). V1 waits at most one output
  frame for a new size (X0 finding 7). Details in `results/V0.md`.
- **Who draws the access and open-with dialogs** (2026-12-12, during P2; a coordinator scoping
  decision, easy to change if David prefers otherwise): no task owned them. **P4** adds them to
  `panels/portal/` beside its other portal dialogs (one dialog shape, one owner). P2 ships the
  portal side and the shell call contract (`portal ask/update/close`, documented in hecate's
  `crates/hecate-crossroads/src/shell.rs`), and `hecate-portals.conf` keeps AppChooser and
  Access on GTK until P4's dialogs land, so no state in between loses a working portal.
- **Tiny-file copy speed** (2026-12-12, X1's open call on F1a): keep the safety. Satchel stages
  every copy as an unnamed temp file and links it in when done, so a file is never half-written;
  that costs 4-17% against `cp` on 10k tiny files. David: "I wouldn't care too much about a safety
  feature slowing down a tiny bit." The copy budget stays 5% for large files and is loosened to
  about 20% for many tiny files; XF does not flag it.
- **Scribe's widget draws its own text** (2026-12-12, during E1): not on iced 0.14's
  `text_editor`, as part 10a said, but on its own cell grid like the kit's `TextInput`
  (IBM VGA 8x16, 8px cells, 20px rows). iced's highlighter can only set a text colour and font,
  so the approved boards' block cursor, lit find matches, the gold current match, the love
  line of a failed check and line numbers in step with scrolling can't be drawn on it, and it
  lays out the whole file. The widget keeps the text in a rope and lays out only the visible
  rows. David chose it on the decision card.
- **7z passwords** (2026-12-12, during F1c): libarchive (3.8.9, nixpkgs) can't read an
  encrypted 7z ("The archive header is encrypted, but currently not supported") and has no 7z
  encryption option, so part 8's "encrypted zip and 7z ask for the password" and "a password for
  zip/7z" couldn't be done with it. David chose on the decision card to **add `sevenz-rust2`**
  (pure Rust, Apache-2.0) for 7z with a password: opening one, creating one (AES-256, names
  encrypted too) and changing one in place. libarchive keeps every other format, plain 7z
  included. Zip passwords stay with libarchive (AES-256).

## 2026-12-13

- **The Game Mode overlay is a hecate-shell panel and a pad-menu page, not a `hecate-wisp
  --overlay` process** (M2; chosen by the coordinator while David was away, so he can revisit it
  at review). Part 10b said the overlay is drawn by `hecate-wisp --overlay` on its own layer
  surface. But the shell owns the pad while a game runs (G1's owner check, and the pad menu's
  `EVIOCGRAB`), and a separate process that opened the pad with gilrs would itself be taken for
  a game. So the resting overlay is the shell's `wisp` panel (click-through, no keyboard, a
  corner of the focused output) and the part you use is a page of the pad shell menu, which
  already holds the pad and gives it back. `hecate-wisp --overlay` stays as a command that runs
  `hecate-shell msg wisp toggle`. The model and view are `hecate_wisp::overlay`, which both draw.
  The pad shell menu page was already what the plan's M2 row said; the panel at rest is the
  change.
- Wisp's window has no pad layout (E2's heads-up: nothing routes pad input to a normal app
  window yet). Only the overlay is pad-usable, through the shell.
- **Apps get pad input from the shell** (David, decision card in E2's thread). Until now nothing
  routed the pad to a normal app window: the shell's gamepad service drives only its own panels,
  and an app opening the pads itself (gilrs) would be taken for a game by G1's owner check. In pad
  mode, with an app window focused that asked for pad input, the shell forwards the kit's pad
  commands (`haiiro_iced::pad::Cmd`) to that window's app and keeps its own buttons (Guide, the
  shell menu chords). Apps never open the pad devices. Scribe (E2), Satchel (F2b) and Scry (V3)
  already map those commands; Wisp's window (M2) can add a layout once the route exists. The
  route is new shell and app-side work (task to be added).
- **The pad route carries the right stick and View alone too** (J1; added in the task, then
  confirmed by David on 2026-12-13: "If they are needed, I don't see why we shouldn't keep
  them."). Forwarding only `pad::Cmd`s left two
  boards short: the kit's `Cmd::Scroll` is the right stick's vertical part, and ScryPad pans in
  two directions; SatchelPad has find on View, which the kit gives no command. So the route also
  sends the right stick's position (`stick x y`) and View pressed and let go alone (`view`). View
  + Menu stays the shell's chord, and G7's shell button can't be View alone.
- **Remote input doesn't answer consent dialogs** (David, 2026-12-13, X3 #3, the review's
  recommendation). A RemoteDesktop app's emulated key presses are dropped while a consent
  surface has the keyboard, and so are its clicks and touches that land on one. Consent surfaces
  are the portal asks (and the share picker), Satchel's file chooser, Bluetooth pairing and the
  drives panel (LUKS passphrase). Polkit prompts still take remote keys, because a remote admin
  typing a password is a real use and the password guards it. Pointer motion and scrolling still
  go through, and so does the release chord. A remote person asks the person at the desk to
  answer those dialogs, which is what a consent dialog is for. Built in P5 (hecate 4cc8300).

## 2026-12-15

- Ship the portal work to master/main now. The portal and its apps are on by default, each with
  an option (`cakeos.hecate.portal.{enable,satchel,scry,scribe,wisp}.enable`), but no default
  app moves and the MIME defaults are unchanged (folders still open in yazi, images in Gwenview,
  video and audio in mpv, text in nvim). `cakeos.hecate.portal.defaults.enable` (off) later
  makes Satchel and Scry the defaults; David then drops the old apps himself. T2 changed
  accordingly; H1 no longer gates the merge, only that switch.
- hecate side: `programs.hecate.crossroads.enable` and `wayland.windowManager.hecate.shell.portalServices.enable`
  default to off in hecate (so another user of the flake changes nothing); CakeOS turns them on.
  Reliquary, Lens and Memento always run: they replace cliphist, the capture list and wf-recorder.

## 2026-12-17

- David (notes on Satchel and Scribe): Satchel opens text files in Scribe. Decision 14 stands for
  the rest of the system (xdg-open and `$EDITOR` stay nvim); only Satchel prefers Scribe, and its
  own "always open with" still wins. A plain start of Satchel from the launcher opens a new
  window; a folder or file still opens as a tab of the running one. hecate PR #50.

## 2026-12-20

- A running capture keeps locked screens lit (David, X2 #4, asked again in X9): `Hold::Capture`
  keeps holding `locked_screen_off` as built in S3 (`services/idle/holds.rs`), so a shared or
  recorded screen shows the lock to its viewers instead of going black. That also means a
  program holding a capture session the whole time it is open (OBS with a screen source) keeps
  the monitors on behind the lock. No code change.

## 2026-12-23: Satchel's copy of tiny files (not David's decision)

- The 5% copy budget stays missed for folders of many tiny files (4 to 17% slower than `cp`,
  portal X1 #14). It is the price of writing each file unnamed and linking it into place, so a
  stopped copy leaves no half-written file. The portal review left this to David; the desktop
  gaps cleanup closed it without asking him. He can reopen it.
