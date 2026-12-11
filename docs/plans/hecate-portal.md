# Plan: hecate's portal and system services

Status: **draft, waiting for David** (written 2026-12-11). Nothing is built yet. Progress will be
tracked in [hecate-portal/](hecate-portal/README.md) the same way as the native shell: the status
of every task, the decisions log, hand-backs and reviews.

## What David asked for

(2026-12-11) A plan, not code, for:

1. **A hecate xdg-desktop-portal backend** with interfaces for the file picker, screen cast,
   screenshot, open URI, settings, inhibit, global shortcuts "etc.".
2. **Idle and lock handling rules.**
3. **Clipboard history.**
4. **Auto-mounting removable drives.**
5. **Screen recording.**
6. **Display management.**
7. **A file manager made from yazi's example**: native, in iced, keyboard first like yazi.
8. **"The screencast program".** Read here as the user-facing capture app (see open question 1).

Added the same day, as tasks in this plan (part 10):

9. **A text editor**: small, for config files and quick edits, with the file manager's keys.
10. **A process monitor**: btop-like, with the shell's meters, kill and priority controls and a
    Game Mode view.
11. **A network and Bluetooth manager**: Wi-Fi, VPN, devices and pairing, usable from the pad.
12. **An image and media viewer** sharing preview code with the file manager. David first
    judged mpv not worth it for stills, then said the viewer can use mpv, then that it should
    not draw everything with mpv: stills are drawn natively, mpv only where it earns its place.

## Already decided (from the native shell plan and its decisions log)

- The toolkit is **iced 0.14** with the **haiiro-iced** kit; layer surfaces go through
  `iced_exwlshell` (native-shell `decisions.md`, 2026-12-08).
- Everything is drawn in the **haiiro design system**: new UI is drawn as boards first (task D0),
  like the gamepad boards were (N20).
- **No QML, no Quickshell, no Python where a crate does the job** (2026-12-07): new services are
  Rust in hecate's workspace.
- Gamepad mode, the pad block API (`services::gamepad::block`), Game Mode (`hecate msg set
  animations.enable false`) and the lock screen already exist and these parts must fit them.
- Commits: author and committer `Kex1016 <cakes@haiiro.moe>`, one conventional-commit subject, no
  body, no co-authors, no trailers. Nothing merges into `master`/`main` without David.

## Summary

- **One new D-Bus service, `xdg-desktop-portal-hecate`**, a small Rust program in hecate's
  workspace (`crates/hecate-portal`). It answers the portal backend interfaces and does no
  drawing of its own: every dialog is a hecate-shell panel or the new file manager, reached over
  IPC. It replaces xdg-desktop-portal-wlr (screen cast, screenshot) and most of
  xdg-desktop-portal-gtk (file chooser, settings, app chooser, ...). GTK stays only for what we
  don't write (Print, Email), and gnome-keyring keeps Secret.
- **One capture library, `crates/hecate-capture`**, shared by four users: the ScreenCast portal
  (PipeWire), the Screenshot portal, the recorder and the share picker's live previews. It is a
  Wayland client of `ext-image-copy-capture-v1`, which hecate already serves for outputs and
  windows, with dmabuf and shm. The compositor work is small and listed below.
- **A native file manager, `hecate-files`**, keyboard first like yazi (three columns, the same
  keys), with mouse support, previews drawn natively and drag and drop in and out. It is also the
  portal's file chooser. Lua plugins are **deferred** (reason below). Wayland drag and drop out
  of an iced window is the one real unknown: a spike (F0) settles it before anything is built.
- **Shell services and panels** for clipboard history (on `ext-data-control`, no cliphist),
  removable drives (udisks2 over D-Bus), screen recording (`hecate-record`, GStreamer with VA-API,
  no wf-recorder or `pactl` modules), display management (a page in Settings with a layout
  editor and per-monitor-set profiles) and the idle and lock rules.
- **Four native apps** (part 10): a text editor (`hecate-edit`) and an image and media viewer
  (`hecate-view`: stills drawn natively, libmpv for video, audio and the images iced can't
  show well) that share the file manager's keys and
  preview code, a btop-like process monitor (`hecate-top`) on the shell's meters, and the
  network and Bluetooth pages of the settings app (`hecate-net`), all usable from the pad.
- About **39 tasks in five waves** (0 to 4), each wave followed by a review, then a final review.
  Wave 0 is three spikes, the design boards and a script for David's PC.

## What hecate has today (master `417f4e9`, 2026-12-11)

| Area | Today | Gap |
| --- | --- | --- |
| Portals | `resources/hecate-portals.conf`: `default=gtk`, ScreenCast and Screenshot from **wlr**, Secret from gnome-keyring. `nix/nixos-module.nix` adds xdpw and xdpg | GTK's file chooser and dialogs aren't haiiro; xdpw needs a chooser script, can't do window capture on its own, no restore tokens |
| Share picker | shell `panels/share`, called by `hecate-share-picker` from xdpw; previews are **grim stills** taken on open | no live previews, no screencopy client in the shell |
| Capture (compositor) | `ext-image-capture-source` + `ext-image-copy-capture` (outputs and toplevels, shm + dmabuf, `handlers/image_copy_capture.rs`), `wlr-screencopy` v3, `hyprland-toplevel-export` (QML leftover) | see "Compositor work" |
| Screenshots | region panel: one `grim` per output into `$XDG_RUNTIME_DIR/hecate-shell/capture`, then crop | grim is an extra process per output |
| Recording | `scripts/videos/record.sh`: wf-recorder, `pactl load-module` null sinks to mix mic + system audio, writes `~/.local/state/quickshell/states.json` | a bash script, QML-era state file, wlr-screencopy only, no GPU encode choice |
| Clipboard | launcher shells out to `cliphist list/decode/delete`; `cliphist` + `wl-paste --watch` run beside | no panel, images as text, secrets stored |
| Removable drives | `gvfs.enable` in cakeos (for GTK's file chooser) | nothing mounts or tells you |
| Idle | `services/idle.rs` (ext-idle-notify, three times: lock, screen off, suspend; keep-awake inhibitor), `panels/lock/idle.rs`, `panels/lock/sleep.rs` (logind delay inhibitor, lock before sleep) | pad input isn't activity, logind `idle` inhibitors are ignored, Game Mode has no say, no portal Inhibit |
| Displays | `[outputs."<name>"]` in `config.toml` (written by Home Manager, read-only), `wlr-output-management`, `msg outputs`, `msg identify`, runtime `msg set` overrides | no UI, nothing survives a restart, no profiles |
| Files | yazi (in kitty) is `defaultApps.fileManager`; Dolphin installed | no native file manager, no haiiro file chooser |
| Global shortcuts | binds in `config.toml` only | apps can't register shortcuts (Discord push-to-talk, OBS) |
| Editor | `textEditor` = nvim (CakeVim) in kitty | nothing graphical for a quick edit; no hint that `/etc` files are Nix-managed |
| Processes | bar ☼ window (`panels/bar/resources.rs`: CPU, memory, swap) and meters widgets (`panels/widgets/sampler.rs`) | no process list, kill or priority; no GPU numbers; two samplers |
| Network, Bluetooth | `services/network` (NM over D-Bus), `services/bluetooth` (BlueZ, **no pairing agent**: PIN/passkey devices fail), quick panel lists and VPN toggles | no saved-connection editing, no enterprise Wi-Fi, no VPN import, no pad text entry |
| Images, media | Gwenview (`imageViewer`), mpv (`videoPlayer`, `audioPlayer`); shell `services/images/thumbs.rs` | not haiiro, nothing shared with a file manager |

## Design

### 1. The portal backend (`crates/hecate-portal`)

**Shape.** One binary, `xdg-desktop-portal-hecate`, D-Bus activated as
`org.freedesktop.impl.portal.desktop.hecate` (a `hecate.portal` file with `UseIn=hecate` and the
interfaces it serves, a D-Bus service file and a systemd user unit, as every backend ships).
It uses `zbus` for the interfaces and keeps per-request and per-session objects
(`org.freedesktop.impl.portal.Request` / `Session`) the frontend expects.

It is **a separate process, not part of the shell**: the frontend starts portals before the shell
may be up, and a shell crash must not take every app's open dialog with it. It draws nothing:

- dialogs and pickers are shell panels, opened over the shell's socket
  (`hecate-shell msg portal.<what> ...`), with answers coming back on the same connection;
- the file chooser is `hecate-files --portal`, an xdg toplevel parented to the app's window
  through xdg-foreign (hecate serves v1 and v2);
- when the shell isn't running, requests that need a person **are refused** (response 2), never
  answered with a guess, and a notification says why. Settings, Inhibit and Notification work
  without the shell.

**Interfaces, in the order they are built.**

| Interface | What hecate does | UI | Task |
| --- | --- | --- | --- |
| **Settings** | `org.freedesktop.appearance`: `color-scheme` (haiiro is dark: 1, unless open question 11 adds a light mode), `accent-color` (the haiiro accent from `theme/haiiro.nix`, as RGB doubles), `contrast` (0, or 1 when the shell's high-contrast setting exists), `reduced-motion` (shell `motion.reduced`). A `moe.haiiro.hecate` namespace adds `game-mode` (on while `animations.enable` is off) and `gamepad-mode`, so our own apps can follow them. `SettingChanged` fires from the shell config watch and hecate's event stream | none | P2 |
| **Inhibit** | `Inhibit` flags: idle → a Wayland idle inhibitor held by the portal for the request's life; suspend → a logind `sleep` block inhibitor; logout / user switch → a list the session menu reads ("Zen is keeping the session: <reason>"). `CreateMonitor` + `SessionStateChanged` (running, query-end, ending) driven by the session menu, `QueryEndResponse` waits up to 5 s | session menu shows who blocks | P2 (+ S3) |
| **Notification** | `AddNotification` / `RemoveNotification` forwarded to the shell's notification server (buttons, default action, icon bytes or files, priority, category); `ActionInvoked` back | shell popups | P2 |
| **AppChooser** | what OpenURI uses when the frontend has to ask: candidates in `defaultApps` order, last choice first, "always use this" writes mimeapps.list. OpenURI itself lives in the frontend; with `defaultApps` set most links never ask | shell "open with" panel | P2 |
| **Access** | the generic yes/no the frontend asks for camera, location, ... | shell dialog | P2 |
| **Screenshot** | `Screenshot` (non-interactive: the whole output under the app, through `hecate-capture`, no grim; interactive: the region panel), saved to `$XDG_RUNTIME_DIR/hecate-portal/` and handed back as a URI; `PickColor` through `hecate msg pick color`, which exists | region panel | P3 |
| **ScreenCast** | `SelectSources` (monitor, window, virtual; `multiple`; cursor hidden / embedded / metadata; `persist_mode` with restore tokens), `Start` returns PipeWire nodes made by `hecate-capture` | share picker with live previews | P3 |
| **GlobalShortcuts** | `CreateSession`, `BindShortcuts` (a dialog lists what the app asks for, the person accepts or changes each trigger), `ListShortcuts`, `ConfigureShortcuts`, `Activated`/`Deactivated` from hecate | shell dialog + a Settings page | P4 |
| **Background** | apps running with no window: `GetAppState` from hecate's window list; `NotifyBackground` asks once per app (allow / close) and remembers | shell dialog | P4 |
| **Wallpaper** | `SetWallpaperURI` into the shell's wallpaper service, with its preview | shell dialog | P4 |
| **FileChooser** | `OpenFile`, `SaveFile`, `SaveFiles`: filters, current filter, choices, current folder/name/file, directory mode, multiple; returns URIs, choices and filter | `hecate-files --portal` | F3 |
| RemoteDesktop, InputCapture | **optional** (open question 10): need an EIS server in hecate (`reis`), the frontend's `ConnectToEIS`, and for InputCapture pointer barriers. Not in the waves unless David says so | — | P5 (optional) |
| Print, Email, Account, Lockdown, Usb, DynamicLauncher | left to GTK or the frontend's defaults | — | — |
| Secret | gnome-keyring, unchanged | — | — |

**portals.conf** (`resources/hecate-portals.conf`, installed by hecate's package; cakeos only
turns it on):

```ini
[preferred]
default=hecate;gtk
org.freedesktop.impl.portal.Settings=hecate;gtk
org.freedesktop.impl.portal.Secret=gnome-keyring
org.freedesktop.impl.portal.Print=gtk
org.freedesktop.impl.portal.Email=gtk
```

`Settings` lists both so GTK's `org.gnome.desktop.interface` keys stay readable while ours win
for the appearance keys (the frontend merges Settings from every listed backend). Each wave moves
the interfaces it finishes to `hecate`; until then the file keeps `wlr`/`gtk` lines for the
rest, so no state in between loses a working portal. xdg-desktop-portal-wlr is dropped from
`nix/nixos-module.nix` when P3 merges.

**Permissions and restore.** The frontend's permission store keeps grants for screenshot and
screen cast. Restore tokens for ScreenCast are kept by the backend in
`$XDG_STATE_HOME/hecate-portal/restore.json`: an opaque id mapped to "this output by
make/model/serial" or "this window by app id + title", so a reboot or a renamed connector still
restores. A window that is gone asks again.

**Testing without a person.** A test client built on `ashpd` calls each interface on headless
hecate; the shell side answers from `HECATE_PORTAL_ANSWERS=<file>` (a test-only switch, refused
outside `cfg(test)`/the VM test) so pickers can be driven. A ScreenCast stream is consumed by
`gst-launch-1.0 pipewiresrc ! fakesink` and counted.

### 2. Capture: library, compositor work, privacy

**`crates/hecate-capture`** (library + a tiny `hecate-capture` CLI for tests):

- sources: output, toplevel (by `ext-foreign-toplevel-list` handle), region (an output with a
  crop, done in the copy or by the consumer);
- buffers: dmabuf first (formats and modifiers the compositor offers, matched to what PipeWire
  consumers accept), shm as the fallback (VMs, lavapipe);
- damage-driven frames at the source's own rate, with a cap; cursor as metadata (a cursor
  session) or embedded;
- a PipeWire producer (`pipewire-rs`): one stream per source with DMA-BUF + modifier
  negotiation and `SPA_META_Cursor`/`SPA_META_VideoDamage`;
- one-shot stills to PNG (screenshots, share picker previews).

**Compositor work (hecate, P1a):**

- check and fix what P0 finds in `ext-image-copy-capture`: dmabuf modifier lists per output,
  **cursor capture sessions** (for metadata mode), frame timing under VRR;
- **hidden windows**: a window on another workspace or minimized still gets frame callbacks while
  a capture session holds it, else a shared window freezes when you switch away;
- **while locked**, captures of outputs get the lock surface (or black) and window captures get
  no new frames: nothing behind the lock can be recorded or shared;
- a **capture event on hecate's IPC** (`capture-sessions`: client, pid, what it captures) so the
  bar shows a red dot with the app's name and the quick panel can stop a session (hecate ends it
  with the protocol's `stopped`);
- `hyprland-toplevel-export` is removed once the share picker uses `hecate-capture` (the QML
  shell was its only user);
- the **virtual** source type uses WoL's virtual output when it lands (branch
  `wol/virtual-output-core`, not on master yet); until then `AvailableSourceTypes` leaves it out.

### 3. Idle and lock rules

The pieces exist (idle service, idle panel, logind sleep inhibitor, lock, pad block). These are
the rules they follow, gathered in one place; S3 builds what is missing and tests each row.

**What counts as activity.**

| Input | Counts? | How |
| --- | --- | --- |
| keyboard, pointer, touch, tablet on any surface | yes | ext-idle-notify (today) |
| **pad input**, game or desktop | **yes** (new) | the pad service sees every pad event (it reads, it doesn't grab), and calls a new hecate IPC action `notify-activity` at most once per second; without it a pad-only game locks after `idle.lock` |
| pad input **while locked** | wakes the screens, doesn't unlock | same call; the pad stays blocked by the lock (`gamepad::block("lock")`) |
| media playing (MPRIS `Playing`) | no, by itself (open question 5) | players and browsers inhibit for video themselves |

**What holds idle off.**

| Source | Holds | Notes |
| --- | --- | --- |
| Wayland idle inhibitor on a visible surface (mpv, games) | lock, screen off, suspend | today |
| fullscreen window with `gaming.fullscreen_inhibits_idle` | all three | today (compositor) |
| keep-awake toggle | all three | today |
| portal `Inhibit` with the idle flag | all three | new (P2) |
| logind inhibitors with `idle` (`systemd-inhibit --what=idle`) | all three | new: the idle service reads logind's `BlockInhibited` |
| a game holding the pad (owner check says `Game`) | all three | new: pad activity already covers it while playing; this covers a cutscene |
| **Game Mode** on | lock and screen off; suspend still follows its timer (open question 5) | new |
| a screen cast or recording running | screen off only (sharing a screen that went black is useless; locking while presenting is still allowed) | new (open question 5) |
| Steam in gamescope (`hecate-steam` unit active) | all three | covered by the owner check (Steam inside gamescope holds the pads) |

**When the screen locks.**

- the `idle.lock` time passes (today);
- **before any sleep**: suspend, hibernate, hybrid sleep, lid close (logind `PrepareForSleep`
  with the delay inhibitor, today) and suspend from the session menu, the pad shell menu or the
  idle suspend timer: all of these go through logind, so the one inhibitor covers them. The
  machine never sleeps unlocked unless `idle.lock = 0` *and* `lock.beforeSleep = false` (new key,
  default true);
- `loginctl lock-session` and Mod+L (today);
- **not** when a screen is turned off by hand or by `screenOff`.

**While locked.**

- screens turn off after `idle.lockedScreenOff` seconds without input (new key, default 30);
  any input wakes them;
- the pad is blocked (today), clipboard history pauses (part 4), new removable drives are not
  mounted until unlock (part 5), captures show the lock (part 2), portal requests that need a
  person wait for unlock (their dialogs open after it) or time out;
- Game Mode doesn't change any of this.

**Order on suspend from idle**: lock → wait for the compositor to confirm the lock (≤ 3 s, today)
→ release the delay inhibitor → sleep. On wake the lock is already up, so no frame of the desktop
shows.

### 4. Clipboard history

- **Service** (`services/clipboard`): a Wayland client of `ext-data-control-v1` (hecate serves it
  and the wlr one). On each new selection it reads the offered types it keeps: text
  (`text/plain;charset=utf-8`), URIs, and images (`image/png`, first one offered) up to 10 MB.
  Primary selection is not kept.
- **Secrets are never stored**: an offer that carries `x-kde-passwordManagerHint` = `secret`,
  or comes from an app in `clipboard.ignore` (password managers by default), is skipped. History
  pauses while locked.
- **Store**: `$XDG_STATE_HOME/hecate/clipboard/`, one file per entry plus an index, user-only
  (0700); limits `clipboard.max` (default 200 entries) and `clipboard.days` (default 7), pinned
  entries never expire. No cliphist, no `wl-paste --watch`.
- **Panel** (`panels/clipboard`, Mod+V and `clipboard toggle` over IPC): newest first, type-ahead
  search, image thumbnails, pin, delete, clear; Enter puts the entry back on the clipboard
  (the service becomes the source) and, with `clipboard.paste = true`, sends Ctrl+V through
  virtual-keyboard. A pad layout (G6's pattern). The launcher's clipboard mode reads the same
  service instead of cliphist.

### 5. Removable drives

- **Service** (`services/udisks`): udisks2 over `zbus` (`ObjectManager`): drives, blocks,
  filesystems, LUKS. A new removable filesystem (USB stick, SD card, external disk, optical disc
  with media) is **mounted with `Filesystem.Mount`** (the active session may mount removable
  media through polkit already), unless it is in `mounts.never` (by UUID) or the session is
  locked (then on unlock).
- **LUKS**: a shell dialog asks for the passphrase (`Encrypted.Unlock`), then mounts; "remember"
  hands it to the keyring, never to a file.
- **UI**: a toast ("<label> mounted · Open · Eject"), a devices list in the quick panel (and the
  bar's tray area while any is mounted) with eject (unmount, then `Drive.PowerOff` when the drive
  allows it) and "busy" with the processes holding it when unmount fails. The file manager's
  places list reads the same service.
- Phones (MTP) and network shares stay with gvfs for now.
- cakeos turns on `services.udisks2` (already pulled in by gvfs) and a polkit rule only if H0's
  run shows the stock rules ask for a password on David's PC.

### 6. Screen recording (`hecate-record`)

- A small binary (and a `recorder` service in the shell for its state), replacing
  `scripts/videos/record.sh`:
  - video from `hecate-capture` (output, window or region), encoded with **GStreamer**:
    VA-API (`vah264enc`, `vah265enc`, `vaav1enc` where the GPU has it; the RX 7600 does AV1),
    `x264enc` as the fallback, into MP4 or MKV;
  - audio from PipeWire directly: the default sink's monitor and/or the default source, mixed in
    the pipeline (no `pactl load-module` null sinks to clean up);
  - state on the shell's IPC (`recorder status/start/stop/pause`), not in a QML state file.
- **Starting and stopping**: the existing `record` action (keybind, the region panel's record
  mode, the pad chord View+Menu+LB and the pad shell menu's "record a clip") calls the recorder.
  While recording the bar shows a red dot with the time; click, the same bind or the same chord
  stops. A toast offers "Open" and "Show in folder".
- **Replay buffer** (open question 8): an optional mode that keeps the last N seconds in memory
  and saves them on a chord, which is what "record a clip" means on a console.
- Settings › recording: folder, container, codec, quality, audio sources, replay length.

### 7. Display management

- **Settings › displays** (a page in the settings app): the outputs drawn to scale as tiles you
  drag (snapping to edges), and per output mode, refresh, scale, rotation, VRR
  (`adaptive_sync`), HDR when hecate has it, enabled, "focus at startup"; "identify" calls
  `hecate msg identify`. Mirroring only if hecate grows it (open question 9).
- **Apply** goes through `wlr-output-management` (hecate serves it), then a "keep these
  settings?" bar that reverts after 15 s, as every desktop does.
- **Persisting**: `config.toml` is written by Home Manager and read-only, so hecate gains an
  **output state file**, `$XDG_STATE_HOME/hecate/outputs.toml`, merged over the config's
  `[outputs]` at load and on hotplug (P1b). It holds **profiles**: one per set of connected
  monitors, keyed by make/model/serial (not connector names), applied when that set appears
  (kanshi's idea, inside hecate). Nix-declared outputs stay the defaults (open question 9 asks
  which wins).
- hecate-greetd's per-user sync already copies the monitor layout for the greeter; it reads the
  state file too, so the login screen matches.

### 8. The file manager (`hecate-files`)

**What it is.** An iced app (an xdg toplevel, not a layer surface) modelled on yazi, drawn with
haiiro-iced. Default `defaultApps.fileManager` once it ships (open question 2), with yazi and
Dolphin still installed.

**Keyboard (yazi's model).** Three columns (parent, current, preview), `h j k l` and arrows,
`gg`/`G`, `/` and `n`/`N` find, `f` filter, `s`/`S` search by name and content (fd/rg), `z`
zoxide jump, `Space` select, `v` visual mode, `y`/`x`/`p` yank, cut, paste, `d` trash, `D`
delete, `r` rename, bulk rename in `$EDITOR`, `a` create, `.` hidden, `,` sort, tabs (`t`, `1`-`9`),
`o`/`Enter` open, `O` open with, `:`/`;` shell command, `w` tasks, `~` help. The keymap file
reads **yazi's `keymap.toml` format** (the subset whose commands exist here), so a user's yazi
keys carry over; unknown commands are listed, not fatal.

**Mouse.** Click to focus/select, Ctrl/Shift click, double click to open, scroll, column resize,
right-click menu (a popup), drag to select, back/forward buttons.

**Capabilities kept from yazi**: async listing of huge folders, tasks with progress (copy, move,
delete, trash with the freedesktop spec, extract), conflict prompts, symlink handling, mime by
content (`file`/`xdg-mime`), openers by mime with `defaultApps`, bookmarks/marks, zoxide,
fd/rg search, "cd on quit" for `hecate-files --chooser-file` (yazi's flag, for shells).

**Previews, native**: text through the **embedded editor** (part 10a, read-only, with the
editor's syntax highlighting), images, video and audio through the **embedded viewer** (part
10d: stills native, dithered to haiiro or in colour, a setting; video and audio as a poster or
cover that plays on a key), video frames for thumbnails (`ffmpegthumbnailer`), PDF first page
(`pdftoppm`), archives (listing), fonts (a sample), audio tags and cover, folders, JSON/TOML
pretty. Thumbnails follow the freedesktop thumbnail cache, so Dolphin and GTK share them. All
off the UI thread, cancelled when focus moves.

**Drag and drop.**

- *In*: accept `text/uri-list` from any app, copy or move by the modifier, into the folder under
  the pointer.
- *Out*: be a `wl_data_source` with `text/uri-list` (and `text/plain`), a drag icon of the
  thumbnails, copy/move/ask actions.
- iced 0.14's winit backend doesn't do Wayland drag and drop out of the box, so **F0 picks a
  route** before F2: (a) libcosmic's iced fork, which has Wayland DnD through sctk, used only in
  `hecate-files`; (b) our own data-device code on winit's Wayland connection, beside winit (the
  pointer serial for `start_drag` is the catch); (c) a patch to winit/iced upstream. The bar: a
  file dragged from `hecate-files` into Zen and Dolphin, and from Dolphin in, on headless hecate
  and on David's PC. If only (a) works, David decides whether a second iced is acceptable for
  one app (decision after F0).

**Reusing yazi.** yazi is MIT, and its crates (`yazi-fs`, `yazi-shared`, `yazi-scheduler`,
`yazi-config`, ...) are published, but they are internal crates versioned with yazi (26.x) with
no stable API, and some pull the TUI stack. F0 checks whether `yazi-fs` and `yazi-scheduler`
build without ratatui and do what we need; if yes, they are pinned and wrapped; if not, the logic
is ported with credit. Either way the keymap format is yazi's.

**Lua plugins: deferred.** yazi's plugins are written against its TUI (`ui.*` widgets, the `cx`
context, `ya.*` with terminal previews). Running them in a GUI means emulating a terminal UI
API, and most popular plugins are previewers we draw natively anyway. Deferred until after
Wave 4; if David wants it, a later task can host "functional" plugins only (entry and fetcher
plugins through `mlua` with a small `ya` subset), never the UI ones (open question 3).

**As the portal's file chooser** (`hecate-files --portal`, F3): the same browser with a bottom
row: file name field (save), the filters as a select, the portal's `choices` as toggles and
selects, and Open/Save; Enter chooses, Escape cancels, overwrite asks. Directory mode picks
folders. It opens as a dialog child of the app's window (xdg-foreign), starts in
`current_folder` or the last folder for that app, and returns through the portal. Places: XDG
folders, GTK bookmarks, mounted drives from part 5.

### 9. "The screencast program" (open question 1)

Read as **one place for everything the capture path does**, `hecate-cast`, a panel in the shell
(an app window if it grows):

- **record**: start a recording of a screen, window or region with audio choices; the replay
  buffer switch;
- **who is capturing now**: every live capture from the compositor's `capture-sessions` event and
  every portal ScreenCast session, with "stop" (privacy control);
- **library**: recent recordings and screenshots with thumbnails, open, show in files, delete;
- optional: **stream** to an RTMP URL (Twitch, YouTube) with the same pipeline (`rtmp2sink`), if
  open question 1 says so.

The other readings, casting the screen to a TV (Chromecast, Miracast) or a full OBS-like
studio, are out of this plan unless David picks them.

### 10. Native apps: editor, process monitor, network and Bluetooth, viewer

(Added 2026-12-11 at David's request.) Four iced apps drawn with haiiro-iced, each an xdg
toplevel with a desktop entry, a pad layout (G6's pattern, the kit's `haiiro_iced::pad`) and
the haiiro look. Names are placeholders (open question 13). They share code instead of each
growing its own copy:

| Shared crate | What it holds | Users | Task |
| --- | --- | --- | --- |
| `crates/hecate-keys` | yazi's `keymap.toml` format: parser, sections, chords, the help list; unknown commands listed, not fatal | `hecate-files`, the editor, the viewer, the process monitor | F1 |
| `crates/hecate-preview` | mime by content, the freedesktop thumbnail cache (moved out of the shell's `services/images/thumbs.rs`, which then uses it), `syntect` highlighting, image decode and EXIF, folder listing for galleries | `hecate-files` previews, the viewer's gallery, the editor's highlighting, the shell | V1 |
| `crates/hecate-mpv` | an iced widget hosting libmpv (route picked by V0), with a small command/property API and events | the viewer; `hecate-files` video preview if V0's numbers allow it | V1 |
| `crates/hecate-edit` (library) | the **editor widget**: buffer, syntax highlighting, find, selection, a read-only mode for previews and the edit mode with modal keys; the `hecate-edit` binary wraps it | `hecate-edit`, `hecate-files`' text preview, the file chooser's preview | E1 |
| `crates/hecate-view` (library) | the **viewer widget**: one file shown by the right path (native still or `hecate-mpv`), zoom/pan/rotate, a preview mode (no chrome, play on a key), info; the `hecate-view` binary wraps it | `hecate-view`, `hecate-files`' media preview, the file chooser's preview | V2 |
| `crates/hecate-sysinfo` | the sampler behind the bar's ☼ window (`panels/bar/resources.rs`) and the meters widgets (`panels/widgets/sampler.rs`), grown to processes and GPUs; both shell call sites move to it | the shell, the process monitor | M1 |

#### 10a. Text editor (`hecate-edit`)

**Two layers** (David, 2026-12-11: the editor must be embeddable): an **editor widget** in
`crates/hecate-edit`'s library (E1) that any iced app can place, and the **app** around it (E2).
The file manager's text preview is that widget in **read-only mode**: scroll, find, select and
copy, the same highlighting, no cursor edits and no save; `e` opens the file in the app (open
question 19 asks whether the pane may switch to editing in place). The file chooser's preview
uses it too.

**What it is.** A small editor for config files and quick edits, not an IDE: CakeVim (nvf) stays
the editor for real work. Opens from the file manager (`e`, and the `textEditor` role if David
makes it the default, open question 14), from `hecate-edit <file>[:line]`, and as `$VISUAL` for
the file manager's bulk rename.

**Keys: the file manager's.** Read from the same `keymap.toml` through `hecate-keys`, under an
`[editor]` section with yazi-style defaults: a **normal** mode where `h j k l`, `gg`/`G`, `/`,
`n`/`N`, `y`/`x`/`p`, `v` (visual), `u`/`Ctrl+r`, `:` (commands: `w`, `q`, `wq`, `e <file>`,
`set`) work as they do in the file manager, and an **insert** mode (`i`, `a`, `o`; Escape
leaves). Tabs as in the file manager (`t`, `1`-`9`). Plain typing editors can set
`editor.modal = false` (insert only, Ctrl chords), see open question 14.

**Capabilities.**

- **syntax highlighting** in both modes (widget): iced 0.14's `text_editor` (cosmic-text) with a
  highlighter on `hecate-preview`'s `syntect` grammars (TOML, Nix, JSON, YAML, INI, shell, Rust,
  Lua, Python, Markdown, KDL, CSS, `.desktop`, systemd units, diff, logs, and every grammar
  syntect ships), detected by name, mime and shebang, with a manual override; the colour theme
  is made from the haiiro tokens (`theme/haiiro.nix`), so code looks the same in the editor,
  the preview pane and the file chooser. Highlighting runs incrementally per changed line and
  off the UI thread for big files, so typing never waits on it. Search matches, the selection,
  the current line and matching brackets are highlighted too;
- line numbers, soft wrap toggle, whitespace marks, indent from `.editorconfig`;
- find and replace (regex), go to line, multiple files in tabs, an unsaved-changes guard;
- **checks on save** for the formats where it is cheap: TOML, JSON and YAML parse in process, Nix
  through `nix-instantiate --parse`, hecate's own `config.toml` through `hecate validate` (which
  exists); a failed check marks the line and still lets you save;
- **NixOS-aware**: a file that resolves into `/nix/store` opens read-only with a bar that says
  which option or module wrote it when that can be found (`/etc` entries from `environment.etc`,
  Home Manager links), and "open the CakeOS source" for `/etc/cakeos`;
- **root files**: opening a file you can't write shows a "save as root" action that writes
  through a polkit-checked helper (`hecate-edit-helper`, copy to a temp file then an atomic
  rename by the helper, owner and mode kept). Open question 14 asks whether to have it at all;
- large files (> 20 MB) open read-only; binary files are refused with a hex hint.
- Pad: browsing and reading work with the pad (scroll, find next, tabs); typing needs a keyboard
  or the on-screen keyboard (open question 18).

#### 10b. Process monitor (`hecate-top`)

**What it is.** A btop-like monitor in a window, drawn with the shell's meters (the same parts
and thresholds as the bar's ☼ window and the meters widgets, so a number means the same thing
everywhere).

**Data (`hecate-sysinfo`).** CPU total and per core (frequency, load, `/proc/pressure`),
memory, swap and zram, disks (throughput, usage, I/O pressure), network per interface, **GPU**
(amdgpu: `gpu_metrics`, busy %, VRAM, clocks, power, temperatures; per-process GPU and VRAM from
`/proc/<pid>/fdinfo` DRM keys, which amdgpu and i915/xe fill), temperatures and fans from hwmon,
battery from the existing upower service. Processes: pid, user, CPU, memory (PSS where
readable), GPU, I/O, state, nice, threads, command line, start time, and the **systemd unit or
scope** from `/proc/<pid>/cgroup` (launcher apps already run in their own scopes, N7b). Sampled
only while a window is open; one sampling thread, at `top.interval` (default 1 s).

**Views.**

- **Overview**: btop's layout in haiiro (CPU graph per core, memory, disks, network, GPU),
  each box can be hidden and the layout is saved;
- **Processes**: a list or a tree (by parent or by unit), sort by any column, `f`/`/` filter by
  name, user or unit, follow a process; details pane with the command line, environment (own
  processes only), open files, children, cgroup limits;
- **Game Mode view**: what matters while gaming, big and pad-first. It follows the game the pad
  service's owner check names (`Game`, `Steam` in gamescope), else the focused fullscreen window:
  its CPU, GPU, VRAM, RAM, threads and temperatures with history, the system's CPU and GPU
  temperatures and clocks, and two actions, "end the game" (SIGTERM, then SIGKILL after a
  confirm) and "priority". It opens by itself when Game Mode is on (a setting) and is a page of
  the pad shell menu.

**Actions.** Signals (TERM, KILL, STOP, CONT, HUP, INT, USR1/2) to one process, a selection or a
whole unit (`systemctl --user stop` for user units, `kill` per pid otherwise); **priority**: nice
(-20 to 19) and I/O class/priority (`ioprio_set`), and for a unit its `CPUWeight`/`IOWeight`
through systemd. Raising priority or touching other users' processes needs privileges: a small
polkit-checked helper (`hecate-top-helper`, one action per verb, the target pid re-checked by
start time so a reused pid is refused), or none at all (open question 15). Killing hecate,
hecate-shell or the session's own services asks twice.

Keys through `hecate-keys` (`j`/`k` move, `K` kill menu, `n` nice, `t` tree, `g` Game Mode
view, `/` filter, `~` help).

#### 10c. Network and Bluetooth (`hecate-net`)

**What it is.** The full manager behind the quick panel's Wi-Fi and Bluetooth lists, which stay
for the quick toggles. It builds on the shell's existing services (`services/network`, NM over
D-Bus; `services/bluetooth`, BlueZ), so it lives **in the settings app** as two pages, Settings ›
network and Settings › bluetooth, with a desktop entry ("Network") and `hecate-shell msg
settings open network` to open them; a separate binary would duplicate both services (open
question 16).

**Network.** Wi-Fi: scan list with strength, security and band, connect (WPA2/3 personal,
**WPA enterprise** 802.1X with PEAP/TTLS/TLS fields), hidden networks, forget, share as a QR
code. Saved connections: edit autoconnect and priority, metered, MAC randomisation, IPv4/IPv6
(auto or manual addresses, DNS, routes), proxy. Ethernet with the same page. **VPN**: WireGuard
(import a `.conf`, or create one: keys generated, peers edited) through NM's native WireGuard,
OpenVPN by importing a `.ovpn` through NM's openvpn plugin (cakeos adds the plugin), other NM
VPN plugins listed if installed; connect/disconnect and "on with this Wi-Fi". A **hotspot**
toggle. Connectivity check and the public IP (already in the service).

**Bluetooth.** Adapters (power, name, discoverable), devices grouped as connected, paired and
nearby, with type icons and battery (already read). **Pairing**: the shell registers a **BlueZ
pairing agent** (`org.bluez.Agent1`, which the service lacks today, so PIN and passkey devices
fail) whose prompts (confirm a passkey, type a PIN, authorise a service) are shell dialogs, so
they also show when the app is closed. Trust, block, rename, forget; audio devices offer the
profile (A2DP / HFP) through the audio service; the AirPods extras stay with librepods.

**Pad.** Every list and toggle is reachable with the pad (G6's pattern). Passwords and PINs
need text entry from the pad: the plan adds an **on-screen keyboard** part to haiiro-iced's pad
layer (D0 draws it, W2 builds it, open question 18), which the editor, the launcher and the
file chooser can then use.

#### 10d. Image and media viewer (`hecate-view`)

**Two layers** (David, 2026-12-11: the viewer must be embeddable): a **viewer widget** in
`crates/hecate-view`'s library (V2) that shows one file by the right path, and the **app**
around it (V3: gallery, media controls, MPRIS). The file manager's image, video and audio
preview is that widget in **preview mode**: no chrome, fit to the pane, stills drawn natively
right away; a video shows a poster frame and an audio file its cover and tags, and either plays
in the pane on a key (`p`), stopping when focus moves. So the file manager and the viewer show
every file the same way, from the same code.

**What it is.** One viewer for images, video and audio, with **two render paths** (David,
2026-12-11: the viewer should not draw everything with mpv):

- **Stills are drawn natively** in iced: decoded by `hecate-preview` (the `image` crate, plus
  `libheif`/`libjxl`/`resvg` for HEIC, JPEG XL and SVG) off the UI thread, shown as an iced image
  with our own zoom, pan and rotate. This is the default for every still, so opening a photo,
  flipping through a gallery and the haiiro dither mode never start mpv. The neighbours of the
  current image are decoded ahead so next/previous is instant.
- **libmpv draws video and audio**, and the **images that the native path can't show well**:
  animated GIF/WebP/APNG/AVIF, HDR stills (tone mapped), and any format `hecate-preview` fails
  to decode (mpv's demuxers as the fallback). The viewer picks the path per file by mime and a
  quick probe; the person can force one per file (`m` toggles) to compare.

iced draws the chrome (controls, gallery, info pane) in both cases.

**Embedding mpv (V0 decides).** libmpv's render API (`mpv_render_context`, OpenGL) drawing into a
**Wayland subsurface** of the iced window, placed below the iced surface, which keeps a
transparent hole and draws controls on top; resizes are synced (`wl_subsurface.set_sync` during
a resize). The surface handle comes from winit's raw window handle. The fallbacks V0 measures:
render into a dmabuf imported as a wgpu texture (one surface, no subsurface), and mpv's software
render API into an iced image (lavapipe VMs, slow but safe).

**Views and keys.**

- **Single**: fit, 1:1, zoom by wheel or keys, pan, rotate and flip (native for stills; mpv's
  `video-rotate` for what mpv draws; written back to the file only on request), fullscreen, an
  info pane (size, format, EXIF or stream info), background black/checker/haiiro, the dither
  view (stills only);
- **Gallery**: the folder's files as a thumbnail strip or grid from `hecate-preview` (the same
  thumbnail cache the file manager and GTK use), sorted as the file manager sorts; `h`/`l` or
  arrows previous/next, `gg`/`G`, `/` filter, `Space` mark, `d` trash, `y` copy path, `r` rename,
  `o` open with: the file manager's keys through `hecate-keys`; slideshow;
- **Video and audio**: play/pause, seek bar with thumbnails, chapters, tracks (audio, subtitles),
  speed, volume, a-b loop, screenshot (to the screenshots folder); audio files show cover art
  and tags, a folder plays as a playlist; MPRIS so the shell's media panel controls it (libmpv
  doesn't publish MPRIS by itself; V3 adds it, or loads `mpv-mpris` as a script).
- Hardware decoding through VA-API (`hwdec=vaapi`, checked by H0) with software fallback.
- Pad: everything (previous/next on the bumpers, zoom on the triggers, play/pause on A).

**Sharing with the file manager.** The file manager embeds the viewer widget for its preview
(above), and both use `hecate-preview` for thumbnails, mime and metadata. Moving the focus
through a folder never starts mpv: only `p` on a video or audio file does, and one mpv instance
is reused for the pane. "Open" on a media file starts the viewer app in gallery mode on that
folder, and the viewer's "show in files" opens the file manager there. An mpv view inside a
pane that scrolls, resizes and gets clipped is part of what V0 tests.

## Design references

- The haiiro shell mockups canvas: https://claude.ai/artifact/JhLjPHf6N7PTanp8mfus2t. D0 adds a
  "**Portal and services**" row: file manager (browse, preview, tasks, help), file chooser (open,
  save, folder), clipboard panel (desktop and pad), drives toast and devices list, LUKS dialog,
  displays page, recorder bar state and `hecate-cast`, share picker with live previews, portal
  dialogs (access, global shortcuts, background app, wallpaper, open with), capture indicator,
  and the apps of part 10: editor (normal, insert, find/replace, read-only Nix bar), process
  monitor (overview, processes tree, Game Mode view on the pad), Settings › network and
  bluetooth (Wi-Fi list, connection editor, VPN import, pairing dialogs), the pad's on-screen
  keyboard, viewer (single image, gallery, video with controls, audio with cover).
- The haiiro design system (tokens in `theme/haiiro.nix`, the kit's parts in hecate's
  `haiiro-iced` gallery). New kit parts D0 is expected to need: a tree/column list with
  selection, a path crumb, a progress row for tasks, a monitor-layout canvas, graphs (per-core CPU, history lines), a
  sortable table/tree, an on-screen keyboard for the pad, media controls (seek bar, volume).
- Mockup scripts go in [`hecate-portal/mockup-src/`](hecate-portal/mockup-src/).

## Tasks

Same way of working as the native shell: a central branch `feat/portal-services` in every repo a
wave touches (hecate from `master`, cakeos and hecate-greetd from `main`), task branches
`portal/<short-description>` (never `claude/...` or a bare task id), merged into the central
branch with `--no-ff` a wave at a time after `nix flake check` passes and the wave's review has no
open blocking finding. One draft PR per repo for the central branch. Each task edits only the
paths it owns plus its README row. Hand-backs go to `docs/plans/hecate-portal/handbacks/<id>.md`,
reviews to `reviews/<id>.md`, measurements to `results/`, decisions to `decisions.md` the day
they are made. Screenshots go to project files `hecate-portal/<id>/`, not git. Every UI task ships
screenshots from the headless harness (hecate headless + lavapipe), and every task that can be
tested headless is.

**Reviews** (X0 to X4, X9; X4 covers the apps) are fresh agents that wrote none of the code, change nothing, and mark
each finding blocking or not; fixes go back to the owning task. David gets three lines per review.

Paths are in hecate unless marked cakeos.

| ID | Task | Owns | Needs | Model | Effort | Why this model |
| --- | --- | --- | --- | --- | --- | --- |
| **Wave 0** | | | | | | |
| P0 | **Capture spike**: an `ext-image-copy-capture` client feeding a PipeWire stream (dmabuf + shm), consumed by `gst pipewiresrc`, OBS and Zen on headless hecate; hidden-window frames, cursor sessions, modifiers; numbers: CPU per 1080p60 stream, frame latency | `spike/capture/` (deleted after) | — | Opus | high | Unknowns across protocol, compositor and PipeWire |
| F0 | **File manager spike**: an iced window on hecate with drag and drop in and out by routes (a), (b), (c); `yazi-fs`/`yazi-scheduler` without the TUI; listing 100k files; one image and one text preview | `spike/files/` (deleted after) | — | Opus | high | Decides the riskiest route of the plan |
| D0 | **Design boards** for every new surface (list under Design references), desktop and pad where the part has a pad layout | `docs/plans/hecate-portal/mockup-src/` (cakeos), the canvas | — | **Fable** | high | Visual fidelity; the one Fable task |
| H0 | **David's PC script**: dmabuf formats/modifiers per output, `vainfo` encoders, a `dbus-monitor` log of the portal calls while he uses Zen, Discord, OBS and Steam, what happens on plugging a USB stick (polkit asks or not), `mpv --hwdec=vaapi` on a 4K HEVC and an AV1 file, amdgpu `gpu_metrics` and DRM fdinfo keys, which Wi-Fi/Bluetooth chips and whether a passkey device pairs today | `docs/plans/hecate-portal/h0/` (cakeos) | — | Sonnet | medium | A script and a short report |
| V0 | **libmpv-in-iced spike** (part 10d): libmpv's render API on a subsurface of an iced window, versus a dmabuf into a wgpu texture, versus mpv's software render; an animated WebP, a 4K video, a resize storm, and an mpv view embedded in a sub-rectangle that moves and is clipped (the file manager's preview pane) on headless hecate (lavapipe) and on David's PC; numbers: time to first frame, CPU at 4K60, frame sync while resizing | `spike/mpv/` (deleted after) | — | Opus | high | Picks the viewer's embedding route; subsurface sync with iced is the unknown |
| X0 | **Wave 0 review**: rerun P0's, F0's and V0's measurements, check the DnD claim on a second client, D0 against the design system | none | P0, F0, V0, D0 | Opus | high | Independent check before the routes are fixed |
| **Decision**: David approves the boards, the DnD route and the mpv route | | | | | | |
| **Wave 1** | | | | | | |
| P1a | **Compositor capture work** (part 2): P0's fixes, frames for hidden windows, captures under lock, `capture-sessions` IPC event and stop | `crates/hecate/src/handlers/image_copy_capture.rs`, `protocols/screencopy.rs`, capture arms in `crates/hecate/src/ipc` | P0 | Opus | high | Compositor rendering and a privacy rule |
| P1b | **Compositor glue**: client-registered binds with press/release events (for GlobalShortcuts), `notify-activity` action, the output state file and profiles | `crates/hecate/src/config/`, bind and idle arms in `crates/hecate/src/ipc`, `crates/hecate/src/input` (binds) | — | Opus | high | Input and config in the compositor; must not leak keys |
| C1 | **`hecate-capture`** library + CLI (part 2) | `crates/hecate-capture/` | P0 | Opus | high | Shared by four users; PipeWire negotiation |
| P2 | **Portal skeleton** + Settings, Inhibit (portal side), Notification, AppChooser, Access; `hecate.portal`, D-Bus + systemd files, portals.conf, Nix | `crates/hecate-portal/` (core + those interfaces), `resources/hecate-portals.conf`, `nix/portal.nix` | — | Opus | high | The D-Bus contract every later portal task hangs on |
| F1 | **Files core**: listing, sorting, filters, tasks and progress, trash, openers, mime, config; the yazi crates or ports per F0; the yazi-format keymap as the shared `hecate-keys` crate (part 10) | `crates/hecate-files/src/core/`, `crates/hecate-keys/` | F0 | Sonnet | high | Well-specified logic with tests |
| S1 | **Clipboard and udisks services** (parts 4 and 5, no UI) with fixtures | `crates/hecate-shell/src/services/{clipboard,udisks}` | — | Sonnet | high | Two D-Bus/Wayland services, clear specs |
| V1 | **`hecate-preview` + `hecate-mpv` crates** (part 10): mime, thumbnail cache (the shell's `services/images/thumbs.rs` moves here and the shell uses it), `syntect` sets, decode/EXIF, gallery listing, the native still decoder and image widget (zoom, pan, rotate, decode-ahead) the viewer and the file manager share; the libmpv iced widget by V0's route | `crates/hecate-preview/`, `crates/hecate-mpv/`, `crates/hecate-shell/src/services/images/thumbs.rs` | V0 | Opus | high | Two shared crates; the mpv widget carries V0's route |
| M1 | **`hecate-sysinfo`** (part 10b): one sampler for the bar's ☼ window, the meters widgets and the monitor; processes, cgroups/units, amdgpu metrics and DRM fdinfo, hwmon, pressure; `hecate-top-helper` (polkit, per-verb actions, pid + start-time check) | `crates/hecate-sysinfo/`, `crates/hecate-top/helper/`, `panels/bar/resources.rs`, `panels/widgets/sampler.rs` | — | Sonnet | high | Well-specified /proc and sysfs parsing with fixtures; the helper is small but checked in X1 |
| W1 | **Network and Bluetooth services** (part 10c): BlueZ pairing agent with shell dialogs, NM connection editing (IP, DNS, 802.1X, metered), WireGuard create/import, OpenVPN import, hotspot; fixtures for each | `crates/hecate-shell/src/services/{network,bluetooth}`, pairing dialog arm | — | Opus | high | A pairing agent and credential handling: security edges |
| X1 | **Wave 1 review**: capture under lock, bind registration can't see other keys, portal object paths and request lifetimes, clipboard secrets, udisks never mounts while locked, the top and edit helpers can't be steered at other files or pids, the pairing agent never auto-accepts | none | P1a to S1, V1, M1, W1 | Opus | high | Security-relevant foundations |
| **Wave 2** | | | | | | |
| P3 | **ScreenCast + Screenshot portals**, restore tokens, share picker with live previews, capture dot in the bar, xdpw removed | `crates/hecate-portal/src/{screencast,screenshot}`, `crates/hecate-shell/src/panels/share`, bar capture arm | C1, P1a, P2 | Opus | high | The most used portal; picker + PipeWire |
| P4 | **GlobalShortcuts, Background, Wallpaper portals** + their dialogs and the Settings › shortcuts page | `crates/hecate-portal/src/{global_shortcuts,background,wallpaper}`, `crates/hecate-shell/src/panels/portal/`, settings page | P1b, P2 | Opus | medium | Assembly on P1b's contract |
| E1 | **Editor widget** (part 10a): embeddable `hecate-edit` library, read-only (preview) and edit modes, syntax highlighting with the haiiro theme, find, selection, modal keys from `hecate-keys`, large-file handling | `crates/hecate-edit/src/widget/`, `crates/hecate-edit/src/lib.rs` | F1, V1 | Opus | high | Text editing correctness; every text preview hangs on it |
| V2 | **Viewer widget** (part 10d): embeddable `hecate-view` library, native still path and `hecate-mpv` path chosen per file, zoom/pan/rotate, preview mode (poster/cover, play on a key, one reused mpv), info | `crates/hecate-view/src/widget/`, `crates/hecate-view/src/lib.rs` | V1 | Opus | high | Two render paths behind one widget, embedded in other apps |
| F2 | **File manager UI**: columns, previews (the editor and viewer widgets, `hecate-preview` for the rest), mouse, tabs, tasks view, help, DnD by F0's route, `hecate-files` binary and desktop entry; media files open in the viewer | `crates/hecate-files/src/{ui,preview,dnd}` | F1, V1, E1, V2, D0 (starts on the columns before E1 and V2 merge) | Opus | high | Large UI, keyboard model, DnD |
| S2 | **Clipboard panel, drives UI** (toast, devices list, LUKS dialog), launcher clipboard mode on the new service, pad layouts | `crates/hecate-shell/src/panels/{clipboard,devices}`, launcher clipboard arm | S1, D0 | Sonnet | high | Repeats existing panel patterns |
| S3 | **Idle and lock rules** (part 3): pad activity, logind idle inhibitors, Game Mode, portal Inhibit, capture holds screen off, `lock.beforeSleep`, `idle.lockedScreenOff`, the session menu's inhibitor list | `crates/hecate-shell/src/services/idle*`, `crates/hecate-shell/src/panels/lock/{idle,sleep}.rs`, session menu arm | P1b, P2 | Opus | high | Rules with security edges (never sleep unlocked) |
| X2 | **Wave 2 review**: a window shared from a hidden workspace keeps updating, restore tokens can't be replayed by another app, shortcut dialog can't be spoofed, each idle rule row tested, clipboard panel shows no secrets, the editor widget's read-only mode can't write, the preview pane never starts mpv until asked | none | P3 to S3, E1, V2 | Opus | high | Privacy and lock rules |
| **Wave 3** | | | | | | |
| F3 | **FileChooser portal** on `hecate-files --portal` (part 8) | `crates/hecate-portal/src/file_chooser`, `crates/hecate-files/src/portal` | F2, P2 | Opus | high | Spec details (filters, choices, xdg-foreign) |
| C2 | **`hecate-record`** + recorder service + Settings › recording, `record.sh` removed, replay buffer if David wants it | `crates/hecate-record/`, `crates/hecate-shell/src/services/recorder`, `scripts/videos/` | C1 | Opus | high | GStreamer, VA-API, audio mixing |
| C3 | **`hecate-cast`** (part 9, per open question 1) | `crates/hecate-shell/src/panels/cast` | C2, P3 | Sonnet | high | Assembly on C2 and P3 |
| S4 | **Display management** (part 7): Settings › displays, apply + revert, profiles; hecate-greetd sync reads the state file | `crates/hecate-shell/src/panels/settings/displays.rs`, hecate-greetd sync arm | P1b | Opus | high | Layout editor and a revert that must always work |
| P5 | *(optional, open question 10)* **RemoteDesktop + InputCapture**: EIS in hecate, the two portals | `crates/hecate/src/eis/`, `crates/hecate-portal/src/{remote_desktop,input_capture}` | P2, P3 | Opus | high | Input injection into the compositor |
| E2 | **Text editor app** (part 10a) on E1's widget: tabs, `:` commands, find/replace, checks on save, Nix-store read-only bar, `hecate-edit-helper` for root files (if open question 14 keeps it), desktop entry, pad reading layout | `crates/hecate-edit/src/{app,helper}`, `crates/hecate-edit/src/main.rs` | E1, D0 | Opus | high | A privileged save path |
| M2 | **Process monitor UI** (part 10b): overview, processes list/tree, details, signals and priority through the helper, Game Mode view (opens with Game Mode, page in the pad shell menu), desktop entry | `crates/hecate-top/src/`, pad shell menu arm | M1, D0 | Sonnet | high | Repeats panel and meter patterns on M1's data |
| W2 | **Settings › network and bluetooth** (part 10c) + the pad's **on-screen keyboard** in haiiro-iced, "Network" desktop entry, `settings open network` | `crates/hecate-shell/src/panels/settings/{network,bluetooth}.rs`, `crates/haiiro-iced/src/pad/keyboard.rs` | W1, D0 | Opus | high | Large pages plus a new kit part every pad text field will use |
| V3 | **Viewer app** (part 10d) on V2's widget: single, gallery, video/audio controls, the per-file path toggle, `hecate-keys` keys, VA-API hwdec, MPRIS, pad layout, desktop entry and mime list | `crates/hecate-view/src/{app,gallery,media}`, `crates/hecate-view/src/main.rs` | V2, D0 | Opus | high | Media UI on V2's embedding |
| X3 | **Wave 3 review**: file chooser against GTK's and KDE's test apps (filters, choices, save overwrite), recordings play back with audio in sync, display revert after a bad mode, cast panel lists every live capture | none | F3, C2, C3, S4 (P5) | Opus | high | User-visible behaviour, many specs |
| X4 | **Apps review**: editor app saves (checks, root helper, Nix files read-only), monitor numbers against `top`/`radeontop`, kill/priority refused where they should be, Wi-Fi/VPN/pairing flows incl. a passkey device, on-screen keyboard from the pad, viewer stills/video/audio and the shared keys behave like the file manager's | none | E2, M2, W2, V3 | Opus | high | Four apps, one independent read |
| **Wave 4** | | | | | | |
| T1 | **VM test** `vm-portal-services`: each portal through the `ashpd` client, a screen cast consumed and counted, a file picked by keys, DnD between `hecate-files` and a test client, clipboard copy/paste/secret skip, a udisks loop device mounted and ejected, a recording that plays, a display profile on a second virtual output; the apps: a TOML edited and saved by keys, a test process found and killed in the monitor, a Wi-Fi network joined on `mac80211_hwsim` and a device paired on `btvirt`, a PNG (native path, no mpv started) and a short video (mpv software render) opened in the viewer; budgets below | `nix/tests/portal*` | all | Opus | high | Integration |
| T2 | **cakeos wiring**: hecate desktop takes the new portal config, udisks2, `defaultApps.fileManager` per open question 2, `textEditor`/`imageViewer`/`videoPlayer`/`audioPlayer` per open questions 14 and 17, NM's openvpn plugin, drops cliphist/wf-recorder/xdpw from the closure; every preset still evaluates | cakeos `modules/desktops/hecate/` | T1 | Sonnet | medium | Plumbing with checks |
| T3 | **Docs**: hecate `docs/portal.md`, `docs/files.md`, `docs/apps.md` (editor, monitor, network, viewer), `docs/shell.md` sections, cakeos CLAUDE.md | docs | T1 | Haiku | low | Text only |
| X9 | **Final review**: everything merged against this plan, open findings from X0 to X4, CakeOS evaluates for every preset, no xdpw/cliphist/wf-recorder left in the hecate closure | none | all | Opus | xhigh | Independent read |

Fable is used once (D0). Haiku only for docs (T3). Agent type is general-purpose throughout.

**Parallelism.** Wave 0's five tasks run at once. In Wave 1, P1a/C1 (capture) and P1b, P2, F1,
S1, V1, M1, W1 are independent. In Wave 2, P3 needs C1+P1a+P2; the rest can start as their needs
merge; E1 and V2 (the embeddable widgets) come early in Wave 2 because F2's previews use them,
and F2 starts on its columns meanwhile. In Wave 3 the apps (E2, M2, W2, V3) are independent of each other and of F3 to S4, and
X4 reviews them apart from X3, so they can merge on their own.

## Budgets (checked in T1 and on David's PC)

| Measure | Pass |
| --- | --- |
| Portal request to picker on screen | ≤ 150 ms |
| ScreenCast 1080p60 output, dmabuf | ≤ 5% of one core in `hecate-capture` on David's PC; no dropped frames at 60 |
| Window cast while its workspace is hidden | keeps the window's frame rate |
| Screenshot (non-interactive, one 1440p output) to URI | ≤ 200 ms |
| File manager: open a folder of 10k files | first rows ≤ 100 ms, full list ≤ 1 s; key to frame ≤ 16 ms |
| Preview of a 24 MP JPEG | ≤ 300 ms, never blocks keys |
| Clipboard panel open | ≤ 100 ms with 200 entries |
| Display apply + revert | revert fires after 15 s with no answer, every time |
| Editor | open a 1 MB TOML to first frame ≤ 150 ms, highlighted ≤ 300 ms; key to frame ≤ 16 ms; a 10k-line file stays at 60 fps while typing |
| Previews (embedded) | text preview of a 1 MB file highlighted ≤ 100 ms for the visible part; image preview ≤ 100 ms for a 12 MP JPEG at pane size; moving focus never starts mpv |
| Process monitor | ≤ 2% of one core at a 1 s interval with 500 processes; the bar and widgets sample once between them, not twice |
| Viewer | a still on screen ≤ 150 ms from launch (warm) without starting mpv; next/previous in a gallery ≤ 50 ms; 4K60 HEVC with `hwdec=vaapi` without dropped frames on David's PC; resizing never shows a frame of the wrong size |
| Network / Bluetooth | page open ≤ 100 ms; a pairing prompt shows ≤ 200 ms after BlueZ asks |
| Idle | `portal`, `hecate-files`, `hecate-record` (stopped) and every app with no window open draw nothing and wake up never at idle; the monitor samples only while its window is visible |

## Risks

- **Wayland DnD out of iced** may need a fork or a patch we carry; F0 exists to find out first.
- **yazi's crates** are internal and change with each yazi release: pin them or port, never track
  them loosely.
- **PipeWire + dmabuf** negotiation differs per consumer (OBS, Chromium, Firefox, Discord). P0
  and H0 test the real ones; shm stays as the fallback.
- **Two dialogs at once** (portal request while another is open, or the lock comes up): the
  shell queues portal dialogs and never shows one over the lock.
- **libmpv inside iced**: a subsurface under an iced window has to stay in sync on resize and
  scale changes, and iced owns the surface; V0 measures the three routes before anything is
  built on one.
- **Privileged helpers** (editor's root save, monitor's kill/renice): small, polkit-checked,
  one action per verb, reviewed in X1 and X4; each can be left out (open questions 14, 15).
- **Pad text entry** is new for the whole shell: the on-screen keyboard is a kit part, so its
  design (D0) and its first user (W2) decide what every later pad text field gets.
- **Scope**: this is about the size of Waves 2 and 3 of the native shell together, plus four apps. The waves are
  ordered so each one leaves a working desktop (GTK and xdpw keep serving until replaced).

## Open questions for David

1. **"The screencast program"**: is it (a) the capture control panel described in part 9
   (record, who is capturing, library), (b) that plus live streaming to Twitch/YouTube, or
   (c) casting the screen to a TV (Chromecast/Miracast)? The plan assumes (a).
2. **File manager**: name (`hecate-files` is a placeholder) and whether it becomes the default
   file manager instead of yazi in kitty (yazi and Dolphin stay installed either way).
3. **yazi Lua plugins**: deferred (recommended), or a later task for functional plugins only?
4. **DnD route** (after F0): if only libcosmic's iced fork works, is a second iced build for
   `hecate-files` acceptable, or should we patch upstream iced/winit and carry it?
5. **Idle**: does Game Mode hold off lock and screen off (plan: yes, suspend still runs)? Does
   playing audio alone hold idle (plan: no)? Does a running screen cast or recording keep the
   screen on (plan: yes, but it may still lock)?
6. **Clipboard**: keep images? 200 entries / 7 days as defaults? Import the current cliphist
   history once, or start empty (plan: start empty)?
7. **Drives**: mount automatically (plan) or ask first? Open the folder on mount (plan: no, the
   toast has "Open")?
8. **Recording**: do you want the replay buffer ("save the last 30 s")? Default codec AV1 on the
   RX 7600 or H.264 for compatibility (plan: H.264 in MP4, AV1 a setting)?
9. **Displays**: do runtime changes from Settings win over the outputs set in Nix (plan: yes,
   the Nix values are defaults until you change them in Settings)? Is mirroring needed?
10. **RemoteDesktop / InputCapture** (EIS in hecate): in this plan (P5) or later?
11. **Colour scheme**: is haiiro dark only, so the Settings portal always says "prefer dark"?
12. **Portal UI without the shell**: refuse (plan) or fall back to GTK's dialogs?
13. **App names**: `hecate-edit`, `hecate-top`, `hecate-net`, `hecate-view` are placeholders.
    Keep them or pick others?
14. **Editor**: modal by default with the file manager's keys (plan), or plain insert with
    `editor.modal` as an opt-in? Should it replace nvim as `defaultApps.textEditor` (plan: no,
    nvim stays the default; the file manager's `e` opens it)? Keep "save as root" through a polkit
    helper (plan), or open root files read-only?
15. **Process monitor**: allow killing and renicing other users' and root's processes through a
    polkit helper that asks for a password (plan), or own processes only? Should the Game Mode
    view open by itself when Game Mode turns on (plan: off by default, a setting)?
16. **Network and Bluetooth**: pages in the settings app with a "Network" desktop entry (plan,
    reuses the shell's services), or a separate window app? Which VPNs besides WireGuard and
    OpenVPN? Is a hotspot wanted?
17. **Viewer**: make it the default for images, video and audio instead of Gwenview and mpv
    (plan: yes once X4 passes; both stay installed)? Should rotations be written back to the
    file (plan: only on request)?
18. **Pad text entry**: an on-screen keyboard in the kit (plan), or rely on Steam's keyboard
    (only while Steam runs)? Layout: QWERTY plus the layouts in `cakeos.keyboardLayouts`?
19. **Embedded editor in the file manager**: read-only (plan: scroll, find, select and copy; `e`
    opens the editor app), or may the pane switch to editing in place with a key?

## Checklist

- [ ] David approves the plan
- [ ] P0 capture spike
- [ ] F0 file manager spike
- [ ] D0 design boards
- [ ] H0 David's PC script
- [ ] V0 libmpv-in-iced spike
- [ ] X0 Wave 0 review, DnD route and boards decided
- [ ] P1a compositor capture work
- [ ] P1b compositor binds, activity, output state
- [ ] C1 hecate-capture
- [ ] P2 portal skeleton + simple interfaces
- [ ] F1 files core
- [ ] S1 clipboard and udisks services
- [ ] V1 hecate-preview + hecate-mpv
- [ ] M1 hecate-sysinfo + monitor helper
- [ ] W1 network and Bluetooth services
- [ ] X1 Wave 1 review
- [ ] P3 ScreenCast + Screenshot
- [ ] P4 GlobalShortcuts, Background, Wallpaper
- [ ] E1 editor widget
- [ ] V2 viewer widget
- [ ] F2 file manager UI
- [ ] S2 clipboard panel and drives UI
- [ ] S3 idle and lock rules
- [ ] X2 Wave 2 review
- [ ] F3 FileChooser portal
- [ ] C2 hecate-record
- [ ] C3 hecate-cast
- [ ] S4 display management
- [ ] P5 RemoteDesktop + InputCapture (optional)
- [ ] E2 text editor app
- [ ] M2 process monitor UI
- [ ] W2 network and Bluetooth pages + pad keyboard
- [ ] V3 viewer app
- [ ] X3 Wave 3 review
- [ ] X4 apps review
- [ ] T1 VM test
- [ ] T2 cakeos wiring
- [ ] T3 docs
- [ ] X9 final review
