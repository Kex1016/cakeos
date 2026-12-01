# Wake on LAN, remote mode and streaming for the main PC: plan (v2)

Revised 2026-12-01. v1, with the full discussion history, is kept outside the repo.
Nothing has been built yet. Code references are against `Kex1016/cakeos` main and `Kex1016/hecate`
master as of 2026-11-30.

Items marked **[proposed]** are changes in this revision that David hasn't confirmed yet. They are
listed together in §11.

## 1. Goal

David's main PC (`universe`, the install with the Mainframe disk) sleeps. Another always-on NixOS
server on the same LAN wakes it with a magic packet. Then David either:

- **SSHes in** over Tailscale SSH as himself, with the monitors left off, or
- **streams the desktop or games** with Moonlight, through an on-demand Sunshine.

When the remote use is over (30 minutes idle, or `cakeos-return`), the PC goes back to sleep. If
someone uses the real keyboard or mouse, the PC simply wakes up for real: monitors on, the same
hecate session with every app as it was, nothing killed, no sleep.

All of it is gated on the existing main-PC condition, `cakeos.mainframe.enable`.

## 2. Facts this plan rests on

**The gate.** The installer offers the Mainframe disk only when the user is `majo` and a second
disk is labelled `Large` (`systems/installer/backend.sh:98-106`, `install-tui.sh:443-483`), and then
writes `cakeos.mainframe.enable = true` into `gen/cakeos.nix`. `modules/cakeos/mainframe.nix` mounts
`/large` from it. Everything here hangs off the same option, so the installed PC picks it all up on
its next update with no reinstall and no `gen/` edit. `/large` itself stays local.

**The PC** (measured 2026-11-30):

| | |
| --- | --- |
| Tailnet name | `universe` |
| NIC | `enp9s0`, MAC `f0:2f:74:31:ff:00`, Realtek RTL8168h, driver `r8169` |
| Wake-on | supports `pumbg`; currently `d` (nothing arms it yet) |
| `device/power/wakeup` | `disabled` today |
| Sleep | `s2idle [deep]`: real S3 already |
| NetworkManager | the wired connection's `wake-on-lan` is `default` |
| GPU | AMD Radeon RX 7600 (VAAPI: H.264, HEVC, AV1 encode) |
| Kernel | `7.3.6-cachyos` |
| Wake test | **passed**: with `wol g` set by hand, a magic packet from the server woke it from S3 |
| Tailscale SSH | works (`tailscale up --ssh`); David is already tailscaled's operator |
| SSH sessions | Tailscale SSH logins are real logind sessions: class `user`, no seat, `pts/N` TTY |

**Constraints.**

- A magic packet is a layer-2 broadcast. While the PC sleeps, tailscaled isn't running, and
  Tailscale never carries broadcasts anyway. So the packet always leaves **the server's Ethernet
  card**. Tailscale only matters once the PC is awake.
- Anything off the LAN (the Mac, a phone) wakes the PC by asking the server: `ssh server wake-mainframe`.
- hecate's `power-off-outputs` clears the CRTC (`backend/tty.rs:1240`), so a powered-off output draws
  nothing. Any input turns the outputs back on (`input/mod.rs:47`, `wake_outputs_on_input`). That
  covers the "physical input wakes it for real" requirement for free, and it's also why streaming
  needs a hecate change (§8).

## 3. Main PC: Wake on LAN (cakeos)

In `modules/cakeos/mainframe.nix`, under `lib.mkIf (cfg.enable && cfg.wakeOnLan.enable)`:

```nix
options.cakeos.mainframe.wakeOnLan.enable = lib.mkOption {
    type = lib.types.bool;
    default = cfg.enable;   # on with Mainframe (David, 2026-11-30)
};
```

1. **udev at device add**, for every wired `en*` card (there's one, but the name isn't in Nix):
   ```
   ACTION=="add", SUBSYSTEM=="net", KERNEL=="en*", ATTR{type}=="1", \
       ATTR{device/power/wakeup}="enabled", RUN+="${pkgs.ethtool}/bin/ethtool -s $name wol g"
   ```
   The `power/wakeup` attribute is set explicitly, since it reads `disabled` today.
2. **NetworkManager:** `networking.networkmanager.settings.connection."ethernet.wake-on-lan" = 64;`
   (64 = magic). The wired connection says `default`, so this global value decides it. Verify the
   numeric form against NetworkManager.conf(5).
3. **Re-arm before every suspend**, because `r8169` is the driver known to drop the flag:
   `powerManagement.powerDownCommands` runs the same `ethtool -s <en*> wol g`.
4. `ethtool` and `pciutils` in `environment.systemPackages` (neither is installed today), and a
   `wol=true` line in `/etc/cakeos/mainframe`.

No kernel parameter is needed: the PC already sleeps in S3. The BIOS is already right (the wake test
passed).

## 4. Server: `wake-mainframe` (cakeos flake output)

The server runs NixOS, so cakeos exports its side:

```nix
# server flake
inputs.cakeos = { url = "github:Kex1016/cakeos"; inputs.nixpkgs.follows = "nixpkgs"; };
modules = [
  inputs.cakeos.nixosModules.wake-mainframe
  {
    services.wake-mainframe = {
      enable = true;
      mac = "f0:2f:74:31:ff:00";
      host = "universe";
      interface = "enp3s0";   # the server's LAN card
      remoteMode = true;      # put the PC in remote mode once it answers (§5)
      sshUser = "majo";
    };
  }
];
```

- **Files:** `modules/server/wake-mainframe.nix` (new, uses only the server's own `pkgs`:
  `wakeonlan`, `tailscale`, `openssh`, `iproute2`), plus `nixosModules.wake-mainframe` and
  `packages.${system}.wake-mainframe` (beside `cakeos-wm`) in `flake.nix`.
- **The script:** if `tailscale ping universe` already answers, it says so and exits **without**
  entering remote mode, because someone may be at the desk. Otherwise, every 3 s for up to 120 s:
  send the packet to the broadcast address of `interface` (read with `ip` at run time), then
  `tailscale ping`. Once the PC answers, and if `remoteMode` is on, it runs
  `ssh majo@universe cakeos-remote start`.
- **[proposed] Flags:** `wake-mainframe --stream` also starts Sunshine (§8), and `--no-remote` skips
  remote mode for a one-off wake.
- **Outside Nix:** Tailscale logged in on the server, key expiry disabled for both machines, and a
  tailnet `ssh` rule letting the server into `universe` as `majo`. A tagged server needs its own
  rule, e.g. `{ "action": "accept", "src": ["tag:server"], "dst": ["universe"], "users": ["majo"] }`.
- **No subnet router is needed.** If the server ever advertises the LAN, keep `--accept-routes` off on
  the PC (cakeos doesn't set it today).
- The server's `flake.lock` gains entries for cakeos's other inputs. Nix only fetches them if
  something evaluates them, and this module doesn't. If that turns out wrong on the server's Nix, the
  module can move to a small separate flake.

## 5. Main PC: remote mode (cakeos)

### 5a. States

| State | How it starts | What it means |
| --- | --- | --- |
| **normal** | default | nothing watches anything; the PC never sleeps by itself (same as today) |
| **remote** | `cakeos-remote start` (from `wake-mainframe`) **[proposed]** or a detected NIC wake (5c) | monitors off, idle timer running, PC goes back to sleep after 30 idle minutes |

Leaving remote mode:

| Trigger | Monitors | SSH sessions | Sunshine | Sleep |
| --- | --- | --- | --- | --- |
| Physical key, button or mouse motion | on (hecate does it) | stay open | stops **[proposed]** | no |
| 30 minutes idle | stay off | ended | stopped | yes |
| `cakeos-return` | stay off | ended | stopped | yes |

The flag lives in `/run/user/<uid>/cakeos-remote` **[proposed]** (it was `/run/cakeos-remote` in
v1). The user can write it, it disappears on logout and reboot, and most of remote mode can then
run as user units (5d).

### 5b. Activity (what keeps the PC awake in remote mode)

The idle timer resets on any of:

1. **Typing in an SSH session**: the atime of its `pts` device (what `w` shows as idle). Typing
   into an attached zellij counts, since it goes through the same pty.
2. **A blocking sleep inhibitor**: an entry in `systemd-inhibit --list` with `what` including
   `sleep` **and mode `block`** **[proposed]**. v1 counted every sleep inhibitor, but NetworkManager,
   UPower and others hold permanent `delay` inhibitors, so the PC would never sleep. Filtering on
   `block` also skips the desktop's lid and power-key handles.
3. **A live `keep-*` user unit** (one with processes in its cgroup).
4. **A connected Moonlight client** (§8).

`awake` and `keep` (§6) are how David creates 2 and 3 on purpose. Nothing else is guessed: no CPU,
disk or nix-daemon heuristics (David, 2026-11-30).

Before ending sessions on idle, a `wall` message 60 s ahead.

### 5c. Detecting a remote wake

- **Explicit** (always works): `wake-mainframe` runs `cakeos-remote start`.
- **[proposed] Automatic fallback:** a resume hook compares `enp9s0`'s
  `device/power/wakeup_count` before and after sleep. If the NIC woke the PC, it enters remote mode
  by itself. Then a PC woken by anything else (a phone app, `--no-remote`, a plain `wakeonlan`)
  still goes back to sleep after 30 idle minutes instead of staying up forever with the monitors
  dark. It also switches the monitors off a few seconds sooner. Whether `r8169` counts wakeups here
  needs one test on the PC (§12).

### 5d. Pieces

| Piece | Runs as | What it does |
| --- | --- | --- |
| `cakeos-remote start` | user (over SSH) | writes the flag, powers the outputs off, starts the idle timer, and starts Sunshine with `--stream` |
| outputs off | user | `hecate msg action power-off-outputs` against the compositor of seat0's **active** session (`loginctl show-seat seat0 -p ActiveSession`). If the PC slept at the greeter, that's the greeter's hecate, so the command runs as the greeter user **[proposed]** |
| idle timer | **user** timer, every minute, only while the flag exists **[proposed]** | checks §5b. After 30 idle minutes it runs `cakeos-return` |
| input watcher | root service, only while the flag exists | watches `/dev/input/event*` of **physical** devices (not under `/sys/devices/virtual/input`, so uinput from Sunshine or ydotool doesn't count). Ignores the first 5 s after resume. On the first key, button or real motion it clears the flag and stops Sunshine. Nothing else |
| `cakeos-return` | user | ends the remote sessions (class `user`, no seat, `pts/*` TTY) with `loginctl terminate-session`, stops Sunshine, clears the flag, suspends |
| polkit rule | | lets `cakeos.primaryUser` suspend from a session that isn't the active seat0 one. Ending one's own sessions needs nothing extra **[proposed]** (v1 used a root unit plus a polkit rule for it) |

**[proposed] Safety:** outside remote mode, `cakeos-return` refuses to end sessions and suspend
("not in remote mode; use `cakeos-return --force`"). Without that, typing it at the desk would close
every SSH session and put the PC to sleep under you.

**Why the desktop survives:** the seat0 hecate never stops. Remote mode only powers its outputs off
and ends sessions *without a seat*. A physical key press makes hecate power the outputs back on, and
the session is exactly as it was (locked if it was locked).

### 5e. SSH

Tailscale SSH only, as `majo`. No OpenSSH, no port 22, no keys in Nix: the tailnet policy decides.
Declaratively: `services.tailscale.extraSetFlags = [ "--ssh" ];` under the mainframe gate (check the
option exists on the pinned nixpkgs; David already ran `tailscale up --ssh`, which persists).

## 6. Long-running work: `awake` and `keep` (cakeos)

Two short commands in `scripts/`, on `PATH` through `essentials.nix`:

- **`awake <command>`** = `systemd-inhibit --what=sleep --mode=block --why=<command> <command>`.
  The PC stays up while the command runs in the foreground. It's part of the SSH session, so
  `cakeos-return` still ends it.
- **`keep <command>`** = `systemd-run --user --collect --unit=keep-<name>-<time> -p RemainAfterExit=yes <command>`.
  It runs outside the SSH session, survives `cakeos-return`, and counts as activity while its cgroup
  has processes (that's what makes it work with tools that fork into the background, like zellij).
  **[proposed]** `keep` with no arguments lists running jobs, `keep log <name>` follows one,
  `keep stop <name>` ends it.

## 7. zellij, and haiiro for zellij and starship

**zellij** replaces tmux (David, 2026-11-30); neither is installed today. `programs.zellij.enable` in
`modules/home/apps/cli.nix`, shell auto-start off. In remote mode:

| You run | Survives `cakeos-return` | Keeps the PC awake |
| --- | --- | --- |
| `zellij attach -c main` | no | while you type |
| `awake zellij attach -c main` | no | while attached |
| `keep zellij attach --create-background main`, then `zellij attach main` | yes | until you quit that session |

kitty at the desk can attach to the same session, and the other way round. Check
`--create-background` on the pinned zellij (0.39+).

**haiiro templates** (when the desktop is hecate), following the Zen/Vesktop/Cider pattern:
templates in hecate's `nix/haiiro/zellij/haiiro.kdl` and `nix/haiiro/starship/starship.nix`, wired by
`modules/desktops/hecate/theme/{zellij,starship}.nix` in cakeos, each guarded with
`builtins.pathExists` so cakeos can merge first.

- **zellij:** Rosé Pine mapped like the kitty/foot templates (fg text, bg base, black overlay, red
  love, green pine, yellow gold, blue foam, magenta iris, cyan rose, white text), square corners,
  `simplified_ui = true` (the powerline arrows aren't in IBM VGA or Unifont). Check the 0.42+
  theme format.
- **starship:** haiiro's prompt line `@ ~/path » ` (love, foam, rose), plus git branch (iris), git
  changes (gold), `nix` and command duration (muted), `»` in love after a failure. Plain-text
  symbols only, literal hex colours, and the hostname in muted only over SSH. **[proposed]** Check
  that Tailscale SSH sets `SSH_CONNECTION`, which is how starship's `ssh_only` decides; if it
  doesn't, show the hostname when `$CAKEOS_REMOTE` is set instead.

## 8. Streaming: on-demand Sunshine (hecate + cakeos)

For desktop and games (David, 2026-11-30). It needs no monitors, but it needs an output that's being
drawn.

### 8a. hecate: virtual outputs (its own PR)

1. **Virtual outputs in the tty backend:** no connector, rendered offscreen on the real GPU at a
   requested mode, listed in `hecate msg outputs`, readable by screencopy. They render on **their own
   timer at the requested refresh rate**, not only on damage, so a 120 Hz client gets 120 frames.
   IPC: `hecate msg output-virtual add <name> <W>x<H>@<Hz>` / `remove <name>`.
2. **Workspaces follow:** adding one in remote mode moves every workspace onto it; removing it moves
   them back (the unplug path that exists today).
3. **Wake-on-input from physical devices only:** skip `/sys/devices/virtual/input` devices in the
   `wake_outputs_on_input` check, so Moonlight's mouse, keyboard and gamepads don't light the
   monitors.
4. **[proposed] If a physical device wakes the outputs while a virtual output exists,** remove the
   virtual output and move the workspaces back, so the person at the desk gets the session. (The
   input watcher stops Sunshine at the same moment.)
5. Tests next to `tests/output_power.rs`.

### 8b. cakeos

- `services.sunshine = { enable = true; autoStart = false; openFirewall = false; capSysAdmin = false; }`
  under the mainframe gate: wlr capture, reachable over Tailscale only (`tailscale0` is trusted).
- Sunshine settings: `capture = "wlr"`, `encoder = "vaapi"`, `output_name` = the virtual output.
- Two apps, both with a `prep-cmd` that adds the virtual output at
  `$SUNSHINE_CLIENT_WIDTH x $SUNSHINE_CLIENT_HEIGHT @ $SUNSHINE_CLIENT_FPS` and an undo that removes
  it: **Desktop**, and **Steam Big Picture** (`steam -gamepadui`, fullscreen on it).
- **[proposed] Starting it:** v1 had a separate `stream` command. Simpler: `wake-mainframe --stream`
  (or `cakeos-remote start --stream`) starts Sunshine as part of remote mode. Sunshine is idle when
  no client is connected, and every way out of remote mode stops it. Keep `stream` / `stream stop`
  only as a manual shortcut.
- One-time: set the admin password and pair Moonlight at `https://universe:47990`.

Checks when built: audio arrives through the default sink's monitor, gamepads reach Steam, and the
added latency in Moonlight's statistics overlay is acceptable. If frame pacing falls short for fast
games, `gamescope --backend headless` is the fallback to try.

## 9. Tailscale popup on Mod+T (hecate)

`Mod+T` is free (`nix/shell-binds.nix`, compositor defaults). Design board and design-system
component first, then:

- `services/Tailscale.qml`: `tailscale status --json` every 5 s while open, 60 s otherwise; actions
  `up`, `down`, `set --exit-node=…`, `set --exit-node-allow-lan-access=…`. David is already the
  operator, so nothing needs root.
- `modules/ii/tailscale/TailscalePanel.qml` from kit parts: status and on/off; this device (name,
  100.x, copy, SSH and exit-node chips); exit node picker (Mullvad nodes grouped by country) with the
  LAN-access toggle; devices (online dot, OS, last seen, copy address, `ssh` button that opens kitty).
- `"Mod+T" = trigger "tailscaleToggle";`, `ShortcutRegistry.qml`, `docs/keybinds.md`, and a test with a
  recorded `status --json`.
- **[proposed] Drop the "wake" button from v1.** The popup only runs on hecate machines, and the only
  one is `universe` itself, which is awake whenever the popup is open. Add it if another hecate
  machine (a laptop) joins later.

## 10. Delivery

**[proposed]** Four PRs instead of three. Sunshine in cakeos is only useful once hecate has virtual
outputs (otherwise it streams black), so it waits for that PR:

| # | Repo | Contents | Depends on |
| --- | --- | --- | --- |
| 1 | hecate | zellij and starship templates | none |
| 2 | cakeos | WoL (§3), server module (§4), remote mode (§5), `awake`/`keep` (§6), zellij + theme wiring (§7), `pciutils` | none (templates guarded) |
| 3 | hecate | virtual outputs (§8a), then the Tailscale popup (§9) after its design board | none |
| 4 | cakeos | Sunshine (§8b) | 3 merged and locked |

Validation for 2 and 4: evaluate `gen-presets/hecate.nix` plus another preset with
`cakeos.mainframe.enable = true` added, and `nix build` the server module in a throwaway
`nixosSystem`. The wake path, remote mode and streaming can only be tested on the real PC: §12 lists
the checks.

## 11. Changes in this revision, for David to confirm

1. Remote mode also starts by itself when the NIC woke the PC, as a fallback (§5c), pending one test.
2. Only **blocking** sleep inhibitors count as activity (§5b). v1 counted all of them and would never
   have slept.
3. The remote-mode flag and the idle timer move to the user level, with a polkit rule only for
   suspend (§5d).
4. `cakeos-return` refuses to run outside remote mode without `--force` (§5d).
5. Powering the outputs off targets seat0's active session, so it also works at the greeter (§5d).
6. Physical input stops Sunshine and hands the session back to the desk (§5a, §8a.4).
7. `wake-mainframe --stream` and `--no-remote`. Sunshine starts with remote mode instead of through a
   separate `stream` command (§4, §8b).
8. `keep` gets list/log/stop subcommands (§6).
9. The Tailscale popup loses the "wake" button (§9).
10. Four PRs: Sunshine in cakeos waits for hecate's virtual outputs (§10).

## 12. Still to check

On the PC, before building:
- After a WoL wake, does `cat /sys/class/net/enp9s0/device/power/wakeup_count` go up? (Decides §5c.)

On the PC, after PR 2:
- `ethtool enp9s0` shows `Wake-on: g` after boot and after several suspends, without the manual step.
- Over Tailscale SSH, `echo $SSH_CONNECTION` is set (§7, starship hostname).

Open:
- Should the PC also wake from **power-off** (S5)? It needs nothing extra in Nix if the BIOS allows
  it, but nobody has tested it.
