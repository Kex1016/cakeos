# Native shell: decisions

David's decisions, newest last. Add an entry the day a decision is made, and change the plan in
the same commit when it moves the plan.

## 2026-12-04

- Weigh a fully native shell (no QML, no Quickshell): plan written, not committed until he had
  read it.
- Gamepad: Xbox 360/One, a small set of system functions with remappable controls.

## 2026-12-07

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
- **Shell button**: View + Menu pressed together (tap = home or the shell menu over a game, hold =
  square menu). The Guide/Xbox button stays Steam's.
- **Toolkit**: David leans to iced ("way more fleshed out") but sees gpui's head start. N1
  decides by the numbers; the plan's recommendation has the tie-break (iced on a tie).
- **Go ahead**: open the plan PR and keep the progress in git (this folder).
- **N1's bar**: as proposed in the plan.
- **Shell menu and chords**: menu = screenshot, record, volume, mic mute, Game Mode, notifications,
  quit game (hold A), session; chords = View+Menu+RB screenshot, +LB record, +Up/Down volume,
  +Y mic mute. All remappable.
- **Mouse-look in Steam in gamescope**: keep gamescope's lock while a game hides its cursor,
  Mod+Escape releases it (David left it to the recommendation; not a priority for him).
- **Mouse-only game focused**: a pad press does not switch the desktop into gamepad mode over
  it; View + Menu still opens the shell menu. Gamepad mode starts on the next pad press once
  the game is no longer focused.
- **Toolkit (2026-12-08)**: iced. N2 builds `haiiro-iced`.
- **Pad holder rules (2026-12-08)**: part 2 of the plan and the G1 row follow G0's results on
  David's PC: pad nodes are chosen by `BTN_GAMEPAD`, not udev's joystick tag; Steam's virtual pad
  exists only for Proton and Big Picture, so any holder except the Steam client counts
  (`winedevice.exe` for Proton); gamescope windows are matched by process tree; Big Picture by
  its command line; browsers are ignored by default. hecate's window list has the pid (R0), so the
  window-to-process map needs no new IPC.
- **Apple desktop widgets (2026-12-08)**: N10 left them out; N11 ports them with their services
  (AirPods, iCloud Drive, Lyrics, Up next), into N10's `background` panel like the Claude widgets.
- **QML leftovers (2026-12-09)**: the five QML features N15 found with no native version (wallpaper selector, screen translator, the launcher's Apple cards, iCloud Photos/Contacts/Cider library, greeter sync) are ported before the QML shell is deleted. New task N22 does it, with N16's shell bugs; R5 reviews it; Wave 5 merges after R5.
- **Bar segments (2026-12-09)**: the QML bar's AirPods, Claude and updates-count segments (R5 #2) are ported to the native bar, not dropped.
- **Screen translator engines (2026-12-09)**: Kagi Translate is dropped; plain `trans` stays the translator. OCR is PaddleOCR (David's firm pick for accuracy): `hecate-ocr`, PP-OCRv6 small on ONNX Runtime with the PP-OCRv5 Korean, Cyrillic, Arabic, Thai and Devanagari recognizers for what it can't read, models fetched by Nix. tesseract is removed (task N23, `results/N23.md`).
- **SteamOS helpers in Steam's sandbox (2026-12-09)**: G9's PC run showed Steam calls `/usr/bin/steamos-polkit-helpers/*` by absolute path, so PATH shims miss them and "Check for updates" errors. The helper stubs also go into Steam's FHS at that path through `programs.steam.extraPackages` (system Steam, desktop Steam included); `jupiter-biosupdate` and `jupiter-dock-updater` answer "no update" (exit 0). G9 does it (`results/G9/`).
- **Decky Loader on by default (2026-12-10)**: after G11's PC run (Decky's tab in Steam in gamescope, ProtonDB Badges and SteamGridDB working), CakeOS turns `programs.hecate.gaming.decky` on by default on the hecate desktop when the gaming group is on. Plugins run as the primary user, as on a Deck and as tried on the PC (the hecate option's own default stays the `decky` system user). cakeos `native/decky-loader`, guarded so a hecate lock without the option still evaluates.
- **Nintendo-layout pads (2026-12-10)**: on a pad with - and +, those two together are the shell button (they are View and Menu). Face buttons stay by position (the bottom one confirms), as the kernel and SDL send them; a per-pad `labels` switch exists but is off. Button problems are fixed by overrides (Settings › gamepad › buttons, like a game's key binds page), not by per-pad debugging (task G12).
- **N15 leftovers (2026-12-10)**: dropped, with no native version: brightness anti-flashbang and gamma below 0 % (N4; the compositor's tint covers dimming), the bar's weather window and gamma OSD (N6), weather GPS and the settings weather tile (N10, N12; a fixed city still works), the Claude-proposed queue (N11), `FirstRunExperience` (`hello-cakeos` covers it) and `ConflictKiller` (the native notification server waits in line for the name). Not deferred but built now (N6b): the bar's power-profile chips and notification progress hints. Closes R5 #14.
- **Decky's local root hole narrowed to the primary user (2026-12-10)**: RG2 #1 found that Decky's port (`127.0.0.1:1337`) lets any local process, any user, install a plugin that runs as root, from boot, with Steam not running. David's call: keep Decky on, and let only root and the primary user's uid connect to Decky (1337) and Steam's CEF port (8080), with an nftables output rule on `meta skuid` set where CakeOS turns Decky on. What stays accepted, as on a Steam Deck: any program running as the primary user can become root through Decky without a password. G11 owns the fix.
- **Pad designs approved (2026-12-10)**: David approved N20's boards (games page, didn't start, empty library, tile states and the held-A ring, Settings › gamepad and its controls). Their reusable parts are in the haiiro design system's Gamepad group.
- **Night light, Game Mode motion (2026-12-11, N18 #3; made by the fix thread as the least surprising choice, for David to confirm or reverse)**: night light works as the QML shell had it on hecate: `wlsunset` (hecate counts as niri-like, by `HECATE_SOCKET`), and `light.night.automatic` with `from`/`to` keeps its schedule (checked every minute; flipping the toggle by hand wins until the next `from` or `to`). The dim (gamma) slider does nothing on hecate, as in QML. Game Mode turns transitions into cuts again, like reduced motion (N9's other "stays in QML" item). Not ported, still to decide: cava in the media panel (N9). Both settled in the next entry.
- **Game Mode motion confirmed, cava ported (2026-12-11)**: David confirmed Game Mode turning transitions into cuts (the entry above), and asked for the cava visualiser to be ported rather than dropped. Task N9b ports it to the media panel and the bar's media hover (where QML drew it), with the haiiro Spark in iris. cava runs only while one of those is open on a playing player, and not with reduced motion or in Game Mode (the bars are motion, and a game wants the CPU). Its sleep timer stops output after a second of silence, and repeated frames aren't sent. It runs at 30 fps, not QML's 60.
- **Merge to master/main (2026-12-11)**: David approved merging the native shell into hecate `master`, hecate-greetd `main` and cakeos `main` (this plan included), then the held branding PRs (cakeos #21 #22, hecate #34 #35 #36, hecate-greetd #6). The central branches were fast-forwarded, so the locked revisions (hecate `5554b59`, hecate-greetd `df39924`) are the merged heads.

## 2026-12-23: deviations recorded after the fact (N18 #8)

These are changes the tasks made that no entry above records. They are what shipped on
2026-12-11. None of them is a new decision by David; any of them can be reopened.

- N3 uses `iced_exwlshell` instead of `iced_layershell` and `iced_sessionlock`, so the lock runs
  in the shell's process (the separate binary of R0 #5 was dropped).
- N1's bar is not met on two lines: idle redraws (N16: 19 frames in 30 s with the default
  widgets, the bar was 0) and memory (249 to 278 MB, the bar was 150 MB).
- N0 has no real-GPU numbers; `run-on-pc.sh` was not ported (N16).
- N7's share picker shows grim stills, not screencopy frames.
- G1 never lights the 360 ring LED (no udev rule).
- G5: entering pad mode always opens the home, and the home has no toggles, now playing or
  controllers.
- G6 has no pad window picker; `windows` opens hecate's overview.
- G7: "record a clip" is start and stop of a recording.
- The square menu keeps its own runner (`TODO(G7)` in `square/mod.rs`).
- The narrow fullscreen fallback (R0 #10) was never put to David.
