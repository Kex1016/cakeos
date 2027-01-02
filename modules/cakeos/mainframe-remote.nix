{
    lib,
    config,
    pkgs,
    ...
}:

# Remote mode for the Mainframe PC (docs/plans/wake-on-lan.md §5): monitors off
# while it is used over Tailscale SSH, back to normal on physical input, and to
# sleep after an idle period or on `cakeos-return`.
#
#   cakeos-remote / cakeos-return  the user CLI (remote/cakeos-remote.nu)
#   cakeos-remote-root             the root helper: input watcher, sleep hooks,
#                                  hecate outputs (remote/cakeos-remote-root.py)
#   awake / keep                   sleep inhibitors (scripts/; also linked into
#                                  ~/.local/bin by essentials.nix)
#
# All of them go into systemPackages: the waking server runs
# `ssh <user>@<pc> cakeos-remote start` non-interactively, and that shell never
# sees ~/.local/bin.
let
    mf = config.cakeos.mainframe;
    cfg = mf.remote;
    user = config.cakeos.primaryUser;
    sd = config.systemd.package;
    binPath = lib.makeBinPath [
        sd
        pkgs.coreutils
        pkgs.procps
    ];
    # NixOS gives every unit, user units included, a PATH of only coreutils,
    # findutils, grep, sed and systemd. The idle tick still has to find
    # commands from systemPackages (`cakeos-stream-active`, plan §8b.4).
    sysPath = "/run/current-system/sw/bin";
    # Tailscale SSH runs a command (`ssh pc cmd`) through `su -l`, which has no pam_systemd
    # and clears the environment, so XDG_RUNTIME_DIR is unset and `systemctl --user` /
    # `systemd-run --user` can't find the user bus. Linger keeps /run/user/<uid> there.
    # The scripts set it themselves too, for their unwrapped copies in ~/.local/bin.
    runtimeDir = "--run 'export XDG_RUNTIME_DIR=\${XDG_RUNTIME_DIR:-/run/user/$(id -u)}'";

    tools =
        pkgs.runCommand "cakeos-remote"
            {
                nativeBuildInputs = [
                    pkgs.makeWrapper
                    pkgs.nushell
                ];
                meta.mainProgram = "cakeos-remote";
            }
            ''
                install -Dm755 ${./remote/cakeos-remote.nu} $out/libexec/cakeos-remote
                install -Dm755 ${../../scripts/awake} $out/libexec/awake
                install -Dm755 ${../../scripts/keep} $out/libexec/keep
                export HOME=$TMPDIR
                for f in $out/libexec/*; do
                    substituteInPlace $f --replace-fail "#!/usr/bin/env nu" "#!${lib.getExe pkgs.nushell}"
                    nu --no-config-file -c "nu-check --debug '$f'"
                done
                substituteInPlace $out/libexec/cakeos-remote --replace-fail "@self@" "$out/bin/cakeos-remote"
                makeWrapper $out/libexec/cakeos-remote $out/bin/cakeos-remote --prefix PATH : ${binPath} --suffix PATH : ${sysPath} ${runtimeDir}
                makeWrapper $out/libexec/cakeos-remote $out/bin/cakeos-return --prefix PATH : ${binPath} --suffix PATH : ${sysPath} ${runtimeDir} --add-flags return
                makeWrapper $out/libexec/awake $out/bin/awake --prefix PATH : ${binPath} ${runtimeDir}
                makeWrapper $out/libexec/keep $out/bin/keep --prefix PATH : ${binPath} ${runtimeDir}
            '';

    root =
        pkgs.writers.writePython3Bin "cakeos-remote-root"
            {
                libraries = [ pkgs.python3Packages.evdev ];
                # flakeIgnore becomes `flake8 --ignore`, which replaces flake8's
                # default list rather than extending it: without the defaults
                # (E121 … W504) W503 and W504 would both be on, and no line could
                # break around a binary operator. On top: long lines and the
                # compact one-liners (`try: x`, `a; b`, lambda assignment,
                # `import a, b`).
                flakeIgnore = [
                    "E121"
                    "E123"
                    "E126"
                    "E226"
                    "E24"
                    "E704"
                    "W503"
                    "W504"
                    "E501"
                    "E701"
                    "E702"
                    "E731"
                    "E401"
                ];
            }
            (
                lib.replaceStrings
                    [
                        "@user@"
                        "@remote@"
                        "@counters@"
                        "@detect@"
                    ]
                    [
                        user
                        (lib.getExe tools)
                        (lib.concatStringsSep " " cfg.wakeCounters)
                        (if cfg.detectNicWake then "1" else "0")
                    ]
                    (builtins.readFile ./remote/cakeos-remote-root.py)
            );

    # systemd.user units are installed for every user manager, the greeter's
    # included; these belong to the primary user only.
    userUnit = extra: lib.recursiveUpdate { unitConfig.ConditionUser = user; } extra;
in
{
    options.cakeos.mainframe.remote = {
        enable = lib.mkOption {
            type = lib.types.bool;
            default = mf.enable;
            defaultText = lib.literalExpression "config.cakeos.mainframe.enable";
            description = ''
                Remote mode (docs/plans/wake-on-lan.md §5): `cakeos-remote start`
                turns the monitors off and keeps the PC up for Tailscale SSH;
                physical input ends it, and the PC sleeps after `idleMinutes`
                without remote activity or on `cakeos-return`.
            '';
        };

        idleMinutes = lib.mkOption {
            type = lib.types.ints.between 2 1440;
            default = 30;
            description = ''
                Minutes without remote activity (typing in a remote session, a
                session without a terminal, a blocking sleep inhibitor, a live
                `keep` job, a Moonlight stream) before remote mode puts the PC to
                sleep. A warning goes to the remote terminals a minute before.
            '';
        };

        detectNicWake = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = ''
                Enter remote mode by itself after a wake that `wakeCounters`
                attributes to the network card. Turn it on once the counter test
                on the PC (plan §12.1) shows which counter rises on a WoL wake and
                only then. Off, every wake is treated as a normal one and the
                waking server starts remote mode itself.
            '';
        };

        wakeCounters = lib.mkOption {
            type = lib.types.listOf lib.types.str;
            default = [ "/sys/class/net/en*/device/power/wakeup_count" ];
            example = [ "/sys/class/wakeup/wakeup12/wakeup_count" ];
            description = ''
                Globs of wakeup counters saved before sleep and compared after
                resume; any that rose means the network card woke the PC. The
                wake may be counted on the PCIe root port or an ACPI GPE instead
                of the NIC, so check `grep . /sys/class/wakeup/*/{name,wakeup_count}`
                after a WoL wake and after a keyboard wake.
            '';
        };
    };

    config = lib.mkIf (mf.enable && cfg.enable) {
        environment.systemPackages = [
            tools
            root
        ];

        # Read by cakeos-remote; mainframe.nix writes the rest of this file
        # (types.lines, so the two merge).
        environment.etc."cakeos/mainframe".text = ''
            remote=true
            remote_idle_minutes=${toString cfg.idleMinutes}
            remote_user=${user}
            remote_desktop=${config.cakeos.desktop}
        '';

        # The flag in /run/user/<uid> and the `keep` jobs must outlive every
        # login, including the last SSH logout at the greeter (plan F2).
        users.users.${user}.linger = true;

        # Tailscale SSH is the only SSH (plan §5h): nixpkgs' tailscaled-set
        # oneshot runs `tailscale set --ssh` after tailscaled starts.
        # Tailscale SSH authenticates the source node, not a key or a Unix user on
        # it: whatever the tailnet policy lets in gets a shell here with no
        # prompt. Allow only `users: ["${user}"]` (never root), from the tagged
        # waking server, and keep that server single-purpose (CLAUDE.md).
        services.tailscale.extraSetFlags = [ "--ssh" ];

        systemd.tmpfiles.rules = [ "d /run/cakeos-remote-sleep 0700 root root -" ];

        # Suspend from the user manager (no session there), take a blocking sleep
        # inhibitor (the hold, `awake`) from there or from a seatless SSH session,
        # and start/stop the root watcher, for the primary user only (plan F16).
        # logind (systemd 262) checks inhibit-block-sleep for every block inhibitor, and
        # outside an active local session that needs admin auth by default.
        # suspend-ignore-inhibit is deliberately not granted.
        security.polkit.enable = true;
        security.polkit.extraConfig = ''
            // cakeos remote mode (modules/cakeos/mainframe-remote.nix)
            polkit.addRule(function (action, subject) {
                if (subject.user != "${user}") return polkit.Result.NOT_HANDLED;
                if (action.id == "org.freedesktop.login1.suspend" ||
                    action.id == "org.freedesktop.login1.suspend-multiple-sessions" ||
                    action.id == "org.freedesktop.login1.inhibit-block-sleep")
                    return polkit.Result.YES;
                if (action.id == "org.freedesktop.systemd1.manage-units" &&
                    action.lookup("unit") == "cakeos-remote-watch.service" &&
                    (action.lookup("verb") == "start" || action.lookup("verb") == "stop"))
                    return polkit.Result.YES;
                return polkit.Result.NOT_HANDLED;
            });
        '';

        # Root: powers off the outputs of seat0's active compositor, and ends
        # remote mode on physical input. Started by `cakeos-remote start` (and
        # so by the resume hook); exits once the flag is gone. Not wanted by
        # anything, so a reboot always comes back in normal mode.
        systemd.services.cakeos-remote-watch = {
            description = "cakeos remote mode: monitors off, back to normal on physical input";
            path = [ sd ];
            serviceConfig = {
                ExecStart = "${lib.getExe root} watch";
                Restart = "on-failure";
                RestartSec = 2;
            };
        };

        systemd.services.cakeos-remote-presleep = {
            description = "cakeos remote mode: save wakeup counters before sleep";
            wantedBy = [ "sleep.target" ];
            before = [ "sleep.target" ];
            serviceConfig = {
                Type = "oneshot";
                ExecStart = "${lib.getExe root} presleep";
            };
        };

        systemd.services.cakeos-remote-resume = {
            description = "cakeos remote mode: decide what a wake means";
            wantedBy = [ "suspend.target" ];
            after = [ "suspend.target" ];
            path = [ sd ];
            serviceConfig = {
                Type = "oneshot";
                ExecStart = "${lib.getExe root} resume";
            };
        };

        # User: a block inhibitor so the desktop shell's own idle-suspend can't
        # fire mid-session; only the remote idle timer decides (plan F1). Type=simple,
        # so `start` succeeds even when logind refuses the lock: the restart keeps
        # the failure visible (`cakeos-remote status` shows the hold's state).
        systemd.user.services.cakeos-remote-hold = userUnit {
            description = "cakeos remote mode: only the remote idle timer puts the PC to sleep";
            serviceConfig = {
                ExecStart = "${sd}/bin/systemd-inhibit --what=sleep --mode=block --who=cakeos-remote '--why=remote mode decides when to sleep' ${pkgs.coreutils}/bin/sleep infinity";
                Restart = "on-failure";
                # Growing to five minutes: a refusal that lasts is still shown, less often.
                RestartSec = 10;
                RestartSteps = 5;
                RestartMaxDelaySec = 300;
            };
        };

        systemd.user.services.cakeos-remote-idle = userUnit {
            description = "cakeos remote mode: idle check";
            serviceConfig = {
                Type = "oneshot";
                ExecStart = "${lib.getExe tools} tick";
            };
        };

        systemd.user.timers.cakeos-remote-idle = userUnit {
            description = "cakeos remote mode: idle check every minute";
            timerConfig = {
                OnActiveSec = "1min";
                OnUnitActiveSec = "1min";
                AccuracySec = "5s";
            };
        };

        # Started by the root watcher (systemctl --user --machine=<user>@) on
        # physical input: stops the timer, the hold and Sunshine.
        systemd.user.services.cakeos-remote-end = userUnit {
            description = "cakeos remote mode: end on physical input";
            serviceConfig = {
                Type = "oneshot";
                ExecStart = "${lib.getExe tools} end --reason input";
            };
        };
    };
}
