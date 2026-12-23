# Plan: hecate's portal and system services

Status: **draft, waiting for David** (written 2026-12-11; open questions answered 2026-12-12; only 4 waits on F0). Nothing is built yet. Progress will be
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
8. **"The screencast program".** The user-facing capture app (reading (a), confirmed 2026-12-12).

Added the same day, as tasks in this plan (part 10):

9. **A text editor**: small, for config files and quick edits, with the file manager's keys.
10. **A process monitor**: btop-like, with the shell's meters, kill and priority controls and a
    Game Mode view.
11. **A network and Bluetooth manager**: Wi-Fi, VPN, devices and pairing, usable from the pad.
12. **An image and media viewer** sharing preview code with the file manager. David first
    judged mpv not worth it for stills, then said the viewer can use mpv, then that it should
    not draw everything with mpv: stills are drawn natively, mpv only where it earns its place.

## Names (David, 2026-12-12)

| Part | Name | Crate / binary / path | Was |
| --- | --- | --- | --- |
| Portal backend | **Crossroads** | `crates/hecate-crossroads`, binary `hecate-crossroads` | `hecate-portal`, `xdg-desktop-portal-hecate` |
| Capture library and the capture panel | **Lens** | `crates/hecate-lens` (library + CLI), shell `panels/lens` | `hecate-capture`, `hecate-cast` |
| Screen recorder | **Memento** | `crates/hecate-memento` | `hecate-record` |
| Display management | **Orrery** | the Settings › displays page, `panels/settings/orrery.rs` | "display management" |
| File manager | **Satchel** | `crates/hecate-satchel` | `hecate-files` |
| Text editor | **Scribe** | `crates/hecate-scribe`, helper `hecate-scribe-helper` | `hecate-edit` |
| Image and media viewer | **Scry** | `crates/hecate-scry` | `hecate-view` |
| Network and Bluetooth | **Ley** | the Settings › network and bluetooth pages and their desktop entry | `hecate-net` |
| Process monitor | **Wisp** | `crates/hecate-wisp`, helper `hecate-wisp-helper` | `hecate-wisp` |
| Clipboard history | **Reliquary** | shell `services/clipboard` (service), `panels/reliquary` (panel) | `panels/clipboard` |

Crates keep the `hecate-<name>` form. The portal's D-Bus and file names stay generic
(`org.freedesktop.impl.portal.desktop.hecate`, `hecate.portal`, `UseIn=hecate`) because
`portals.conf` and `XDG_CURRENT_DESKTOP=hecate` key on the desktop's name, not the program's.
Shared libraries (`hecate-keys`, `hecate-preview`, `hecate-mpv`, `hecate-sysinfo`) keep plain
names. Branches stay `portal/<what>` and the central branch `feat/portal-services`; the plan
file and its folder keep the name `hecate-portal`.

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

- **One new D-Bus service, `hecate-crossroads`**, a small Rust program in hecate's
  workspace (`crates/hecate-crossroads`). It answers the portal backend interfaces and does no
  drawing of its own: every dialog is a hecate-shell panel or the new file manager, reached over
  IPC. It replaces xdg-desktop-portal-wlr (screen cast, screenshot) and most of
  xdg-desktop-portal-gtk (file chooser, settings, app chooser, ...). GTK stays only for what we
  don't write (Print, Email), and gnome-keyring keeps Secret.
- **One capture library, `crates/hecate-lens`**, shared by four users: the ScreenCast portal
  (PipeWire), the Screenshot portal, the recorder and the share picker's live previews. It is a
  Wayland client of `ext-image-copy-capture-v1`, which hecate already serves for outputs and
  windows, with dmabuf and shm. The compositor work is small and listed below.
- **A native file manager, `hecate-satchel`**, that **replaces Dolphin** for David and **feels like
  yazi** (three columns, the same keys, prompts and hints instead of toolbars and dialogs), with
  Dolphin's capabilities where a daily user would miss them (a parity table in part 8: undo,
  clipboard with other apps, trash, archives, network mounts, tags, git marks, "show in folder"),
  full mouse support, the embedded viewer and editor as previews and drag and drop in and out. It
  is also the portal's file chooser, and it becomes the default only when David switches `cakeos.hecate.portal.defaults.enable` on (decided 2026-12-15; the trial H1 no longer gates the merge). Lua plugins are **deferred** (reason below). Wayland drag and drop out
  of an iced window is the one real unknown: a spike (F0) settles it before anything is built.
- **Shell services and panels** for clipboard history (on `ext-data-control`, no cliphist),
  removable drives (udisks2 over D-Bus), screen recording (`hecate-memento`, GStreamer with VA-API,
  no wf-recorder or `pactl` modules), display management (a page in Settings with a layout
  editor and per-monitor-set profiles) and the idle and lock rules.
- **Four native apps** (part 10): a text editor (`hecate-scribe`) and an image and media viewer
  (`hecate-scry`: stills drawn natively, libmpv for video, audio and the images iced can't
  show well) that share the file manager's keys and
  preview code, a btop-like process monitor (Wisp, `hecate-wisp`) on the shell's meters, and the
  network and Bluetooth pages of the settings app (Ley), all usable from the pad.
- About **45 tasks in five waves** (0 to 4), each wave followed by a review, then a final review.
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
| Files | yazi (in kitty) is `defaultApps.fileManager`; Dolphin installed and what David uses day to day; `user-places.xbel` shared by Dolphin and KDE dialogs (the shell's iCloud entry writes it); `mimeapps.list` written by Home Manager (`modules/desktops/hecate/mime.nix`), so read-only | no native file manager, no haiiro file chooser, nowhere for "always open with" to write |
| Global shortcuts | binds in `config.toml` only | apps can't register shortcuts (Discord push-to-talk, OBS) |
| Editor | `textEditor` = nvim (CakeVim) in kitty | nothing graphical for a quick edit; no hint that `/etc` files are Nix-managed |
| Processes | bar ☼ window (`panels/bar/resources.rs`: CPU, memory, swap) and meters widgets (`panels/widgets/sampler.rs`) | no process list, kill or priority; no GPU numbers; two samplers |
| Network, Bluetooth | `services/network` (NM over D-Bus), `services/bluetooth` (BlueZ, **no pairing agent**: PIN/passkey devices fail), quick panel lists and VPN toggles | no saved-connection editing, no enterprise Wi-Fi, no VPN import, no pad text entry |
| Images, media | Gwenview (`imageViewer`), mpv (`videoPlayer`, `audioPlayer`); shell `services/images/thumbs.rs` | not haiiro, nothing shared with a file manager |

## Design

### 1. The portal backend: Crossroads (`crates/hecate-crossroads`)

**Shape.** One binary, `hecate-crossroads`, D-Bus activated as
`org.freedesktop.impl.portal.desktop.hecate` (a `hecate.portal` file with `UseIn=hecate` and the
interfaces it serves, a D-Bus service file and a systemd user unit, as every backend ships).
It uses `zbus` for the interfaces and keeps per-request and per-session objects
(`org.freedesktop.impl.portal.Request` / `Session`) the frontend expects.

It is **a separate process, not part of the shell**: the frontend starts portals before the shell
may be up, and a shell crash must not take every app's open dialog with it. It draws nothing:

- dialogs and pickers are shell panels, opened over the shell's socket
  (`hecate-shell msg portal.<what> ...`), with answers coming back on the same connection;
- the file chooser is `hecate-satchel --portal`, an xdg toplevel parented to the app's window
  through xdg-foreign (hecate serves v1 and v2);
- when the shell isn't running, requests that need a person **are refused** (response 2), never
  answered with a guess, and a notification says why. Settings, Inhibit and Notification work
  without the shell.

**Interfaces, in the order they are built.**

| Interface | What hecate does | UI | Task |
| --- | --- | --- | --- |
| **Settings** | `org.freedesktop.appearance`: `color-scheme` (always 1, prefer dark: haiiro is dark only, decided 2026-12-12), `accent-color` (the haiiro accent from `theme/haiiro.nix`, as RGB doubles), `contrast` (0, or 1 when the shell's high-contrast setting exists), `reduced-motion` (shell `motion.reduced`). A `moe.haiiro.hecate` namespace adds `game-mode` (on while `animations.enable` is off) and `gamepad-mode`, so our own apps can follow them. `SettingChanged` fires from the shell config watch and hecate's event stream | none | P2 |
| **Inhibit** | `Inhibit` flags: idle → a Wayland idle inhibitor held by the portal for the request's life; suspend → a logind `sleep` block inhibitor; logout / user switch → a list the session menu reads ("Zen is keeping the session: <reason>") from Crossroads' own `moe.haiiro.hecate.Crossroads1` (`Inhibitors`, `QueryEnd`, `EndSession`, `CancelEnd`). `CreateMonitor` + `SessionStateChanged` (running, query-end, ending) driven by the session menu, `QueryEndResponse` waits up to 5 s | session menu shows who blocks | P2 (+ S3) |
| **Notification** | `AddNotification` / `RemoveNotification` forwarded to the shell's notification server (buttons, default action, icon bytes or files, priority, category); `ActionInvoked` back | shell popups | P2 |
| **AppChooser** | what OpenURI uses when the frontend has to ask: candidates in `defaultApps` order, last choice first, "always use this" writes `~/.config/hecate-mimeapps.list` (Home Manager owns `mimeapps.list` read-only; part 8). OpenURI itself lives in the frontend; with `defaultApps` set most links never ask | shell "open with" panel | P2 (dialog: P4) |
| **Access** | the generic yes/no the frontend asks for camera, location, ... | shell dialog | P2 (dialog: P4) |
| **Screenshot** | `Screenshot` (non-interactive: the whole output under the app, through `hecate-lens`, no grim; interactive: the region panel), saved to `$XDG_RUNTIME_DIR/hecate-crossroads/` and handed back as a URI; `PickColor` through `hecate msg pick color`, which exists | region panel | P3 |
| **ScreenCast** | `SelectSources` (monitor, window, virtual; `multiple`; cursor hidden / embedded / metadata; `persist_mode` with restore tokens), `Start` returns PipeWire nodes made by `hecate-lens` | share picker with live previews | P3 |
| **GlobalShortcuts** | `CreateSession`, `BindShortcuts` (a dialog lists what the app asks for, the person accepts or changes each trigger), `ListShortcuts`, `ConfigureShortcuts`, `Activated`/`Deactivated` from hecate | shell dialog + a Settings page | P4 |
| **Background** | apps running with no window: `GetAppState` from hecate's window list; `NotifyBackground` asks once per app (allow / close) and remembers | shell dialog | P4 |
| **Wallpaper** | `SetWallpaperURI` into the shell's wallpaper service, with its preview | shell dialog | P4 |
| **FileChooser** | `OpenFile`, `SaveFile`, `SaveFiles`: filters, current filter, choices, current folder/name/file, directory mode, multiple; returns URIs, choices and filter | `hecate-satchel --portal` | F3 |
| **RemoteDesktop** | an app asks to control this machine: a shell dialog names the app and what it wants (keyboard, pointer, touch, the screens through a ScreenCast session, the clipboard), with a persist token like ScreenCast's; `ConnectToEIS` hands it a socket to hecate's **EIS server** (libei, through `reis`), whose devices hecate treats as virtual input; the clipboard through the portal's Clipboard interface on Reliquary's data-control service; refused while locked; shown in Lens's "who is capturing" list with stop | shell dialog | P5 |
| **InputCapture** | an app (Deskflow, Input Leap) asks to take the pointer when it hits a screen edge: `SetPointerBarriers` (hecate checks them against the output layout), then while active hecate sends that app the input through EIS instead of the desktop, until the app releases it or the person presses the release chord (Mod+Escape, as G10's pointer lock); a dialog approves it once per app | shell dialog | P5 |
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

**Not covered by the Sunshine work** (checked 2026-12-12 against the wake-on-LAN plan,
project files `wol/plan.md`, cakeos PR #16 and hecate PR #15). That work streams this PC to
Moonlight: Sunshine captures a virtual output through **wlr-screencopy** (its §8b.2 sets
`capture = "wlr"`; ext-image-copy-capture and export-dmabuf aren't used), and Moonlight's
mouse, keyboard and pads come in through **Sunshine's own uinput devices** (inputtino, `gamepad
= "x360"`), which hecate counts as virtual input (§8a.9). No portal is involved, and Moonlight
has no clipboard sharing. So these still need P5:

- remote-desktop apps that ask through the **RemoteDesktop portal** on Wayland: RustDesk,
  KDE Connect's remote input, GNOME's and KDE's RDP servers, and any app that wants to drive the
  desktop without root or uinput (`/dev/uinput` is root-only, Sunshine runs with a capability);
- **keyboard and mouse sharing** between PCs (Deskflow, Input Leap), whose server side needs the
  **InputCapture** portal on Wayland and whose client side needs RemoteDesktop;
- a **clipboard** shared with a remote session;
- a **consent dialog and indicator**: uinput input can't be told apart by app and has no "who is
  controlling this PC" list; the portal path does.

What Sunshine already does (Moonlight streaming, its input, the virtual output) stays in the WoL
plan and P5 doesn't touch it. EIS devices are virtual input in hecate like uinput ones, so they
never wake outputs or end remote mode (the WoL plan's §8a.9 rule holds for both).

**Permissions and restore.** The frontend's permission store keeps grants for screenshot and
screen cast. Restore tokens for ScreenCast are kept by the backend in
`$XDG_STATE_HOME/hecate-crossroads/restore.json`: an opaque id mapped to "this output by
make/model/serial" or "this window by app id + title", so a reboot or a renamed connector still
restores. A window that is gone asks again.

**Testing without a person.** A test client built on `ashpd` calls each interface on headless
hecate; the shell side answers from `HECATE_PORTAL_ANSWERS=<file>` (a test-only switch, refused
outside `cfg(test)`/the VM test) so pickers can be driven. A ScreenCast stream is consumed by
`gst-launch-1.0 pipewiresrc ! fakesink` and counted.

### 2. Capture: Lens library, compositor work, privacy

**`crates/hecate-lens`** (library + a tiny `hecate-lens` CLI for tests):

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
- `hyprland-toplevel-export` is removed once the share picker uses `hecate-lens` (the QML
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
| media playing (MPRIS `Playing`) | no, by itself (decided 2026-12-12) | players and browsers inhibit for video themselves |

**What holds idle off.**

| Source | Holds | Notes |
| --- | --- | --- |
| Wayland idle inhibitor on a visible surface (mpv, games) | lock, screen off, suspend | today |
| fullscreen window with `gaming.fullscreen_inhibits_idle` | all three | today (compositor) |
| keep-awake toggle | all three | today |
| portal `Inhibit` with the idle flag | all three | new (P2) |
| logind inhibitors with `idle` (`systemd-inhibit --what=idle`) | all three | new: the idle service reads logind's `BlockInhibited` |
| **`org.freedesktop.ScreenSaver`** `Inhibit`/`SimulateUserActivity` (Steam, SDL games, Zen) and `org.gnome.Mutter.IdleMonitor` `GetIdletime` | all three | new (S3), found by H0: nothing on the session bus owns these names today, so every call fails with `ServiceUnknown`; the idle service serves `ScreenSaver` (and may serve `IdleMonitor`) |
| a game holding the pad (owner check says `Game`) | all three | new: pad activity already covers it while playing; this covers a cutscene |
| **Game Mode** on | lock and screen off; suspend still follows its timer (decided 2026-12-12) | new |
| a screen cast or recording running | lock and screen off (decided 2026-12-12: a shared or recorded screen must neither go black nor lock); suspend still follows its timer | new |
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

**Order on suspend from idle**: lock → wait for the compositor to confirm the lock (`LOCK_WAIT`,
5 s, in hecate's `panels/lock/sleep.rs`; no confirmation, no sleep) → release the delay inhibitor
(held at most `RELEASE_AFTER`, 3 s, when logind starts the sleep itself) → sleep. On wake the lock is already up, so no frame of the desktop
shows.

### 4. Clipboard history: Reliquary

- **Service** (`services/clipboard`): a Wayland client of `ext-data-control-v1` (hecate serves it
  and the wlr one). On each new selection it reads the offered types it keeps: text
  (`text/plain;charset=utf-8`), URIs, and images (`image/png`, first one offered) up to 10 MB (images kept, decided 2026-12-12).
  Primary selection is not kept.
- **Secrets are never stored**: an offer that carries `x-kde-passwordManagerHint` = `secret`,
  or comes from an app in `clipboard.ignore` (password managers by default), is skipped. History
  pauses while locked.
- **Store**: `$XDG_STATE_HOME/hecate/clipboard/`, one file per entry plus an index, user-only
  (0700); limits `clipboard.max` (default 200 entries) and `clipboard.days` (default 7), pinned
  entries never expire. No cliphist, no `wl-paste --watch`. Reliquary **starts empty**: the
  cliphist history is not imported (decided 2026-12-12).
- **Panel**, Reliquary (`panels/reliquary`, Mod+V and `clipboard toggle` over IPC): newest first, type-ahead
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
- **UI** (mount automatically, then tell: decided 2026-12-12): a toast ("<label> mounted · Open · Eject"; Open shows it in Satchel, nothing opens by itself), a devices list in the quick panel (and the
  bar's tray area while any is mounted) with eject (unmount, then `Drive.PowerOff` when the drive
  allows it) and "busy" with the processes holding it when unmount fails. The file manager's
  places list reads the same service.
- Phones (MTP) and network shares stay with gvfs for now.
- cakeos turns on `services.udisks2` (already pulled in by gvfs) and a polkit rule only if H0's
  run shows the stock rules ask for a password on David's PC.

### 6. Screen recording: Memento (`hecate-memento`)

- A small binary (and a `recorder` service in the shell for its state), replacing
  `scripts/videos/record.sh`:
  - video from `hecate-lens` (output, window or region), encoded with **GStreamer**:
    VA-API (`vah264enc`, `vah265enc`, `vaav1enc` where the GPU has it; the RX 7600 does AV1),
    `x264enc` as the fallback, into MP4 or MKV;
  - audio from PipeWire directly: the default sink's monitor and/or the default source, mixed in
    the pipeline (no `pactl load-module` null sinks to clean up);
  - state on the shell's IPC (`recorder status/start/stop/pause`), not in a QML state file.
- **Starting and stopping**: the existing `record` action (keybind, the region panel's record
  mode, the pad chord View+Menu+LB and the pad shell menu's "record a clip") calls the recorder.
  While recording the bar shows a red dot with the time; click, the same bind or the same chord
  stops. A toast offers "Open" and "Show in folder".
- **Replay buffer** (wanted, decided 2026-12-12): an optional mode that keeps the last N seconds
  in memory and saves them on a chord, which is what "record a clip" means on a console. **N is
  a setting** (default 30 s, from 5 s to 10 min); the buffer holds encoded packets, not frames,
  and Settings shows the memory it will take at the chosen length, codec and quality before
  it is turned on.
- **Codec**: H.264 in MP4 by default (plays everywhere); **AV1 is a setting** (the RX 7600
  encodes it), as are H.265 and MKV.
- Settings › recording: folder, container, codec, quality, audio sources, replay buffer on/off
  and its length.

### 7. Display management: Orrery

- **Settings › displays** (a page in the settings app): the outputs drawn to scale as tiles you
  drag (snapping to edges), and per output mode, refresh, scale, rotation, VRR
  (`adaptive_sync`), HDR when hecate has it, enabled, "focus at startup"; "identify" calls
  `hecate msg identify`. **Mirroring** (needed, decided 2026-12-12): drop a tile onto another to
  mirror it; the mirror shows the source scaled to fit with bars, or stretched (a setting). hecate
  has no mirroring today, so P1c adds it.
- **Apply** goes through `wlr-output-management` (hecate serves it), then a "keep these
  settings?" bar that reverts after 15 s, as every desktop does.
- **Persisting**: `config.toml` is written by Home Manager and read-only, so hecate gains an
  **output state file**, `$XDG_STATE_HOME/hecate/outputs.toml`, merged over the config's
  `[outputs]` at load and on hotplug (P1b). It holds **profiles**: one per set of connected
  monitors, keyed by make/model/serial (not connector names), applied when that set appears
  (kanshi's idea, inside hecate). Nix-declared outputs are **only the defaults**: what is set in
  Orrery wins until it is reset (decided 2026-12-12). A "reset to defaults" button drops the
  state file's entry for the current monitor set.
- hecate-greetd's per-user sync already copies the monitor layout for the greeter; it reads the
  state file too, so the login screen matches.

### 8. The file manager: Satchel (`hecate-satchel`)

**What it is, and the rule it follows.** An iced app (an xdg toplevel, not a layer surface),
drawn with haiiro-iced, that **replaces Dolphin** as David's file manager (2026-12-11), so it
has to be polished enough to live in all day. It is **not a Dolphin clone**: it feels like yazi
(David, same day). The split is:

- **yazi decides how it feels**: keyboard first, Miller columns, no toolbar and no menu bar,
  single-letter keys and prefixed chords with a hint popup, prompts and confirmations in a line
  at the bottom, a status line, tasks in a list (`w`), the cursor remembered per folder, instant
  everything.
- **Dolphin decides what it can do**: everything in the parity table below that a person who
  used Dolphin every day would miss, reached through yazi's model (a key, a prompt, the spot
  pane, a goto entry), not through Dolphin's widgets (no icon view, no details table, no
  sidebar by default, no dialogs where a prompt line does).
- Where the two disagree, the table says which way it went and why.

**Layout.**

- **Three columns** (parent, current, preview), ratio configurable as in yazi (`[mgr] ratio`);
  the preview column holds the embedded viewer or editor (read-only) or a folder listing.
- **Header line**: the path as a crumb (click a part to go there, `Ctrl+L` or yazi's `g Space` to
  type a path, with completion), and the tabs (`t` new, `1`-`9`, `[`/`]`, `{`/`}` swap, middle
  click on a folder opens it in a tab).
- **Status line**: mode (normal, visual, select), the hovered file's permissions, size and mtime
  (or the selection's count and total size), free space on that filesystem, and a running task's
  progress; errors show here for a few seconds instead of a dialog.
- **Linemodes** (`m`, yazi's): what each row shows on its right: size, mtime, btime,
  permissions, owner, or nothing. This is the answer to Dolphin's details view.
- **The spot** (`Tab`, yazi's): a pane over the preview with everything about the hovered file
  (part "Metadata" below). This is the answer to Dolphin's information panel and properties
  dialog.
- **Which-key**: after a prefix key (`g`, `c`, `,`, `m`, ...) a small hint lists what can follow,
  as yazi does.
- **Optional places sidebar** (`[mgr] sidebar = true`, off by default): the same list as the `g`
  goto menu, for mouse use. A photo folder is browsed in the viewer's gallery (`Enter` on an
  image), not in an icon grid here.

**Keys.** yazi's defaults, read from **yazi's `keymap.toml` format** through `hecate-keys` (the
`[mgr]`, `[tasks]`, `[spot]`, `[pick]`, `[input]`, `[confirm]`, `[help]` sections whose commands
exist here; unknown commands are listed, not fatal), so a user's yazi keys carry over:

- move: `h j k l` and arrows, `gg`/`G`, `H`/`L` history back/forward, `J`/`K` scroll the preview;
- find and filter: `/`, `?`, `n`/`N`, `f` filter, `s` search by name, `S` by content (built in, fd's and rg's rules),
  `z` zoxide jump, `Z` fuzzy jump;
- select: `Space`, `v`/`V` visual, `Ctrl+a` all, `Ctrl+r` invert;
- operate: `y` yank, `x` cut, `p` paste, `P` paste overwriting, `-`/`_` symlink absolute/relative,
  `Ctrl+-` hardlink, `d` trash, `D` delete for good, `a` create (`name/` makes a folder), `r`
  rename (a selection opens bulk rename), `u` undo and `U` redo (yazi has no undo; this is
  ours);
- copy text: `cc` path, `cd` folder, `cf` name, `cn` name without extension;
- open: `o`/`Enter` open, `O` open with, `e` the editor app, `;` shell command, `:` shell command
  that waits, `T` terminal here;
- views: `.` hidden, `,` sort prefix, `m` linemode, `Tab` spot, `w` tasks, `~`/`F1` help.

On top of those, a **few desktop chords that clash with nothing** in yazi's map, in the default
keymap and removable: `Ctrl+C`/`Ctrl+X`/`Ctrl+V` (system clipboard, same as `y`/`x`/`p`),
`Ctrl+Z`/`Ctrl+Shift+Z` undo/redo, `F2` rename, `Delete`/`Shift+Delete`, `Ctrl+L`, `Ctrl+T`/
`Ctrl+W`, `Alt+Left`/`Alt+Right`, `Alt+Up`, `F5` reload. Someone coming from Dolphin can work on
day one; the yazi keys are still the way it is meant to be used.

**Mouse.** Click focuses, double click opens (single-click open is a setting), Ctrl/Shift click
and rubber-band drag select, a select marker on hover (as in Dolphin, so the mouse can select
without modifiers), right click opens a context menu with the same actions as the keys (the
menu shows each key, so it teaches them), wheel scrolls, `Ctrl`+wheel changes the row size,
back/forward mouse buttons, middle click opens in a tab, column borders drag.

**The engine (`core`).** What makes it trustworthy:

- **Names are bytes**: paths are `OsString` everywhere; a non-UTF-8 name lists, renames,
  copies and deletes like any other (shown with escapes).
- **Never blocks**: every filesystem call runs off the UI thread; listings stream in (first
  rows first), a slow mount shows a spinner row, and the UI never waits on a disk.
- **Live**: the folders on screen are watched (inotify through `notify`, debounced; polling
  for FUSE/remote mounts where inotify is blind); a change elsewhere shows within 200 ms.
- **Mime in process**: the shared-mime-info database (globs, then magic for the hovered file
  and when globs are ambiguous) read by a crate, not `file` or `xdg-mime` per file, so a 10k
  folder gets its icons without 10k processes.
- **Sorting**: natural (`file2` before `file10`), folders first (setting), by name, size,
  mtime, btime, extension, mime; per-folder sort and hidden setting remembered (Dolphin does
  this, yazi doesn't; it's a setting, default on) in `$XDG_STATE_HOME/hecate-satchel/`, never in
  `.directory` files.
- **Backends** (a small VFS trait): local; **trash** (`trash:///`); **archives** browsed as
  folders by the **archive explorer** (below);
  **remote and devices through GVfs's FUSE mounts** (`$XDG_RUNTIME_DIR/gvfs/`: sftp, smb,
  WebDAV, FTP, MTP phones, Apple devices), mounted with `gio mount` from a "connect to server"
  prompt or the goto menu; on remote mounts thumbnails and content sniffing are off by
  default. This is the answer to Dolphin's KIO.
- **File operations as tasks** (yazi's scheduler, ported or wrapped per F0): copy, move, link,
  trash, delete, extract, compress, chmod/chown. Copy uses `copy_file_range`/reflink where the
  filesystem has it (btrfs, XFS), keeps permissions, times and xattrs, keeps sparse files
  sparse; a move across filesystems copies, checks the size and then removes the source, never
  the other way. Each task shows speed, ETA and the current file, can pause, resume and cancel,
  and a cancelled copy removes its partial file. On a removable drive a task syncs before it says
  "done", and eject waits for running tasks.
- **Conflicts** ask in the prompt line, once per name with "apply to the rest": overwrite (shows
  both sizes and dates), skip, keep both (`name (1).ext`), and for folders merge.
- **Undo** (`u`, `Ctrl+Z`): rename, move, copy (the copy goes to the trash), trash (restores),
  create, link, chmod; a session log of 100 steps; a permanent delete can't be undone and asks
  first.
- **Trash** per the freedesktop spec, including each mount's `.Trash-$UID` (so trashing on a USB
  stick doesn't copy to home); the trash place lists origin and date, restores (to the original
  folder, asking on conflict) and empties; size shown in the status line.
- **Errors**: permission denied, a vanished file, ENOSPC, EIO and a read-only filesystem all end
  the task cleanly with the reason and what was done; the engine has fault-injection tests for
  each.

**Clipboard, the way other apps see it.** yazi's `y`/`x` are internal; here they also put the
files on the **Wayland clipboard** as `text/uri-list`, `x-special/gnome-copied-files` (with
`copy`/`cut`) and `application/x-kde-cutselection`, so a yank pastes in Dolphin, Nautilus, a
terminal and Zen's upload field, and files copied in those apps paste here with `p`. `p` on
clipboard text or an image with no files creates a file from it ("paste as file", asks for the
name). The shell's clipboard history keeps file copies as URI entries.

**Opening files.**

- The **mime database and `mimeapps.list`** decide, as for every other app; `O` lists the
  candidates (defaults first, then other installed apps for the type, then "any app").
- **"Always open with" can't write `~/.config/mimeapps.list`**: cakeos writes that file through
  Home Manager's `xdg.mimeApps` (`modules/desktops/hecate/mime.nix`), so it is a read-only link
  into the Nix store. Choices made at runtime go to **`~/.config/hecate-mimeapps.list`**, the
  desktop-specific file the spec reads first when `XDG_CURRENT_DESKTOP=hecate` (hecate sets
  it). The AppChooser portal (part 1) writes the same file. The Nix defaults stay the base.
- Executables and scripts ask "run, run in terminal, or open"; a `.desktop` file launches only
  when it is executable (trusted), as in Dolphin.
- **Context-menu entries are ours** (decided 2026-12-12): KDE service menus (`kio/servicemenus/`)
  are **not** read. Satchel ships its own entries in its code, each a builtin: extract here,
  extract to, compress, open in Scribe, open in Scry, open with, copy path, set as wallpaper,
  checksums, properties (the spot), new from template, show in terminal. Users can add
  `[[action]]` entries in `hecate-satchel.toml` (a name, a mime/glob match, a command, "for each
  file" or "all at once"), shown in `:`'s completion and the context menu.
- **Builtins over external apps** (David, 2026-12-12): Satchel moves away from running other
  programs for its own features. What runs an external program today is replaced by a library
  where one exists: archives through `libarchive` (no Ark), name search through the `ignore`
  crate's walker and content search through ripgrep's `grep` crates (no `fd`/`rg` processes),
  zoxide's database read directly (no `zoxide` process), PDF pages through a PDF library
  (poppler's or pdfium's bindings, F0 picks), video frames for thumbnails through `hecate-mpv`
  or an FFmpeg binding (no `ffmpegthumbnailer`). What stays external is what isn't an app:
  GVfs (a service) for remote mounts, and the apps you open files with.
- **Terminal here** (`T`): the **default terminal** in the current folder, started through
  `xdg-terminal-exec` (the default-terminal spec; cakeos lists kitty first), falling back to
  `$TERMINAL`. No terminal panel and no linked terminal (decided 2026-12-12).
- **Templates**: `a` offers the files in `~/Templates` (`XDG_TEMPLATES_DIR`) as starting points,
  as Dolphin's "Create New" does.

**Places and goto.** `g` opens the goto hint: home, downloads, documents, pictures, music,
videos, config, `/`; **bookmarks** from `user-places.xbel` (the file KDE's dialogs and Dolphin
use, and where the shell's iCloud entry already goes) plus GTK's bookmarks, read and written so
all three stay in step; **drives** from the udisks service (part 5): mount, unmount, eject, unlock
LUKS; **remotes**: mounted GVfs locations and "connect to server" (`sftp://`, `smb://`,
`davs://`, ...), saved ones listed; **trash**; **recent** folders and files (`zoxide` and
`recently-used.xbel`). `'` + a letter jumps to a mark set with `M` + a letter (built in, the way
yazi's bookmark plugins work).

**Metadata (the spot, `Tab`).** Name, real path and symlink target, size (a folder's total is
computed in the background on request, with file count), permissions as text and octal, owner
and group, times (modified, accessed, created, changed), mime and the app that opens it, the
filesystem and free space; image size and EXIF, media streams and duration, PDF pages (from
`hecate-preview`); **git status** of the file in a repository; checksums (SHA-256, SHA-1, MD5) on
request. In the spot the same keys edit: permissions (`c` chmod prompt with the usual checkboxes
for the mouse), owner and group (through the admin helper below), and **tags, comment and rating**
stored in xattrs the KDE way (`user.xdg.tags`, `user.xdg.comment`, `user.baloo.rating`), so tags
set in Dolphin show here and back. Rows carry small marks for symlinks, read-only, mount points
and git status (modified, untracked, ignored), the git ones read with `gix` off the UI thread and
only inside a repository.

**Search.** `s` (by name, globs or regex, fd's rules) and `S` (by content, rg's rules), both
built in (`ignore` and `grep` crates), stream results into a
search view that behaves like a folder (yazi's model: select, preview, operate on results);
`f` filters the current folder as you type; `z`/`Z` jump. No indexer: Baloo isn't on hecate and
a parallel walk on an SSD is fast enough for a home folder; a search that runs longer than a second shows
its progress and can be cancelled.

**Previews.** Text through the **embedded editor** (part 10a, read-only, with the editor's
syntax highlighting), images, video and audio through the **embedded viewer** (part 10d: stills
native, dithered to haiiro or in colour, a setting; video and audio as a poster or cover that
plays on a key), PDF first page (a PDF library), archives (their listing, from the archive explorer), fonts (a sample), folders (their
listing), JSON/TOML pretty. Thumbnails for the rows' icons and the viewer's gallery use the
freedesktop thumbnail cache (including its `fail/` entries), so Dolphin and GTK share them;
thumbnail jobs (video frames, PDF pages, images) run in process on a pool of at most one per two
cores. Per-type size
limits (no preview of a 4 GB text file beyond its first megabyte). All off the UI thread and
cancelled when focus moves.

**Drag and drop.**

- *In*: accept `text/uri-list` from any app into the folder under the pointer: move on the same
  filesystem, copy across them, `Shift` forces move, `Ctrl` copy, `Ctrl+Shift` link, and with no
  modifier on a different filesystem a small menu (copy, move, link, cancel), as Dolphin asks.
  Dropping on a tab or on a crumb part targets that folder; hovering over a folder during a drag
  for 700 ms opens it (spring-loaded).
- *Out*: be a `wl_data_source` with `text/uri-list` (and `text/plain`), a drag icon of the
  thumbnails, copy/move/link actions, so a file drops into Zen uploads, Discord, Dolphin and
  kitty.
- iced 0.14's winit backend doesn't do Wayland drag and drop out of the box, so **F0 picks a
  route** before F2a: (a) libcosmic's iced fork, which has Wayland DnD through sctk, used only in
  `hecate-satchel`; (b) our own data-device code on winit's Wayland connection, beside winit (the
  pointer serial for `start_drag` is the catch); (c) a patch to winit/iced upstream. The bar: a
  file dragged from `hecate-satchel` into Zen and Dolphin, and from Dolphin in, on headless hecate
  and on David's PC. If only (a) works, David decides whether a second iced is acceptable for
  one app (decision after F0).
  **Decided 2026-12-12: route (b)** on stock iced; F0 and X0 passed it against Dolphin, Firefox,
  Thunar and Nautilus. X0's findings 1 to 4 are what F2a's module must get right.
- **One iced everywhere?** David asked (2026-12-12) whether libcosmic's iced could carry
  everything instead of being a second copy for Satchel. So F0 also reports what moving
  **everything** to the fork would cost, for him to pick "one iced everywhere" or "two": the kit
  (`haiiro-iced`) and every app on it, the shell's layer surfaces (we use `iced_exwlshell`;
  libcosmic has its own layer-shell path through sctk, so every panel's surface code changes),
  the CakeOS installer (it copies the kit), the version gap between the fork and upstream iced
  0.14 and how often the fork rebases, what the fork adds or changes that the kit relies on
  (renderer, text, theming), build time and closure size, and who keeps it working. F0
  measures, it doesn't move anything.

**Archive explorer** (builtin, no Ark; David, 2026-12-12, "like yazi already has"). An
archive is a folder you can walk into with `l`/`Enter`, through `libarchive` (a library), and
`sevenz-rust2` (a pure Rust library) for 7z with a password, which libarchive can neither read
nor write (decided 2026-12-12):

- **Read**: zip, tar (gz, xz, zst, bz2, lz4), 7z, rar (read only), iso, cpio, deb and rpm; nested
  archives open in place (a zip inside a tar); the columns, linemodes, spot and previews work
  inside as anywhere else (a text file previews from the archive without extracting all of it).
  Listing streams, so a 100k-entry tarball opens fast. Encrypted zip and 7z ask for the password
  in the prompt line (a 7z with encrypted names asks before it lists).
- **Extract**: yank from inside an archive and paste anywhere (only those entries are
  extracted), "extract here" (smart: one top-level folder stays one folder; loose files go into a
  folder named after the archive), "extract to" (a path prompt), all as tasks with progress,
  conflicts and undo.
- **Create**: "compress" on a selection asks for a name whose extension picks the format (zip,
  tar.gz, tar.xz, tar.zst, 7z), with level and an optional password for zip/7z (AES-256; a
  7z's names are encrypted too).
- **Change**: paste into an open archive or delete inside it rewrites the archive (to a temporary
  file, then replaced), for the writable formats; rar and iso stay read only.
- **Safety**: entries with absolute paths, `..`, or symlinks pointing outside the target are
  refused (zip-slip), devices and setuid bits are never extracted, and a zip bomb is stopped by a
  size ratio limit.

**Bulk rename.** `r` on a selection opens the **editor widget in edit mode** in a prompt pane
with one name per line (yazi's bulk rename, without leaving for `$EDITOR`); saving shows the
changes as a list (old → new, clashes in red) and applies them as one undoable task.

**Admin** (wanted, decided 2026-12-12). A folder you can't write shows that in the status line.
Root-owned operations (copy or move into a root-owned folder, rename or delete root's files,
chmod, chown) go through **`hecate-satchel-helper`**, a polkit-checked helper that asks for your
password: one polkit action per verb, paths passed as open file descriptors where it can (so a
swapped symlink can't redirect it), each run shown in the task list as "as root". Nix-managed
paths (`/nix/store` links, `/etc` entries from NixOS) are refused with the reason, the way Scribe
points them out; `/etc/cakeos` is allowed.

**Integration.**

- **One process, many windows**: a second `hecate-satchel` call opens a window (or a tab, a
  setting) in the running instance over D-Bus, which is what makes opening a folder instant.
- **`org.freedesktop.FileManager1`** (`ShowFolders`, `ShowItems`, `ShowItemProperties`), so Zen's
  "show in folder", Steam's "browse local files" and every other app that asks land here with the
  file selected.
- Default for `inode/directory` through `defaultApps.fileManager` once David's trial passes
  (T2); the desktop entry has a "new window" action.
- `hecate-satchel --chooser-file <f>` writes the chosen path(s) and exits, and `--cwd-file`
  writes the last folder on quit (yazi's flags, for shell "cd on quit").
- **Session**: open tabs and their folders are restored on start (a setting, default on).
- **Pad**: a pad layout (G6's pattern) for browsing and opening from the couch; operations that
  need typing use the on-screen keyboard (part 10c).
- Reduced motion and Game Mode cut its animations like the shell's.

**Dolphin parity, row by row.** What a Dolphin user has, and where it went:

| Dolphin | hecate-satchel | How |
| --- | --- | --- |
| Icons / compact / details views | **not copied** | Miller columns + linemodes (`m`); photo folders in the viewer's gallery |
| Split view (F3) | **no** (decided 2026-12-12) | tabs + yank/paste do the job |
| Places panel | yes | `g` goto (+ optional sidebar), `user-places.xbel` shared |
| Breadcrumb / editable location bar | yes | header crumb, `Ctrl+L` |
| Tabs, restore on start | yes | `t`, `1`-`9`, session restore |
| Information panel, properties dialog | yes | the spot (`Tab`) |
| Permissions / owner editing | yes | spot, admin helper for root |
| Checksums | yes | spot, on request |
| Folder size | yes | spot, background count |
| Filter bar (Ctrl+I) | yes | `f` |
| Search (Baloo + file name) | yes, no indexer | `s` fd, `S` rg, results as a folder |
| Tags, ratings, comments | yes | KDE xattrs, compatible |
| Version control plugin | yes | git marks and spot status (`gix`) |
| Undo (Ctrl+Z) | yes | `u` / `Ctrl+Z`, 100 steps |
| Trash with restore, per-mount trash | yes | `trash:///` backend |
| Copy/move with conflicts, pause, ETA | yes | tasks (`w`), prompt-line conflicts |
| Drop menu (copy/move/link) | yes | by modifier, menu across filesystems |
| Spring-loaded folders, drop on tabs | yes | 700 ms hover |
| Copy/paste with other apps | yes | uri-list + gnome + kde clipboard formats |
| Paste clipboard text/image as a file | yes | `p` with no files |
| "Create New" from templates | yes | `a` with `~/Templates` |
| Batch rename | yes | editor widget, undoable |
| Service menus (Ark compress/extract, ...) | **ours** (decided 2026-12-12) | builtin entries in Satchel's code + user `[[action]]`; KDE service menus not read |
| Archives as folders (KIO), Ark | yes, builtin | the archive explorer: browse, extract, create, change |
| Network (sftp, smb, WebDAV), MTP (KIO) | yes | GVfs FUSE mounts + connect prompt |
| Mount / unmount / eject, LUKS | yes | udisks service (part 5) |
| Terminal panel (F4) | **no** (decided 2026-12-12) | "terminal here" (`T`) only |
| Open terminal here | yes | `T`, the default terminal |
| Previews and thumbnails | yes | embedded viewer/editor, shared thumbnail cache |
| Show hidden, sort per folder | yes | `.`, `,`, remembered per folder |
| Select markers on hover, rubber band | yes | mouse |
| Single-click open | setting | off by default |
| Open with, set default | yes | `O`, `hecate-mimeapps.list` |
| FileManager1 D-Bus ("show in folder") | yes | single instance |
| Recent files / locations | yes | `recently-used.xbel`, zoxide |
| Admin mode (kio-admin) | yes | `hecate-satchel-helper` (polkit, asks for the password) |
| Disk usage (Filelight) | later | folder size in the spot; a treemap is out of scope |
| Activities, KDE Connect menu | no | not on hecate |
| Toolbar, menu bar, configurable toolbar | **not copied** | keys, which-key hints, context menu |

**Reusing yazi.** yazi is MIT, and its crates (`yazi-fs`, `yazi-shared`, `yazi-scheduler`,
`yazi-config`, ...) are published, but they are internal crates versioned with yazi (26.x) with
no stable API, and some pull the TUI stack. F0 checks whether `yazi-fs` and `yazi-scheduler`
build without ratatui and do what we need; if yes, they are pinned and wrapped; if not, the logic
is ported with credit. Either way the keymap format is yazi's.

**Lua plugins: a later task, with a stub now** (decided 2026-12-12). yazi's plugins are written
against its TUI (`ui.*` widgets, the `cx` context, `ya.*` with terminal previews). Running them in
a GUI means emulating a terminal UI API, and most popular plugins are previewers we draw natively
anyway. So the waves only leave room for it: F1b defines a `Plugin` trait at the two places a
plugin would hook in (an entry command from the keymap's `plugin <name>`, and a fetcher that adds
to a file's metadata), parses `[plugin]` in the config and yazi's `plugin` keymap commands, and
reports them as "plugins aren't supported yet" in the help instead of failing. **L1** (after
Wave 4, not scheduled) would host "functional" plugins only (entry and fetcher plugins through
`mlua` with a small `ya` subset), never the UI ones.

**As the portal's file chooser** (`hecate-satchel --portal`, F3): the same browser with a bottom
row: file name field (save), the filters as a select, the portal's `choices` as toggles and
selects, and Open/Save; Enter chooses, Escape cancels, overwrite asks. Directory mode picks
folders. It opens as a dialog child of the app's window (xdg-foreign), starts in
`current_folder` or the last folder for that app, and returns through the portal. Places: XDG
folders, GTK bookmarks, mounted drives from part 5.

### 9. "The screencast program": Lens

Read as **one place for everything the capture path does**, **Lens**, a panel in the shell
(an app window if it grows):

- **record**: start a recording of a screen, window or region with audio choices; the replay
  buffer switch;
- **who is capturing now**: every live capture from the compositor's `capture-sessions` event and
  every portal ScreenCast session, with "stop" (privacy control);
- **library**: recent recordings and screenshots with thumbnails, open, show in files, delete;
David confirmed this reading (a) on 2026-12-12: no live streaming, no casting to a TV, no
OBS-like studio.

### 10. Native apps: editor, process monitor, network and Bluetooth, viewer

(Added 2026-12-11 at David's request.) Four iced apps drawn with haiiro-iced, each an xdg
toplevel with a desktop entry, a pad layout (G6's pattern, the kit's `haiiro_iced::pad`) and
the haiiro look. **Pad input comes from the shell** (decided 2026-12-13): in pad mode the shell
forwards `haiiro_iced::pad::Cmd`s to the focused app window that asked for them; apps never open
the pad devices (G1's owner check would take them for games). **Reuse first** (David, 2026-12-12): each app is standalone, but takes what the
shell, the kit and the shared crates already have before writing its own (Ley is pages of the
settings app on the shell's services; Wisp's numbers are the meters'; Satchel and Scry share
previews; every app reads `hecate-keys`). They share code instead of each growing its own copy:

| Shared crate | What it holds | Users | Task |
| --- | --- | --- | --- |
| `crates/hecate-keys` | yazi's `keymap.toml` format: parser, sections, chords, the help list; unknown commands listed, not fatal | `hecate-satchel`, the editor, the viewer, the process monitor | F1b |
| `crates/hecate-preview` | mime by content, the freedesktop thumbnail cache (moved out of the shell's `services/images/thumbs.rs`, which then uses it), `syntect` highlighting, image decode and EXIF, folder listing for galleries | `hecate-satchel` previews, the viewer's gallery, the editor's highlighting, the shell | V1 |
| `crates/hecate-mpv` | an iced widget hosting libmpv (subsurface, software fallback; V0), with a small command/property API and events | the viewer; `hecate-satchel` video preview if V0's numbers allow it | V1 |
| `crates/hecate-scribe` (library) | the **editor widget**: buffer, syntax highlighting, find, selection, a read-only mode for previews and the edit mode with modal keys; the `hecate-scribe` binary wraps it | `hecate-scribe`, `hecate-satchel`' text preview, the file chooser's preview | E1 |
| `crates/hecate-scry` (library) | the **viewer widget**: one file shown by the right path (native still or `hecate-mpv`), zoom/pan/rotate, a preview mode (no chrome, play on a key), info; the `hecate-scry` binary wraps it | `hecate-scry`, `hecate-satchel`' media preview, the file chooser's preview | V2 |
| `crates/hecate-sysinfo` | the sampler behind the bar's ☼ window (`panels/bar/resources.rs`) and the meters widgets (`panels/widgets/sampler.rs`), grown to processes and GPUs; both shell call sites move to it | the shell, the process monitor | M1 |

#### 10a. Text editor: Scribe (`hecate-scribe`)

**Two layers** (David, 2026-12-11: the editor must be embeddable): an **editor widget** in
`crates/hecate-scribe`'s library (E1) that any iced app can place, and the **app** around it (E2).
The file manager's text preview is that widget in **read-only mode**: scroll, find, select and
copy, the same highlighting, no cursor edits and no save; `e` opens the file in the app (open
question 19 asks whether the pane may switch to editing in place). The file chooser's preview
uses it too.

**What it is.** A small editor for config files and quick edits, not an IDE: CakeVim (nvf) stays
the editor for real work. Opens from the file manager (`e`) and from `hecate-scribe <file>[:line]`.
**nvim stays `defaultApps.textEditor`, `$EDITOR` and `$VISUAL`** (decided 2026-12-12); Scribe is
not made the default. Today `$EDITOR` is actually `nano` on hecate: the Home Manager
`sessionVariables` that set nvim only reach POSIX shells, and the login shell is nushell, so
NixOS's default wins. T4 fixes that, separately from the waves. The file manager's bulk rename uses the widget directly.

**Keys: the file manager's.** Read from the same `keymap.toml` through `hecate-keys`, under an
`[editor]` section with yazi-style defaults: a **normal** mode where `h j k l`, `gg`/`G`, `/`,
`n`/`N`, `y`/`x`/`p`, `v` (visual), `u`/`Ctrl+r`, `:` (commands: `w`, `q`, `wq`, `e <file>`,
`set`) work as they do in the file manager, and an **insert** mode (`i`, `a`, `o`; Escape
leaves). Tabs as in the file manager (`t`, `1`-`9`). **Modal by default** (decided
2026-12-12); `editor.modal = false` gives insert only with Ctrl chords for anyone who wants it.

**Capabilities.**

- **syntax highlighting** in both modes (widget): the widget's own text area on the haiiro cell
  grid (IBM VGA 8x16, the kit's fixed-width model, not iced's `text_editor`, whose highlighter
  can only set colour and font; decided 2026-12-12), coloured by `hecate-preview`'s `syntect` grammars (TOML, Nix, JSON, YAML, INI, shell, Rust,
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
  through a polkit-checked helper (`hecate-scribe-helper`, copy to a temp file then an atomic
  rename by the helper, owner and mode kept). Kept (decided 2026-12-12);
- large files (> 20 MB) open read-only; binary files are refused with a hex hint.
- Pad: browsing and reading work with the pad (scroll, find next, tabs); typing needs a keyboard
  or the pad's on-screen keyboard (part 10c).

#### 10b. Process monitor: Wisp (`hecate-wisp`)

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
- **Game Mode view** (approved 2026-12-12): a **small overlay over the game**, not a page of the
  window. It is **a panel of hecate-shell** (`wisp`: overlay layer, a corner of the focused
  output, no keyboard focus, click-through) and, once opened, **a page of the pad shell menu**,
  because the shell owns the pad while a game runs (G1's owner check, the menu's grab); a
  separate process that read the pad itself would be taken for a game. Both draw the model and
  view in `hecate_wisp::overlay`; `hecate-wisp --overlay` only asks the shell to toggle it
  (decided 2026-12-13, see decisions.md). It shows CPU and GPU
  load, CPU and GPU temperatures, RAM (and VRAM), the **frame rate** when it is available, and
  the **top few processes** by CPU. It is **off by default**; it is toggled from the pad shell
  menu, a pad chord and a keybind, and is fully usable with the pad once opened (pick a process,
  end it with a confirm, change its priority). The frame rate comes from hecate: the commit rate
  of the focused fullscreen surface (for gamescope, its own output rate), a new field P1b adds to
  the window info.

**Actions.** Signals (TERM, KILL, STOP, CONT, HUP, INT, USR1/2) to one process, a selection or a
whole unit (`systemctl --user stop` for user units, `kill` per pid otherwise); **priority**: nice
(-20 to 19) and I/O class/priority (`ioprio_set`), and for a unit its `CPUWeight`/`IOWeight`
through systemd. Raising priority or touching other users' processes needs privileges: a small
polkit-checked helper (`hecate-wisp-helper`, one action per verb, the target pid re-checked by
start time so a reused pid is refused); it asks for the password through polkit. **Allowed for
other users' and root's processes** (decided 2026-12-12). Killing hecate,
hecate-shell or the session's own services asks twice.

Keys through `hecate-keys` (`j`/`k` move, `K` kill menu, `n` nice, `t` tree, `g` Game Mode
view, `/` filter, `~` help).

#### 10c. Network and Bluetooth: Ley

**What it is.** The full manager behind the quick panel's Wi-Fi and Bluetooth lists, which stay
for the quick toggles. It builds on the shell's existing services (`services/network`, NM over
D-Bus; `services/bluetooth`, BlueZ), so it lives **in the settings app** as two pages, Settings ›
network and Settings › bluetooth, with a desktop entry ("Network") and `hecate-shell msg
settings open network` to open them; a separate binary would duplicate both services (decided
2026-12-12: reuse as much as possible).

**Network.** Wi-Fi: scan list with strength, security and band, connect (WPA2/3 personal,
**WPA enterprise** 802.1X with PEAP/TTLS/TLS fields), hidden networks, forget, share as a QR
code. Saved connections: edit autoconnect and priority, metered, MAC randomisation, IPv4/IPv6
(auto or manual addresses, DNS, routes), proxy. Ethernet with the same page. **VPN**
(decided 2026-12-12: Tailscale first, WireGuard and OpenVPN welcome, no hotspot):

- **Tailscale** (cakeos already runs `tailscaled` on every machine): up/down, the signed-in
  account and tailnet, the exit node (pick one, or none; "allow LAN access"), the peers with
  their Tailscale IPs and MagicDNS names (copy either, online state, OS), and the login link
  when it needs one. Read and set through tailscaled's **LocalAPI** on its unix socket (what the
  `tailscale` CLI uses); changing settings needs the user to be tailscaled's **operator**, which
  T2 sets in cakeos (`services.tailscale.extraSetFlags = [ "--operator=<primary user>" ]`).
  Tailscale shows in the quick panel's VPN list beside the NM ones.
- **WireGuard** (import a `.conf`, or create one: keys generated, peers edited) through NM's
  native WireGuard.
- **OpenVPN** by importing a `.ovpn` through NM's openvpn plugin (cakeos adds the plugin); other
  NM VPN plugins listed if installed.
- connect/disconnect and "on with this Wi-Fi" for the NM ones.

**No hotspot.** Connectivity check and the public IP (already in the service).

**Bluetooth.** Adapters (power, name, discoverable), devices grouped as connected, paired and
nearby, with type icons and battery (already read). **Pairing**: the shell registers a **BlueZ
pairing agent** (`org.bluez.Agent1`, which the service lacks today, so PIN and passkey devices
fail) whose prompts (confirm a passkey, type a PIN, authorise a service) are shell dialogs, so
they also show when the app is closed. Trust, block, rename, forget; audio devices offer the
profile (A2DP / HFP) through the audio service; the AirPods extras stay with librepods.

**Pad.** Every list and toggle is reachable with the pad (G6's pattern). Passwords and PINs
need text entry from the pad, so W2 adds an **on-screen keyboard** part to haiiro-iced's pad
layer (D0 draws it first), which Scribe, the launcher, Satchel's prompts and the file chooser
then use. Not Steam's keyboard (only there while Steam runs).

**The dual-stick keyboard** (decided 2026-12-12). It follows the twin-stick keyboard of
**CakeTV**, David's own controller-first browser (C++/Qt, source uploaded 2026-12-12, kept for
reference in project files `hecate-portal/osk-reference/`: `SplitKeyboardModel.{h,cpp}`,
`SplitKeyboardPanel.qml`, `test_keyboard.cpp` and the README). The archive carries no licence
file, but it is **David's own code and he allows any of it to be used** (2026-12-12), so W2 may
port its model and tests to Rust directly, not only follow the design. What it does, as CakeTV does it:

- **Two halves of 4 rows × 5 columns**, side by side, left hand and right hand of a QWERTY
  keyboard (`q`-`t` / `y`-`p` on the first row, `a`-`g` / `h`-`'`, `z`-`b` / `n`-`?`, and the
  digits `1`-`5` / `6`-`0` as the bottom row on every layer).
- **Each stick points absolutely at a key of its half**: full deflection reaches the corners.
  Per axis the key is `round(centre + v × (centre + 0.49))`, clamped, with a **0.12 deadzone**
  so a resting stick doesn't flicker across a row boundary. The key under each stick is lit
  (its half's accent, a bigger key, bold label).
- **At rest a stick sits on the home row**, on its middle key: `d` on the left, `k` on the right
  (David, 2026-12-12). This is the one place the kit leaves CakeTV's model: four rows have no
  middle row (`centre` is 1.5), CakeTV rounds that half up and rests on `c` and `,`, the kit
  rounds the row's half **down**. So up past half is the top row, a light push down is the third
  row and all the way down is the digits. CakeTV's test "the 4-row center (1.5) rounds to row 2"
  becomes row 1 when W2 ports it.
- **Typing**: the left half's key with **LT or LB**, the right half's with **RT, RB or A**.
  Triggers type on the press edge (crossing 0.55), so a held trigger types once.
- **B** backspace, **X** space, **Y** cycles the layer **abc → ABC → #+=**; capitals are
  **one-shot** (after one capital it drops back to abc). The `#+=` layer holds
  `! @ # $ % ^ & * ( )`, `` - _ = + / \ : ; " ` ``, `[ ] { } ~ < > | € £`.
- **Menu** is Enter: it submits and closes the keyboard. **View** closes it without submitting.
  The **d-pad** moves the text caret.
- It **opens by itself** when a text field gets focus in pad mode, and **closes by itself** when
  that field loses focus (CakeTV polls focus every 600 ms; the kit gets focus events, so no
  poll). It also opens on demand (CakeTV uses Y outside the keyboard; here a pad chord that G7
  assigns). The layer name sits between the halves, with the button hints.
- There is **no prediction and no key repeat** in CakeTV, and the kit doesn't add any in this
  plan.

What the kit adds on top, because it serves a whole desktop rather than one browser: the haiiro
look from D0's board instead of CakeTV's colours; the button map lives in the per-controller pad
maps (G12's), so it follows each controller's real labels and can be changed (CakeTV's map is
the default). **QWERTY only**: D0 found that a layout which only moves letters (QWERTZ, AZERTY)
would fit the 5-column halves, but letters beyond a to z need a layer of their own after `#+=`
(the three layers are full), which this plan doesn't add. Text goes to the focused field through the kit when the field
is ours (Scribe, Satchel's prompts, Ley, the launcher) and through `zwp_virtual_keyboard` into
other apps. The model is pure and unit-tested like CakeTV's (`indexForStick`, one-shot shift,
layer cycling).

#### 10d. Image and media viewer: Scry (`hecate-scry`)

**Two layers** (David, 2026-12-11: the viewer must be embeddable): a **viewer widget** in
`crates/hecate-scry`'s library (V2) that shows one file by the right path, and the **app**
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

**Embedding mpv (decided 2026-12-12 after V0).** libmpv's render API (`mpv_render_context`,
OpenGL) drawing into a **Wayland subsurface** of the iced window, placed below the iced surface,
which keeps a transparent hole and draws controls on top. Geometry is applied on iced's thread
before iced commits; resizes are synced (`wl_subsurface.set_sync` during a resize, waiting at
most one output frame for mpv's frame at the new size, a stretched frame covering the rest). The
surface comes from winit's `wl_display` and `wl_surface`. **Fallback**: mpv's software render API
into an iced image when there is no GPU (lavapipe VMs; fine at 1080p, not 4K). The dmabuf and
readback routes are dropped. Animated images loop with `loop-playlist`, not `loop-file`.
Numbers: `plan/hecate-portal/results/V0.md`.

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
  "**Portal and services**" row: file manager (columns with each linemode, the spot, goto and which-key hints, the prompt line with a conflict, tasks list, trash, search results, bulk rename, connect to server, drop menu, context menu, help), file chooser (open,
  save, folder), clipboard panel (desktop and pad), drives toast and devices list, LUKS dialog,
  displays page, recorder bar state and Lens, share picker with live previews, portal
  dialogs (access, global shortcuts, background app, wallpaper, open with), capture indicator,
  and the apps of part 10: editor (normal, insert, find/replace, read-only Nix bar), process
  monitor (overview, processes tree, the Game Mode overlay over a game, pad-driven), Settings › network and
  bluetooth (Wi-Fi list, connection editor, VPN import, pairing dialogs), the pad's on-screen
  keyboard, viewer (single image, gallery, video with controls, audio with cover).
- The haiiro design system (tokens in `theme/haiiro.nix`, the kit's parts in hecate's
  `haiiro-iced` gallery). New kit parts D0 is expected to need: a tree/column list with
  selection, a path crumb, a progress row for tasks, a monitor-layout canvas, graphs (per-core CPU, history lines), a
  sortable table/tree, the dual-stick on-screen keyboard for the pad (CakeTV's twin-stick layout: two 4×5 halves, the lit key per stick, the layer name and button hints between them), media controls (seek bar, volume).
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
| F0 | **Satchel spike** (file manager): an iced window on hecate with drag and drop in and out by routes (a), (b), (c); `yazi-fs`/`yazi-scheduler` without the TUI; listing 100k files with inotify on; files copied to and pasted from Dolphin through the clipboard formats; a GVfs sftp mount listed without blocking; in-process shared-mime-info against `file` on 10k files; one image and one text preview; the cost of moving the kit, the shell and every app to libcosmic's iced (part 8, "One iced everywhere?") | `spike/files/` (deleted after) | — | Opus | high | Decides the riskiest route of the plan |
| D0 | **Design boards** for every new surface (list under Design references), desktop and pad where the part has a pad layout | `docs/plans/hecate-portal/mockup-src/` (cakeos), the canvas | — | **Fable** | high | Visual fidelity; the one Fable task |
| H0 | **David's PC script**: dmabuf formats/modifiers per output, `vainfo` encoders, a `dbus-monitor` log of the portal calls while he uses Zen, Discord, OBS and Steam, what happens on plugging a USB stick (polkit asks or not), `mpv --hwdec=vaapi` on a 4K HEVC and an AV1 file, amdgpu `gpu_metrics` and DRM fdinfo keys, which Wi-Fi/Bluetooth chips and whether a passkey device pairs today | `docs/plans/hecate-portal/h0/` (cakeos) | — | Sonnet | medium | A script and a short report |
| V0 | **libmpv-in-iced spike** (part 10d): libmpv's render API on a subsurface of an iced window, versus a dmabuf into a wgpu texture, versus mpv's software render; an animated WebP, a 4K video, a resize storm, and an mpv view embedded in a sub-rectangle that moves and is clipped (the file manager's preview pane) on headless hecate (lavapipe) and on David's PC; numbers: time to first frame, CPU at 4K60, frame sync while resizing | `spike/mpv/` (deleted after) | — | Opus | high | Picks the viewer's embedding route; subsurface sync with iced is the unknown |
| X0 | **Wave 0 review**: rerun P0's, F0's and V0's measurements, check the DnD claim on a second client, D0 against the design system | none | P0, F0, V0, D0 | Opus | high | Independent check before the routes are fixed |
| **Decision**: David approves the boards, the DnD route and the mpv route | | | | | | |
| **Wave 1** | | | | | | |
| P1a | **Compositor capture work** (part 2): P0's fixes, frames for hidden windows, captures under lock, `capture-sessions` IPC event and stop | `crates/hecate/src/handlers/image_copy_capture.rs`, `protocols/screencopy.rs`, capture arms in `crates/hecate/src/ipc` | P0 | Opus | high | Compositor rendering and a privacy rule |
| P1b | **Compositor glue**: client-registered binds with press/release events (for GlobalShortcuts), `notify-activity` action, the output state file and profiles, a frame-rate field (commit rate) in the window info for Wisp's overlay | `crates/hecate/src/config/`, bind and idle arms in `crates/hecate/src/ipc`, `crates/hecate/src/input` (binds) | — | Opus | high | Input and config in the compositor; must not leak keys |
| P1c | **Output mirroring** in hecate (part 7, decided 2026-12-12): an output can mirror another (scaled to fit with bars, or stretched), set in the output state file, `[outputs."<name>"] mirror = "<source>"` and over IPC; the mirror is a copy of the source's frame, not a second layout | `crates/hecate/src/backend/mirror.rs`, the mirror arms of `crates/hecate/src/config/` and `ipc` | — | Opus | high | Rendering one output's frame on another, per backend |
| C1 | **Lens library** (`hecate-lens`) + CLI (part 2) | `crates/hecate-lens/` | P0 | Opus | high | Shared by four users; PipeWire negotiation |
| P2 | **Crossroads skeleton** (portal) + Settings, Inhibit (portal side), Notification, AppChooser and Access (portal side and the shell call contract; their dialogs are P4's, decided 2026-12-12); `hecate.portal`, D-Bus + systemd files, portals.conf, Nix | `crates/hecate-crossroads/` (core + those interfaces), `resources/hecate-portals.conf`, `nix/portal.nix` | — | Opus | high | The D-Bus contract every later portal task hangs on |
| F1a | **Satchel engine** (part 8, "The engine"): VFS (local, trash, GVfs FUSE; the trait the archive backend plugs into), streaming listing, watching, in-process mime, natural sort, tasks (copy/move/link/trash/delete/extract/compress/chmod) with reflink, verification, pause/cancel and conflicts, undo log, per-mount trash, clipboard formats; fault-injection and property tests | `crates/hecate-satchel/src/core/{vfs,ops,tasks,trash,undo,clipboard,mime}` | F0 | Opus | high | Where data can be lost; needs the strongest model and tests |
| F1b | **Satchel model**: the yazi-format keymap as the shared `hecate-keys` crate (part 10), config, openers and `hecate-mimeapps.list`, user actions (KDE service menus are not read, decision 22), places/bookmarks (`user-places.xbel` + GTK), marks, fd/rg/zoxide search, tags/comments/ratings in xattrs, git status (`gix`), per-folder view state, session, the Lua plugin stub (part 8) | `crates/hecate-satchel/src/core/{keys,config,open,places,search,meta,git,state,plugin}`, `crates/hecate-keys/` | F0 | Sonnet | high | Well-specified pieces with tests |
| F1c | **Satchel archive explorer** (part 8): `libarchive` backend on F1a's VFS trait (`sevenz-rust2` for encrypted 7z), nested archives, streaming listing, passwords, extract (selected, here, to), create, change in place, zip-slip/bomb guards with fuzz and fixture tests; no Ark | `crates/hecate-satchel/src/core/archive/` | F0 (F1a's VFS trait) | Opus | high | Untrusted input that writes to disk |
| S1 | **Clipboard and udisks services** (parts 4 and 5, no UI) with fixtures | `crates/hecate-shell/src/services/{clipboard,udisks}` | — | Sonnet | high | Two D-Bus/Wayland services, clear specs |
| V1 | **`hecate-preview` + `hecate-mpv` crates** (for Scry and Satchel) (part 10): mime, thumbnail cache (the shell's `services/images/thumbs.rs` moves here and the shell uses it), `syntect` sets, decode/EXIF, gallery listing, the native still decoder and image widget (zoom, pan, rotate, decode-ahead) the viewer and the file manager share; the libmpv iced widget (subsurface, software fallback) | `crates/hecate-preview/`, `crates/hecate-mpv/`, `crates/hecate-shell/src/services/images/thumbs.rs` | V0 | Opus | high | Two shared crates; the mpv widget carries V0's route |
| M1 | **`hecate-sysinfo`** (part 10b): one sampler for the bar's ☼ window, the meters widgets and the monitor; processes, cgroups/units, amdgpu metrics and DRM fdinfo, hwmon, pressure; `hecate-wisp-helper` (polkit, per-verb actions, pid + start-time check; may act on other users' and root's processes after the password) | `crates/hecate-sysinfo/`, `crates/hecate-wisp/helper/`, `panels/bar/resources.rs`, `panels/widgets/sampler.rs` | — | Sonnet | high | Well-specified /proc and sysfs parsing with fixtures; the helper is small but checked in X1 |
| W1 | **Ley services** (network and Bluetooth) (part 10c): BlueZ pairing agent with shell dialogs, NM connection editing (IP, DNS, 802.1X, metered), Tailscale through tailscaled's LocalAPI (status, up/down, exit node, peers), WireGuard create/import, OpenVPN import; no hotspot; fixtures for each | `crates/hecate-shell/src/services/{network,bluetooth}`, pairing dialog arm | — | Opus | high | A pairing agent and credential handling: security edges |
| X1 | **Wave 1 review**: capture under lock, bind registration can't see other keys, portal object paths and request lifetimes, clipboard secrets, udisks never mounts while locked, the Wisp, Scribe and Satchel helpers can't be steered at other files or pids (symlink swaps, reused pids), the pairing agent never auto-accepts | none | P1a to S1, P1c, F1c (archive guards), V1, M1, W1 | Opus | high | Security-relevant foundations |
| **Wave 2** | | | | | | |
| P3 | **ScreenCast + Screenshot portals**, restore tokens, share picker with live previews, capture dot in the bar, xdpw removed | `crates/hecate-crossroads/src/{screencast,screenshot}`, `crates/hecate-shell/src/panels/share`, bar capture arm | C1, P1a, P2 | Opus | high | The most used portal; picker + PipeWire |
| P4 | **GlobalShortcuts, Background, Wallpaper portals** + their dialogs, **the access and open-with dialogs** for P2's Access and AppChooser (on P2's `portal ask` contract; then `hecate-portals.conf` moves those two from `gtk` to `hecate`), and the Settings › shortcuts page | `crates/hecate-crossroads/src/{global_shortcuts,background,wallpaper}`, `crates/hecate-shell/src/panels/portal/`, settings page | P1b, P2 | Opus | medium | Assembly on P1b's contract |
| E1 | **Scribe widget** (part 10a): embeddable `hecate-scribe` library, read-only (preview) and edit modes, syntax highlighting with the haiiro theme, find, selection, modal keys from `hecate-keys`, large-file handling | `crates/hecate-scribe/src/widget/`, `crates/hecate-scribe/src/lib.rs` | F1b, V1 | Opus | high | Text editing correctness; every text preview hangs on it |
| V2 | **Scry widget** (part 10d): embeddable `hecate-scry` library, native still path and `hecate-mpv` path chosen per file, zoom/pan/rotate, preview mode (poster/cover, play on a key, one reused mpv), info | `crates/hecate-scry/src/widget/`, `crates/hecate-scry/src/lib.rs` | V1 | Opus | high | Two render paths behind one widget, embedded in other apps |
| F2a | **Satchel browser**: columns, header crumb and tabs, status line, linemodes, which-key hints, the prompt line (input, confirm, conflicts), the spot, previews (the editor and viewer widgets, `hecate-preview` for the rest), mouse (markers, rubber band, context menu), DnD by F0's route with the drop menu and spring-loaded folders, search view, `hecate-satchel` binary | `crates/hecate-satchel/src/{ui,preview,dnd}` | F1a, F1b, F1c, V1, E1, V2, D0 (starts on the columns before E1 and V2 merge) | Opus | high | Large UI, keyboard model, DnD |
| S2 | **Reliquary panel** (clipboard history), **drives UI** (toast, devices list, LUKS dialog), launcher clipboard mode on the new service, pad layouts | `crates/hecate-shell/src/panels/{reliquary,devices}`, launcher clipboard arm | S1, D0 | Sonnet | high | Repeats existing panel patterns |
| S3 | **Idle and lock rules** (part 3): pad activity, logind idle inhibitors, Game Mode, portal Inhibit, capture holds screen off, `lock.beforeSleep`, `idle.lockedScreenOff`, the session menu's inhibitor list | `crates/hecate-shell/src/services/idle*`, `crates/hecate-shell/src/panels/lock/{idle,sleep}.rs`, session menu arm | P1b, P2 | Opus | high | Rules with security edges (never sleep unlocked) |
| X2 | **Wave 2 review**: a window shared from a hidden workspace keeps updating, restore tokens can't be replayed by another app, shortcut dialog can't be spoofed, each idle rule row tested, clipboard panel shows no secrets, the editor widget's read-only mode can't write, the preview pane never starts mpv until asked | none | P3 to S3, E1, V2 | Opus | high | Privacy and lock rules |
| **Wave 3** | | | | | | |
| F2b | **Satchel integration and finish**: tasks list (`w`), trash place, bulk rename on the editor widget, connect to server, drives and remotes in goto, terminal here (default terminal), templates, admin operations through `hecate-satchel-helper`, single instance, `org.freedesktop.FileManager1`, desktop entry, `--chooser-file`/`--cwd-file`, session restore, pad layout | `crates/hecate-satchel/src/{app,dbus,dialogs,pad}`, `crates/hecate-satchel/helper/` | F2a, S1, W2 (pad keyboard) | Opus | high | Many small features that make it a daily driver |
| F3 | **FileChooser portal** on `hecate-satchel --portal` (part 8) | `crates/hecate-crossroads/src/file_chooser`, `crates/hecate-satchel/src/portal` | F2a, P2 | Opus | high | Spec details (filters, choices, xdg-foreign) |
| C2 | **Memento** (`hecate-memento`) + recorder service + Settings › recording, `record.sh` removed, AV1/H.265 as settings, replay buffer with an adjustable length and its memory estimate | `crates/hecate-memento/`, `crates/hecate-shell/src/services/recorder`, `scripts/videos/` | C1 | Opus | high | GStreamer, VA-API, audio mixing |
| C3 | **Lens panel** (part 9, reading (a)) | `crates/hecate-shell/src/panels/lens` | C2, P3 | Sonnet | high | Assembly on C2 and P3 |
| S4 | **Orrery** (display management, part 7): Settings › displays, apply + revert, profiles, mirroring, reset to the Nix defaults; hecate-greetd sync reads the state file | `crates/hecate-shell/src/panels/settings/orrery.rs`, hecate-greetd sync arm | P1b, P1c | Opus | high | Layout editor and a revert that must always work |
| P5 | **RemoteDesktop + InputCapture** (restored 2026-12-12: the Sunshine / wake-on-LAN work doesn't cover these; see "Not covered by the Sunshine work" below): EIS server in hecate (`reis`), virtual-input rules shared with the WoL plan's §8a.9, the two portals and their dialogs, clipboard in remote sessions, release chord, never while locked | `crates/hecate/src/eis/`, `crates/hecate-crossroads/src/{remote_desktop,input_capture}`, `crates/hecate-shell/src/panels/portal/remote.rs` | P2, P3, S1 | Opus | high | Input injection into the compositor; a security edge |
| E2 | **Scribe app** (text editor) (part 10a) on E1's widget: tabs, `:` commands, find/replace, checks on save, Nix-store read-only bar, `hecate-scribe-helper` for root files, desktop entry, pad reading layout | `crates/hecate-scribe/src/{app,helper}`, `crates/hecate-scribe/src/main.rs` | E1, D0 | Opus | high | A privileged save path |
| M2 | **Wisp app** (process monitor, part 10b): overview, processes list/tree, details, signals and priority through the helper, Game Mode overlay (a shell panel at rest and a page of the pad shell menu once opened, off by default; `--overlay` toggles it) (opens with Game Mode), desktop entry | `crates/hecate-wisp/src/`, `crates/hecate-shell/src/panels/wisp/`, pad shell menu arm | M1, D0 | Sonnet | high | Repeats panel and meter patterns on M1's data |
| W2 | **Ley pages** (Settings › network and bluetooth) (part 10c) + the pad's **dual-stick on-screen keyboard** in haiiro-iced, after CakeTV's twin-stick keyboard (part 10c; pure model with `indexForStick`/layer tests, auto-open on text focus, `zwp_virtual_keyboard` for other apps), "Network" desktop entry, `settings open network` | `crates/hecate-shell/src/panels/settings/{network,bluetooth}.rs`, `crates/haiiro-iced/src/pad/keyboard.rs` | W1, D0 | Opus | high | Large pages plus a new kit part every pad text field will use |
| V3 | **Scry app** (viewer) (part 10d) on V2's widget: single, gallery, video/audio controls, the per-file path toggle, `hecate-keys` keys, VA-API hwdec, MPRIS, pad layout, desktop entry and mime list | `crates/hecate-scry/src/{app,gallery,media}`, `crates/hecate-scry/src/main.rs` | V2, D0 | Opus | high | Media UI on V2's embedding |
| X3 | **Wave 3 review**: file chooser against GTK's and KDE's test apps (filters, choices, save overwrite), recordings play back with audio in sync, display revert after a bad mode, cast panel lists every live capture, RemoteDesktop driven by a libei test client and refused under the lock, an InputCapture barrier crossed and released | none | F3, C2, C3, S4, P5 | Opus | high | User-visible behaviour, many specs |
| XF | **Satchel review** (Dolphin replacement): the parity table row by row on headless hecate, then a daily-driver script: copy 20 GB with conflicts, pause, cancel and undo; a USB stick from plug to eject; an sftp share; archives browsed, extracted, created and changed (and a zip-slip archive refused); clipboard and DnD with Dolphin, Zen and kitty; Zen's "show in folder"; a 100k folder; non-UTF-8 names; ENOSPC on a full loop device; yazi's keymap of David's dotfiles loaded | none | F1a, F1b, F1c, F2a, F2b, F3 | Opus | xhigh | It replaces a daily tool; one more independent read |
| H1 | **David's Satchel trial**: a week with `hecate-satchel` as his file manager on his PC (Dolphin still installed), a short form for what he missed or what annoyed him; fixes go back to F1a-F2b before T2 makes it the default | `docs/plans/hecate-portal/results/h1.md` (cakeos) | XF | Sonnet | medium | His word decides the default |
| J1 | **Pad route to apps** (decided 2026-12-13): in pad mode the shell's gamepad service turns pad input into the kit's `pad::Cmd`s and forwards them to the focused app window that asked for them (a socket in `$XDG_RUNTIME_DIR/hecate-shell/`, the app's pid checked against the focused window's), keeping Guide and the shell menu chords and staying quiet while a shell panel takes the pad, under the lock and the polkit dialog; the client apps subscribe through (`haiiro_iced::pad::route`); Scribe, Scry and Satchel wired to their mappings, and a pad layout for Wisp's window | `crates/hecate-shell/src/services/gamepad/route.rs`, `crates/haiiro-iced/src/pad/route.rs`, the apps' `pad` modules and their subscription arms | E2, V3, F2b, M2 | Opus | high | Input to other processes; must never reach a window that isn't focused |
| X4 | **Apps review**: editor app saves (checks, root helper, Nix files read-only), monitor numbers against `top`/`radeontop`, kill/priority refused where they should be, Wi-Fi/VPN/pairing flows incl. a passkey device, the dual-stick keyboard typing a Wi-Fi password, Tailscale exit node switch, viewer stills/video/audio and the shared keys behave like the file manager's | none | E2, M2, W2, V3, J1 | Opus | high | Four apps, one independent read |
| **Wave 4** | | | | | | |
| T1 | **VM test** `vm-portal-services`: each portal through the `ashpd` client, a screen cast consumed and counted, a file picked by keys, DnD between `hecate-satchel` and a test client, files yanked in `hecate-satchel` pasted by a GTK test client and back, a `FileManager1.ShowItems` call selecting the file, a move undone, clipboard copy/paste/secret skip, a udisks loop device mounted and ejected, a recording that plays, a display profile on a second virtual output; the apps: a TOML edited and saved by keys, a test process found and killed in the monitor, a Wi-Fi network joined on `mac80211_hwsim` and a device paired on `btvirt`, a PNG (native path, no mpv started) and a short video (mpv software render) opened in the viewer; budgets below | `nix/tests/portal*` | all | Opus | high | Integration |
| T2 | **cakeos wiring** (decided 2026-12-15: options, and no default app moves): `cakeos.hecate.portal.{enable,satchel,scry,scribe,wisp}.enable`, all on by default (the portal, the shell's portal panels, the apps, NM's openvpn plugin, tailscaled's operator set to the primary user), and `cakeos.hecate.portal.defaults.enable`, off, which sets `defaultApps.fileManager` = Satchel and `imageViewer`/`videoPlayer`/`audioPlayer` = Scry (`textEditor` stays nvim) as plain defaults; `defaultApps` and the MIME files are otherwise unchanged and Dolphin, Gwenview and mpv stay installed; hecate side: `programs.hecate.crossroads.enable` and `shell.portalServices.enable` (off in hecate, cakeos turns them on); every preset still evaluates | cakeos `modules/desktops/hecate/` | T1 | Sonnet | medium | Plumbing with checks |
| T4 | **Fix `$EDITOR`** (cakeos, independent of the waves, can go now): `EDITOR`/`VISUAL` are `nano` on hecate because Home Manager's `sessionVariables` (nvim, and `TERMINAL=kitty`) only reach POSIX shells and the login shell is nushell; set them where nushell and the graphical session both see them (nushell's `environmentVariables` and the systemd user environment, or the system default when CakeVim is on), for every desktop preset, not only hecate | cakeos `modules/home/shell/`, `modules/home/editor/cakevim.nix`, the desktops' `home.nix`/`terminal.nix` | — | Sonnet | medium | A small config fix with an eval check |
| T3 | **Docs**: hecate `docs/portal.md`, `docs/satchel.md`, `docs/apps.md` (Scribe, Wisp, Ley, Scry), `docs/shell.md` sections, cakeos CLAUDE.md | docs | T1 | Haiku | low | Text only |
| X9 | **Final review**: everything merged against this plan, open findings from X0 to X4, CakeOS evaluates for every preset, no xdpw/cliphist/wf-recorder left in the hecate closure | none | all | Opus | xhigh | Independent read |

**Later, not scheduled:** L1, yazi "functional" Lua plugins in Satchel (entry and fetcher
plugins through `mlua`, a small `ya` subset), on the stub F1b leaves (decided 2026-12-12: a
later task, maybe never; the stub costs little).

Fable is used once (D0). Haiku only for docs (T3). Agent type is general-purpose throughout.

**Parallelism.** Wave 0's five tasks run at once. In Wave 1, P1a/C1 (capture) and P1b, P2, F1a,
F1b, S1, V1, M1, W1 are independent. In Wave 2, P3 needs C1+P1a+P2; the rest can start as their needs
merge; E1 and V2 (the embeddable widgets) come early in Wave 2 because F2a's previews use them,
and F2a starts on its columns meanwhile. The file manager's finish (F2b), its review (XF) and
David's trial (H1) run through Wave 3, beside the apps. In Wave 3 the apps (E2, M2, W2, V3) are independent of each other and of F3 to S4, and
X4 reviews them apart from X3, so they can merge on their own.

## Budgets (checked in T1 and on David's PC)

| Measure | Pass |
| --- | --- |
| Portal request to picker on screen | ≤ 150 ms |
| ScreenCast 1080p60 output, dmabuf | ≤ 5% of one core in `hecate-lens` on David's PC; no dropped frames at 60 |
| Window cast while its workspace is hidden | keeps the window's frame rate |
| Screenshot (non-interactive, one 1440p output) to URI | ≤ 200 ms |
| File manager: open a folder of 10k files | first rows ≤ 100 ms, full list with icons ≤ 1 s; key to frame ≤ 16 ms; a 100k folder scrolls at 60 fps |
| File manager: start | a new window from the running instance ≤ 100 ms; cold start ≤ 400 ms |
| File manager: copy | within 5% of `cp --reflink=auto` on large files; a reflink copy on btrfs is instant. Many tiny files may run up to ~20% slower, the cost of never leaving a half-written file (David, 2026-12-12) |
| File manager: watch | a file created by another program shows ≤ 200 ms later |
| File manager: never lose data | every fault-injection case (ENOSPC, EIO, EACCES, vanished source, cancel mid-file) leaves the source whole and no partial file behind |
| Preview of a 24 MP JPEG | ≤ 300 ms, never blocks keys |
| Reliquary open | ≤ 100 ms with 200 entries |
| Display apply + revert | revert fires after 15 s with no answer, every time |
| Editor | open a 1 MB TOML to first frame ≤ 150 ms, highlighted ≤ 300 ms; key to frame ≤ 16 ms; a 10k-line file stays at 60 fps while typing |
| Previews (embedded) | text preview of a 1 MB file highlighted ≤ 100 ms for the visible part; image preview ≤ 100 ms for a 12 MP JPEG at pane size; moving focus never starts mpv |
| Wisp | ≤ 2% of one core at a 1 s interval with 500 processes; the bar and widgets sample once between them, not twice |
| Viewer | a still on screen ≤ 150 ms from launch (warm) without starting mpv; next/previous in a gallery ≤ 50 ms; 4K60 HEVC with `hwdec=vaapi` without dropped frames on David's PC; resizing never shows a frame of the wrong size |
| Network / Bluetooth | page open ≤ 100 ms; a pairing prompt shows ≤ 200 ms after BlueZ asks |
| Idle | `portal`, `hecate-satchel`, `hecate-memento` (stopped) and every app with no window open draw nothing and wake up never at idle; the monitor samples only while its window is visible |

## Risks

- **Wayland DnD out of iced** may need a fork or a patch we carry; F0 exists to find out first.
- **Data loss in the file manager** is the worst failure in the whole plan: the engine (F1a) is
  Opus-owned, copies before it removes, verifies cross-device moves, and has fault-injection
  tests; XF comes before it merges; David's trial (H1) runs on the opt-in build and decides when he turns `portal.defaults.enable` on.
- **"Feels like yazi" vs "does what Dolphin does"** pull apart: every Dolphin feature goes
  through a key, a prompt or the spot, and D0's boards are checked against yazi's look, not
  Dolphin's.
- **yazi's crates** are internal and change with each yazi release: pin them or port, never track
  them loosely.
- **PipeWire + dmabuf** negotiation differs per consumer (OBS, Chromium, Firefox, Discord). P0
  and H0 test the real ones; shm stays as the fallback.
- **Two dialogs at once** (portal request while another is open, or the lock comes up): the
  shell queues portal dialogs and never shows one over the lock.
- **libmpv inside iced**: a subsurface under an iced window has to stay in sync on resize and
  scale changes, and iced owns the surface; V0 measured it on David's PC: in sync with no late
  frame once the wait counts any swap at the new size (decided: subsurface).
- **Privileged helpers** (Scribe's root save, Wisp's kill/renice, Satchel's admin operations): small, polkit-checked,
  one action per verb, reviewed in X1 and X4; all three are wanted (decided 2026-12-12).
- **Pad text entry** is new for the whole shell: the on-screen keyboard is a kit part, so its
  design (D0) and its first user (W2) decide what every later pad text field gets.
- **Scope**: this is about the size of Waves 2 and 3 of the native shell together, plus four apps. The waves are
  ordered so each one leaves a working desktop (GTK and xdpw keep serving until replaced).

## Open questions for David

Answered 2026-12-12 (each answer is in `decisions.md` and in the parts above).

**Still open:** none for Wave 0.

**Answered:**

1. Screencast program: **(a)**, the capture control panel (Lens). No streaming, no TV casting.
2. Dolphin **stays installed** for now after Satchel becomes the default.
3. yazi Lua plugins: **a later task** (L1), with a stub in F1b now.
4. DnD route: **route (b), stock iced 0.14 everywhere, no libcosmic fork** (2026-12-12, after F0
   and X0). Satchel carries its own data-device module beside winit (F2a, `src/dnd`), dropped
   once iced ships on a winit release with `DataTransfer` (route (c)).
5. Idle: **Game Mode holds lock and screen off**; **audio alone doesn't** hold idle; a **screen
   cast or recording keeps the screen on and doesn't lock**.
6. Reliquary: **keeps images**, **starts empty** (no cliphist import); 200 entries / 7 days stay
   the defaults.
7. Drives: **mount automatically**, with a toast that offers Open.
8. Recording: **replay buffer** with an **adjustable length**; **AV1 a setting**, H.264 the
   default.
9. Displays: **Nix values are only defaults**; **mirroring is needed** (P1c).
11. haiiro is **dark only**; the Settings portal always says prefer dark.
12. Portal UI without the shell: **refuse**.
13. Names: all decided (see Names).
14. Scribe: **modal by default**, **nvim stays the default editor**, **save as root through
    polkit stays**. `$EDITOR` is `nano` today: T4 fixes it.
15. Wisp: **may kill and renice other users' and root's processes** through polkit.
16. Ley: **settings pages reusing the shell's services**; VPNs **Tailscale**, WireGuard,
    OpenVPN; **no hotspot**.
17. Scry **becomes the default** for images, video and audio once David turns on `cakeos.hecate.portal.defaults.enable` (decided 2026-12-15; Gwenview and mpv stay installed);
    rotations written **only on request**.
18. Pad text entry: **our own on-screen keyboard, dual-stick** (part 10c), not Steam's.
18b. The app is **CakeTV**, David's own browser; its twin-stick keyboard is the model (part 10c).
19. The embedded editor in Satchel's preview is **read-only**.
20. **No split view**; tabs do it.
21. **Admin operations: yes**, through a polkit helper that asks for the password.
23. **No terminal panel**; "terminal here" with the default terminal.
10. RemoteDesktop / InputCapture: David first dropped it, thinking the Sunshine update covered it, then asked for a check. It doesn't (see below), so **P5 is back in Wave 3**, scoped to what the Sunshine work leaves out.
15b. Wisp's Game Mode view: **approved** as a compact overlay (CPU/GPU load, temperatures, RAM,
    frame rate when available, top processes), pad-usable, off by default.
22. KDE service menus: **not read**; Satchel's context-menu entries are its own builtins, and
    Satchel moves away from external apps. Plus: an **archive explorer** like yazi's, builtin
    (F1c).

## Checklist

- [x] David approves the plan
- [x] P0 capture spike
- [x] F0 Satchel spike
- [x] D0 design boards (approved 2026-12-12)
- [x] H0 David's PC script
- [x] V0 libmpv-in-iced spike
- [x] X0 Wave 0 review, DnD route and boards decided
- [x] P1a compositor capture work
- [x] P1b compositor binds, activity, output state
- [x] P1c output mirroring
- [x] C1 Lens library
- [x] P2 Crossroads skeleton + simple interfaces
- [x] F1a Satchel engine
- [x] F1b Satchel model
- [x] F1c Satchel archive explorer
- [x] S1 clipboard and udisks services
- [x] V1 hecate-preview + hecate-mpv
- [x] M1 hecate-sysinfo + monitor helper
- [x] W1 Ley services
- [x] X1 Wave 1 review
- [x] P3 ScreenCast + Screenshot
- [x] P4 GlobalShortcuts, Background, Wallpaper
- [x] E1 Scribe widget
- [x] V2 Scry widget
- [x] F2a Satchel browser
- [x] S2 clipboard panel and drives UI
- [x] S3 idle and lock rules
- [x] X2 Wave 2 review
- [x] F2b Satchel integration and finish
- [x] F3 FileChooser portal
- [x] C2 Memento
- [x] C3 Lens panel
- [x] S4 Orrery
- [x] P5 RemoteDesktop + InputCapture
- [x] E2 Scribe app
- [x] M2 Wisp app
- [x] W2 Ley pages + pad keyboard
- [x] V3 Scry app
- [x] X3 Wave 3 review
- [x] X4 apps review
- [x] XF Dolphin-replacement review
- [ ] H1 David's Satchel trial (gates only `cakeos.hecate.portal.defaults.enable`, not the merge: 2026-12-15)
- [x] T1 VM test
- [x] T2 cakeos wiring
- [ ] T3 docs (open in PR #26)
- [x] T4 fix $EDITOR (any time)
- [x] X9 final review
