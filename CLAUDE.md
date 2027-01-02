# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## almanac: issues and plans (read first)

Every fixed bug and every review finding for this repository is recorded in
[Kex1016/almanac](https://github.com/Kex1016/almanac) under `issues/Kex1016/<repo>/`. Before work, read
its `LESSONS.md`, `INDEX.md` and this repository's records, and follow their Prevention sections.
Every bug you fix and every review finding you raise gets a record there in the same task
(rules in almanac's `AGENTS.md`). Every new plan and coordinator prompt carries this rule.
New plans go there too, under `plans/Kex1016/<repo>/`, not in this repository.

## What this is

CakeOS is a personal NixOS flake configuration (not an application codebase). It defines multiple
NixOS system profiles built from shared modules, plus a custom TUI installer that produces a live
ISO. There is no app to build/lint/test in the traditional sense — "correctness" here means "does
the flake evaluate and build."

## Commands

```bash
# Check the host evaluates (fast sanity check, catches syntax/eval errors). It needs
# gen/cakeos.nix and gen/cakeos-hardware.nix, as CI's make_workspace writes them.
# `nix flake check` can't pass: the universe and tarot aliases want gen/ files of their own.
nix eval --raw .#nixosConfigurations.cakeos.config.system.build.toplevel.drvPath

# Build a specific host's system closure without switching to it
nix build .#nixosConfigurations.cakeos.config.system.build.toplevel

# Build and boot-test the installer ISO in a throwaway QEMU VM
./build-installer.sh          # just builds
./build-installer.sh vm       # builds + boots ISO in a VM with an ephemeral 64G scratch disk
#                               (disk lives in a temp dir, removed when the VM stops)

KEEP_DISK=1 ./build-installer.sh vm      # same, but the disk persists at ./empty-drive.qcow2
KEEP_DISK=1 ./build-installer.sh empty   # boots that persistent disk (post-install test)
#                                          `empty` requires KEEP_DISK — an ephemeral disk is
#                                          blank, so there would be nothing to boot

# Build/run a VM for a real host config, using autologin presets from gen-presets/
# (copies the untracked repo into a temp dir so Nix can see files that don't exist in git yet)
# Fetches qemu/rsync from nixpkgs if they are not on PATH, and keeps every VM
# scratch file (root disk, Nix store image) inside the temp dir so nothing is
# left behind once the VM stops.
# `installer` boots UEFI (OVMF) with an ephemeral 64G install target attached,
# so the installer TUI actually has a disk to offer.
# It also passes `-cpu host` (or `-cpu max` without KVM): QEMU's default
# `qemu64` model has no AVX2, and nixpkgs' bun is the AVX2 build, so
# `bun install` inside the Millennium build dies with SIGILL.
# The install target is attached as virtio-blk with tuned cache, and the NIC is
# virtio-net. QEMU defaults to emulated IDE and e1000, both of which are badly
# suited to a Nix store install (tens of thousands of small files, each fsync
# passed through to the host).
# `-serial mon:stdio` puts an auto-logged-in root shell on the terminal that
# launched QEMU (the ISO boots with console=ttyS0), which is the practical way
# to poke at a running install: Ctrl-Alt-F2 is eaten by the host compositor.
# Ctrl-A C toggles that terminal between the guest shell and the QEMU monitor.
./build-vm.sh installer   # default
./build-vm.sh gnome       # any name in gen-presets/ = a desktop preset
./build-vm.sh plasma
./build-vm.sh hecate      # boots with virtio-vga-gl (virgl), since hecate renders with GLES

# Boot the hecate desktop built from a local hecate checkout, uncommitted changes
# included (copies it into the temp workspace, minus target/ and .git, and passes
# --override-input hecate path:...). Defaults to ../hecate.
./hecate-vm.sh [path/to/hecate]
# Same thing for any preset: HECATE_SRC=/path/to/hecate ./build-vm.sh <preset>

# Format nix files (repo uses nixfmt-style formatting; check before assuming a formatter is wired in)
nixfmt <file>.nix
```

`.github/tests/run.sh [lock]` runs the script tests and builds the parts no preset turns on.
There are no unit tests for the modules. Validating a change means making sure the relevant
`nixosConfigurations.cakeos` still evaluates/builds for each desktop preset, and — for anything touching the installer TUI
or disko layout — booting it in a VM via `build-vm.sh` / `build-installer.sh`.

## Architecture

### The `gen/` indirection (important, easy to miss)

`systems/cakeos/configuration.nix` imports `../../gen/${genName}.nix` and
`../../gen/${genName}-hardware.nix`. **`gen/` is gitignored and does not exist in this repo.** It
is created at install time by `systems/installer/install-tui.sh`, which writes per-machine
identity (hostname, username, hashed passwords, tmpfs layout), every install-time choice
(`cakeos.*`), and the `nixos-generate-config`-captured hardware config into `/etc/cakeos/gen/` on
the target. `scripts/update-cakeos` excludes `gen/` from its rsync, so a deployed machine's local
identity survives updates.

Consequently `nixosConfigurations.cakeos` **cannot evaluate from a fresh clone** — only
`installer` can. `gen-presets/<desktop>.nix` are stand-ins used by `build-vm.sh`, which copies
one into a temp `gen/cakeos.nix` before building.

### Flake layout (`flake.nix`)

- Single system (`x86_64-linux`). There is **one** host configuration, `cakeos`, produced by
  `mkHost`. `universe` and `tarot` are kept as aliases of that same generic config so machines
  installed before this layout keep resolving — they still have `gen/universe.nix` on disk and
  `update-cakeos` derives the flake attr from that filename.
- `mkHost <genName>` passes `genName` via `specialArgs`, which is how the host config knows which
  `gen/` files to import.
- `cakeosDesktops` is a flake output listing the available desktops (`modules/desktops/list.nix`).
  The installers read that file directly (`nix eval --json --file .../list.nix`), not the flake
  output: evaluating the flake fetches inputs, which fails offline (the ISO has no network
  until the user connects).
- `commonSystemModules` are shared by every host: disko, home-manager, spicetify, `system.nix`.
  `installer` does not use them — it is built on `installation-cd-base.nix` + disko.

### Desktops (`modules/desktops/`)

One directory per desktop environment. `list.nix` discovers them by looking for a `system.nix`
inside each subdirectory, so **adding a desktop is a drop-in**: create the directory and nothing
else needs editing — not the option enum, not any import list, not the installer.

Each `modules/desktops/<de>/` provides:

- `system.nix` — NixOS config: display manager, session, desktop packages
- `home.nix` — imports the home-manager pieces for this desktop
- `groups.nix` — desktop-specific additions per package group
- `meta.nix` — `{ description = "..."; }`, the blurb shown in the installer menu
- `state.nix` (optional) — `{ paths = [ ... ]; dconf = [ ... ]; }`: what the desktop writes at
  runtime (`$HOME`-relative files/dirs, globs allowed, and dconf directories). `cakeos-wm`
  stashes it when switching away and restores it on return. `modules/desktops/state.nix`
  collects them as plain Nix so the script can `nix eval --file` it. Only list what is *this*
  desktop's: state shared with another desktop stays out, or switching would hide it from the
  other one. hecate and Plasma both run the Qt apps (Okular, KolourPaint) and KDE's file
  dialog, so their state, including `user-places.xbel`, is in neither `state.nix`

`hecate/` is the exception to "DE packages from nixpkgs": it comes from the `hecate` flake
input (Kex1016/hecate, public, fetched with the plain `github:` fetcher). Its
`system.nix` and `home.nix` import that flake's NixOS and Home Manager modules unconditionally
(they only declare options) and enable them under the usual gate. Its apps are its own:
`apps.nix` (terminal apps that run in Seance, the Qt app set, and the
`cakeos.hecate.defaultApps` options) and `mime.nix`; GNOME's app set and MIME file are not used.
Qt apps follow KDE's platform theme. kitty, foot, GTK and Qt get hecate's fixed haiiro templates
(its Home Manager module's `shell.theming.apps` and `.qt`: `gtk.css`, a seeded `kdeglobals` with the
Haiiro colour scheme, kitty/foot includes, `monospace` as the haiiro mono stack); nothing is
coloured from a wallpaper. Zen Browser gets hecate's `nix/haiiro/zen/` templates through
`hecate/theme/zen.nix`: `userChrome.css`, `userContent.css`, `prefs.nix` as profile settings, the
two kept mods, and `motion.cfg.js` as autoconfig (`extraPrefsFiles`), which cuts Zen's own motion
without `ui.prefersReducedMotion`. Zellij (themes `haiiro` / `haiiro-legacy` plus `simplified_ui`, square frames) and starship (the
haiiro prompt line) get hecate's `nix/haiiro/{zellij,starship}/` templates through
`hecate/theme/{zellij,starship}.nix`, each behind `builtins.pathExists` so a hecate without them
still evaluates; other desktops keep stock zellij and starship (`programs.starship` itself is
enabled in `modules/home/shell/nushell.nix`). On every desktop `modules/home/shell/prompt.nix` has
starship run git for the status (its own library would run a folder's filters) and puts the git of
`completion-git.sh` in front of it, so opening a prompt in a folder starts nothing of the folder's;
`tests/test_prompt.py` plants each case. That git passes only the commands and options on its list,
for the prompt's own custom modules too, and shows no status where a config names more than 100
filters and hooks. `hecate/home.nix` must not enable Home Manager's `gtk` module (it would
fight those templates over `gtk.css`). `hecate/system.nix` also puts the haiiro mono stack first in
`fonts.fontconfig.defaultFonts.monospace`. The window frame is hecate's haiiro double frame: don't
set `border.width` or `border.radius` in `hecate/home.nix`, its `settings` override the frame.
The desktop shell is the native `hecate-shell` (iced, in hecate's repo; see its `docs/shell.md`).
It has no Quickshell and no QML.
Its login screen is not SDDM but `hecate-greetd` (the `hecate-greetd` flake input, which
follows `hecate`): greetd running the native shell's lock screen in greeter mode (`hecate-shell greeter`) inside hecate, always over the blob background,
with the monitor layout, keyboard, input and cursor of the user being logged in. Each user's shell
shares those by itself (`hecate-greetd sync` into `/var/lib/hecate-greetd/users/<user>`) and
configures it under Settings → hecate-greetd. `cakeos.autoLogin` becomes greetd's
`initial_session`. `HECATE_GREETD_SRC=<checkout> ./build-vm.sh hecate` builds against a local
hecate-greetd.

hecate's own apps are the defaults, and what they replace is not installed: Seance (kitty), Satchel (Dolphin,
Ark, Yazi), Scry (Gwenview, Haruna), Scribe (Neovim, which stays `$EDITOR`), Lectern (Okular and zathura for PDF),
Wisp (Plasma's System Monitor) and Ley (blueman, KDE's network and Bluetooth pages). Switching one of the apps
off brings back what it replaced; `apps.nix` has the list. foot is the spare terminal.

Seance, hecate's terminal, is `modules/desktops/hecate/seance.nix`: `$TERMINAL`, xdg-terminal-exec and the
terminal apps go to it. Off with `cakeos.hecate.seance.enable = false`, which is kitty again;
its settings are Home Manager's `programs.hecate.seance.settings`. Lectern, the PDF viewer, is `modules/desktops/hecate/portal.nix` (`cakeos.hecate.portal.lectern.enable`,
on when the locked hecate has it). `mime.nix` gives it PDF only; EPUB, comics, DjVu and PostScript go to Okular,
and playlists, which Scry doesn't read, to mpv.

Steam's own "Check for updates" in the gamescope session updates CakeOS: `modules/desktops/hecate/steam-update.nix`
gives hecate's `programs.hecate.gaming.steamSession.update` a check (`update-cakeos check --json`) and a root unit,
`cakeos-steam-update.service`, that runs only `update-cakeos apply --mode boot`. A polkit rule lets the primary user
start it without a password. It never switches the running system: the shell asks to restart over Steam when it is done.

KDE Connect is `modules/desktops/hecate/kdeconnect.nix` (`programs.kdeconnect.enable`). fcitx5, for
Japanese, Chinese and Korean input, is `modules/cakeos/input-method.nix`, set with
`cakeos.inputMethod.fcitx5.enable = true;` in `gen/<config>.nix`; it is off, and the installer does not ask.
Under hecate, Kamoso is installed with the bundled apps. Seahorse (`cakeos.hecate.seahorse.enable`) and Vorta
(`cakeos.hecate.vorta.enable`) are options that are off, set in `modules/desktops/hecate/apps.nix`.
The `installer` job of `.github/workflows/flake-update.yml` builds the graphical installer against the lock
the update made, before `commit` pushes it, so a kit change that breaks the ISO stops the lock.

Every one of those gates itself on `config.cakeos.desktop` (home-manager modules use
`osConfig.cakeos.desktop`), so all desktops are imported unconditionally and only the selected
one materialises. GNOME additionally splits its home side into `dconf.nix` / `theme.nix` /
`mime.nix` / `terminal.nix`; Plasma mirrors that shape.

### Package groups (`modules/groups/`)

`modules/groups/<group>.nix` is the desktop-agnostic half of a group, gated on `cakeos.groups`.
The desktop-specific half lives in `modules/desktops/<de>/groups.nix` and merges on top. That
split is what lets `creative` mean GIMP + Inkscape under GNOME and Krita + Kdenlive under Plasma
while OBS stays shared.

### Install-time options (`modules/cakeos/install-options.nix`)

The installer never edits module lists. It writes a `cakeos.*` block into `gen/cakeos.nix`:

- `cakeos.desktop` — declared in `modules/desktops/default.nix` from the discovered list
- `cakeos.groups` — `gaming`, `creative`, `development`, `office`, `communication`, `media`, `flatpak`
- `cakeos.hardware` — `tablet`, `airpods`, `vpn`
- `cakeos.kernel`: `latest`, `cachyos`, `cachyos-v3` (the same CachyOS kernel built for x86-64-v3; the
  installers offer it only on the PC in `mainframe-pc.json`, elsewhere set it in `gen/<config>.nix`) or `lts`
- `cakeos.virtualMachine` — `none`, `vmware` or `qemu`: detected, never asked
- `cakeos.primaryUser`, `cakeos.autoLogin`, `cakeos.timeZone`, `cakeos.keyboardLayouts`

A gated module is a plain `lib.mkIf (...) { ... }` wrapper around its whole body, so the host can
import everything unconditionally and let the install-time choice decide.

### Remaining shared modules (`modules/`)

- `modules/cakeos/personal.nix` — `cakeos.personal.enable`: the maintainer's root certificate,
  open SSH, web, VNC and game ports, and the blocked `wacom` module. On by default so older installs
  keep them; `backend.sh` writes `false` for a new install, so a reinstalled machine that needs them
  sets it to `true` in `gen/<config>.nix` (or drops the line).
- `modules/system/core/` — locale/keyboard, boot splash, fonts, low-level fixes
  - `grub.nix` is the installed system's boot loader: GRUB with `efiSupport`, wearing the ISO's
    haiiro theme (`theme.grubTheme`), so the boot menu matches the installer's. It boots BIOS and
    UEFI alike: `disko-config.nix` adds a 1M BIOS boot partition (EF02) beside the ESP, and the
    installer writes `boot.loader.grub.devices = [ <disk by-id> ]` into `gen/<config>.nix`; when it
    ran under BIOS it also sets `canTouchEfiVariables = false` + `efiInstallAsRemovable`
    (no EFI variables to write, which is what made the old Limine setup fail in VMware's default
    BIOS mode). Older installs have no `devices` and keep `nodev` (EFI only). Limine is gone;
    setting `cakeos.limine.wallpaper` is an error pointing here
  - `vm-guest.nix` turns on guest integration from `cakeos.virtualMachine`, which the installer
    sets from `systemd-detect-virt`: open-vm-tools for `vmware`, qemu-guest-agent and
    spice-vdagentd for `qemu`
- `modules/system/apps/` — optional system services gated on `cakeos.groups`/`cakeos.hardware`
  (steam, ntsync, gaming tweaks, vpn, tablet, librepods)
- `modules/home/apps/` — always-on user packages (browsers, cli, essentials, extras)
- `modules/home/apps/affinity.nix` — Affinity v3 under Wine (`pkgs.affinity-v3`, from the
  `affinity-nix` input's overlay in `flake.nix`), off unless `cakeos.affinity.enable = true`
  (declared in `modules/cakeos/affinity.nix`, which also adds upstream's cache.forall.systems
  substituter; set it by hand in `gen/<config>.nix`, the installer doesn't ask). The overlay
  builds against our nixpkgs, so upstream's cache rarely has our patched Wine; the
  flake-update `affinity` job builds it and pushes it to Attic (`.github/cache/affinity.sh`)
- `modules/home/shell/` — nushell + ssh. Nushell is the default login shell
  (`users.defaultUserShell` in `system.nix`, listed in `environment.shells` so the display
  manager lists the user). carapace completes external commands, and for git it runs git in the
  folder being completed, so CakeOS' carapace has its own git in front (`completion-git.sh`): no
  config program, hook, filter, connection setting or alias of more than one word of a folder runs
  on Tab, and only the commands and options carapace, gh and starship pass get through: a name from
  a folder that starts with a dash is not taken for an option. A new one they start passing has to
  be added to the script's list, or its completions come up empty.
  `tests/test_completion.py` plants each one. `make` targets still come from running the Makefile.
  cargo, rustc, rustup, npm, nix and nix-instantiate are run through
  `completion-programs.sh` for the same reason (a folder's `.cargo/config.toml`, `rust-toolchain`
  file, `.npmrc` or Nix files): cargo, rustc, rustup and npm's registry commands from `/`, with
  only the commands carapace passes, and nix with no network, no import-from-derivation, no
  `flake.lock` written and nothing on `PATH` but that git (evaluation would start ssh and hg). `tests/test_tab_programs.py` plants each one
- `modules/cakeos/mainframe.nix` / `mainframe-remote.nix` — both gated on `cakeos.mainframe.enable`.
  `cakeos.mainframe.wakeOnLan.{enable,interfaces}` arms Wake on LAN on the wired NIC (udev rule,
  NetworkManager `wake-on-lan`, re-arm before suspend). Remote mode (`cakeos.mainframe.remote.*`):
  `cakeos-remote` / `cakeos-return` (`modules/cakeos/remote/cakeos-remote.nu`), `awake` and `keep`
  (`scripts/`, sleep inhibitors), the root helper `cakeos-remote-root` (Python + evdev), and the
  watch/presleep/resume and user idle/hold/end units. Tailscale SSH is on through
  `services.tailscale.extraSetFlags`, and the primary user lingers. A Tailscale SSH *command*
  (`ssh pc cmd`, `-t` or not) runs through `su -l`: no pam_systemd and a cleared environment,
  so `XDG_RUNTIME_DIR` is unset; the wrappers and the nu scripts set it from the uid, and
  anything else run that way that needs `systemctl --user` must too. The polkit rule grants the
  primary user suspend, `inhibit-block-sleep` (needed for the hold and `awake` outside an active
  local session) and start/stop of the watcher, nothing else. WoL is armed by a udev rule on
  `NAME` (at `add`, `KERNEL` is still `eth0`), by NetworkManager, before sleep
  (`sleep-actions.service`, via `powerDownCommands`) and at poweroff (`cakeos-wol-poweroff`). Builds run nu-check and flake8
  (R3's `flakeIgnore` replaces flake8's default ignore list, so it spells the defaults out); the
  wrappers append `/run/current-system/sw/bin` to PATH because NixOS units only get coreutils and
  systemd. Tests: `python3 -I -m unittest discover -s modules/cakeos/remote -p test_root.py` and
  `nu modules/cakeos/remote/test_remote.nu`
- `modules/cakeos/stream.nix` — on-demand Sunshine for Moonlight (`cakeos.mainframe.stream.*`, on
  by default with remote mode under hecate). `services.sunshine` with `autoStart = false`: only
  `cakeos-remote start --stream` (or `wake-mainframe --stream`) starts it, every way out of remote
  mode stops it, and no port opens on the LAN (tailscale0 is trusted). Each app's prep-cmd
  `cakeos-stream-output add|remove` adds a hecate virtual output `SUNSHINE` at the client's size
  and rate (`output_name` matches it by name); `cakeos-stream-active` (a capture in the last 90 s)
  keeps the idle tick from sleeping. The Steam app is hecate's gamescope session (`hecate-steam
  --output SUNSHINE`; quitting in Moonlight ends it with the game, `--stop --force`, while a stopping
  Sunshine leaves a running game up, `--stop`) when `programs.hecate.gaming.steamSession` is on, else
  desktop Steam's Big Picture. `gamepad = "x360"`: Sunshine's Linux input (libvirtualhid)
  makes Xbox pads, mouse and keyboard uinput devices, but DualShock/DualSense/Switch pads uhid,
  which hecate and the remote watcher count as physical input. Pair through
  `ssh -L 47990:localhost:47990`, since the web UI only answers localhost
- `modules/server/` — server-side Wake on LAN: `nixosModules.wake-mainframe`
  (`services.wake-mainframe`, writes `/etc/wake-mainframe.conf`) and `packages.wake-mainframe`
  (`wake-mainframe`: magic packet, wait for Tailscale, then `cakeos-remote start` over SSH; its
  default `remoteCommand` is `/run/current-system/sw/bin/cakeos-remote`). Tests:
  `nix build .#wake-mainframe.tests.script`; module cases in `modules/server/tests/module.nix`.
  Security: Tailscale SSH authenticates the source node, not a Unix user on it, so every
  account and service on the server gets a shell as the PC user with no prompt. Keep the server
  single-purpose, tag it, and let the tailnet policy's `ssh` rule accept only that tag with
  `"users": ["majo"]` (the PC's primary user; no `root`, no `autogroup:nonroot`)
- `modules/home/xdg/` — XDG user directories
- `modules/home/editor/cakevim.nix` — CakeVim: Neovim through upstream nvf's Home Manager
  module (`programs.nvf`, the `nvf` input, `git+https` like hecate), set up after NvChad:
  One Dark, lualine, bufferline, nvim-tree, telescope, which-key, a dashboard-nvim start
  screen with the CakeVim banner, LSP + treesitter for the usual languages, and NvChad's key
  bindings (leader is Space). `nvim`, `vim` and `vi` all start it


### `systems/installer/`

- `configuration.nix` embeds the *entire flake source* into the ISO at `/etc/cakeos` (via
  `environment.etc."cakeos".source = inputs.self`) and autologins root on tty1, which runs
  `install-tui.sh` from `loginShellInit`. It is deliberately **not** `exec`-ed: the script has to
  be able to return to the login shell, otherwise "drop to a shell" just respawns the installer
  via getty. On any abnormal exit the script touches `/run/cakeos-installer-stopped`, which stops
  the next login from auto-starting it; `cake-install` clears the flag and relaunches, and a
  reboot clears it too since it lives on `/run`.
- `theme.nix` builds the ISO look in haiiro from `theme/`: the GRUB menu (`theme/grub-theme.nix`,
  shared with installed systems: a blobs still behind a haiiro window, Cantrip entries, Jacquard title, Unifont as `unifont.pf2`
  for the glyphs Cantrip lacks), the 800x600 syslinux splash for BIOS boot, the console palette
  (Rosé Pine's terminal colours), a PSF2 console font (`theme.consoleFont`), and root's prompt.
  GRUB's PNG loader rejects palette PNGs, hence `png32:`/`png24:`.
- `gui.nix` + `gui/` are the graphical installer, which is what tty1 starts: `cakeos-installer`,
  an iced app (a Cargo crate in `gui/`) in `cage`, drawn in haiiro with hecate's native kit
  (`haiiro-iced`). The kit is not kept here: `gui.nix` copies `crates/haiiro-iced` from the hecate
  input into `gui/kit/`, inside the installer's own Cargo workspace (the kit inherits its
  `[workspace.package]` fields); for `cargo run`, `gui/harness/kit.sh` copies it from a hecate
  checkout. `gui/Cargo.lock` is committed and keeps hecate's versions of the kit's dependencies.
  Its fonts come from hecate's `haiiro-fonts` (`HAIIRO_FONTS_DIR` at build time). cage has no
  background, so `gui/src/blobs.rs` runs the blob simulation on the CPU. `cake-install-gui`
  launches it, retries with pixman and iced's tiny-skia renderer (`ICED_BACKEND=tiny-skia`) when
  the first try fails (a VM without virgl), and falls back to the TUI if it still cannot start.
  Its "text installer" and "open a shell" buttons hand over to the TUI or leave a prompt.
  `CAKEOS_REDUCED_MOTION=1` freezes the blobs and cuts transitions. `gui/harness/shot.sh` takes
  headless screenshots of every step against `gui/harness/fake-backend.sh`.
- `backend.sh` (`/etc/cake-install-backend.sh`) is what both installers share: `probe` (disks,
  desktops, RAM, network as JSON), `timezones`, `mainframe`, `kernel` (the kernel made for this PC: only when
  the account, the data disk, the board and the processor all match `modules/cakeos/mainframe-pc.json`, which
  holds model names and never anything unique to one machine; both installers then list it first and picked,
  and a kernel picked by hand stays), `wifi-scan`/`wifi-connect`, and
  `install <answers.json>`, which does the disko -> flake copy -> `gen/` -> `nixos-install`
  part described below. Written for a terminal it prints readable lines; otherwise
  `::stage`/`::error`/`::crash` markers the GUI parses. The answers file carries plain-text
  passwords and is deleted as soon as it is read.
- `install-tui.sh` is a `gum`-driven TUI (no `dialog`): centred block logo, one step per screen.
  It walks disk -> desktop -> identity -> localisation -> package groups -> storage/kernel
  -> review. The desktop menu is built from `modules/desktops/list.nix`, partitions via `disko-config.nix` (parameterized by disk + swap size via
  `--argstr`), copies the flake to `/mnt/etc/cakeos`, generates hardware config into
  `gen/<config>-hardware.nix`, writes every answer into `gen/<config>.nix`, then runs
  `nixos-install --flake /mnt/etc/cakeos#<config>`.
- The install step deliberately sets `TMPDIR=/mnt/tmp` and `NIX_CONFIG="max-jobs = N"`.
  `nixos-install` runs `nix-build --store /mnt`, so outputs land on the target disk, but build
  *working directories* follow $TMPDIR — and the ISO's tmpfs root has no `size=`, so the
  kernel caps it at 50% of RAM. Building anything large there competes with the compilers for
  the same memory. `max-jobs` is budgeted at one parallel build per 4 GiB rather than Nix's
  default of one per core.
- Crashes are reported by a single `report_crash` path (both `die` and an `ERR` trap). It writes
  `cakeos-install-crash.log` with the failing line/command/status, a context dump and the log
  tail — onto `/mnt/var/log` once the target disk is mounted, otherwise into the ISO's RAM-backed
  `/var/log` with a warning that it will not survive a reboot.
- Two bash-special variable names are deliberately avoided in that script: `GROUPS` (bash
  overwrites it with the caller's supplementary GIDs, silently discarding assignments) and
  `HOSTNAME`. They are spelled `PKG_GROUPS` and `TARGET_HOSTNAME`.
- `disko-params.nix` is a checked-in *stub* (defaults) for the disko args so the flake can
  evaluate outside the installer; the TUI overwrites it on the target with real values.
- `user-settings.nix` is a similar checked-in stub for `universe`'s identity, overridden by real
  `gen/` values post-install.

### `theme/`

`theme/` is the look for everything that themes itself outside the hecate shell (the installer,
the boot loaders, the console). `haiiro.nix` is the palette, named as the design system's tokens.
`blobs.py` draws the blobs background as one deterministic still, and `pixel.py`, `grub-art.py`,
`syslinux-art.py` and `console-font.py` draw the boot art and console font. Cantrip comes from
hecate's `haiiro-fonts`, and `pixel.py` fills its outlines itself (FreeType's autohinter moves
pixels of ª º Ů). `console-font.py` also writes the PSF1 that syslinux's `FONT` loads. `import ./theme
{ inherit pkgs; hecate = inputs.hecate; }` exports `haiiro`, `blobs { width, height, seed }`, `grubTheme`, `consoleFont` and `fonts`.
`cursor/` is the haiiro pixel cursor theme.

`logo.py` reads the CakeOS logo (`assets/logo/`, The Cake tarot card) back as pixels; `theme.logo`
is everything built from it: hicolor `cakeos` icons (os-release's `LOGO=cakeos`), the card and
lockup PNGs, fastfetch's half-block logo and the `cakeos` Plymouth theme.
`modules/system/core/branding.nix` installs it and sets os-release and Plymouth; the boot menus
use the lockup as their title, GDM shows it under the user list, and the hecate desktop hands the
card to hecate's generic `programs.hecate.distroLogo` (hecate itself carries no CakeOS logo).

### Options added with the haiiro shell

- `cakeos.hecate.defaultApps` (hecate, `apps.nix`): one role per default app, each a desktop-file
  id or a list of them (first choice first): `fileManager` (Satchel), `textEditor` (Scribe),
  `imageViewer` (Scry), `documentViewer` (Lectern, then Okular), `archiver` (Satchel), `videoPlayer` and
  `audioPlayer` (Scry), `browser` (zen-beta). `mimeTypes` overrides single types, applied last.
  Set it in `gen/<config>.nix`:

  ```nix
  cakeos.hecate.defaultApps = {
    textEditor = "nvim.desktop";
    mimeTypes."application/x-shellscript" = "org.kde.kate.desktop";
  };
  ```

  An app that is not installed (kate, Dolphin) must be added by the user.
- `cakeos.claude.cli`, `cakeos.claude.hooks`, `cakeos.claude.mcp` and `cakeos.claude.shell`
  (`modules/home/apps/claude.nix`). `cli` installs Claude Code, pinned by `flake.lock`. `hooks`
  registers the bridge that reports Claude sessions to the shell (its `hook.py` and python env
  come from the shell). `mcp` adds `hecate-mcp` as a user MCP server, writing
  `~/.config/hecate/mcp.toml`; `allow` (default `["tint"]`) sets what it may change, and
  `screenshots` (default true) offers the screenshot tool. `shell` turns on the shell's own
  Claude switch, only while that setting is missing (a switch-off in the shell sticks). All four
  are off by default on every desktop, hecate included; the hecate desktop only fills in the
  paths they need (hook.py and its python, `hecate-mcp` from the hecate flake), so opting in is
  `home-manager.users.<user>.cakeos.claude.<part>.enable = true` (in `gen/<config>.nix`, say).
- `cakeos.apple.icloudpd` (iCloud Photos albums on a timer: `username`, `directory`, `albums`,
  `interval`) and `cakeos.apple.rclone` (iCloud Drive mounted as a user service: `remote`,
  `mountPoint`; not with Advanced Data Protection). Both are in `modules/home/apps/apple.nix`,
  off by default, and the hecate desktop does not turn them on because they need per-user setup.
  The icloudpd password is read from the keyring, never from Nix.
- `cakeos.cursor.enable` and `cakeos.cursor.size` (24, 32 or 48; `modules/home/apps/cursor.nix`):
  the haiiro pixel cursor as the default cursor. The hecate desktop turns it on.

### Scripts

Everything under `scripts/` is nushell (`#!/usr/bin/env nu`). The scripts at the repo root
(`build-installer.sh`, `build-vm.sh`) and `systems/installer/install-tui.sh` stay bash — they are
build/install-time tooling that must run before nushell is on the target.

- `scripts/update-cakeos` — deployed to `/etc/cakeos` on real installs; pulls latest `main` from
  the upstream GitHub repo via a temp clone + rsync, explicitly preserving `gen/` and never
  leaving a `.git` dir in `/etc/cakeos` (a `.git` there would make Nix treat `gen/` as untracked
  and ignore it under flakes' git-tracked-files-only semantics). Every rebuild that
  set a new system records the upstream commit in `/etc/cakeos/.cakeos-version` (JSON: repo,
  branch, rev, updated, built; excluded from the rsync), so after a failed or declined rebuild
  the check still offers the update; a record without `built` is from an older updater, which
  wrote it before the rebuild, and is only believed when the system profile is newer. The installer
  (from the ISO's `/etc/cakeos-version.json`, when the ISO was built from a clean tree) and
  `cakeos-wm` write it too. Subcommands: `check [--json]` compares that
  revision with the branch through the GitHub API (no root; an unknown revision lists recent
  commits) and is what hecate's shell polls; `apply --mode boot|switch` syncs and rebuilds
  without asking (root; the shell's updater runs it through `sudo -S`). With no subcommand it
  is the old interactive flow. Every entry point first hands over to the latest updater, `nix run --refresh github:Kex1016/cakeos#update-cakeos` (the flake package, whose wrapper sets `CAKEOS_UPDATER_LATEST` so it doesn't hand over again), so where updates come from and how they're applied is always the newest CakeOS's call. Evaluating the flake fetches its inputs, which can fail, so a failed handover makes `check` carry on with the installed copy (`apply` still exits). Installs whose script predates that still sync their recorded branch, so retired branches (`feat/hecate`, `modularity`) are kept fast-forwarded to main: one sync brings the new script; the newest updater maps them to main (`RETIRED_BRANCHES`). A recorded branch that main already contains, or that is gone, is followed as main too.
  Tests: `python3 tests/test_update_cakeos.py` (needs nu, git and rsync).
- `scripts/cakeos-wm` — switches an installed machine to another desktop, from any CakeOS
  version: it is also the flake package `cakeos-wm`, so an old install can
  `nix run 'github:Kex1016/cakeos#cakeos-wm'` (or `?ref=<branch>` with `--branch <branch>`). It clones the
  latest `--branch` (default: `main`, and it says so when the machine was on another; `--no-update` keeps the installed
  one) into a staging dir, copies `/etc/cakeos/gen/` in, writes
  `gen/overrides/desktop.nix` (`cakeos.desktop = lib.mkForce "<de>"`, imported by
  `systems/cakeos/configuration.nix` when present, so the installer's `gen/<config>.nix` is
  never edited) and builds as the user with the session still up. It checks the built system's
  `/etc/cakeos/desktop` really is the target (a branch without the override import would
  silently build the old desktop), then `sudo systemd-run`s itself (unit `cakeos-wm-switch`, log
  in `/var/log/cakeos-wm.log`) because the rest outlives the session: rsync the staging dir into
  `/etc/cakeos` (old copy in `/var/lib/cakeos-wm/previous`, `gen/` untouched apart from the
  override; nothing there changes unless the unit starts), stop the display manager, terminate the user's graphical
  sessions, stash the old desktop's `state.nix` paths into `~/.local/state/cakeos/desktops/<de>/`
  (dconf dirs dumped then reset, on a private `dbus-run-session`), `nix-env --set` +
  `switch-to-configuration switch`, restore the new desktop's stash, start the display manager.
  NixOS-owned files (symlinks into `/nix/store`) are never moved, and a stashed file whose path
  Home Manager now manages stays in the stash. Whatever already sits where a file is restored
  goes to `desktops/.displaced/<time>/`. A failed activation puts back the old system,
  `/etc/cakeos` and the old desktop's stash. Tools an old system may lack (git, rsync, dconf)
  come from nixpkgs on demand. `cakeos-wm stash|restore <de> [--dry-run]` run just those
  halves; `cakeos-wm dotfiles [<de>]` prints what a switch would stash and whether it exists.
  On top of `state.nix`, users list their own paths in `~/.config/cakeos/wm.toml`
  (`[dotfiles] shared = [...]`, `<de> = [...]`, `exclude = [...]`; a bare string moves,
  `{ path, mode = "copy" }` snapshots and leaves the original). Read at runtime, never needed by
  the build; a broken file or bad entry (absolute, `..`, `.config/dconf/*`, unknown mode) is
  skipped with a warning rather than failing a switch. "shared" means every desktop keeps its
  own copy.
- `scripts/hello-cakeos`, `scripts/boot-windows` (EFI boot-to-Windows helper),
  `scripts/compress-media` (ffmpeg/ImageMagick "shrink to N MiB", zenity dialogs),
  `scripts/prism-tmp-wrapper` (stages a Prism Launcher Minecraft instance into `/tmp` for
  performance, syncs back on exit) — these get symlinked into the user's `~/.local/bin` via
  `modules/home/apps/essentials.nix` (`home.file.".local/bin"`).

### CI (`.github/workflows/`)

- `release.yml` — builds the installer ISO and publishes it as a GitHub release: on a pushed
  `v*` tag (named after it), or by hand (`workflow_dispatch`) with a supplied tag or a timestamp.
- `flake-update.yml` — on main only: every push, weekly (Mondays), on `repository_dispatch`
  `flake-input-updated` (sent by hecate's and hecate-greetd's own workflows when their main
  branch moves), and by hand. Runs `.github/flake-update/update.sh`: `nix flake update`, and
  only when an input changed, evaluates every `gen-presets/` desktop before and after with
  `inspect.nix` (installed packages by name/version; every enabled `*.enable` and the
  `*.package` of every enabled module) and writes the commit for `flake.lock` as
  "chore(flake): updated X inputs, Y packages and Z options", with the inputs, packages, options and new
  evaluation warnings in the body (`report.py`). An update that stops a preset from evaluating
  is not committed. `inspect.nix` only walks into modules whose `enable` is on, skips hidden
  (renamed) options and `hardware.nvidia`: unset defaults of other modules can fail in ways
  `tryEval` can't catch. If it still fails, the script checks the system's `drvPath` instead
  and reports that preset without details.
  Before that, `kernel-gate.sh` holds back `nix-cachyos-kernel` for the run when the new
  CachyOS kernel, normal or v3, is in neither lantian's cache nor xinux's (a kernel nobody has is a
  multi-hour compile). `update.sh` doesn't commit: it hands the lock to the `desktops` job,
  one runner per preset, which builds the system with `cakeos.kernel = "cachyos"` and pushes
  it to the Attic cache (`.github/cache/build.sh`; `unfree.nix` + `push-list.py` leave out
  non-redistributable packages and what only they bring in). `desktops` runs on every
  trigger, lock change or not, and skips a preset whose system is already in the cache. The
  `kernel` job copies the v3 kernel, which no preset picks, from lantian's cache to ours
  (`.github/cache/kernel.sh`) and holds the lock back like a desktop. The
  `affinity` job builds Affinity's patched Wine (no preset turns Affinity on) and pushes an
  allowlist of its free parts; Affinity itself and every Wine prefix layer (Microsoft
  runtimes inside) stay out. The `commit` job waits for it without needing it to pass. The
  `commit` job (`commit.sh`) commits the lock only after every preset was pushed, then the
  `appliance` job runs. The whole workflow is one concurrency group.
- The cache's URL and public key are in `modules/cakeos/cakeos-cache.json`, read by
  `substituters.nix` (machines and the installer ISO), the workflow, `backend.sh` and
  `systems/cakeos/configuration.nix`. Its `servesCachyosKernel` switch drops `cache.xinux.uz`
  from CachyOS machines and installs; turn it on once CI has pushed a CachyOS desktop.
- hecate and hecate-greetd are public, so neither workflow needs a token for them.
- `build.sh` also pushes crane's dependency builds (`<crate>-deps-<version>`) from the system's
  build graph: no closure holds them, and with them cached a hecate commit that leaves
  `Cargo.lock` alone only compiles hecate's own crates. `release.yml` pulls from the cache too.
- hecate's and hecate-greetd's own CI pull from and push to the same `cakeos` cache (their
  `ATTIC_TOKEN` secrets), once against their own lock and once against cakeos main's locked
  nixpkgs (and hecate), so what they push is what this repository's systems and
  `./hecate-vm.sh` build. Their flakes carry the cache as `nixConfig`.

### The Attic appliance (`systems/attic*/`, `appliance/`)

A separate, non-desktop machine: a NixOS VM on Proxmox that runs the `cakeos` binary cache
(Attic, S3-backed, Litestream for the database). Operator guide: `docs/attic-appliance.md`.

- `nixosConfigurations.cakeos-attic` is **one system for every install**, plain nixpkgs (none of
  the desktop overlays or inputs). Nothing machine-specific is baked in. Runtime state lives in
  `/var/lib/cakeos-attic/` (`settings.toml` 0644, `secrets.env` 0600, `pin.hash` 0600, `atticd/`
  the SQLite database), and `cakeos-attic-settings render` writes `/run/cakeos-attic/` from it at
  boot and on Apply. Units read from `/run`, so settings changes never need a rebuild.
- Boot is systemd-boot, UEFI only. File systems are mounted **by label**: ESP `ATTIC-ESP`, root
  `attic-root`. No swap (zram). The installer must make those labels.
- The firewall is an nftables table rendered from settings (`inet cakeos_attic`, drop policy);
  `networking.firewall` is off. Before setup, a fallback table allows SSH and DHCP only.
- SSH is root, keys only, with no console password. The PIN-locked dashboard is the only console
  UI. Only `cakeos-attic-ctl` (root) or a member of group `cakeos-attic` can reach the daemon.
- Crates are picked up by `systems/attic/options.nix`: `appliance/nix/<crate>.nix`, else
  `appliance/crates/<crate>/package.nix`, passed to `pkgs.callPackage`. A missing file turns the
  matching unit off rather than failing the build. Current crates and their binaries:

  | Crate | Nix file | Binary |
  | --- | --- | --- |
  | `settings` | `appliance/nix/settings.nix` | `cakeos-attic-settings` (render, validate, pin) |
  | `ctl` | `appliance/crates/ctl/package.nix` | `cakeos-attic-ctl` (root daemon on a socket, group `cakeos-attic`) |
  | `update` | `appliance/crates/update/package.nix` | `cakeos-attic-update` (timer check, Discord, apply/rollback) |
  | `dash` | `appliance/crates/dash/package.nix` | `cakeos-attic-dash` (kiosk, run by cage on tty1) |
  | `setup` | `appliance/crates/setup/package.nix` | `cakeos-attic-setup` (installer app, `--answers` headless) |
  | `haiiro-gpui` | `appliance/crates/haiiro-gpui/nix/package.nix` | the component kit, not a service |

- `appliance/` is a Cargo workspace; `appliance/Cargo.lock` is committed. Never `cargo update`
  it for an unrelated change. A Nix build fails if a lock entry is missing, and gpui's git
  dependencies need `outputHashes` from `crates/haiiro-gpui/nix/git-hashes.nix`.
- Checks: `nix eval .#checks.x86_64-linux.attic-appliance.drvPath` evaluates the VM test. The VM test is
  `checks.x86_64-linux.attic-appliance` (`systems/attic/test.nix`: Garage S3, three nodes, the
  appliance runs with the Litestream restore and the update path). Without `/dev/kvm`, build
  `.driver` and run `driver/bin/nixos-test-driver --output_directory <dir>` by hand; it takes
  about 5 minutes under TCG. Use the root nixpkgs of the lock (`nixpkgs_5`), not the older
  `nixpkgs` node.
- The installer ISO is `nixosConfigurations.cakeos-attic-installer` (`systems/attic-installer/`).
  It embeds the appliance toplevel, and its disko layout is evaluated at ISO build time and
  written as a prebuilt script with the disk placeholder `/dev/@ATTIC_DISK@`, so the installer
  never evaluates or builds anything offline. `cakeos-attic-partition <disk>` runs it; the setup
  app's exit codes are 0 reboot, 10 shell, 11 show the Done text, anything else a shell.
  Installer is UEFI only.
- CI: `.github/workflows/flake-update.yml` builds `cakeos-attic` and pushes it with the
  `ATTIC_TOKEN` repo secret, then publishes `appliance.json` to the rolling `attic-appliance`
  release. Without the secret it builds but does not push. Do not set
  `system.configurationRevision` on the appliance: a commit that doesn't change it must not
  change its store path.

## Adding a desktop environment

1. `mkdir modules/desktops/<name>`
2. Add `meta.nix`, `system.nix`, `home.nix`, `groups.nix` (copy the shape from `plasma/`).
   Gate `system.nix` on `config.cakeos.desktop == "<name>"` and the home-side files on
   `osConfig.cakeos.desktop == "<name>"`.
3. Add `gen-presets/<name>.nix` so `./build-vm.sh <name>` can boot it.
4. Add `state.nix` listing what it writes at runtime, so `cakeos-wm` can switch away from it
   and back cleanly.

Nothing else changes: the option enum, the module imports and the installer menu all derive from
`modules/desktops/list.nix`.

## Conventions

- Nix formatting: 4-space indent (see `.editorconfig`), no trailing final newline enforced either
  way.
- `system.stateVersion` / `home.stateVersion` are pinned to `"26.05"` across all hosts — keep them
  in sync when touching host configs.
- Prefer adding a new file under the appropriate `modules/{system,home}/<category>/` directory and
  importing it from the relevant host config, rather than growing an existing host
  `configuration.nix`/`home.nix` inline.
