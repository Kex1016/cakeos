# Wake on LAN, remote mode and streaming for the main PC: plan (v3)

v3, 2026-12-02. David approved v2 and its ten proposed changes on 2026-12-02. v3 turns each part
into an implementation spec: file paths, near-final code, state machines, tests, and the agent and
effort level for every build task (§10). v1, with the full discussion history, is kept outside the
repo. Nothing has been built yet. Code references are against `Kex1016/cakeos` main and
`Kex1016/hecate` `62d5fcd` (2026-12-02).

Writing this version turned up a few things v2 got wrong. Each section says where (tags like
**[F7]** in §5, the list in §8e), and the ones that need David are in §11. *(unverified)* marks
facts about Smithay, Sunshine or nixpkgs that couldn't be checked offline; each has a check in §12.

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
- hecate's `power-off-outputs` clears the CRTC (`backend/tty.rs:1240`), so a powered-off output never
  redraws (`tty.rs:910`). Any input turns the outputs back on (`input/mod.rs:47-57`,
  `wake_outputs_on_input`). That covers "physical input wakes it for real" for free. Screencopy
  can still read a dark output, but frame callbacks and pacing only advance on a redraw, so games
  would run at about 1 fps: that's why streaming needs a virtual output in hecate (§8a).
- hecate's IPC socket is `0600` for its owner and `hecate msg` only finds it through `$HECATE_SOCKET`,
  which an SSH shell doesn't have. Turning monitors off from SSH, or at the greeter (owned by
  `greeter`), therefore goes through a small root helper (§5g).
- The desktop shell suspends by itself after 3 h idle (`Config.qml:195`, `HecateIdle.qml:45-50`). In
  remote mode its idle clock never sees input, so remote mode holds a sleep inhibitor (§5a #15).
- David's hecate uses the default `global` workspace scope. Removing an output there moves no
  windows, so a virtual output has to record and restore window positions itself (§8a.8).

## 3. Main PC: Wake on LAN (cakeos)

Everything lives in `modules/cakeos/mainframe.nix` (options at `:16-80`, config at `:82-107`). The
module header becomes `{ lib, config, pkgs, ... }:`.

### 3.1 Options

Inside `options.cakeos.mainframe`:

```nix
wakeOnLan = {
    enable = lib.mkOption {
        type = lib.types.bool;
        default = cfg.enable;
        defaultText = lib.literalExpression "config.cakeos.mainframe.enable";
        description = ''
            Arm Wake on LAN (magic packet) on the wired NIC, so another machine on the
            LAN can wake this one from suspend. Only has an effect together with
            `cakeos.mainframe.enable`.
        '';
    };
    interfaces = lib.mkOption {
        type = lib.types.str;
        default = "en*";
        description = ''
            Glob of network interface names to arm. It is used in a udev match and in
            a shell glob under /sys/class/net, so it must be a plain glob. The default
            matches systemd's predictable names for wired cards (enp9s0); the card's
            name is not written in Nix.
        '';
    };
};
```

Default-on with Mainframe (David, 2026-11-30). The gate `cfg.enable && cfg.wakeOnLan.enable` looks
redundant, but it lets WoL be turned off alone.

### 3.2 Config

The existing body is wrapped in a `lib.mkMerge`, unchanged, and the WoL block follows:

```nix
config = lib.mkIf cfg.enable (lib.mkMerge [
    { fileSystems…; environment.etc."cakeos/mainframe".text = …; }   # existing, untouched

    (lib.mkIf cfg.wakeOnLan.enable (
        let
            ethtool = "${pkgs.ethtool}/bin/ethtool";
            glob = cfg.wakeOnLan.interfaces;
        in
        {
            services.udev.extraRules = ''
                ACTION=="add", SUBSYSTEM=="net", KERNEL=="${glob}", ATTR{type}=="1", \
                    ATTR{device/power/wakeup}="enabled", \
                    RUN+="${ethtool} -s $name wol g"
            '';

            # verify on the pinned nixpkgs: networking.networkmanager.settings
            networking.networkmanager.settings.connection."ethernet.wake-on-lan" = 64;

            powerManagement.powerDownCommands = ''
                for dev in /sys/class/net/${glob}; do
                    [ -e "$dev/device" ] || continue
                    echo enabled > "$dev/device/power/wakeup" || true
                    ${ethtool} -s "''${dev##*/}" wol g || true
                done
            '';

            environment.systemPackages = [ pkgs.ethtool pkgs.pciutils ];
            environment.etc."cakeos/mainframe".text = "wol=true\n";   # `lines`: merges with the existing text
        }
    ))
]);
```

Why each piece:

- **udev rule.** It fires when the card appears, whatever it's called.
  - `ATTR{type}=="1"` limits it to Ethernet, so `tailscale0` and tun devices are skipped.
  - `extraRules` lands in `99-local.rules`, after the driver has bound.
  - `ethtool` is a store path, because udev's PATH is bare.
  - The `power/wakeup` write is probably redundant: r8169's `set_wol` enables device wakeup by
    itself, and the manual wake test passed with it reading `disabled`. It's kept as cheap insurance.
- **NetworkManager.** NM reapplies the connection's WoL setting on every activation. The wired
  profile says `default`, and the `[connection]` value in `NetworkManager.conf` decides what that
  means. 64 is the magic bit (nm-settings-nmcli(5)).
  - Fallback if `networking.networkmanager.settings` doesn't exist on the pinned nixpkgs:
    `networking.networkmanager.extraConfig = "[connection]\nethernet.wake-on-lan=64\n";`.
- **`powerDownCommands`** is NixOS's `pre-sleep` oneshot (`Before=sleep.target`, as root).
  - It runs after NetworkManager has released its sleep delay, so it re-arms after anything NM did
    to the link. That matters because `r8169` is known to drop the flag.
  - `|| true` keeps a failed re-arm from blocking suspend.
  - It also runs at poweroff, which arms the NIC for S5 as well. That's tied to the open question
    in §12.
- **Packages.** `ethtool` for the rule and for debugging, `pciutils` for `lspci`.

## 4. Server: `wake-mainframe` (cakeos flake output)

### 4.1 Files

| File | Role |
| --- | --- |
| `modules/server/wake-mainframe.sh` | the script (bash) |
| `modules/server/wake-mainframe-package.nix` | `callPackage`-able `writeShellApplication` |
| `modules/server/wake-mainframe.nix` | the NixOS module |
| `flake.nix` | `nixosModules.wake-mainframe` and `packages.${system}.wake-mainframe` |

- **Bash, not nushell.** The server's closure shouldn't pull in nushell. `writeShellApplication` pins
  `runtimeInputs` and runs shellcheck at build time.
- **Not in `scripts/`.** `modules/home/apps/essentials.nix:37` links that whole directory into every
  user's `~/.local/bin`.
- **The server's own `pkgs`.** The package is built with `callPackage` from the server's `pkgs`, so
  it doesn't pull in cakeos's overlays.

`modules/server/wake-mainframe-package.nix`:

```nix
{ lib, writeShellApplication, wakeonlan, tailscale, openssh, iproute2, gawk, coreutils }:
writeShellApplication {
    name = "wake-mainframe";
    runtimeInputs = [ wakeonlan tailscale openssh iproute2 gawk coreutils ];
    text = builtins.readFile ./wake-mainframe.sh;
    meta = {
        description = "Wake the main PC with a magic packet and optionally enter remote mode";
        mainProgram = "wake-mainframe";
    };
}
```

`flake.nix`:

```nix
# beside packages.${system}.cakeos-wm (flake.nix:144)
wake-mainframe = pkgs.callPackage ./modules/server/wake-mainframe-package.nix { };
# top level, beside cakeosDesktops (flake.nix:140); not per-system
nixosModules.wake-mainframe = ./modules/server/wake-mainframe.nix;
```

### 4.2 Module

```nix
{ config, lib, pkgs, ... }:
let
    cfg = config.services.wake-mainframe;
in
{
    options.services.wake-mainframe = {
        enable = lib.mkEnableOption "the wake-mainframe command (magic packet, then optional remote mode)";
        package = lib.mkOption {
            type = lib.types.package;
            default = pkgs.callPackage ./wake-mainframe-package.nix {
                tailscale = config.services.tailscale.package;   # match the running daemon
            };
            defaultText = lib.literalExpression "pkgs.callPackage ./wake-mainframe-package.nix { }";
        };
        mac = lib.mkOption {
            type = lib.types.strMatching "([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}";
            example = "f0:2f:74:31:ff:00";
            description = "MAC address of the PC's wired NIC.";
        };
        host = lib.mkOption {
            type = lib.types.str;
            default = "universe";
            description = "Tailnet name of the PC, resolved with `tailscale ip -4` (MagicDNS not needed).";
        };
        interface = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            example = "enp3s0";
            description = "The server's LAN interface; the packet goes to its broadcast address. null = the default route's interface.";
        };
        remoteMode = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "Once the PC answers, run `cakeos-remote start` on it over Tailscale SSH.";
        };
        sshUser = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            example = "majo";
            description = "User on the PC that runs `cakeos-remote`. Required with remoteMode.";
        };
        timeout = lib.mkOption { type = lib.types.ints.positive; default = 120; description = "Seconds to keep resending."; };
        interval = lib.mkOption { type = lib.types.ints.positive; default = 3; description = "Seconds between packets."; };
    };

    config = lib.mkIf cfg.enable {
        assertions = [
            { assertion = config.services.tailscale.enable;
              message = "services.wake-mainframe needs services.tailscale.enable (readiness uses `tailscale ping`)."; }
            { assertion = !cfg.remoteMode || cfg.sshUser != null;
              message = "services.wake-mainframe.sshUser must be set when remoteMode is on."; }
        ];
        environment.systemPackages = [ cfg.package ];
        # `: "${VAR:=default}"` lets the environment override the configured value.
        environment.etc."wake-mainframe.conf".text = ''
            : "''${WAKE_MAC:=${cfg.mac}}"
            : "''${WAKE_HOST:=${cfg.host}}"
            : "''${WAKE_IFACE:=${toString cfg.interface}}"
            : "''${WAKE_REMOTE:=${if cfg.remoteMode then "1" else "0"}}"
            : "''${WAKE_SSH_USER:=${toString cfg.sshUser}}"
            : "''${WAKE_TIMEOUT:=${toString cfg.timeout}}"
            : "''${WAKE_INTERVAL:=${toString cfg.interval}}"
        '';
    };
}
```

On the server:

```nix
modules = [
    inputs.cakeos.nixosModules.wake-mainframe
    {
        services.wake-mainframe = {
            enable = true;
            mac = "f0:2f:74:31:ff:00";
            host = "universe";
            interface = "enp3s0";
            remoteMode = true;
            sshUser = "majo";
        };
    }
];
```

`nixosModules` isn't per-system, so an aarch64 server also works.

### 4.3 The script: `modules/server/wake-mainframe.sh`

`writeShellApplication` adds the shebang and `set -euo pipefail`.

```bash
CONF=${WAKE_CONF:-/etc/wake-mainframe.conf}
# shellcheck source=/dev/null
[ -r "$CONF" ] && . "$CONF"
: "${WAKE_MAC:?}" "${WAKE_HOST:=universe}" "${WAKE_TIMEOUT:=120}" "${WAKE_INTERVAL:=3}"
: "${WAKE_IFACE:=}" "${WAKE_REMOTE:=0}" "${WAKE_SSH_USER:=}"

# Exit codes: 0 awake (woken, or already awake) | 2 usage | 3 setup problem
#             4 no answer within timeout        | 5 woke, but remote start failed
fail() { code=$1; shift; echo "wake-mainframe: $*" >&2; exit "$code"; }

stream=0 noremote=0
for a in "$@"; do
    case $a in
        --stream) stream=1 ;;
        --no-remote) noremote=1 ;;
        -h|--help) echo "usage: wake-mainframe [--stream] [--no-remote]"; exit 0 ;;
        *) fail 2 "unknown argument: $a" ;;
    esac
done
[ $stream = 1 ] && [ $noremote = 1 ] && fail 2 "--stream needs remote mode; drop --no-remote"
remote=$WAKE_REMOTE
[ $noremote = 1 ] && remote=0
[ $stream = 1 ] && remote=1
[ "$remote" = 1 ] && [ -z "$WAKE_SSH_USER" ] && fail 3 "remote mode needs an ssh user (services.wake-mainframe.sshUser)"

ip=$(tailscale ip -4 "$WAKE_HOST" 2>/dev/null | head -n1) \
    || fail 3 "tailscaled is not running here, or '$WAKE_HOST' is not in the tailnet"
[ -n "$ip" ] || fail 3 "no tailnet address for '$WAKE_HOST'"

pc_up() { tailscale ping --c 1 --timeout 2s "$ip" >/dev/null 2>&1; }

if pc_up; then
    echo "$WAKE_HOST is already awake; leaving remote mode alone (someone may be at the desk)."
    exit 0
fi

iface=$WAKE_IFACE
[ -n "$iface" ] || iface=$(ip -4 route show default | awk '{for(i=1;i<NF;i++) if($i=="dev"){print $(i+1); exit}}')
[ -n "$iface" ] || fail 3 "no interface given and no default route"
brd=$(ip -4 -o addr show dev "$iface" scope global | awk '{for(i=1;i<NF;i++) if($i=="brd"){print $(i+1); exit}}')
if [ -z "$brd" ]; then
    echo "wake-mainframe: no broadcast address on $iface; using 255.255.255.255" >&2
    brd=255.255.255.255
fi

echo "Waking $WAKE_HOST ($WAKE_MAC) via $iface, broadcast $brd; waiting up to ${WAKE_TIMEOUT}s."
start=$SECONDS
deadline=$((SECONDS + WAKE_TIMEOUT))
while :; do
    t0=$SECONDS
    wakeonlan -i "$brd" "$WAKE_MAC" >/dev/null || fail 3 "wakeonlan failed on $iface"
    if pc_up; then break; fi
    [ $SECONDS -ge $deadline ] && fail 4 "$WAKE_HOST did not answer within ${WAKE_TIMEOUT}s"
    spent=$((SECONDS - t0))
    [ "$spent" -lt "$WAKE_INTERVAL" ] && sleep $((WAKE_INTERVAL - spent))
done
echo "$WAKE_HOST is up after $((SECONDS - start))s."

[ "$remote" = 1 ] || exit 0

cmd=(cakeos-remote start)
[ $stream = 1 ] && cmd+=(--stream)
# The tailnet answers before the SSH policy and the user session are ready, so retry.
for attempt in 1 2 3 4 5; do
    rc=0
    ssh -o BatchMode=yes -o ConnectTimeout=10 -o StrictHostKeyChecking=accept-new \
        "$WAKE_SSH_USER@$ip" "${cmd[*]}" || rc=$?
    if [ $rc = 0 ]; then
        if [ $stream = 1 ]; then echo "Remote mode started, streaming."; else echo "Remote mode started."; fi
        exit 0
    fi
    [ $rc = 255 ] && [ $attempt -lt 5 ] || break
    sleep 3
done
fail 5 "'${cmd[*]}' failed (ssh exit $rc). The PC is awake and its monitors may still be on."
```

- **Already awake** exits 0 without entering remote mode, with `--stream` too: remote mode would
  blank the monitors in front of someone. A later "stream even if awake" would be a separate
  `--force`.
- **`ssh` goes to the tailnet IP**, so the server's resolver never matters. Exit 255 is an SSH-level
  failure and is retried; any other code is `cakeos-remote`'s own result.
- **`cakeos-remote` must be on the non-interactive PATH.** David's login shell is nushell, and
  `ssh host 'cakeos-remote start'` runs through `nu -c`, which doesn't read `~/.local/bin`. So
  `cakeos-remote` is installed as a **system package** (§5), not only linked into `~/.local/bin`.
- `wakeonlan -i` sends a directed broadcast from the server's NIC. `etherwake` would need root.

### 4.4 Outside Nix

- Tailscale logged in on the server.
- Key expiry off for both machines.
- A tailnet `ssh` rule letting the server into `universe` as `majo`, with `"action": "accept"`
  (`check` asks for a browser re-auth, which a script can't do). A tagged server needs its own rule,
  e.g. `{ "action": "accept", "src": ["tag:server"], "dst": ["universe"], "users": ["majo"] }`.
- `StrictHostKeyChecking=accept-new` pins the first host key. If tailscaled's SSH host key rotates,
  clear the server's `known_hosts` entry.
- No subnet router is needed. If the server ever advertises the LAN, keep `--accept-routes` off on
  the PC.
- Adding cakeos as an input locks all of cakeos's inputs in the server's `flake.lock`. Normally
  they're only fetched if evaluated, which this module doesn't do. If the server's Nix fetches them
  anyway, move the module into a small separate flake.

### 4.5 Validation

**PC module, in a cloud session.** `gen/` is missing from a clone, so copy what `build-vm.sh:81-84`
does:

```bash
d=$(mktemp -d); rsync -a --exclude .git /home/user/cakeos/ $d/; cd $d; mkdir gen
cp gen-presets/cakeos-hardware.nix gen/cakeos-hardware.nix
cat > gen/cakeos.nix <<'EOF'
{ ... }: { imports = [ ../gen-presets/hecate.nix ]; cakeos.mainframe.enable = true; }
EOF
nix eval .#nixosConfigurations.cakeos.config.services.udev.extraRules --raw | tail -4
nix eval .#nixosConfigurations.cakeos.config.networking.networkmanager.settings --json
nix eval .#nixosConfigurations.cakeos.config.powerManagement.powerDownCommands --raw
nix eval .#nixosConfigurations.cakeos.config.environment.etc.\"cakeos/mainframe\".text --raw
```

Repeat the evals for each of these cases:
- The same with `gnome.nix`.
- With `wakeOnLan.enable = false`: the rule must disappear.
- Without Mainframe: nothing changes.

Then run `nixfmt` on the edited files.

**Server module and script:**

- `nix build .#wake-mainframe` (shellcheck runs as part of the build).
- A throwaway `lib.nixosSystem` that imports `nixosModules.wake-mainframe`, with
  `services.tailscale.enable = true`, a stub `fileSystems."/"` and `boot.loader.grub.enable = false`.
  Evaluate its `toplevel.drvPath`.
- Expected failures:
  - without `sshUser` (with `remoteMode` on): the assertion fires;
  - a malformed `mac`: a type error;
  - Tailscale off: the assertion fires.
- Script logic with stub `tailscale`, `ip`, `wakeonlan` and `ssh` first on PATH, and
  `WAKE_CONF=/dev/null`:
  - already up: exit 0, no ssh;
  - never up: exit 4, with a small timeout;
  - up on the 3rd try;
  - ssh exits 255 twice, then 0;
  - ssh exits 1: exit 5;
  - `--stream` with `--no-remote`: exit 2.

**On the real PC after PR 2:**

- `ethtool enp9s0 | grep Wake-on` shows `g` after boot, after 3 or more suspend cycles, and after
  `nmcli con down/up`.
- `power/wakeup` reads `enabled`.
- `systemctl status pre-sleep` shows the re-arm ran.
- `wake-mainframe --no-remote` from the server wakes it.

**On the real server:**

- `ssh majo@<PC tailnet IP> true` with no prompt.
- `wake-mainframe` against an awake PC: exit 0, no remote mode.
- `wake-mainframe` against a sleeping PC.
- `--stream` once PR 4 is in.

## 5. Main PC: remote mode (cakeos)

Everything here goes into PR 2 and sits under `cakeos.mainframe.enable && cakeos.mainframe.remote.enable`. Items tagged **[F#]** correct or fill in something in v2; they are listed together in 5k.

### 5a. State machine

There are three states. In **N** (normal) the PC is awake and there is no flag. In **R** (remote) the PC is awake, the flag `/run/user/<uid>/cakeos-remote` exists, the user units `cakeos-remote-hold` and `cakeos-remote-idle.timer` are running, and the root unit `cakeos-remote-watch` is running. **Z** means asleep, and it comes in three kinds: slept from N; slept through a return, with the marker `…/cakeos-remote.d/slept-from-remote` set; or slept while the flag was still set (Zr).

| # | From | Trigger | What happens | To |
|---|---|---|---|---|
| 1 | N | `cakeos-remote start [--stream]` (the server over SSH, or by hand) | Writes the flag as JSON `{since, by, stream}` with tmp + `mv`, so the new mtime becomes the idle baseline. Starts `cakeos-remote-hold` and `cakeos-remote-idle.timer` (user) and `cakeos-remote-watch` (system, through polkit). The watcher powers off the outputs of seat0's active compositor. With `--stream`, also starts Sunshine. Exits 0 | R |
| 2 | R | `cakeos-remote start` again | Idempotent: keeps `since` and `by`, ORs in `stream`, and rewrites the flag, which resets the idle baseline. The watcher sees the new mtime and asserts outputs-off again. Prints "already in remote mode" and **exits 0** | R |
| 3 | R | Physical key or button press, wheel, or pointer motion of at least 10 units within 1 s, after the grace period | Watcher (root): removes the flag, sends `power_on_outputs`, starts the user unit `cakeos-remote-end` (stops the timer, the hold and Sunshine). SSH sessions, `awake` and `keep` are left alone | N |
| 4 | R | Idle tick: idle ≥ limit−60 s | Writes a warning to every remote session's pty and records `warned` | R |
| 5 | R | Idle tick: idle ≥ limit and the warning went out ≥ 50 s ago | `do-return` (below) | Z (marker) |
| 6 | R | `cakeos-return` | Checks for foreign blocking inhibitors, detaches into the user manager, then runs `do-return` | Z (marker) |
| 7 | N | `cakeos-return` | Refuses: "not in remote mode; use `cakeos-return --force`", exit 1. `--force` runs `do-return` anyway | N or Z |
| 8 | R | `cakeos-remote end` | The same cleanup as #3, minus `power_on`. The PC stays awake | N |
| 9 | Z | Wake that the NIC counter attributes to the NIC (`detectNicWake` on) | The resume unit (root) runs `cakeos-remote start --by nic` as the user. Then the server's own `start` falls into #2 | R |
| 10 | Zr | NIC wake | Same as #9, through #2. The running watcher sees the CLOCK_BOOTTIME jump and ignores input for 5 s | R |
| 11 | Zr | Any other wake (`detectNicWake` on) | Resume: removes the flag, `power_on_outputs`, starts the user end unit | N |
| 12 | Z (marker) | Any other wake (`detectNicWake` on) | Resume: `power_on_outputs`, so a key-press wake lights the monitors at once **[F12]** | N |
| 13 | Z | Any wake with `detectNicWake` off | If the flag is set, it only `utime`s it, which resets the idle baseline **[F6]**. Otherwise nothing; `wake-mainframe` then runs #1 | same |
| 14 | any | Reboot | `/run` is tmpfs, so the flag and markers are gone. No remote unit is `wantedBy` anything | N |
| 15 | R | Shell idle-suspend (`HecateIdle.qml:45-50`, default 3 h, `Config.qml:195`) | Blocked by the hold inhibitor **[F1]**. Only the remote idle timer decides | R |
| 16 | R | `nixos-rebuild switch` | If the watcher unit changed, it restarts with a new 5 s grace and asserts outputs-off again | R |

`do-return` runs inside the user manager, never inside an SSH session **[F4]**, in this order:
1. Touch the marker.
2. Warn the ptys.
3. Stop the idle timer and Sunshine.
4. `rm` the flag. The watcher exits.
5. `loginctl terminate-session` each remote session.
6. Stop the hold.
7. `systemctl suspend`.
8. If the suspend fails, log it, remove the marker and run `start --by retry`, so it tries again after another idle period instead of staying dark forever.

**At the greeter.** Same flow. Only root can reach the greeter's compositor (below).

**David at the desk.** He has to touch the keyboard or mouse to log in, so #3 fires first. A login after that starts a new hecate with its outputs on.

**Second wake.** See #10 and #2. The idle count starts again from the wake, not from before the sleep **[F6]**.

### 5b. Activity

Each tick, the idle service computes `last = max(stored last-activity, flag mtime, newest atime of a remote pty)`, or `now` if any of the following holds:
1. A remote session **without a TTY** (scp, rsync, `ssh host cmd`) exists **[F7]**.
2. A logind inhibitor exists with `mode == block`, `sleep` among its `what`, and `who != "cakeos-remote"` (the hold) **[F9]**.
3. A `keep-*.service` user unit exists whose cgroup `cgroup.events` says `populated 1`.
4. `moonlight-connected` is true: `cakeos-stream-active` (§8b.4) exits 0. It's absent until PR 4, which reads as false.

`last` is stored in `cakeos-remote.d/last-activity`, so activity in a session that has since closed still counts.

**Remote session** means all of: owned by this uid, class `user`, empty seat, state not `closing`, and a leader whose process ancestry (itself plus up to 8 parents) includes comm `tailscaled` **[F8]**. Typing is the atime of `/dev/<TTY>`. The kernel updates it at most every 8 s, which is fine.

### 5c. Detecting a NIC wake

`presleep` (root, before `sleep.target`) saves every counter matching `remote.wakeCounters` to `/run/cakeos-remote-sleep/counters.json`. `resume` (root, after `suspend.target`) reads them again. If any counter rose, the NIC woke the PC.

The default is `/sys/class/net/en*/device/power/wakeup_count`, which avoids hard-coding `enp9s0`. The wake may be counted on the PCIe root port or the ACPI GPE instead **[F13]**, so the §12 test must snapshot `grep . /sys/class/wakeup/*/{name,wakeup_count}` after a WoL wake and after a keyboard wake, then point `wakeCounters` at whichever counter differs. `detectNicWake` defaults to `false` and is turned on in this PR once that test passes. With it off, behaviour falls back to #13.

### 5d. Files and units

| File | What |
|---|---|
| `modules/cakeos/mainframe-remote.nix` (new; add to `system.nix:3-8` next to `mainframe.nix`) | options, packages, units, polkit, linger, Tailscale |
| `modules/cakeos/remote/cakeos-remote.nu` | the user CLI: `start`, `status`, `end`, `return`, `tick`. `cakeos-return` is a wrapper that adds `return` |
| `modules/cakeos/remote/cakeos-remote-root.py` | the root helper (`watch`, `presleep`, `resume`, `outputs on/off`, `devices`), python-evdev |
| `modules/cakeos/remote/test_root.py`, `modules/cakeos/remote/fakes/` | the cloud-side tests (§5k) |
| `scripts/awake`, `scripts/keep` | nushell. Stay in `scripts/` (so they also land in `~/.local/bin`), and are **also** packaged into systemPackages |

`cakeos-remote` stays out of `scripts/` **[F11]**. Two reasons: `essentials.nix:37-38` links `scripts/` recursively on every machine, and the units need a store path with `@self@` substituted. Everything is installed with `environment.systemPackages`, because the server runs `ssh majo@… cakeos-remote start` non-interactively under nushell, which won't see `~/.local/bin` **[F15]**.

| Unit | Runs as | Key settings |
|---|---|---|
| `cakeos-remote-watch.service` | root | `ExecStart=… watch`, `Restart=on-failure`, `RestartSec=2`. Not `wantedBy` anything: `start` and the resume hook start it. It exits once the flag is gone |
| `cakeos-remote-presleep.service` | root | oneshot, `wantedBy` and `before` `sleep.target` |
| `cakeos-remote-resume.service` | root | oneshot, `wantedBy` and `after` `suspend.target` |
| `cakeos-remote-hold.service` | user | `systemd-inhibit --what=sleep --mode=block --who=cakeos-remote … sleep infinity` |
| `cakeos-remote-idle.timer` / `.service` | user | `OnActiveSec=1min`, `OnUnitActiveSec=1min`, `AccuracySec=5s`; the oneshot runs `cakeos-remote tick` |
| `cakeos-remote-end.service` | user | oneshot `cakeos-remote end --reason input`, started by root with `systemctl --user --machine=<user>@` |
| `cakeos-remote-return` (transient) | user | `systemd-run --user --collect`. The fixed name stops a second return running at the same time |
| `keep-<name>-<time>` (transient) | user | §6 |

All user units carry `ConditionUser=<primaryUser>`. Linger is on **[F2]**, so `/run/user/<uid>` and the flag outlive every login and disappear only on reboot. That keeps the flag path the starship section reads.

### 5e. Nix module (near final)

```nix
{ lib, config, pkgs, ... }:
let
    mf = config.cakeos.mainframe;
    cfg = mf.remote;
    user = config.cakeos.primaryUser;
    sd = config.systemd.package;
    binPath = lib.makeBinPath [ sd pkgs.coreutils pkgs.procps ];
    tools = pkgs.runCommand "cakeos-remote" { nativeBuildInputs = [ pkgs.makeWrapper ]; meta.mainProgram = "cakeos-remote"; } ''
        install -Dm755 ${./remote/cakeos-remote.nu} $out/libexec/cakeos-remote
        install -Dm755 ${../../scripts/awake} $out/libexec/awake
        install -Dm755 ${../../scripts/keep} $out/libexec/keep
        for f in $out/libexec/*; do
            substituteInPlace $f --replace-fail "#!/usr/bin/env nu" "#!${pkgs.nushell}/bin/nu"
        done
        substituteInPlace $out/libexec/cakeos-remote --replace-fail "@self@" "$out/bin/cakeos-remote"
        makeWrapper $out/libexec/cakeos-remote $out/bin/cakeos-remote --prefix PATH : ${binPath}
        makeWrapper $out/libexec/cakeos-remote $out/bin/cakeos-return --prefix PATH : ${binPath} --add-flags return
        makeWrapper $out/libexec/awake $out/bin/awake --prefix PATH : ${binPath}
        makeWrapper $out/libexec/keep $out/bin/keep --prefix PATH : ${binPath}
    '';
    root = pkgs.writers.writePython3Bin "cakeos-remote-root" {
        libraries = [ pkgs.python3Packages.evdev ];
        flakeIgnore = [ "E501" ];
    } (lib.replaceStrings [ "@user@" "@remote@" "@counters@" "@detect@" ]
        [ user (lib.getExe tools) (lib.concatStringsSep " " cfg.wakeCounters) (if cfg.detectNicWake then "1" else "0") ]
        (builtins.readFile ./remote/cakeos-remote-root.py));
    userUnit = extra: lib.recursiveUpdate { unitConfig.ConditionUser = user; } extra;
in
{
    options.cakeos.mainframe.remote = {
        enable = lib.mkOption { type = lib.types.bool; default = mf.enable; description = "Remote mode (wol/plan.md §5)."; };
        idleMinutes = lib.mkOption { type = lib.types.ints.between 2 1440; default = 30; };
        detectNicWake = lib.mkOption { type = lib.types.bool; default = false; description = "Enter remote mode by itself after a NIC wake. On once §12's counter test passes."; };
        wakeCounters = lib.mkOption { type = lib.types.listOf lib.types.str; default = [ "/sys/class/net/en*/device/power/wakeup_count" ]; };
    };

    config = lib.mkIf (mf.enable && cfg.enable) {
        environment.systemPackages = [ tools root ];
        environment.etc."cakeos/mainframe".text = ''   # merges with mainframe.nix:100 (types.lines)
            remote=true
            remote_idle_minutes=${toString cfg.idleMinutes}
            remote_user=${user}
        '';
        users.users.${user}.linger = true;          # verify on the pinned nixpkgs; fallback:
        # systemd.tmpfiles.rules = [ "f /var/lib/systemd/linger/${user}" ];
        services.tailscale.extraSetFlags = [ "--ssh" ];   # verify on the pinned nixpkgs (§5h)
        systemd.tmpfiles.rules = [ "d /run/cakeos-remote-sleep 0700 root root -" ];

        security.polkit.enable = true;
        security.polkit.extraConfig = ''
            // cakeos remote mode (modules/cakeos/mainframe-remote.nix)
            polkit.addRule(function (action, subject) {
                if (subject.user != "${user}") return polkit.Result.NOT_HANDLED;
                if (action.id == "org.freedesktop.login1.suspend" ||
                    action.id == "org.freedesktop.login1.suspend-multiple-sessions")
                    return polkit.Result.YES;
                if (action.id == "org.freedesktop.systemd1.manage-units" &&
                    action.lookup("unit") == "cakeos-remote-watch.service" &&
                    (action.lookup("verb") == "start" || action.lookup("verb") == "stop"))
                    return polkit.Result.YES;
                return polkit.Result.NOT_HANDLED;
            });
        '';

        systemd.services.cakeos-remote-watch = {
            description = "cakeos remote mode: monitors off, back to normal on physical input";
            path = [ sd ];
            serviceConfig = { ExecStart = "${lib.getExe root} watch"; Restart = "on-failure"; RestartSec = 2; };
        };
        systemd.services.cakeos-remote-presleep = {
            wantedBy = [ "sleep.target" ]; before = [ "sleep.target" ];
            serviceConfig = { Type = "oneshot"; ExecStart = "${lib.getExe root} presleep"; };
        };
        systemd.services.cakeos-remote-resume = {
            wantedBy = [ "suspend.target" ]; after = [ "suspend.target" ];
            path = [ sd ];
            serviceConfig = { Type = "oneshot"; ExecStart = "${lib.getExe root} resume"; };
        };

        systemd.user.services.cakeos-remote-hold = userUnit {
            description = "cakeos remote mode: only the remote idle timer puts the PC to sleep";
            serviceConfig.ExecStart = "${sd}/bin/systemd-inhibit --what=sleep --mode=block --who=cakeos-remote '--why=remote mode decides when to sleep' ${pkgs.coreutils}/bin/sleep infinity";
        };
        systemd.user.services.cakeos-remote-idle = userUnit {
            serviceConfig = { Type = "oneshot"; ExecStart = "${lib.getExe tools} tick"; };
        };
        systemd.user.timers.cakeos-remote-idle = userUnit {
            timerConfig = { OnActiveSec = "1min"; OnUnitActiveSec = "1min"; AccuracySec = "5s"; };
        };
        systemd.user.services.cakeos-remote-end = userUnit {
            serviceConfig = { Type = "oneshot"; ExecStart = "${lib.getExe tools} end --reason input"; };
        };
    };
}
```

Linger side effect: the user manager starts at boot, even when the PC sits at the greeter. The Home Manager units here hang off `graphical-session.target` or are socket-activated (pipewire), so nothing visible changes. Check `systemctl --user list-units` at the greeter once.

### 5f. `cakeos-remote` (nushell core)

Wrap any external whose failure is expected in `| complete`. `error make` exits 1. Nothing exits 255, which the server retries.

```nu
#!/usr/bin/env nu
# cakeos-remote: remote mode for the Mainframe PC (wol/plan.md §5)
const SELF = "@self@"
def rt [] { $env.XDG_RUNTIME_DIR? | default $"/run/user/(^id -u | str trim)" }
def flag [] { $"(rt)/cakeos-remote" }          # the starship section reads this path
def sdir [] { $"(rt)/cakeos-remote.d" }
def now [] { date now | format date "%s" | into int }
def conf [] {
    let f = ($env.CAKEOS_MAINFRAME_CONF? | default "/etc/cakeos/mainframe")
    if not ($f | path exists) { return {} }
    open --raw $f | lines | parse "{key}={value}" | transpose -rd
}
def setup [] {
    let c = (conf)
    if ($c.remote? | default "false") != "true" { error make --unspanned { msg: "remote mode isn't set up on this machine" } }
    if (^id -un | str trim) != $c.remote_user { error make --unspanned { msg: $"remote mode belongs to ($c.remote_user)" } }
    $c
}
def login1 [method: string] {
    ^busctl --json=short call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager $method | from json | get data.0
}
def from-tailscaled [pid: int] {
    mut p = $pid
    for _ in 1..8 {
        if $p <= 1 { return false }
        let st = (try { open --raw $"/proc/($p)/status" | lines } catch { [] })
        if ($st | is-empty) { return false }
        if ($st | where ($it starts-with "Name:") | first | str replace "Name:" "" | str trim) == "tailscaled" { return true }
        $p = ($st | where ($it starts-with "PPid:") | first | str replace "PPid:" "" | str trim | into int)
    }
    false
}
# Tailscale SSH sessions of this user (class user, no seat, leader under tailscaled)
def remote-sessions [] {
    let uid = (^id -u | str trim | into int)
    login1 ListSessions | where {|s| $s.1 == $uid and $s.3 == "" }
    | each {|s| ^loginctl show-session $s.0 -p Id -p Class -p State -p TTY -p Leader | lines | parse "{key}={value}" | transpose -rd }
    | where {|p| $p.Class == "user" and $p.State != "closing" and (from-tailscaled ($p.Leader | into int)) }
}
def blocking-inhibitors [] {
    login1 ListInhibitors
    | each {|i| { what: $i.0, who: $i.1, why: $i.2, mode: $i.3, uid: $i.4, pid: $i.5 } }
    | where {|i| $i.mode == "block" and ("sleep" in ($i.what | split row ":")) and $i.who != "cakeos-remote" }
}
def populated [unit: string] {
    let cg = (^systemctl --user show $unit -p ControlGroup --value | str trim)
    if $cg == "" { return false }
    try { open --raw $"/sys/fs/cgroup($cg)/cgroup.events" | str contains "populated 1" } catch { false }
}
def live-keeps [] {
    ^systemctl --user list-units "keep-*.service" --all --plain --no-legend
    | lines | each {|l| $l | str trim | split row " " | first } | where {|u| $u != "" and (populated $u) }
}
def moonlight-connected [] {            # §8b.4: Sunshine captured a virtual output in the last 90 s
    (which cakeos-stream-active | is-not-empty) and ((^cakeos-stream-active | complete).exit_code == 0)
}
def activity [] {
    let s = (remote-sessions)
    let ttys = ($s | where TTY != "" | get TTY)
    {
        ttys: $ttys
        typed: ($ttys | each {|t| ^stat -c %X $"/dev/($t)" | into int } | append 0 | math max)
        reasons: ([]
            | append ($s | where TTY == "" | each {|x| $"ssh command, session ($x.Id)" })
            | append (blocking-inhibitors | each {|i| $"($i.who): ($i.why)" })
            | append (live-keeps | each {|u| $"keep: ($u)" })
            | append (if (moonlight-connected) { ["moonlight"] } else { [] }))
    }
}
def tell [ttys: list<string>, msg: string] {
    for t in $ttys { try { $"\r\n($msg)\r\n" | save --append --raw $"/dev/($t)" } }
}
def idle-decision [now: int, last: int, limit: int, warned: any] {
    let idle = $now - $last
    if $idle >= $limit and $warned != null and ($now - $warned) >= 50 { "return" } else if $idle >= ($limit - 60) and $warned == null { "warn" } else { "none" }
}
def cleanup [] {
    ^systemctl --user stop cakeos-remote-idle.timer cakeos-remote-hold.service sunshine.service | complete | ignore
    rm -f (flag) $"(sdir)/warned" $"(sdir)/last-activity"
}
def do-return [reason: string] {
    let s = (remote-sessions)
    touch $"(sdir)/slept-from-remote"
    tell ($s | where TTY != "" | get TTY) $"cakeos: going to sleep \(($reason))."
    ^systemctl --user stop cakeos-remote-idle.timer sunshine.service | complete | ignore
    rm -f (flag) $"(sdir)/warned"
    for x in $s { ^loginctl terminate-session $x.Id | complete | ignore }
    ^systemctl --user stop cakeos-remote-hold.service
    sleep 1sec
    let r = (^systemctl suspend | complete)
    if $r.exit_code != 0 { print -e $"suspend failed: ($r.stderr)"; rm -f $"(sdir)/slept-from-remote"; main start --by retry }
}

def main [] { main status }
def "main start" [--stream, --by: string = "ssh"] {
    setup | ignore
    mkdir (sdir)
    let prev = (try { open --raw (flag) | from json } catch { null })
    { since: ($prev.since? | default (now)), by: ($prev.by? | default $by), stream: (($prev.stream? | default false) or $stream) }
    | to json | save -f $"(flag).tmp"
    mv -f $"(flag).tmp" (flag)
    rm -f $"(sdir)/warned"
    ^systemctl --user start cakeos-remote-hold.service cakeos-remote-idle.timer
    ^systemctl --no-ask-password start --no-block cakeos-remote-watch.service
    if $stream {
        if (^systemctl --user cat sunshine.service | complete).exit_code == 0 { ^systemctl --user start sunshine.service } else { print -e "streaming isn't set up yet (plan §8)" }
    }
    print (if $prev == null { "remote mode on" } else { "already in remote mode; idle timer reset" })
}
def "main tick" [] {
    let c = (setup)
    if not ((flag) | path exists) { cleanup; return }
    let limit = ($c.remote_idle_minutes | into int) * 60
    let a = (activity)
    let t = (now)
    let prev = (try { open --raw $"(sdir)/last-activity" | into int } catch { 0 })
    let last = (if ($a.reasons | is-empty) { [$prev (^stat -c %Y (flag) | into int) $a.typed] | math max } else { $t })
    $last | into string | save -f $"(sdir)/last-activity"
    let warned = (try { open --raw $"(sdir)/warned" | into int } catch { null })
    match (idle-decision $t $last $limit $warned) {
        "warn" => { $t | into string | save -f $"(sdir)/warned"; tell $a.ttys "cakeos: idle; this PC goes to sleep in 60 s. Type anything, or use awake/keep." }
        "return" => { do-return "idle" }
        _ => { if ($t - $last) < ($limit - 60) { rm -f $"(sdir)/warned" } }
    }
}
def "main end" [--reason: string = "manual"] {
    setup | ignore; cleanup
    ^systemctl --no-ask-password stop --no-block cakeos-remote-watch.service | complete | ignore
    print $"remote mode off \(($reason))"
}
def "main return" [--force, --detached, --reason: string = "manual"] {
    setup | ignore
    if $detached { do-return $reason; return }
    if not ((flag) | path exists) and not $force { error make --unspanned { msg: "not in remote mode; use `cakeos-return --force`" } }
    let ids = (remote-sessions | get Id)
    let foreign = (blocking-inhibitors | where {|i|
        let cg = (try { open --raw $"/proc/($i.pid)/cgroup" } catch { "" })
        not ($ids | any {|id| $cg | str contains $"/session-($id).scope" }) })
    if ($foreign | is-not-empty) {
        $foreign | each {|i| print -e $"held awake by ($i.who): ($i.why) \(pid ($i.pid))" } | ignore
        error make --unspanned { msg: "stop those first" }
    }
    ^systemd-run --user --quiet --collect --unit=cakeos-remote-return $SELF return --detached --reason $reason
    print "Ending remote sessions; the PC goes to sleep."
}
def "main status" [--json] { ... }  # mode, since, by, idle/limit minutes, activity.reasons,
                                     # remote sessions (Id, TTY), watcher is-active (via complete)
```

### 5g. Root helper (python-evdev)

```python
"""cakeos-remote-root: the root half of remote mode (wol/plan.md §5)."""
import contextlib, glob, json, os, pwd, select, socket, subprocess, sys, time
import evdev
from evdev import ecodes as e

USER = os.environ.get("CAKEOS_REMOTE_USER", "@user@")
REMOTE = os.environ.get("CAKEOS_REMOTE_BIN", "@remote@")
COUNTERS = os.environ.get("CAKEOS_REMOTE_COUNTERS", "@counters@").split()
DETECT = os.environ.get("CAKEOS_REMOTE_DETECT", "@detect@") == "1"
SLEEPDIR, GRACE, MOTION = "/run/cakeos-remote-sleep", 5.0, 10
WHEELS = {e.REL_WHEEL, e.REL_HWHEEL, getattr(e, "REL_WHEEL_HI_RES", 11), getattr(e, "REL_HWHEEL_HI_RES", 12)}

def rt(): return f"/run/user/{pwd.getpwnam(USER).pw_uid}"
def flag(): return rt() + "/cakeos-remote"
def marker(): return rt() + "/cakeos-remote.d/slept-from-remote"
def log(m): print(m, file=sys.stderr, flush=True)
def out(*a): return subprocess.run(a, capture_output=True, text=True).stdout.strip()

def compositor_socket():
    """seat0's active session -> its hecate's socket (hecate-ipc lib.rs:580: hecate.<display>.<pid>.sock)."""
    sid = out("loginctl", "show-seat", "seat0", "-p", "ActiveSession", "--value")
    if not sid:
        return None
    uid = out("loginctl", "show-session", sid, "-p", "User", "--value")
    socks = glob.glob(f"/run/user/{uid}/hecate.*.sock")
    pid = lambda s: s.rsplit(".", 2)[-2]
    def ours(s):
        try:
            with open(f"/proc/{pid(s)}/cgroup") as f:
                return f"/session-{sid}.scope" in f.read()
        except OSError:
            return False
    live = [s for s in socks if ours(s)] or [s for s in socks if os.path.exists(f"/proc/{pid(s)}")]
    return max(live, key=os.path.getmtime, default=None)

def hecate(action, tries=10):
    """Same as `HECATE_SOCKET=<sock> hecate msg action power-off-outputs` (client.rs:247-252 turns - into _)."""
    for _ in range(tries):
        sock = compositor_socket()
        if sock:
            try:
                with socket.socket(socket.AF_UNIX) as s:
                    s.settimeout(2); s.connect(sock)
                    s.sendall((json.dumps({"action": {"action": action}}) + "\n").encode())
                    reply = json.loads(s.makefile().readline())
                if "error" not in reply:
                    log(f"{action} via {sock}"); return True
                log(f"{action}: {reply['error']}")
            except (OSError, ValueError) as err:
                log(f"{action}: {err}")
        time.sleep(1)
    return False

def physical(path):
    # Exactly /devices/virtual/input/ (uinput: Sunshine, ydotool). uhid BLE keyboards live under
    # /devices/virtual/misc/uhid/ and are physical [F10].
    return "/devices/virtual/input/" not in os.path.realpath(f"/sys/class/input/{os.path.basename(path)}")

class Motion:
    def __init__(self): self.sum, self.t = 0, 0.0
    def add(self, v, now):
        if now - self.t > 1: self.sum = 0
        self.t = now; self.sum += abs(v)
        return self.sum >= MOTION

def is_activity(ev, motion, now):
    if ev.type == e.EV_KEY: return ev.value == 1          # presses only: no releases, no repeats
    if ev.type == e.EV_REL:
        if ev.code in (e.REL_X, e.REL_Y): return motion.add(ev.value, now)
        return ev.code in WHEELS and ev.value != 0
    return False                                           # EV_ABS (stick drift), EV_SW, EV_MSC ignored

def end_remote():
    with contextlib.suppress(FileNotFoundError): os.unlink(flag())
    hecate("power_on_outputs", tries=1)
    subprocess.run(["systemctl", "--user", f"--machine={USER}@", "start", "--no-block", "cakeos-remote-end.service"])

def watch():
    mono = time.monotonic
    gap = lambda: time.clock_gettime(time.CLOCK_BOOTTIME) - mono()
    grace, slept, seen, devs, scanned, motion = mono() + GRACE, gap(), None, {}, 0.0, Motion()
    while True:
        try: mtime = os.stat(flag()).st_mtime
        except FileNotFoundError: log("flag gone"); return 0
        if mtime != seen: seen = mtime; hecate("power_off_outputs")       # start, and every later `start`
        if gap() - slept > 1: slept = gap(); grace = mono() + GRACE; log("resumed: ignoring input 5 s")
        if mono() - scanned > 2:                                          # hotplug and re-enumeration after resume
            scanned = mono()
            for p in glob.glob("/dev/input/event*"):
                if p not in devs and physical(p):
                    with contextlib.suppress(OSError): devs[p] = evdev.InputDevice(p)
        ready, _, _ = select.select(list(devs.values()), [], [], 1.0)
        now = mono()
        for d in ready:
            try: evs = list(d.read())
            except BlockingIOError: continue
            except OSError: devs.pop(d.path, None); d.close(); continue
            if now >= grace and any(is_activity(x, motion, now) for x in evs):
                log(f"physical input from {d.name} ({d.path}): back to normal"); end_remote(); return 0

def counters():
    res = {}
    for pat in COUNTERS:
        for p in glob.glob(pat):
            with contextlib.suppress(OSError, ValueError), open(p) as f: res[p] = int(f.read())
    return res

def decide(before, after, detect, remote, slept_remote):
    nic = detect and before is not None and any(v > before.get(k, v) for k, v in after.items())
    if nic: return "start"
    if not detect: return "touch" if remote else "none"
    if remote: return "end"
    return "lights" if slept_remote else "none"

def resume():
    try: before = json.load(open(f"{SLEEPDIR}/counters.json"))
    except (OSError, ValueError): before = None
    after, slept = counters(), os.path.exists(marker())
    with contextlib.suppress(FileNotFoundError): os.unlink(marker())
    what = decide(before, after, DETECT, os.path.exists(flag()), slept)
    log(f"resume: {what} counters {before} -> {after}")
    if what == "start":
        subprocess.run(["systemd-run", "--user", f"--machine={USER}@", "--quiet", "--collect", "--wait",
                        "--unit=cakeos-remote-nic-start", REMOTE, "start", "--by", "nic"])
    elif what == "touch": os.utime(flag())
    elif what == "end": end_remote()
    elif what == "lights": hecate("power_on_outputs")

# main(): argv[1] in watch | presleep (write counters() to SLEEPDIR/counters.json) | resume
#         | outputs on|off | devices (list each event node, its sysfs path and physical/virtual)
```

Root is needed for the outputs because hecate's socket is `0600` for its owner (`crates/hecate/src/ipc/server.rs:60`), and at the greeter the owner is `greeter` (hecate-greetd `nix/nixos-module.nix:248`). Also, `hecate msg` only reads `$HECATE_SOCKET` (`crates/hecate/src/ipc/client.rs:214-217`), which an SSH shell never has **[F3]**. hecate does no peer-credential check, so root's request works. `power_off_outputs` sets `wake_outputs_on_input` (`crates/hecate/src/actions.rs:37-41`), and any input then lights the outputs again (`crates/hecate/src/input/mod.rs:49-57`).

### 5h. Tailscale SSH

Add `services.tailscale.extraSetFlags = [ "--ssh" ]` in this module. The list merges with the unconditional `modules/system/apps/tailscale.nix`. Verify the option on the pinned nixpkgs. If it's missing, use a oneshot `after = [ "tailscaled.service" ]` that runs `tailscale set --ssh`. The setting already persists from David's manual `tailscale up --ssh`.

`system.nix:45` opens TCP 22 although OpenSSH is off. That is harmless (Tailscale SSH doesn't use the host firewall), and dropping it is out of scope **[F14]**.

### 5i. Edge cases and failure modes

- **Detection off or broken:** every wake is treated as normal (#13). `wake-mainframe` still enters remote mode explicitly.
- **Bad counter source:** if the counter rises on other wakes too, a key-press wake would enter remote mode. The first key press after the 5 s grace ends it again. Harmless, but §12 should catch it.
- **ydotool or uinput input during remote mode:** the watcher ignores it, but hecate lights the monitors until §8a.9 lands. Remote mode stays on and the monitors stay lit until the next sleep.
- **Sunshine's emulated DualSense:** inputtino builds it on uhid, so it looks physical and would end remote mode. §8b.2 sets `gamepad = "x360"` (uinput pads), which keeps both the watcher and hecate's rule (§8a.9) correct **[F10]**.
- **Greeter restart during remote mode:** greetd respawns a crashed greeter, and the new compositor starts with its outputs on. Nothing re-asserts outputs-off. Known gap.
- **Unlocked desk:** with `autoLogin`, a reboot followed by remote mode leaves an unlocked desktop behind dark monitors, as today. Locking on `start` is optional later work.
- **Path rule for the watcher:** `physical()` must check exactly `/devices/virtual/input/`, not `/devices/virtual/`.
- **Watcher crash:** `Restart=on-failure`. Removing the flag by hand is always safe.
- **Exit codes:** `cakeos-remote start` exits 0 when already in remote mode and 1 on setup errors, never 255. The server should call `/run/current-system/sw/bin/cakeos-remote` if Tailscale SSH's non-interactive PATH turns out not to include `/run/current-system/sw/bin` **[F15]**.

### 5j. Tests

**Cloud session** (no KVM here, and nixpkgs can't be fetched; run these wherever the flake inputs can be):
1. Build a temp `gen/cakeos.nix` from `gen-presets/hecate.nix` plus `cakeos.mainframe.enable = true` (`build-vm.sh` style). Then `nix eval` `config.systemd.services.cakeos-remote-watch.serviceConfig.ExecStart`, `config.users.users.cakeos.linger`, `config.environment.etc."cakeos/mainframe".text` and the polkit text.
2. `nix build` `config.systemd.units."cakeos-remote-watch.service".unit` (this pulls the Python helper and runs flake8) and `config.systemd.user.units."cakeos-remote-idle.service".unit` (this pulls the nushell package).
3. Run `python3 -I -m unittest modules/cakeos/remote/test_root.py`. Put a stub `evdev` into `sys.modules` and point the `CAKEOS_REMOTE_*` env vars at a temp dir. Cover:
   - `decide()` over its full truth table;
   - `is_activity`: press, release, repeat, motion under and over the threshold, wheel, EV_ABS;
   - `physical()` with fake `/sys/class/input` symlinks, uinput vs uhid vs PCI;
   - socket choice by name, pid and cgroup;
   - a `socketserver.UnixStreamServer` fake that asserts the JSON line `{"action":{"action":"power_off_outputs"}}`.
4. Nushell: `nu -c 'nu-check --debug <file>'` for all three scripts. Then run `cakeos-remote tick|start|return` with `PATH` = `fakes/` (shell stubs for `busctl`, `loginctl`, `systemctl`, `systemd-run`, `stat` that print fixtures and log their argv), a temp `XDG_RUNTIME_DIR` and `CAKEOS_MAINFRAME_CONF`. Assert:
   - warn, then return;
   - `start` twice exits 0;
   - `return` refuses without the flag;
   - the stop, terminate and suspend calls go out in order.

**On the PC** (step by step):
1. Switch. Check `loginctl show-user majo -p Linger` is `yes` and `systemctl is-active cakeos-remote-watch` is `inactive`.
2. Over Tailscale SSH, run `loginctl show-session $XDG_SESSION_ID`, then walk `ps -o pid,ppid,comm` from the Leader up to `tailscaled`. While `ssh universe sleep 30` runs, check whether a no-TTY session appears **[F7]**.
3. `cakeos-remote start`: monitors go dark within about 2 s. `cakeos-remote status`; `journalctl -u cakeos-remote-watch`.
4. Run `cakeos-remote start` again and check `echo $LAST_EXIT_CODE` is 0.
5. At the desk, nudge the mouse by a pixel: still remote. Press a key: monitors on, status normal, SSH session still open, idle timer and hold inactive.
6. Rebuild with `idleMinutes = 3`. `start` and stay quiet: the warning arrives at 2 min, sleep at 3 min, and the SSH session is closed.
7. `awake sleep 600`: no sleep while it runs. Ctrl-C, and it sleeps 3 min later.
8. `keep sleep 900`, then log out of SSH: the PC stays up until it's done, plus 3 min. Try `keep`, `keep log sleep` and `keep stop sleep`.
9. `cakeos-return` at the desk refuses. Over SSH it ends the sessions and sleeps.
10. Run `wake-mainframe` from the server: the resume journal says `start` (once detection is on) and the monitors go off. Wake with the keyboard: it says `lights` and the monitors come on with the first key.
11. Log out, then put the PC to sleep at the greeter and WoL it: the greeter's monitors go off. Type the password: remote mode ends and the login works.
12. Set the shell's idle-suspend to 2 min, `start`, and wait: the journal shows the shell's suspend inhibited.
13. `ydotool mousemove 50 50` in remote mode: remote mode stays on (the monitors may light; see 5i).
14. `cakeos-remote start --stream` before PR 4: warns and exits 0.
15. Reboot while in remote mode: comes back in normal mode.

### 5k. Corrections to v2 (flags)

- **F1. "Normal: the PC never sleeps by itself" is wrong.** The shell suspends after 3 h idle by default (`shell/end4-pC/modules/common/Config.qml:195`, `HecateIdle.qml:45-50`). In remote mode its idle clock never sees input, so it would suspend in the middle of remote work. Fix: the hold inhibitor, which the activity rule excludes.
- **F2. The flag in `/run/user/<uid>` vanishes when the user manager stops.** Without linger, at the greeter, the last SSH logout would remove the flag and the timer and kill `keep` jobs, leaving the PC awake forever with dark monitors. Fix: linger. The path stays, as the starship section needs.
- **F3. "Runs as the greeter user" can't work from majo.** The socket is 0600 and `hecate msg` needs `$HECATE_SOCKET`. Root does it.
- **F4. `cakeos-return` would kill itself** when it terminates its own SSH session. It must detach into the user manager first.
- **F5. "Input watcher: nothing else" is incomplete.** The idle timer and the hold must stop too; the user end unit does that.
- **F6. A second wake would go straight back to sleep.** Typing atimes from before the sleep make idle look huge. Fix: reset the baseline on wake and on `start`.
- **F7. SSH sessions without a pty** (scp, rsync, `ssh host cmd`) have no atime to read. Proposed: they count as active while they exist. Also measure whether Tailscale makes logind sessions for them at all.
- **F8. "class user, no seat, pts" also matches desk-side `run0` or `machinectl shell`.** Added the `tailscaled` ancestry check.
- **F9. The inhibitor rule must skip the hold.** A foreign blocker makes `cakeos-return` refuse; `--force` doesn't override it, because that would need `suspend-ignore-inhibit`.
- **F10. The virtual-device rule must be exactly `/devices/virtual/input/`.** uhid devices sit elsewhere. Sunshine's uhid DualSense will look physical; §8 must handle it.
- **F11. File placement:** `cakeos-remote` lives in `modules/cakeos/remote/`, not `scripts/`. All four commands are also in systemPackages.
- **F12. New:** after a remote sleep, a key-press wake left the monitors dark until a second input. The resume hook now turns them on.
- **F13. The wake may be counted on the root port, not `enp9s0`.** §12 should test all of `/sys/class/wakeup`.
- **F14.** TCP 22 open in `system.nix:45` without OpenSSH. Harmless.
- **F15.** The server's non-interactive SSH PATH. Verify, or call the absolute path.
- **F16. Polkit needs more than v2 says:** besides suspend (and `suspend-multiple-sessions`), majo needs `manage-units` for `cakeos-remote-watch.service` only.
- **F17.** Linger starts majo's user manager at boot. Check that nothing visible starts at the greeter.
- **F18.** In normal mode, `keep` doesn't block the desktop's idle-suspend.
- **To verify on the pinned nixpkgs** (none could be checked here): `users.users.<n>.linger`, `services.tailscale.extraSetFlags`, `writers.writePython3Bin` `flakeIgnore`, `python3Packages.evdev`; nushell's `def --wrapped main` alongside `main <sub>` dispatch, and its behaviour on a nonzero external exit (if it aborts, wrap the `awake` call in `try` and exit with `$env.LAST_EXIT_CODE`); `systemctl --user --machine=<u>@`.

### 5l. Files to read first
- /home/user/cakeos/modules/cakeos/mainframe.nix (gate; `environment.etc` at :100)
- /home/user/cakeos/system.nix (module imports :3-8; port 22 at :45)
- /home/user/cakeos/modules/home/apps/essentials.nix (`scripts/` link at :37-38)
- /home/user/cakeos/flake.nix (runCommand/makeWrapper pattern at :145-165)
- /home/user/hecate/crates/hecate/src/ipc/server.rs, /home/user/hecate/crates/hecate-ipc/src/lib.rs:580, /home/user/hecate/crates/hecate/src/actions.rs:37-45, /home/user/hecate/crates/hecate/src/input/mod.rs:49-57, /home/user/hecate/shell/end4-pC/modules/ii/idle/HecateIdle.qml

## 6. `awake` and `keep`

```nu
#!/usr/bin/env nu
# awake <command> [args...]: the PC doesn't sleep while it runs (wol/plan.md §6)
def --wrapped main [...cmd: string] {
    if ($cmd | is-empty) { print -e "usage: awake <command> [args...]"; exit 2 }
    ^systemd-inhibit --what=sleep --mode=block --who=awake $"--why=($cmd | str join ' ')" -- ...$cmd
    exit $env.LAST_EXIT_CODE
}
```

```nu
#!/usr/bin/env nu
# keep <command> [args...]: run it as a user unit outside this login; it counts as activity
# keep | keep list   jobs        keep log <name>   follow one        keep stop <name> [--all] | --finished
def units [] { ^systemctl --user list-units "keep-*.service" --all --plain --no-legend | lines | each {|l| $l | str trim | split row " " | first } | where $it != "" | sort }
def info [u: string] {
    let p = (^systemctl --user show $u -p Description -p ActiveEnterTimestamp -p ControlGroup | lines | parse "{key}={value}" | transpose -rd)
    let run = (try { open --raw $"/sys/fs/cgroup($p.ControlGroup)/cgroup.events" | str contains "populated 1" } catch { false })
    { name: ($u | str replace -r '\.service$' ''), state: (if $run { "running" } else { "finished" }), since: $p.ActiveEnterTimestamp, command: ($p.Description | str replace "keep: " "") }
}
def matches [name: string] { let n = ($name | str replace -r '^keep-' '' | str replace -r '\.service$' ''); units | where {|u| $u | str starts-with $"keep-($n)" } }
def "main list" [] { units | each {|u| info $u } }
def "main log" [name: string] {
    let m = (matches $name); if ($m | is-empty) { error make --unspanned { msg: $"no keep job ($name)" } }
    ^journalctl --user -u ($m | last) -f -n 200 -o cat
}
def "main stop" [name?: string, --all, --finished] {
    let m = (if $finished { units | where {|u| (info $u).state == "finished" } } else { matches ($name | default "") })
    if ($m | length) > 1 and not ($all or $finished) { $m | each {|u| print -e $u } | ignore; error make --unspanned { msg: "several match; name one or add --all" } }
    for u in $m { ^systemctl --user stop $u }
}
def --wrapped main [...cmd: string] {
    if ($cmd | is-empty) { return (main list) }
    let base = ($cmd.0 | path basename | str replace -ra '[^A-Za-z0-9_]' '_' | str substring 0..23)
    let unit = $"keep-($base)-(date now | format date '%Y%m%d-%H%M%S')"
    (^systemd-run --user --quiet --collect --remain-after-exit --same-dir
        $"--setenv=PATH=($env.PATH | str join (char esep))" $"--setenv=LANG=($env.LANG? | default 'C.UTF-8')"
        $"--unit=($unit)" $"--description=keep: ($cmd | str join ' ')" -- ...$cmd)
    print $"($unit): `keep log ($base)` follows it, `keep stop ($base)` ends it"
}
```

How they behave:
- `--remain-after-exit` keeps a zellij that forks into the background alive after its client exits. "Running" means the cgroup is populated, exactly the §5b test.
- A job whose processes have all exited shows as `finished` until `keep stop --finished` clears it.
- `list`, `log` and `stop` are reserved names. To run a program called `log`, use `keep env log …`.
- `awake` needs no polkit, since `inhibit-block-sleep` is allowed for anyone by default. Verify with `awake true` over SSH.
- In normal mode `keep` doesn't block the desktop shell's 3 h idle-suspend; only `awake` does **[F18]**.

## 7. zellij, and haiiro for zellij and starship

zellij replaces tmux (David, 2026-11-30); neither is installed today, so this is purely additive. It's
enabled on every desktop. The haiiro theme and prompt only apply when the desktop is hecate.

How zellij behaves in remote mode:

| You run | Survives `cakeos-return` | Keeps the PC awake |
| --- | --- | --- |
| `zellij attach -c main` | no | while you type |
| `awake zellij attach -c main` | no | while attached |
| `keep zellij attach --create-background main`, then `zellij attach main` | yes | until you quit that session |

kitty at the desk can attach to the same session, and the other way round.

Anything marked **verify** couldn't be checked without the pinned zellij, starship or Home Manager.

### 7.1 Files

**hecate (PR 1, templates only):**
- `nix/haiiro/zellij/haiiro.kdl` (new): two themes, `haiiro` (0.42+ component format) and
  `haiiro-legacy` (palette format).
- `nix/haiiro/starship/starship.nix` (new): a plain attrset with no arguments, imported like
  `zen/prefs.nix`.
- `nix/haiiro/README.md`, after the `vesktop/` paragraph:
  > `zellij/` holds the zellij themes, which the module does not install: `haiiro.kdl` defines
  > `haiiro` (the 0.42+ component theme) and `haiiro-legacy` (the palette theme) for
  > `~/.config/zellij/themes/`. `starship/` holds `starship.nix`, an attrset for
  > `programs.starship.settings`. The consumer wires them (see `docs/nix.md`). They use literal Rosé
  > Pine hex colours, so the terminal must support truecolor.
- `docs/nix.md`: a "zellij and starship (not installed by the module)" bullet after Vesktop
  (around `docs/nix.md:194-207`), with the wiring snippet from 7.3.
- `CHANGELOG.md`: one Unreleased bullet.

hecate's Home Manager module doesn't install these: `shell.theming.apps` covers only kitty, foot,
GTK, Qt and fontconfig (`nix/hm-module.nix:417-426`). zellij and starship follow the
consumer-wired Zen/Vesktop/Cider pattern.

**cakeos (PR 2):**
- `modules/home/apps/cli.nix`: `programs.zellij`, enable only (7.2).
- `modules/desktops/hecate/theme/zellij.nix` and `starship.nix` (new).
- `modules/desktops/hecate/theme/default.nix`: add both to `imports` (`default.nix:19-24`) and
  name them in the header comment (`default.nix:12-18`).
- `CLAUDE.md`, in the hecate paragraph after the Zen sentence:
  > Zellij (themes `haiiro` / `haiiro-legacy` plus `simplified_ui`, square frames) and starship (the
  > haiiro prompt line) get hecate's `nix/haiiro/{zellij,starship}/` templates through
  > `hecate/theme/{zellij,starship}.nix`, each behind `builtins.pathExists` so a hecate without them
  > still evaluates; other desktops keep stock zellij and starship (`programs.starship` itself is
  > enabled in `modules/home/shell/nushell.nix`).

**Order:** PR 2 can merge first; the guards keep stock zellij and starship. The theme only appears
once hecate PR 1 merges **and the cakeos `hecate` input is bumped** (the flake-update workflow does
this; until then it's a no-op).

### 7.2 zellij

`modules/home/apps/cli.nix`, inside `programs = { ... }` (starts at `cli.nix:36`):

```nix
    zellij = {
        enable = true;
        # No auto-start: remote mode attaches by hand. Nushell has no
        # integration option, so this only silences the shells that do.
        enableBashIntegration = false;
        enableZshIntegration = false;
        enableFishIntegration = false;
    };
```

**verify** the three integration options exist on the pinned Home Manager; drop any that don't.
No `settings` here, so other desktops get stock zellij.

`nix/haiiro/zellij/haiiro.kdl` (Rosé Pine: base #191724, overlay #26233a, muted #6e6a86, subtle
#908caa, text #e0def4, love #eb6f92, gold #f6c177, rose #ebbcba, pine #31748f, foam #9ccfd8, iris
#c4a7e7, highlight_med #403d52; mapped like `kitty.conf` / `foot.ini`):

```kdl
// haiiro for zellij: Rosé Pine (main), mapped like kitty.conf / foot.ini.
// `haiiro` is the 0.42+ component format (selected frame foam, the rest muted);
// `haiiro-legacy` is the palette format for older zellij.
themes {
    haiiro-legacy {
        fg "#e0def4"
        bg "#191724"
        black "#26233a"
        red "#eb6f92"
        green "#31748f"
        yellow "#f6c177"
        blue "#9ccfd8"
        magenta "#c4a7e7"
        cyan "#ebbcba"
        white "#e0def4"
        orange "#f6c177"
    }
    haiiro {
        text_unselected { base "#e0def4"; background "#191724"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#31748f"; emphasis_3 "#c4a7e7"; }
        text_selected   { base "#e0def4"; background "#26233a"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#31748f"; emphasis_3 "#c4a7e7"; }
        ribbon_unselected { base "#6e6a86"; background "#191724"; emphasis_0 "#eb6f92"; emphasis_1 "#e0def4"; emphasis_2 "#c4a7e7"; emphasis_3 "#9ccfd8"; }
        ribbon_selected   { base "#e0def4"; background "#26233a"; emphasis_0 "#eb6f92"; emphasis_1 "#f6c177"; emphasis_2 "#c4a7e7"; emphasis_3 "#9ccfd8"; }
        table_title           { base "#9ccfd8"; background "#191724"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#31748f"; emphasis_3 "#c4a7e7"; }
        table_cell_unselected { base "#e0def4"; background "#191724"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#31748f"; emphasis_3 "#c4a7e7"; }
        table_cell_selected   { base "#e0def4"; background "#26233a"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#31748f"; emphasis_3 "#c4a7e7"; }
        list_unselected { base "#e0def4"; background "#191724"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#31748f"; emphasis_3 "#c4a7e7"; }
        list_selected   { base "#e0def4"; background "#26233a"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#31748f"; emphasis_3 "#c4a7e7"; }
        frame_selected    { base "#9ccfd8"; background "#191724"; emphasis_0 "#f6c177"; emphasis_1 "#9ccfd8"; emphasis_2 "#c4a7e7"; emphasis_3 "#eb6f92"; }
        frame_highlight   { base "#f6c177"; background "#191724"; emphasis_0 "#f6c177"; emphasis_1 "#f6c177"; emphasis_2 "#f6c177"; emphasis_3 "#f6c177"; }
        frame_unselected  { base "#403d52"; background "#191724"; emphasis_0 "#6e6a86"; emphasis_1 "#6e6a86"; emphasis_2 "#6e6a86"; emphasis_3 "#6e6a86"; }
        exit_code_success { base "#31748f"; background "#191724"; emphasis_0 "#31748f"; emphasis_1 "#31748f"; emphasis_2 "#31748f"; emphasis_3 "#31748f"; }
        exit_code_error   { base "#eb6f92"; background "#191724"; emphasis_0 "#eb6f92"; emphasis_1 "#eb6f92"; emphasis_2 "#eb6f92"; emphasis_3 "#eb6f92"; }
        multiplayer_user_colors {
            player_1 "#eb6f92"; player_2 "#9ccfd8"; player_3 "#f6c177"; player_4 "#c4a7e7"; player_5 "#31748f"
            player_6 "#ebbcba"; player_7 "#e0def4"; player_8 "#908caa"; player_9 "#6e6a86"; player_10 "#403d52"
        }
    }
}
```

**verify** against the pinned zellij: hex strings in the component format (else `r g b` triples,
e.g. `156 207 216`); `;`-separated nodes on one line (else one per line); two themes in one file
(else two files).

`modules/desktops/hecate/theme/zellij.nix`:

```nix
{ lib, pkgs, osConfig, inputs, ... }:

# zellij in haiiro: hecate's fixed theme file, simplified UI (the powerline
# arrows are not in IBM VGA or Unifont) and square pane frames.
let
    theme = "${inputs.hecate}/nix/haiiro/zellij/haiiro.kdl";
    # 0.42 changed the theme format; haiiro.kdl carries both.
    name = if lib.versionAtLeast pkgs.zellij.version "0.42" then "haiiro" else "haiiro-legacy";
in
{
    # The guard lets cakeos merge before the hecate input has the template.
    config = lib.mkIf (osConfig.cakeos.desktop == "hecate" && builtins.pathExists theme) {
        xdg.configFile."zellij/themes/haiiro.kdl".source = theme;
        programs.zellij.settings = {
            theme = name;
            simplified_ui = true;
            show_startup_tips = false;
            show_release_notes = false;
            ui.pane_frames.rounded_corners = false;
        };
    };
}
```

**verify:**
- `show_startup_tips` (0.40+) and `show_release_notes` (0.41+) exist. Drop them otherwise, because
  an unknown key can stop zellij from starting.
- Home Manager renders `ui.pane_frames` as nested KDL.
- `xdg.configFile` is used rather than `programs.zellij.themes`, because it has fewer unknowns.

### 7.3 starship

The haiiro prompt line is `@ ~/path » `: `@` in love, the path in foam, `»` in rose (love after a
failure). The only in-repo reference is the installer's PS1 (`systems/installer/theme.nix:84-87`).
Segment order: `@ [host ]path [branch] [changes] [nix] [duration] » `.

`nix/haiiro/starship/starship.nix` (literal hex, ASCII symbols; `»` is CP437 0xAF, so IBM VGA has it):

```nix
# haiiro's prompt line, `@ ~/path » `: `@` love, path foam, `»` rose (love after a failure).
{
    add_newline = false;
    format = builtins.concatStringsSep "" [
        "[@](fg:#eb6f92) "
        "$hostname"
        "\${custom.remote_host}"
        "$directory"
        "$git_branch"
        "$git_status"
        "$nix_shell"
        "$cmd_duration"
        "$character"
    ];

    directory = {
        format = "[$path]($style)[$read_only]($read_only_style) ";
        style = "fg:#9ccfd8";
        read_only = " ro";
        read_only_style = "fg:#eb6f92";
        truncation_length = 3;
        truncate_to_repo = false;
        home_symbol = "~";
    };

    git_branch = {
        symbol = "";
        format = "[$branch]($style) ";
        style = "fg:#c4a7e7";
    };
    git_status = {
        format = "[($all_status$ahead_behind )]($style)";
        style = "fg:#f6c177";
        conflicted = "!";
        modified = "*";
        staged = "+";
        untracked = "?";
        deleted = "x";
        renamed = ">";
        stashed = "$";
        ahead = "^$count";
        behind = "v$count";
        diverged = "^$ahead_count v$behind_count";
    };

    nix_shell = {
        format = "[nix]($style) ";
        style = "fg:#6e6a86";
        heuristic = false;
    };
    cmd_duration = {
        min_time = 2000;
        format = "[$duration]($style) ";
        style = "fg:#6e6a86";
    };

    character = {
        success_symbol = "[» ](fg:#ebbcba)";
        error_symbol = "[» ](fg:#eb6f92)";
        vimcmd_symbol = "[« ](fg:#ebbcba)";
    };

    # Over SSH only, in muted. ssh_only reads SSH_CONNECTION / SSH_CLIENT / SSH_TTY.
    hostname = {
        ssh_only = true;
        ssh_symbol = "";
        format = "[$hostname]($style) ";
        style = "fg:#6e6a86";
    };

    # Fallback if Tailscale SSH sets none of those (a §12 check): remote mode's
    # flag file (§5), shown only when ssh_only above stayed quiet.
    custom.remote_host = {
        when = ''test -e "$XDG_RUNTIME_DIR/cakeos-remote" && test -z "$SSH_CONNECTION$SSH_CLIENT$SSH_TTY"'';
        command = "uname -n";
        format = "[$output]($style) ";
        style = "fg:#6e6a86";
    };
}
```

- The fallback uses the remote-mode **flag file**, not an environment variable. v2 named
  `$CAKEOS_REMOTE`, which nothing defines and which existing shells couldn't see anyway. If the §12
  check shows Tailscale SSH sets `SSH_CONNECTION`, delete `custom.remote_host` in a follow-up.
- **verify** `nix_shell.heuristic`, the `git_status` variable names, and the `${custom.remote_host}`
  placeholder on the pinned starship.

`modules/desktops/hecate/theme/starship.nix`:

```nix
{ lib, osConfig, inputs, ... }:

# starship in haiiro: hecate's prompt-line settings. `programs.starship` itself
# (enable + nushell integration) is in modules/home/shell/nushell.nix; this only
# adds `settings`, so the two do not fight.
let
    settings = "${inputs.hecate}/nix/haiiro/starship/starship.nix";
in
{
    config = lib.mkIf (osConfig.cakeos.desktop == "hecate" && builtins.pathExists settings) {
        programs.starship.settings = import settings;
    };
}
```

### 7.4 Other desktops and merging

- Both modules are behind `mkIf (osConfig.cakeos.desktop == "hecate" && pathExists …)`, like
  `zen.nix:14`. On GNOME and Plasma nothing is written: stock zellij (from `cli.nix`) and stock
  starship (from `nushell.nix:4-7`).
- `nushell.nix` sets no `starship.settings`, so there's no priority conflict. Don't wrap the
  attrset in `mkDefault`: one plain definition elsewhere would then drop all of it.
- **Truecolor:** literal hex needs a truecolor terminal. kitty and foot are fine. macOS Terminal.app
  isn't, so from the Mac use kitty or iTerm. The Linux VT downsamples, which is acceptable.

### 7.5 Validation

In a cloud session (with `--override-input hecate path:/home/user/hecate` once PR 1's files exist;
without it the guards make everything absent, which is the expected pre-bump state):
1. **hecate preset:** evaluate `home-manager.users.<user>.xdg.configFile."zellij/themes/haiiro.kdl".source`
   and `programs.starship.settings.format`. The zellij config text must contain `theme "haiiro"`,
   `simplified_ui true` and `rounded_corners false`.
2. **gnome or plasma preset:** `programs.zellij.enable` is true, `programs.zellij.settings` and
   `programs.starship.settings` are `{}`, and there's no theme file.
3. **Templates:** build the generated files. Check the zellij config with
   `zellij --config-dir <dir> setup --check`. Render the prompt with `STARSHIP_CONFIG=… starship prompt`,
   once plain and once with `SSH_CONNECTION="1 2 3 4"`.
4. **Visual:** `HECATE_SRC=/home/user/hecate ./build-vm.sh hecate`. In kitty: zellij with a few panes
   (selected frame foam, the rest muted, no powerline arrows, square corners), and `starship prompt`
   in a git repo. Compare against the design system's prompt-line component and the installer PS1.
5. **Real PC (§12):** `echo $SSH_CONNECTION` over Tailscale SSH, and the prompt from the Mac in kitty
   or iTerm.

## 8. Streaming: on-demand Sunshine (hecate + cakeos)

Code references are against the local checkouts: hecate `62d5fcd` and cakeos main. Anything marked *(unverified)* comes from memory of Smithay, Sunshine or nixpkgs, because their sources weren't available offline. Each one has a check listed in 8d or 8e.

**Read first: three findings change v2's §8** (details in 8e):
1. **Sunshine's `capture = "wlr"` may need a protocol hecate doesn't have.** For years Sunshine's Wayland grabber bound `zwlr_export_dmabuf_manager_v1`. hecate lists wlr-export-dmabuf as "Not planned" (`docs/protocols.md:93`) and implements only wlr-screencopy and ext-image-copy-capture. This has to be checked against the pinned Sunshine **before PR 3 starts**, because it decides whether hecate needs an extra protocol and a GBM render target.
2. **"Removing it moves them back (the unplug path)" doesn't hold.** David's config uses the default `global` workspace scope (`config/mod.rs:561-567,596`). cakeos's `hecate/home.nix` sets no `workspaces`. In `global` scope the unplug path (`Wm::remove_output`, `wm/mod.rs:201-250`) moves nothing: windows stay at their coordinates. In `per_output` scope it's lossy: every window lands on the first output's active workspace at +40,+40 (`wm/mod.rs:218-247`). hecate has to record where each window was and put it back exactly. The unplug path stays as the last safety net.
3. **Sunshine's `output_name` for wlr is probably an index into its monitor list, not a name** *(unverified)*. "`output_name` = the virtual output" needs a number, or a wrapper that works it out (8b.2).

### 8a. hecate: virtual outputs (PR 3)

**Why a virtual output is needed** (stated so nobody simplifies it away). hecate's screencopy `copy` renders the scene into the client's buffer whenever a client asks, even for a powered-off output (`render/screencopy.rs:28-41,93-116`). So grabbing frames isn't the problem. The problem is that a powered-off output never redraws (`tty.rs:910`). Frame callbacks (`state.rs:667`), fifo barriers (`handlers/sync.rs:241`) and commit-timing (`sync.rs:234`) only advance on a redraw. Games on a dark output would get the 1 s fallback callbacks (`state.rs:710-719`) and run at about 1 fps. A virtual output brings a clock at the client's rate and a mode at the client's size.

#### 8a.1 Shape: shared by both backends, routed from tty

The tty backend (`backend/tty.rs`) has one `GlesRenderer` on the primary GPU (`tty.rs:220`). That renderer is built from an `EGLDisplay` over the device's `GbmDevice` (`tty.rs:475-494`). Real outputs get `DrmOutput`s with a `GbmAllocator` using `RENDERING | SCANOUT` (`tty.rs:508`). A virtual output needs neither a CRTC nor a `DrmOutput`, so most of the feature can live outside the backends:

- **New `crates/hecate/src/virtual_output.rs`**, with the registry on `Hecate` (`hecate.virtual_outputs`). Add/remove, the frame clock, the per-tick bookkeeping, takeover and restore all live here. None of it depends on the backend, so the headless test harness exercises the same code the PC runs.
- **Backend changes** (`backend/mod.rs`):
  - `render` (`:159`): if the output carries the `VirtualOutput` marker, call `virtual_output::render` through `with_renderer` (`:310-319`). On tty, first require `session.is_active()`, the same rule as `tty.rs:910`.
  - `waits_for_vblank()` (`:167-170`) becomes `waits_for_vblank(&Output)`: tty returns true; headless returns true for virtual outputs; winit returns false. `Hecate::redraw` (`state.rs:648,660`) passes the output.
  - `set_output_powered` (`:200-215`) returns early for virtual outputs. Without that, `power-off-outputs` (`:192-197`, `actions.rs:37-41`) and wlr-output-power (`protocols/output_power.rs:130-146`) would blank the stream, for example when the shell's idle handler turns screens off during a movie.
  - `heads` (`:272-282`): tty (`tty.rs:1277-1323`) and headless (`headless.rs:133-146`) also list the virtual heads. Winit already lists every `wm` output.
  - The add command refuses winit ("not supported when nested").
- Headless virtual outputs must **not** go into `Headless::known`. `apply_output_config` re-adds every known output that is missing (`headless.rs:150-161`), so a removed virtual output would come back.

#### 8a.2 Data structures

```rust
pub struct VirtualOutputMarker;                  // in output.user_data(), like TtyOutputId (tty.rs:689)
pub struct VirtualOutputs { list: Vec<VirtualOutput> }
pub struct VirtualOutput {
    output: Output,
    mode: smithay::output::Mode,                 // size + refresh in mHz
    interval: Duration,                          // 1 s / refresh
    clock: RegistrationToken,                    // timerfd source (8a.4)
    sequence: u64,
    damage: OutputDamageTracker,                 // ::from_output, used without drawing (8a.3)
    feedback: Option<OutputPresentationFeedback>,// sent at the next tick
    last_capture_request: Option<Duration>,      // monotonic; IPC + cakeos activity (8b.5)
    takeover: Option<Takeover>,                  // 8a.7
    added_at: Duration,
}
struct Takeover {
    homes: Vec<(Window, Home)>,                  // every window, hidden workspaces and minimized too
    pointer: Point<f64, Logical>,
    focused_output: Option<String>,
    active_index: HashMap<String, usize>,        // per_output: active workspace index per output
}
struct Home { output: String, loc: Point<i32, Logical>, restore: Option<Rectangle<i32, Logical>>,
              ws_index: Option<usize> /* per_output */ }
```

Creating a virtual output:
- `Output::new(name, PhysicalProperties { size: (0,0), subpixel: Unknown, make: "hecate", model: "virtual", serial_number: name })`, then `add_mode`, `set_preferred` and `change_current_state(Some(mode), ..)` (the pattern in `headless.rs:94-111`).
- Insert the marker, then call `Hecate::add_output` (`backend/mod.rs:331-382`). That creates the wl_output global, places the output to the right of the others (`:346-365`), applies `outputs.<name>.scale/position` from the config (`:415-426`), and registers it with the `wm`.

Name and mode rules:
- Names must not match a connected head.
- Sizes from 320x200 to 7680x4320; refresh from 1 to 480 Hz. Parse with `config::load::parse_mode` (as in `backend/mod.rs:105`), so `119.88` works. A missing `@Hz` means 60.
- `outputs.<name>.enable = false` refuses the add.
- `add` on an existing name is **idempotent and changes the mode**: swap the mode, `update_output_buffers` (`render/mod.rs:903`), `layer_map_for_output().arrange()` (as `headless.rs:163-168`), re-arm the clock, `on_usable_area_changed` (`wm/ops.rs:746`). It never takes over twice.

#### 8a.3 Rendering: the capture client's buffer is the scanout

Recommendation for v1: **no buffer of the virtual output's own.** Every capture path hecate already has re-renders the scene into the client's buffer with the shared `GlesRenderer`:
- wlr-screencopy: `render_to_dmabuf` (`render/capture.rs:20-38`) or shm.
- ext-image-copy-capture: `handlers/image_copy_capture.rs:180-230`.

Sunshine allocates those dmabufs with GBM on the same GPU, so one GPU composite per streamed frame lands directly in the encoder's input. An own target would be a second composite that nobody reads.

Per tick, `virtual_output::render`:
1. `elements = hecate.render_elements(renderer, output)` (`render/mod.rs:236`). This also imports client buffers.
2. `(damage, states) = vo.damage.damage_output(1, &elements)`, with no GPU draw. The same call is used at `render/screencopy.rs:140`.
3. `update_primary_scanout_output(output, &states)` (`render/mod.rs:921`). If there was damage, `vo.feedback = Some(take_presentation_feedback(output, &states))` (`render/mod.rs:967`).
4. Return `true` **every tick**, so `waiting_for_vblank` is set and only the next tick clears it. That gives strict pacing at the requested rate and no busy loop while animations run.

**Contingency, if 8d check 1 finds Sunshine needs export-dmabuf.** The virtual output then needs a dmabuf of its own:
- A 4-slot `Swapchain<GbmAllocator<DrmDeviceFd>>` on the tty primary device's `Device.gbm` (`tty.rs:206`). Flags `RENDERING` only. Format XRGB8888. Modifiers from `egl_context().dmabuf_render_formats()` (`tty.rs:511-516`).
- Render with `OutputDamageTracker::render_output(.., slot.age(), ..)`, which gives damage-only redraws.
- Plus `zwlr_export_dmabuf_manager_v1` for virtual outputs: `frame`, one `object` per plane, then `ready` once the sync point is reached. A slot stays held while a client holds the frame.
- Headless has no GBM, so the export path can't be tested in the cloud.
- This reverses `docs/protocols.md:93`, so it is David's call. Swapchain and `Slot` API at Smithay rev `19c16d3` *(unverified)*.

#### 8a.4 Frame clock

- **Source:** a `timerfd` (`libc::timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK|TFD_CLOEXEC)` plus `timerfd_settime` with `it_interval = interval`). It's wrapped in `calloop::generic::Generic` (the pattern in `protocols/screencopy.rs:443`). `libc` is already a dependency (`tty.rs:1592`).
  - Why timerfd: a kernel hrtimer has no drift, and reading it returns the number of expirations, so missed ticks are counted.
  - The calloop `Timer` with `TimeoutAction::ToInstant` is the fallback; its precision depends on `polling` *(unverified)*.
- **`State::virtual_output_tick(name, expirations)`:**
  1. `now = monotonic_time()`; add `expirations` to `sequence`.
  2. If there is a stored feedback: `presented(now, Refresh::fixed(interval), sequence, Kind::Vsync)`, as `tty.rs:1145-1165` does.
  3. `hecate.on_vblank(&output, now, interval)` (`state.rs:671-676`). This clears `waiting_for_vblank`. `FrameStats::presented` (`frame_stats.rs:60-73`) already counts gaps as `missed`.
  4. `queue_redraw(&output)`, **unconditionally**. This is the "not damage-only" part. The existing loop then runs `pre_repaint` → `redraw` → `post_repaint` (`state.rs:301-307`): commit-timing, the render above, screencopy with damage (`state.rs:655-657`), frame callbacks (`:667`) and fifo release all happen once per tick.
- A 120 Hz client gets exactly 120 frame callbacks a second. A commit arriving between ticks waits for the next one, like vsync on a monitor.
- An idle virtual output costs 120 wakeups a second plus building the element list, and only while streaming.

#### 8a.5 Screencopy pacing on virtual outputs

Today a plain `copy` renders the moment it's asked for (`render/screencopy.rs:28-41`). If Sunshine pulls on its own clock while games draw on ours, the stream drifts against the game and judders.

For virtual outputs only, queue plain `copy` requests and serve them at the next tick-driven redraw **even without damage**. This is wlroots' behaviour. It adds at most one frame of latency (about 4 ms on average at 120 Hz).

Implementation:
- `ScreencopyQueue` (`protocols/screencopy.rs:39-72`) keeps `with_damage = false` entries for virtual outputs.
- `render_for_screencopy_with_damage` (`render/screencopy.rs:59-91`) renders them even when `damage_screencopy` returns `None`.
- Also record `last_capture_request = now` on `CaptureOutput` / `CaptureOutputRegion` (`protocols/screencopy.rs:166-212`) and on new image-copy frames for that output.

Physical outputs are unchanged.

#### 8a.6 How clients see a virtual output

| Interface | What happens | Change needed |
| --- | --- | --- |
| wl_output, xdg-output | global from `Hecate::add_output` (`backend/mod.rs:332`, `OutputManagerState::new_with_xdg_output` at `state.rs:359`); mode = requested size and refresh; name = the given name | none |
| wlr-screencopy | `CaptureOutput` works for any output in `output_state` (`protocols/screencopy.rs:172-178`); XRGB8888 shm and dmabuf (`:229-242`) | pacing and bookkeeping (8a.5) |
| ext-image-copy-capture | output sources resolve for any output; frames served in `refresh_image_copy_capture` (`handlers/image_copy_capture.rs:180`) | record capture requests |
| wlr-output-management | listed as a head: make `hecate`, model `virtual`, one mode. Position, scale and transform become overrides (`protocols/output_management.rs:5-6,264-331`); other modes are refused by the existing check (`:290`); `enable=false` **removes** it (checked in `State` after `apply_output_config`, because `Tty::apply_output_enablement` only walks connectors, `tty.rs:1326-1357`) | heads + removal |
| wlr-output-power | always `On`; `set_mode(Off)` is ignored | early return (8a.1) |
| ext-workspace, foreign-toplevel | groups and `output_enter` come automatically from `output_bound` (`handlers/mod.rs:177-179`, `protocols/ext_workspace.rs:98-103,219`) | none |
| gamma, VRR, tearing | not supported (no `TtyOutputId`: `tty.rs:877-881,1404-1412`) | none |
| layer shell | the shell puts a bar on it; on removal its layers get `closed` (`backend/mod.rs:402-410`) | none |

#### 8a.7 IPC and CLI

- **`crates/hecate-ipc/src/lib.rs`:**
  - New request `OutputVirtual(OutputVirtual)`, where `enum OutputVirtual { Add { name, width, height, refresh_mhz }, Remove { name, if_exists: bool }, List }`.
  - `Output` (`:168-182`) gains `#[serde(rename = "virtual", default, skip_serializing_if = "Option::is_none")] virtual_info: Option<VirtualInfo { refresh_mhz, took_over: bool, captured_ms_ago: Option<u64>, age_ms }>`. This is an additive change, so `VERSION` stays 1 (`:15`).
- **Replies:** `Add` returns `Payload::Output(Some(..))`. `Remove` returns `Unit`, or an error "no virtual output NAME" unless `if_exists`. `List` returns `Payload::Outputs` filtered to virtual outputs. `OutputsChanged` events fire as for any other output.
- **CLI** (`ipc/client.rs:56-200`): `MsgCommand::OutputVirtual { #[command(subcommand)] .. }`, shaped like `BlobsCommand` (`:202-212`). It gives:
  - `hecate msg output-virtual add <name> <W>x<H>[@<Hz>]`
  - `hecate msg output-virtual remove [--if-exists] <name>`
  - `hecate msg output-virtual list`

  `hecate msg outputs` marks virtual ones. `-j` already exists (`:13-15`).
- **Server:** `ipc/server.rs:280` area, plus `ipc/payload.rs:173`.
- **Docs:** `docs/ipc.md`, `docs/cli.md`, CHANGELOG.

#### 8a.8 Workspaces: takeover and restore

**The rule:** an added virtual output **takes over** when every physical output is powered off (`output_state.powered_off`). That is remote mode, and hecate needs no knowledge of cakeos to detect it. Added while monitors are on, it's simply an extra output on the right: its own workspaces in `per_output`, an empty area in `global`. A `--take-over` flag can come later if wanted.

**Takeover**, a `State` method:
1. Record a `Home` for **every** window in every workspace, minimized ones included. Also record the pointer, the focused output and, in `per_output`, the active index per output.
2. `global` scope: for each window, `wm.translate_between_outputs(&w, from, &virtual)` (`wm/mod.rs:823-838`), with `from = wm.output_for_window(&w)` (`:263`).
3. `per_output` scope: move windows of physical workspace *i* to the virtual output's workspace *i* with `insert_window` (`:713`), by index like `migrate_scope` (`:413-430`), translating geometry as above. In `auto` kind, `resolve_workspace(Index(i))` creates missing workspaces (`:491`). The virtual output's active index becomes the focused output's.
4. `on_usable_area_changed(&virtual)` (`wm/ops.rs:746-776`) re-fits maximized, fullscreen and snapped windows and sets `bounds`. Then `focused_output = virtual`, `warp_pointer(center)` (`input/mod.rs:631`, as at `actions.rs:302-303`), `focus_topmost()`, `queue_redraw_all()`.
5. **Pointer confinement while taken over:** `clamp_to_outputs` (`input/mod.rs:450-469`) treats powered-off outputs as absent. Otherwise Moonlight's mouse can wander onto a dark monitor's area and the cursor is lost.

**Restore** runs before removal, whether from IPC, output-management, or a physical wake:
1. For each living window with a `Home` whose output still exists: put back the exact `loc` and `restore` and, in `per_output`, the workspace by index. Then `on_usable_area_changed(home)` for each physical output.
2. Windows with no `Home` (opened while streaming), or whose home monitor was unplugged meanwhile: translate them to the recorded focused output, or else the first output.
3. Restore the pointer, the focus and the active indices.
4. **Then** the unplug path, `Hecate::remove_output` (`backend/mod.rs:384-412`): the global is disabled with the 10 s grace, screencopies fail, layers close, and `Wm::remove_output` runs (`wm/mod.rs:201-250`). Its orphan handling (`:218-247`) now only catches stragglers.
5. Drop the clock source and `queue_redraw_all()`.

#### 8a.9 Only physical input wakes the outputs

- **Rule:** a device is virtual when its canonical sysfs path starts with **`/sys/devices/virtual/input/`**, which is where uinput puts devices (Sunshine, ydotool, Steam Input). The prefix must be exactly that. BLE keyboards and mice come through BlueZ's uhid and live under `/sys/devices/virtual/misc/uhid/…`; Bluetooth is on (`cakeos/system.nix:96-100`), so those must stay physical.
- **Pure helper:** `fn is_uinput_syspath(p: &Path) -> bool`, unit-tested.
- **Where it runs:**
  - On `InputEvent::DeviceAdded`, resolve the path with `Device::syspath()` from Smithay's input `Device` trait *(unverified at this rev)*. Fallback: `canonicalize("/sys/class/input/<sysname>")`, using libinput's `sysname()`.
  - Cache the ids of virtual devices on `Hecate`; drop them on `DeviceRemoved`.
  - If the path can't be resolved, treat the device as **physical**. That fails safe, as today.
- **Code** (`input/mod.rs:47-57`):
  - Split out `pub fn on_user_input(&mut self, origin: InputOrigin)`.
  - `process_input_event` finds the event's device with a small `device_of(&InputEvent<I>)` match over the variants (`Event::device`), maps it to an origin, and calls `on_user_input` for anything that isn't `DeviceAdded`/`DeviceRemoved`.
  - `notify_activity` stays for every device: Moonlight input is user activity for ext-idle-notify.
- **Side effect:** ydotool (started by `programs.hecate.shell`) no longer lights the monitors. That's intended and matches §5i.
- **Edge case:** Sunshine's emulated DualSense uses uhid *(unverified)*, so its touchpad would count as physical. cakeos sets `gamepad = "x360"` (8b.2).

#### 8a.10 A physical wake removes virtual outputs

In `on_user_input(Physical)`, when `wake_outputs_on_input` is set:
1. `set_outputs_powered(true)`, as today.
2. For every virtual output: restore (8a.8), then remove.

The root input watcher stops Sunshine at the same moment (§5g). Sunshine's undo then finds the output already gone, which is why it uses `remove --if-exists`. A virtual output added at the desk, with monitors on, is never touched by input.

#### 8a.11 Tasks for PR 3

| # | Task | Depends on | Suggested agent / effort |
| --- | --- | --- | --- |
| H1 | IPC types, CLI subcommand, server stubs, docs (8a.7) | none | Rust implementer, medium |
| H2 | `virtual_output.rs`: registry, create/remove/mode change, timerfd clock, tick, damage-only render, `waits_for_vblank(&Output)`, render routing, heads, power skip, `enable=false` removal (8a.1–8a.4, 8a.6) | H1 | Rust implementer (Smithay), high |
| H3 | Screencopy pacing and capture bookkeeping (8a.5) | H2 | Rust implementer, medium |
| H4 | Takeover, restore, pointer confinement (8a.8) | H2 | Rust implementer, high |
| H5 | Input origin and physical-only wake, release on wake (8a.9, 8a.10) | H4 (release) | Rust implementer, medium |
| H6 | Tests below, written TDD-style alongside H2–H5 | – | test-focused agent, medium |
| H7 | Review: clippy, `cargo fmt`, the tty path by reading (it can't run in CI) | all | reviewer, high |
| H8 *(only if 8d check 1 says export-dmabuf)* | GBM swapchain target plus `zwlr_export_dmabuf_manager_v1` for virtual outputs | H2, David's OK | Rust implementer (Smithay), high |

#### 8a.12 Tests

New file `crates/hecate/src/tests/virtual_output.rs`, registered in `tests/mod.rs`. It uses `Fixture` (`tests/fixture.rs`): `add_output` (`:126-129`), `enable_rendering` (`:135-151`, skipped under `HECATE_SKIP_RENDER_TESTS`) and IPC through `ipc_request` (`ipc/server.rs:247`, as in `tests/ipc.rs:26-60`). Ticks are driven by calling `virtual_output_tick` directly, so the tests are deterministic.

1. `add_list_remove_over_ipc`: the output is in `wm`; the client sees the wl_output (`f.client(id).output(name)`, as at `tests/output_power.rs:16`); mode is 1280x720 at 120000 mHz; `virtual` shows in `outputs`; a second `add` changes the mode; a bad mode or a clashing name errors; `remove` errors when missing unless `if_exists`.
2. `ticks_pace_frame_callbacks`: a window on the virtual output gets exactly one frame callback per tick, none without a tick, and `waiting_for_vblank` is cleared only by a tick.
3. `real_clock_runs_near_rate` (loose): 100 Hz for 300 ms of real dispatch gives 15–45 ticks.
4. `screencopy_reads_virtual_output` (render): same scene and assertions as `tests/screencopy.rs:29-48`, plus ext-image-copy-capture as at `:51-79`.
5. `copy_is_served_on_tick`: a plain `copy` isn't ready before a tick and is ready after one with no damage. A `copy_with_damage` follows `tests/screencopy.rs:100-149`, driven by ticks.
6. `takeover_and_restore_global`: two physical outputs (`tests/workspaces.rs:125-136`), windows on both, one maximized, one on a hidden workspace. `PowerOffOutputs`, add: every window rect is inside the virtual output, the maximized one fills its usable area, focus and pointer are on it. Remove: every `loc` is exactly what it was and the maximized window is re-fitted at home.
7. `takeover_and_restore_per_output`: as 6 with `scope = "per_output"` (`tests/workspaces.rs:138-171`). Workspace indices and active indices are preserved.
8. `no_takeover_with_monitors_on`: placed to the right, windows untouched.
9. `virtual_input_does_not_wake`: the pattern of `tests/output_power.rs:46-59`. `on_user_input(Virtual)` leaves outputs off and the flag set. `Physical` powers them on, clears the flag, removes the virtual output and restores the windows.
10. `power_off_skips_virtual`: an output-power client on the virtual output keeps seeing `On`.
11. `output_management_head`: listed with one mode; disabling it removes it (pattern `tests/output_management.rs`).
12. `pointer_confined_during_takeover`, plus unit tests for `is_uinput_syspath`: uinput → true, uhid → false, PCI → false. Also mode parsing of `2560x1440@119.88` → 119880 mHz.

### 8b. cakeos (PR 4)

#### 8b.1 Gate and files

- New file `modules/cakeos/stream.nix`, imported in `system.nix:3-7` next to `mainframe.nix`.
- New option `cakeos.mainframe.stream.enable`, defaulting to `cfg.enable && config.cakeos.desktop == "hecate"`. v2 gated only on mainframe, but `hecate msg` exists only under hecate.
- Two helpers, built with `writeShellApplication` and also put in `systemPackages`. Nix-built absolute paths mean Sunshine's unit doesn't depend on `PATH`.
- The user manager already has `WAYLAND_DISPLAY` and `HECATE_SOCKET`: hecate imports them at session start (`hecate/src/session.rs:7-15,48`).

```nix
streamOutput = pkgs.writeShellApplication {
  name = "cakeos-stream-output";            # Sunshine prep-cmd
  runtimeInputs = [ config.programs.hecate.package ];
  text = ''
    name=SUNSHINE
    case "''${1:-}" in
      add) exec hecate msg output-virtual add "$name" \
             "''${SUNSHINE_CLIENT_WIDTH:-1920}x''${SUNSHINE_CLIENT_HEIGHT:-1080}@''${SUNSHINE_CLIENT_FPS:-60}" ;;
      remove) exec hecate msg output-virtual remove --if-exists "$name" ;;
      *) echo "usage: cakeos-stream-output add|remove" >&2; exit 2 ;;
    esac
  '';
};
streamActive = pkgs.writeShellApplication {
  name = "cakeos-stream-active";            # exit 0 while a Moonlight client streams
  runtimeInputs = [ config.programs.hecate.package pkgs.jq ];
  text = ''
    hecate msg --json outputs 2>/dev/null | jq -e \
      '[.[] | .virtual.captured_ms_ago? | select(. != null and . < 90000)] | length > 0' >/dev/null
  '';
};
```

A script is used instead of inline `$VAR`s because Sunshine runs prep-cmds without a shell *(unverified; its docs wrap Linux examples in `sh -c`)*. If there's no hecate session (at the greeter), `add` fails, Sunshine aborts the launch, and the client gets an error instead of a black stream.

#### 8b.2 `services.sunshine`

The option names are nixpkgs' module as I remember it *(unverified; check on the pinned nixpkgs)*.

```nix
services.sunshine = {
  enable = true;
  autoStart = false;        # remote mode starts it (§5); no wantedBy graphical-session.target
  openFirewall = false;     # reachable over tailscale0 only (trusted: modules/system/apps/tailscale.nix:4)
  capSysAdmin = false;      # only KMS capture needs it, and KMS can't see a virtual output
  settings = {
    sunshine_name = "universe";
    capture = "wlr";
    encoder = "vaapi";
    adapter_name = "/dev/dri/by-path/pci-<RX 7600>-render";  # fill in from the PC (8d)
    output_name = "<index>";            # see below
    address_family = "both";            # MagicDNS may hand Moonlight the fd7a: address
    origin_web_ui_allowed = "pc";       # web UI only through an SSH tunnel (8b.7)
    gamepad = "x360";                   # uinput pads; avoids uhid DualSense (8a.9)
  };
  applications.apps = [
    { name = "Desktop"; image-path = "desktop.png"; auto-detach = "true";
      prep-cmd = [ { do = "${streamOutput}/bin/cakeos-stream-output add";
                     undo = "${streamOutput}/bin/cakeos-stream-output remove"; } ]; }
  ] ++ lib.optional (builtins.elem "gaming" config.cakeos.groups) {
    name = "Steam Big Picture"; image-path = "steam.png"; auto-detach = "true";
    prep-cmd = [
      { do = "${streamOutput}/bin/cakeos-stream-output add";
        undo = "${streamOutput}/bin/cakeos-stream-output remove"; }
      { do = ""; undo = "/run/current-system/sw/bin/steam steam://close/bigpicture"; }
    ];
    detached = [ "${pkgs.util-linux}/bin/setsid /run/current-system/sw/bin/steam steam://open/bigpicture" ];
  };
};
```

**`output_name`:** if Sunshine's wlr monitors are indexes (expected), the virtual output is always the last wl_output global, so its index is the number of enabled physical monitors.
- Simple option: `cakeos.mainframe.stream.outputIndex` (default `"1"`), checked once in Sunshine's log line `Monitor N is SUNSHINE`.
- Robust option: replace the unit's `ExecStart` with a wrapper. The wrapper counts non-virtual outputs (`hecate msg -j outputs | jq '[.[]|select(.virtual==null)]|length'`) and runs `sunshine <conf> output_name=$N`, using Sunshine's `name=value` command-line overrides *(unverified)*. The wrapper would also generate the conf itself, because the module doesn't expose its file.
- If the pinned Sunshine matches by name, set `"SUNSHINE"`.

**Steam:** v2's `steam -gamepadui` only works when Steam isn't already running. In David's session it usually is, so the `steam://open/bigpicture` URL is used. Undo closes Big Picture and Steam keeps running. Big Picture opens on the focused output, which is the virtual one after takeover.

#### 8b.3 Remote mode starts and stops it

These fold in the remote-mode facts. The flag is `/run/user/<uid>/cakeos-remote`.

- **Start:** `cakeos-remote start --stream` (run over non-interactive SSH, installed system-wide) first powers outputs off, so a later prep-cmd sees remote mode and takes over. Then it runs `systemctl --user start sunshine.service` and prints `Moonlight: connect to universe`. Tailscale SSH sessions are logind user sessions, so `systemctl --user` reaches majo's manager. By hand it's the same command, and `cakeos-remote end` (or `return`) stops it.
- **Stop:** every way out of remote mode runs `systemctl --user stop sunshine.service`: `cleanup` and `do-return` in `cakeos-remote` (§5f), and on physical input the root watcher starts the user unit `cakeos-remote-end`, which does the same (§5g).
- **Undo on stop:** stopping Sunshine runs the running app's undo (*unverified*), which removes the virtual output and restores the windows before `cakeos-return` suspends. `systemctl stop` waits for it to finish.

#### 8b.4 Activity check (the "is a Moonlight client connected" test)

`cakeos-stream-active` succeeds if Sunshine asked hecate for a frame of a virtual output in the last 90 s. Sunshine only captures while a client streams *(unverified, check 8d)*. The once-a-minute idle check calls it, and exit 0 resets the timer.

Why not the alternatives:
- `ss`: Sunshine's streams are UDP on unconnected sockets (video 47998, ENet control 47999, audio 48000), so `ss` shows no peer. TCP 48010 and 47984/47989 are only open during setup and polling.
- Sunshine's web API needs the admin password and has no known "active sessions" endpoint.

Fallback, if the hecate socket is unavailable:

```sh
journalctl --user -u sunshine.service -o cat -g 'CLIENT (CONNECTED|DISCONNECTED)' -n 1 | grep -q 'CLIENT CONNECTED'
```

The log strings are *unverified*.

A client that disconnects without quitting leaves the app and virtual output in place but stops capture. The PC then sleeps after 30 idle minutes, and `cakeos-return` stops Sunshine, which removes the output.

#### 8b.5 uinput, gamepads, audio

- **uinput:** the nixpkgs module loads `uinput` and installs Sunshine's udev rules (`TAG+="uaccess"` on `/dev/uinput`) *(unverified)*. uaccess follows the **active seat0 session**. In remote mode that's still majo's hecate, so access works. At the greeter it doesn't, so streaming is desktop-session-only; no extra group is added. `programs.steam` (`modules/system/apps/steam.nix:9`) brings the steam-hardware rules for the pads.
- **Audio:** PipeWire with pulse is already on (`system.nix:88-94`). Sunshine creates `sink-sunshine-*` null sinks and captures their monitor when Moonlight's "play audio on host" is off; the PC speakers stay silent. The thing to check is EasyEffects (`modules/home/apps/essentials.nix:31`): its output must follow the default sink.

#### 8b.6 One-time setup

v2's `https://universe:47990` from the tailnet may be refused, because `100.x` likely counts as WAN. Pair through a tunnel instead: `ssh -L 47990:localhost:47990 majo@universe`, then open `https://localhost:47990`. Set the admin password there and pair Moonlight; the host is `universe`.

Avahi is already on with its firewall open (`system.nix:152-156`). Sunshine may advertise itself on the LAN, but LAN clients can't connect because the ports stay closed.

**cakeos tasks:**
- C1: `stream.nix` with options, helpers and `services.sunshine`. Config implementer, medium.
- C2: remote-mode hooks (start, stop, the watcher's stop, the activity call). This belongs to the remote-mode PR; it depends only on C1's helper names. Config implementer, low.
- C3: evaluation (8c). Low.

### 8c. Validation

**In a cloud session:**
- hecate: `cargo test -p hecate`. Without EGL, use `HECATE_SKIP_RENDER_TESTS=1`; then everything except tests 4 and 5 still runs. Under `nix develop` (llvmpipe) the screencopy pixel tests run too. Plus `cargo clippy --all-targets` and `cargo fmt --check`.
- A manual nested smoke run: `hecate --backend headless`, then `hecate msg output-virtual add T 1280x720@120`, `grim -o T`, and `hecate msg frames --output T` showing about 120 fps.
- cakeos: evaluate `gen-presets/hecate.nix` with `cakeos.mainframe.enable = true` and `cakeos.groups = [ "gaming" ]`, then assert:
  - `systemd.user.services.sunshine.wantedBy == [ ]`
  - the generated `apps.json` holds both apps with the store paths
  - `networking.firewall.allowedTCPPorts` lacks 47984, 47989, 47990 and 48010
  - `cakeos.mainframe.stream.enable` is false on the gnome preset

  All of this needs network access to fetch the flake inputs.

### 8d. On the PC

**Before PR 3** (add these to §12):
1. Which Wayland protocols the pinned Sunshine binds:
   `strings "$(nix build --no-link --print-out-paths nixpkgs#sunshine)/bin/sunshine" | grep -oE 'zwlr_(export_dmabuf|screencopy)_manager_v1|ext_image_copy_capture_manager_v1|portal' | sort -u`
   If only export-dmabuf shows up, H8 is needed, or `capture = "portal"` through `xdg-desktop-portal-wlr` (already installed, `hecate/nix/nixos-module.nix:67-71`) if that capture method exists and can run without the chooser.
2. The RX 7600's render node: `ls -l /dev/dri/by-path/`. Check whether a Ryzen iGPU is also present; hecate must import Sunshine's dmabufs on the same GPU.

**After PR 3** (hecate alone):
- `hecate msg output-virtual add T 2560x1440@120`, `wlr-randr`, `grim -o T`.
- Run `vkcube` moved onto T; `hecate msg frames --output T` should show about 120 fps with `missed` near 0.
- Remove it; every window is back where it was, in both scopes.

**After PR 4** (from the Mac):
- [ ] `ssh server wake-mainframe --stream`, then Moonlight Desktop at 2560x1440@120. The monitors stay dark, and Sunshine's log shows `Monitor N is SUNSHINE`.
- [ ] Moonlight's statistics overlay: incoming rate about 120 fps, network drops under 1 %, host processing latency a few ms on average. Note the end-to-end figure.
- [ ] The Moonlight mouse and keyboard work and never light the monitors. The cursor can't leave the stream.
- [ ] Touching the physical mouse: monitors on, Sunshine stopped, windows exactly as before, focus and pointer restored.
- [ ] Gamepad: Steam Big Picture lists an Xbox 360 pad; a game reacts. Check `getfacl /dev/uinput` (majo has rw).
- [ ] Audio arrives, the PC speakers stay silent, and EasyEffects doesn't steal it.
- [ ] A session locked before streaming shows the lock screen on the stream and unlocks from Moonlight.
- [ ] Disconnect without quitting: `cakeos-stream-active` turns false within 90 s, and the PC sleeps after 30 minutes.
- [ ] Quit the app: the virtual output disappears.

### 8e. Risks, unknowns, corrections to v2

1. **(blocking)** Sunshine's wlr capture protocol (8d check 1). hecate doesn't do export-dmabuf (`docs/protocols.md:93`).
2. `output_name` semantics: index or name (8b.2).
3. §8a.2 "the unplug path moves them back" is wrong for `global` scope (David's default) and lossy for `per_output`; replaced by 8a.8.
4. §2 and v1 §12a overstate it: hecate's screencopy `copy` still renders a powered-off output. The real gap is frame callbacks and pacing (top of 8a).
5. v2 doesn't say that the pointer can escape onto dark monitors (confinement, 8a.8) or that `power-off-outputs` would blank the virtual output (8a.1).
6. The device rule must be exactly `/sys/devices/virtual/input/`. A broader `/sys/devices/virtual/` would stop BLE keyboards and mice (uhid) from waking the PC, in hecate and in §5g's watcher alike. The emulated DualSense would wake it, hence `gamepad = "x360"`.
7. hecate's wake rule (any physical event) and §5g's watcher (a "real motion" threshold) differ. Mouse jitter could turn the monitors on while remote mode stays on. With a stream running it would also remove the virtual output (8a.10) and cut the stream. Decision in §11 (recommended: hecate uses the watcher's rule).
8. Streaming needs majo's hecate session on seat0 (environment, uaccess). At the greeter it fails cleanly; v2 doesn't say so.
9. §8b's `steam -gamepadui` and the `https://universe:47990` pairing URL (8b.2, 8b.6).
10. The `gamescope --backend headless` fallback is underspecified: Sunshine can only reach it through PipeWire (portal capture), if at all.
11. Unverified APIs: Smithay `Device::syspath()` and the Swapchain at `19c16d3`; nixpkgs `services.sunshine` option names and `applications` JSON; Sunshine prep-cmd shell behaviour, undo on stop, capture stopping on disconnect, log strings, and `name=value` command-line overrides.
12. Tick-aligned `copy` (8a.5) trades up to one frame of latency for even pacing. Measure it in Moonlight's overlay; it can be reverted per output if latency matters more.

### 8f. Files to read first

- /home/user/hecate/crates/hecate/src/backend/mod.rs (render routing, `waits_for_vblank`, power, heads, `add_output`/`remove_output`)
- /home/user/hecate/crates/hecate/src/state.rs (`redraw`, `on_vblank`, frame callbacks; the new `virtual_outputs` field)
- /home/user/hecate/crates/hecate/src/wm/mod.rs and /home/user/hecate/crates/hecate/src/wm/ops.rs (takeover and restore via `translate_between_outputs` and `on_usable_area_changed`)
- /home/user/hecate/crates/hecate/src/input/mod.rs (`wake_outputs_on_input`, `clamp_to_outputs`)
- /home/user/hecate/crates/hecate/src/render/screencopy.rs and /home/user/hecate/crates/hecate/src/protocols/screencopy.rs (pacing, capture bookkeeping)
- /home/user/cakeos/system.nix (import of the new `modules/cakeos/stream.nix`)

## 9. Tailscale popup on Mod+T (hecate)

The design board comes first (9.7), then one hecate PR. That PR touches nothing in cakeos. The shell
code lives in `shell/end4-pC/`; paths below are relative to it unless they start with `nix/` or `docs/`.

**`Mod+T`:** hecate's defaults and cakeos don't bind it. But `docs/keybinds.md:170,181` suggest it
as a personal bind (a file manager), and personal binds win (`keybinds.md:5`). **Check David's own
binds before building.** If `Mod+T` is in use there, move that bind or pick another key.

### 9.1 Data: `tailscale status --json`

All parsing is in a pure JS library, `modules/ii/tailscale/TailscaleParse.js` (`.pragma library`),
tested with `node --test` like `modules/ii/claude/AskParse.js` (`tests/askParse.test.mjs:5-8`).
`parse(text, now)` never throws. Bad input gives `{ ok: false, state: "unreadable" }`.

| Field | Use |
| --- | --- |
| `BackendState` | `NeedsLogin` → `loggedOut`, `NeedsMachineAuth` → `needsApproval`, `Stopped` → `off`, `Starting`/`NoState` → `starting`, `Running` → `on`, else `unknown` |
| `AuthURL` | login URL when logged out |
| `Health[]` | a gold line under the status when non-empty and `on` |
| `MagicDNSSuffix`, else `CurrentTailnet.MagicDNSSuffix` | stripped from `DNSName` for short names |
| `CurrentTailnet.Name` | tailnet name in the status line |
| `Self.HostName`, `DNSName` (trailing dot stripped), `OS`, `Tags`, `TailscaleIPs[]`, `ExitNodeOption` | this device. IPv4 = first `100.*`, IPv6 = first with `:` |
| `Self.CapMap` keys, else `Self.Capabilities` | the `ssh` chip (**verify against a real capture**) |
| `ExitNodeStatus.ID`, `.Online`, `.TailscaleIPs` | the active exit node, matched to a peer by `ID`, falling back to IP; absent = none |
| `Peer` (map) | `Object.values`; per peer `HostName`, `DNSName`, `OS`, `Online`, `TailscaleIPs`, `LastSeen`, `ExitNode`, `ExitNodeOption`, `Tags`, `Location` |

- **Defensive:** `Self`, `Peer`, `ExitNodeStatus`, `CurrentTailnet` and `Location` may be null.
  Arrays go through `Array.isArray`. A peer with no name is dropped. A `LastSeen` of
  `0001-01-01T00:00:00Z` means never. Unknown fields are ignored.
- **Exit nodes aren't only Mullvad.** Tailnet devices that offer an exit node form an `own` group,
  listed first. A peer is **Mullvad** if any of these holds: its `DNSName` ends in
  `.mullvad.ts.net.`, its `Tags` contains `tag:mullvad-exit-node`, or it has a `Location` and
  `ExitNodeOption`.
  - Mullvad nodes are grouped by `Location.CountryCode`. Without a `Location`, the code comes from
    the DNS prefix, e.g. `se-sto-wg-001`.
  - Countries are sorted by name. Within a country, nodes go by city, then `Priority` descending.
  - The group holding the active node is flagged `containsActive`.
- **Devices** are the non-Mullvad peers, online first, then by name.
- **Size:** with Mullvad there are hundreds of peers. The service parses once per poll and only
  replaces its exposed object when the reduced result changed (compared as JSON), so the UI doesn't
  rebuild every 5 s.

### 9.2 Service: `services/Tailscale.qml`

A `pragma Singleton` in the pattern of `services/Vpn.qml:1-12`.

**State it exposes:**

| Property | Meaning |
| --- | --- |
| `state` | `unreadable`, `missing`, `daemonDown`, `loggedOut`, `needsApproval`, `off`, `starting`, `on` |
| `self`, `tailnet`, `suffix` | this device |
| `exitNode`, `exitNodeOnline` | the active exit node, or `null` |
| `allowLan` | last known LAN access setting (`?` when unknown) |
| `devices`, `exitGroups` | the 9.1 models |
| `authUrl`, `health` | |
| `busy`, `error`, `lastPoll` | `error` clears on the next good poll or action |

**Polling:**
- One `Timer`, `interval: TailscaleState.open ? 5000 : 60000`, `triggeredOnStart`.
- Overlap is guarded like `Vpn.refresh()` (`Vpn.qml:70`).
- It refreshes right away when the panel opens and after every action (`Vpn.qml:128-131`).

**Commands.** Every call is `["sh", "-c", 'exec tailscale "$@"', "_", ...args]`, so a missing
binary exits 127 instead of failing inside Quickshell. The argv builders live in the JS (`cmd.*`)
so tests can check them.

| Action | argv | Notes |
| --- | --- | --- |
| poll | `status --json` | `StdioCollector`; exit code and stderr give the daemon-down and missing states |
| connect | `up` | no flags, so cakeos's saved prefs (`--ssh` and the rest) stay as they are |
| disconnect | `down` | |
| set exit node | `set --exit-node=<v4 IP>` | the IP is unambiguous and doesn't need MagicDNS |
| clear exit node | `set --exit-node=` | |
| LAN access | `set --exit-node-allow-lan-access=true\|false` | |
| read LAN access | `debug prefs` → `ExitNodeAllowLANAccess` | `status --json` doesn't carry it. Read on open and after each `set`. If it fails, show `?` and keep the toggle usable |
| copy | `Quickshell.clipboardText = value` | as in `ClaudeClipboardWidget.qml:97` |

One action at a time: `busy` disables every button, as in `Vpn.connectTo` (`Vpn.qml:71-76`).

**Errors** (`classify(stderr, code)` in the JS):

| Case | Detection | Shown |
| --- | --- | --- |
| not installed | exit 127 | "tailscale is not installed" |
| daemon down | `status` fails, stderr matches `/failed to connect to local\|no such file\|connection refused\|is Tailscale running/i` | stderr plus `systemctl status tailscaled`, polled at the normal rate |
| logged out | JSON with `NeedsLogin` | the login flow below |
| not operator | stderr matches `/access denied/i` or mentions `--operator` | `sudo tailscale set --operator=$USER` in a `CodeBlock`. Shown once, no toast spam |
| other | nonzero exit | first stderr line, plus `notify-send` like `Vpn.notifyFailure` (`Vpn.qml:96-98`) |

**Logging in.** `tailscale up` on a logged-out node blocks and prints the login URL on stderr.
- A separate `loginProc` reads stderr with a `SplitParser`, and the first `https://login.tailscale.com/…`
  line sets `authUrl`.
- The panel shows the URL with `copy`, `open` (`xdg-open` through `execDetached`) and `cancel`.
- Closing the panel doesn't kill `loginProc`, and only one runs at a time.

David is already the operator. The not-operator message is for other machines.

### 9.3 Panel: `modules/ii/tailscale/TailscalePanel.qml` (kit parts only)

**Frame.** `H.HWindow { label: "tailscale: ~/net" }`, 620 px wide like `SessionsPanel.qml:67`.
- It imports only the haiiro kit and the local JS, never `qs.services`.
- Every press leaves as a signal (the `SessionsPanel.qml:10-12` rule). The scope wires it to the
  service.
- Variant: `pine` normally, `gold` when logged out or awaiting approval, `love` when the daemon is
  down or an error is shown.
- Footer hints: `enter act`, `c copy`, `s ssh` (only on device rows), `esc close`.
- Note: "Mod+T closes".

**Sections**, each opened by an `H.HRule` and an `H.HLabel`:

1. **Status.**
   - An `H.PromptLine` (`~/net`, `tailscale status`).
   - The state text: `connected · <tailnet>`, `stopped`, `not logged in` or `daemon not running`.
   - One `H.InkButton`: `connect` in c3 when off, or a flat c1 `disconnect` when on. That keeps it
     to at most one c3 button.
   - In a fatal state (logged out, daemon down, missing, not operator) only this section shows,
     with its message or the login `CodeBlock`.
2. **This device.** `name · 100.x.y.z` with a flat `copy` button (`shift+c` copies the DNS name),
   then non-interactive `H.Chip`s: `ssh`, `exit` (when it offers itself), the OS and each tag.
3. **Exit node.**
   - An `H.SettingRow` showing the current node or "none", with a flat `clear` button.
   - The picker: the `own` nodes, then one country row per Mullvad country (`H.ListRow` with a count
     `H.Chip` and `+`/`-`).
   - Only one country is expanded at a time, the active node's by default. Its nodes are indented
     `H.ListRow`s.
   - The active node shows an `in use` chip. Offline nodes are dimmed.
   - "allow LAN access" is an `H.SettingRow` with an interactive `H.Chip`, disabled while no exit
     node is set.
4. **Devices.** One `H.ListRow` per device:
   - a `●` in pine (online) or muted (offline);
   - the name;
   - `os · 100.x` when online, or `os · seen 3h ago` when offline;
   - flat `copy` and `ssh` buttons. `ssh` is disabled when offline and hidden on this device's own
     row.
   - The selected row shows `H.Keycap`s (`ListRow.qml:7-8`).
5. **Empty and long lists.** With no devices: "No other devices on this tailnet." With many:
   `HWindow` sizes to its content and doesn't scroll (`HWindow.qml:35-36`). So the panel body sits in
   a `Flickable` capped at 70 % of the screen height, and the selected row is kept in view.

**Keyboard** (as `SessionsPanel.qml:69-83`: `Shortcut` for Up/Down, `Keys.onPressed` for the rest):
- `Up`/`Down` move through one flat list of focusable rows, wrapping. `Left`/`Right` collapse or
  expand a country.
- `Enter` acts on the row under the cursor:
  - connect or disconnect;
  - set the exit node, or clear it if it's already active;
  - expand a country;
  - toggle LAN access;
  - ssh to a device.
- `c` copies, `s` runs ssh, `r` refreshes, `Esc` closes. Modified keys are ignored. There's no armed
  delay, because nothing is destructive.
- The cursor and row-flattening logic (`moveCursor`, `flattenRows`) live in the JS, so they're tested.

**ssh.** The scope runs `Config.options.apps.terminal` (`kitty -1`, `Config.qml:103`) with
`ssh <short name>`, single-quoted because names come from the tailnet. The panel then closes, the
same way `showDiff` does in `Sessions.qml:84-92`. The tailnet's `ssh` rule decides whether it's
allowed; a refusal shows in kitty.

### 9.4 Files

**New:**

| File | Purpose |
| --- | --- |
| `services/Tailscale.qml` | the singleton (9.2) |
| `modules/ii/tailscale/Tailscale.qml` | the scope: `PanelWindow` (`namespace: "quickshell:tailscale"`, `keyboardFocus: OnDemand`), `GlobalFocusGrab`, `H.PixelTransition`, `IpcHandler { target: "tailscale" }` with toggle/open/close, `CompositorGlobalShortcut { name: "tailscaleToggle" }`. Same structure as `modules/ii/claude/Sessions.qml:166-262` |
| `modules/ii/tailscale/TailscalePanel.qml` | the panel (9.3) |
| `modules/ii/tailscale/TailscaleState.qml` | singleton with `open`, like `SessionsState.qml` |
| `modules/ii/tailscale/TailscaleParse.js` | `parse`, `classify`, `cmd`, `groupExit`, `relTime`, `shellQuote`, `moveCursor`, `flattenRows` |
| `modules/ii/tailscale/TailscaleMock.qml` | `TAILSCALE_MOCK=1` stand-in for screenshots, like `SessionsMock.qml` |
| `modules/ii/tailscale/tests/tailscaleParse.test.mjs`, `tests/fixtures/*.json`, `tests/fake/tailscale` | tests (9.5) |

**Changed:**

| File | Change |
| --- | --- |
| `nix/shell-binds.nix` (after `:55`) | `"Mod+T" = trigger "tailscaleToggle";` |
| `panelFamilies/IllogicalImpulseFamily.qml` (`:25`, after `:66`) | `import qs.modules.ii.tailscale` and `PanelLoader { component: Tailscale {} }`. Optionally hecate-only with `extraCondition: WM.compositor === "hecate"` (as `AltTab`, `:55`) |
| `docs/keybinds.md` | add the row to the shell table (after `:100`); take `Mod+T` out of `:121`'s "left out" sentence and `:181`'s personal example; update `:170` |
| `nix/checks.nix:70-72` | extend the `shell-js` glob to `modules/ii/tailscale/tests/*.test.mjs`, or the new tests never run in CI |

`ShortcutRegistry.qml` needs **no** change. v2 was wrong there: `CompositorGlobalShortcut`
registers itself (`CompositorGlobalShortcut.qml:14-15`). `nix/tests/keybind-docs.py` fails if the
binding and the docs disagree, so the docs edits keep it green.

### 9.5 Tests

The repo has no QML unit tests. The suite is `node --test` over pure JS (`nix/checks.nix:69-72`),
so all logic sits in `TailscaleParse.js`.

**Fixtures**, recorded on the PC with `tailscale status --json`, with keys, IPs, emails and the
tailnet name replaced by documentation values:
1. `logged-out.json`
2. `connected-no-exit.json`: two peers, one offline.
3. `connected-mullvad.json`: an active Mullvad node, other nodes in two countries.
4. `many-peers.json`: about 300 peers, generated in the test.
5. Broken input, inline in the test: `""`, `null`, `{}`, truncated JSON, `Peer: null`, an unknown
   state.

**Cases:**
- The state mapping.
- Self IPs and short names.
- The three Mullvad rules; the `own` group isn't Mullvad.
- Grouping and sorting; `containsActive`.
- Finding the active node by `ID` and by the IP fallback.
- The device list: Mullvad excluded, sort order, `lastSeen` (with `0001-01-01` meaning never).
- Broken input never throws.
- `many-peers` parses in under ~200 ms and gives stable JSON across two calls.
- `classify` on every stderr case.
- `cmd.*` gives exact argv lists.
- `shellQuote` keeps `a'b` and names containing `;` as one argument.
- `moveCursor` and `flattenRows`.

**Fake `tailscale`** (POSIX sh):
- It logs its argv to `$TAILSCALE_FAKE_LOG`, and `status --json` prints `$TAILSCALE_FIXTURE`.
- Actions exit 0. `TAILSCALE_FAKE_FAIL=operator|daemon|generic` makes them fail with the matching
  stderr.
- `up` while logged out prints a fake login URL and sleeps.
- `debug prefs` prints `{"ExitNodeAllowLANAccess": false}`.
- A node test runs it and compares the argv log with `cmd.*`.

**Screenshots.** The harness in project files `haiiro-sessions-panel/harness/shot.sh` works like
this:
- It copies the shell and patches the family loader with `sed`.
- It runs headless sway with pixman at 1440×900, plus `qs`.
- It drives the panel over IPC and takes a `grim` shot after each step.

Its tool paths point into a scratchpad that no longer exists, so rebuild them from nixpkgs first
(sway, grim, quickshell, qmllint). Then:
- put the fake first on `PATH`;
- do one run per fixture.

Keyboard input doesn't reach surfaces in headless sway, which is why the cursor logic is covered by
node tests instead. Commit the harness into the repo (e.g. `shell/end4-pC/scripts/headless/`) as
part of this PR, so the next panel doesn't have to rebuild it.

### 9.6 Build order

1. Record the fixtures on the PC, including `debug prefs` and the field that shows SSH.
2. `TailscaleParse.js` and its tests, then the fake binary.
3. `services/Tailscale.qml` and `TailscaleState.qml`.
4. The panel and scope against `TailscaleMock.qml`, then screenshots per fixture.
5. Binding, loader and docs. Then run `keybind-docs.py`, the shell lint and `node --test`.

### 9.7 What the design board must show

At 620 px, with the frame variant noted:
1. Connected, no exit node (pine): all sections; 3–5 devices with one offline ("seen 3h ago"); the
   `ssh` chip; a selected row with keycaps.
2. Connected through a Mullvad node (pine): `in use` chip, its country expanded, LAN access on and
   off, an offline exit node dimmed.
3. The exit picker collapsed and expanded: `own` plus 6 countries with counts, one opened with 4
   nodes.
4. Many peers: the panel at its height cap, the scroll position, the cursor kept in view.
5. Disconnected: a gold `connect`, the sections below dimmed.
6. Logged out (gold): the login URL with `copy`, `open`, `cancel`.
7. Daemon not running (love), and not operator (love, with the `sudo` command).
8. Busy (buttons dimmed) and a transient failure line.
9. No other devices, and tailscale not installed.
10. Copy feedback. The kit has no toast; for example, `copy` turns into `copied` for 1.5 s.
11. The keyboard cursor in each section, and how the footer hints change per row type.

## 10. Delivery

### 10.1 Pull requests

| # | Repo | Contents | Depends on |
| --- | --- | --- | --- |
| 1 | hecate | zellij and starship templates (§7.1) | none |
| 2 | cakeos | WoL (§3), server module (§4), remote mode (§5), `awake`/`keep` (§6), zellij + theme wiring (§7) | none: the theme wiring is guarded and stays a no-op until cakeos locks a hecate with PR 1 |
| 3 | hecate | virtual outputs and physical-only wake (§8a), then the Tailscale popup (§9) after its design board | the Sunshine protocol check (§12.1) before 8a starts |
| 4 | cakeos | Sunshine (§8b) | 3 merged and locked |

PR 2 already calls `cakeos-stream-active` and stops `sunshine.service`. Both are no-ops until PR 4.

### 10.2 Build tasks, agents and effort

Every task runs as a `general-purpose` agent; the model and effort columns are the choice per task.
Reviews are separate agents that get the code, not the implementer's summary. Tasks in the same PR
with no dependency between them run in parallel.

| Task | PR | What | Needs | Model, effort |
| --- | --- | --- | --- | --- |
| T1 | 1 | `nix/haiiro/zellij/haiiro.kdl`, `nix/haiiro/starship/starship.nix`, docs (§7.1) | – | Sonnet, medium |
| W1 | 2 | WoL options and config in `mainframe.nix` (§3) | – | Sonnet, medium |
| W2 | 2 | server module, package, script, script tests with stubs (§4) | – | Opus, medium |
| R1 | 2 | `cakeos-remote.nu` + nushell tests with `fakes/` (§5f, §5j.4) | – | Opus, high |
| R2 | 2 | `cakeos-remote-root.py` + `test_root.py` (§5g, §5j.3) | – | Opus, high |
| R3 | 2 | `mainframe-remote.nix`: options, packaging, units, polkit, linger, Tailscale SSH (§5d, §5e, §5h) | R1, R2 file names | Opus, high |
| R4 | 2 | `scripts/awake`, `scripts/keep` (§6) | – | Sonnet, medium |
| Z1 | 2 | `programs.zellij` in `cli.nix`, `hecate/theme/{zellij,starship}.nix` (§7) | – | Sonnet, low |
| V2 | 2 | evaluate every preset with Mainframe on and off, `nix build` the units and server module (§3/§4/§5 validation) | all of PR 2 | Sonnet, low |
| X2 | 2 | review of PR 2 | V2 | Opus, high |
| H1 | 3 | IPC types, CLI, server stubs, docs (§8a.7) | – | Sonnet, medium |
| H2 | 3 | `virtual_output.rs`: registry, mode change, timerfd clock, tick, render routing, heads, power skip (§8a.1–8a.4, 8a.6) | H1 | Opus, high |
| H3 | 3 | screencopy pacing and capture bookkeeping (§8a.5) | H2 | Sonnet, medium |
| H4 | 3 | takeover, restore, pointer confinement (§8a.8) | H2 | Opus, high |
| H5 | 3 | input origin, physical-only wake, release on wake (§8a.9, 8a.10, §11 decision 2) | H4 | Sonnet, medium |
| H6 | 3 | the tests in §8a.12, written alongside H2–H5 | – | Sonnet, medium |
| H8 | 3 | *only if §12.1 says so and David agrees:* GBM swapchain + `zwlr_export_dmabuf_manager_v1` for virtual outputs (§8a.3) | H2 | Opus, high |
| D9 | 3 | Tailscale popup design board (§9.7) | fixtures from §12.1 | Opus, high |
| S1 | 3 | `TailscaleParse.js` + `node --test`, fake binary (§9.1, §9.5) | – | Sonnet, medium |
| S2 | 3 | `services/Tailscale.qml`, panel, binding, loader, docs (§9.2–9.4) | D9 approved, S1 | Opus, high |
| X3 | 3 | review of PR 3: clippy, fmt, the tty path by reading (CI can't run it), shell lint | all of PR 3 | Opus, high |
| C1 | 4 | `stream.nix`: options, helpers, `services.sunshine` (§8b) | 3 locked | Sonnet, medium |
| C3 | 4 | evaluation and review of PR 4 (§8c) | C1 | Sonnet, medium |

Why these picks: Opus at high effort where a mistake is subtle and only shows up on the real PC
(Smithay rendering and clocks, logind and polkit, window bookkeeping, the root watcher). Sonnet
where the spec is close to final code or the task is mechanical. The whole set fits the
"under 10 agents at once" guideline if PRs 2 and 3 run one after the other.

## 11. Decisions

### 11.1 Approved (2026-12-02)

v2's ten changes: remote mode may start by itself after a NIC wake; only blocking inhibitors count;
flag and timer at user level with a narrow polkit rule; `cakeos-return` refuses outside remote mode;
outputs off through seat0's active session; physical input stops Sunshine; `wake-mainframe --stream`
and `--no-remote`; `keep` subcommands; no wake button in the popup; four PRs.

### 11.2 New in v3, for David

Each has a recommendation; the build follows it unless David says otherwise.

1. **If Sunshine needs wlr-export-dmabuf** (§12.1): add it to hecate for virtual outputs only (H8),
   which reverses "Not planned" in `docs/protocols.md:93`, or use portal capture. *Recommended:
   decide after the check; prefer portal if it runs without the chooser, otherwise H8.*
2. **One wake rule for hecate and the watcher.** Today hecate wakes on any physical event, the
   watcher only on a key, button, wheel or 10 units of motion within 1 s. A 1 px nudge would light
   the monitors, and with a stream running it would end the stream. *Recommended: hecate uses the
   watcher's rule for `wake_outputs_on_input` (H5).*
3. **Virtual outputs take over only when every monitor is off**, and put every window back exactly
   when removed (§8a.8). Added at the desk, it's just an extra output. *Recommended: yes.*
4. **SSH without a terminal** (scp, rsync, `ssh universe cmd`) keeps the PC awake while it runs
   (§5b, [F7]). *Recommended: yes.*
5. **Streaming needs your hecate session.** It's on only with the hecate desktop and fails cleanly at
   the greeter (§8b.1, §8e.8). *Recommended: accept.*
6. **Tick-aligned capture** adds up to one frame (about 4 ms at 120 Hz) for even pacing (§8a.5).
   *Recommended: yes, measure it in Moonlight's overlay.*
7. **Mod+T** may clash with a personal bind (§9). *Recommended: check before S2; move the personal
   bind if needed.*

Notes, no decision needed: linger is turned on for `majo` (the flag and `keep` jobs must outlive
every login, [F2]); NIC-wake detection ships off and is turned on once §12.1's counter test passes.

## 12. Still to check

### 12.1 On the PC, before building

- **Wake counter:** `grep . /sys/class/wakeup/*/{name,wakeup_count}` before and after a WoL wake,
  and again after a keyboard wake. The counter that moves only for WoL goes into
  `remote.wakeCounters` (§5c).
- **No-terminal SSH:** while `ssh universe sleep 30` runs, does `loginctl list-sessions` show a
  session with no TTY? (§5b, [F7])
- **Non-interactive PATH:** `ssh universe 'which cakeos-remote; echo $PATH'` once PR 2 is in; if
  `/run/current-system/sw/bin` is missing, the server calls the absolute path ([F15]).
- **Sunshine's protocols** (blocks PR 3's §8a):
  `strings "$(nix build --no-link --print-out-paths nixpkgs#sunshine)/bin/sunshine" | grep -oE 'zwlr_(export_dmabuf|screencopy)_manager_v1|ext_image_copy_capture_manager_v1|portal' | sort -u`
- **GPU:** `ls -l /dev/dri/by-path/` for the RX 7600's render node, and whether an iGPU is present.
- **Mod+T:** in your personal binds.
- **Tailscale fixtures** for the popup: `tailscale status --json` and `tailscale debug prefs`, with
  and without an exit node (§9.6).

### 12.2 On the PC, after each PR

- **PR 2:** the WoL checks in §4.5, the 15 steps in §5j, `echo $SSH_CONNECTION` over Tailscale SSH
  (§7.5), and `systemctl --user list-units` at the greeter to see what linger started ([F17]).
- **PR 3:** the virtual-output checks in §8d (vkcube at 120 fps, windows back in place).
- **PR 4:** the Moonlight checklist in §8d.

### 12.3 Open

- Should the PC also wake from **power-off** (S5)? Nothing extra in Nix if the BIOS allows it;
  untested.
