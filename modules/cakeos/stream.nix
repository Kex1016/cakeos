{
    lib,
    config,
    pkgs,
    ...
}:

# On-demand Sunshine for the Mainframe PC (docs/plans/wake-on-lan.md §8b). Remote mode starts it
# (`cakeos-remote start --stream`, `wake-mainframe --stream`) and every way out of remote mode
# stops it. Each Moonlight app adds a hecate virtual output named SUNSHINE at the client's size
# and rate before the stream and removes it afterwards, so the monitors stay dark and the windows
# go back where they were. Facts checked against the pinned Sunshine (2026.914):
# - `capture = "wlr"` binds wlr-screencopy (Sunshine still calls it WLR_EXPORT_DMABUF inside),
#   which hecate has; `output_name` matches the xdg_output name first, then an index.
# - prep-cmds run without a shell, with SUNSHINE_CLIENT_{WIDTH,HEIGHT,FPS} in the environment;
#   a `do` that exits non-zero aborts the launch; undo runs on quit and when Sunshine stops.
# - Linux input goes through libvirtualhid: mouse, keyboard and the Xbox pads are uinput
#   (/sys/devices/virtual/input/, which hecate and the remote watcher treat as not physical);
#   DualShock/DualSense/Switch pads are uhid and would count as physical input, so `x360`.
let
    mf = config.cakeos.mainframe;
    cfg = mf.stream;
    user = config.cakeos.primaryUser;
    hecate = config.programs.hecate.package;
    outputName = "SUNSHINE";

    # Every run logs to the journal (`journalctl --user -t cakeos-stream-output`): Sunshine
    # throws a prep-cmd's own output away and only logs its exit code.
    streamOutput = pkgs.writeShellApplication {
        name = "cakeos-stream-output"; # Sunshine prep-cmd
        runtimeInputs = [
            hecate
            pkgs.systemd
        ];
        text = ''
            name=${outputName}
            log() { echo "$1" | systemd-cat -t cakeos-stream-output -p "''${2:-info}" 2>/dev/null || echo "$1" >&2; }
            # A whole number above 0, else the fallback.
            num() { case "$1" in "" | *[!0-9]* | 0*) echo "$2" ;; *) echo "$1" ;; esac; }
            case "''${1:-}" in
              add)
                w=$(num "''${SUNSHINE_CLIENT_WIDTH:-}" 1920)
                h=$(num "''${SUNSHINE_CLIENT_HEIGHT:-}" 1080)
                fps=$(num "''${SUNSHINE_CLIENT_FPS:-}" 60)
                # A client that sends millihertz (59940) instead of hertz.
                if [ "$fps" -gt 1000 ]; then fps=$(( (fps + 500) / 1000 )); fi
                if [ "$fps" -gt 480 ]; then fps=60; fi
                log "client ''${SUNSHINE_CLIENT_NAME:-?} asked for ''${SUNSHINE_CLIENT_WIDTH:-?}x''${SUNSHINE_CLIENT_HEIGHT:-?}@''${SUNSHINE_CLIENT_FPS:-?}; adding $name at ''${w}x''${h}@$fps"
                if out=$(hecate msg output-virtual add "$name" "''${w}x''${h}@$fps" 2>&1); then
                  log "added: $out"
                else
                  rc=$?
                  log "hecate refused (exit $rc): $out" err
                  exit "$rc"
                fi
                ;;
              remove)
                if out=$(hecate msg output-virtual remove --if-exists "$name" 2>&1); then
                  log "removed $name"
                else
                  rc=$?
                  log "remove failed (exit $rc): $out" err
                  exit "$rc"
                fi
                ;;
              *) echo "usage: cakeos-stream-output add|remove" >&2; exit 64 ;;
            esac
        '';
    };

    # Exit 0 while a Moonlight client streams: Sunshine only captures while one does, and hecate
    # reports how long ago a virtual output was last captured. The idle tick calls it (§8b.4).
    streamActive = pkgs.writeShellApplication {
        name = "cakeos-stream-active";
        runtimeInputs = [
            hecate
            pkgs.jq
        ];
        text = ''
            hecate msg --json outputs 2>/dev/null | jq -e \
              '[.[] | .virtual.captured_ms_ago? | select(. != null and . < ${toString (cfg.activeSeconds * 1000)})] | length > 0' >/dev/null
        '';
    };

    # The Steam app's undo. Quitting the stream in Moonlight ends the session with the game in it
    # (hecate-steam still asks Steam to quit first). When Sunshine itself stops, because remote mode
    # ended or the unit failed, nobody asked for that: `--stop` alone leaves a running game up on
    # the PC, and the next stream picks it up again. Needs a hecate whose hecate-steam knows
    # `--force`: an older one refuses it and stops nothing.
    steamStop = pkgs.writeShellApplication {
        name = "cakeos-stream-steam-stop";
        runtimeInputs = [ pkgs.systemd ];
        text = ''
            if [ "$(systemctl --user show -P ActiveState sunshine.service)" = active ]; then
              exec ${hecateSteamBin} --stop --force
            fi
            exec ${hecateSteamBin} --stop
        '';
    };

    addOutput = {
        do = "${streamOutput}/bin/cakeos-stream-output add";
        undo = "${streamOutput}/bin/cakeos-stream-output remove";
    };
    steam = "/run/current-system/sw/bin/steam";
    # hecate's gamescope Steam session (`hecate-steam`), opened on the stream's output at its size
    # and rate; stopping it ends gamescope and the session's Steam. Guarded so a hecate lock
    # without it falls back to desktop Steam's Big Picture.
    session = config.programs.hecate.gaming.steamSession or { };
    hecateSteam = session.enable or false;
    hecateSteamBin = "${session.package}/bin/hecate-steam";
in
{
    options.cakeos.mainframe.stream = {
        enable = lib.mkOption {
            type = lib.types.bool;
            default = mf.enable && mf.remote.enable && config.cakeos.desktop == "hecate";
            defaultText = lib.literalExpression ''config.cakeos.mainframe.remote.enable && config.cakeos.desktop == "hecate"'';
            description = ''
                On-demand Sunshine for Moonlight, started by remote mode
                (`cakeos-remote start --stream`) and reachable over Tailscale only. Needs hecate's
                virtual outputs, so it is off on other desktops.
            '';
        };

        adapter = lib.mkOption {
            type = lib.types.nullOr lib.types.str;
            default = null;
            example = "/dev/dri/renderD128";
            description = ''
                The render node VAAPI encodes on (Sunshine's `adapter_name`). Null lets Sunshine
                pick, which is right with one GPU. With two, use the one hecate renders on.
            '';
        };

        activeSeconds = lib.mkOption {
            type = lib.types.ints.positive;
            default = 90;
            description = ''
                A virtual output captured within this many seconds counts as a Moonlight client
                streaming, which keeps remote mode from putting the PC to sleep.
            '';
        };
    };

    config = lib.mkIf cfg.enable {
        assertions = [
            {
                assertion = config.programs.hecate.enable;
                message = "cakeos.mainframe.stream needs the hecate desktop (virtual outputs).";
            }
        ];

        environment.systemPackages = [
            streamOutput
            streamActive
        ];

        services.sunshine = {
            enable = true;
            autoStart = false; # remote mode starts it (§8b.3)
            openFirewall = false; # tailscale0 is trusted; nothing opens on the LAN
            capSysAdmin = false; # only KMS capture needs it, and KMS can't see a virtual output
            settings = {
                sunshine_name = config.networking.hostName;
                capture = "wlr";
                encoder = "vaapi";
                output_name = outputName;
                address_family = "both"; # MagicDNS may hand Moonlight the fd7a: address
                origin_web_ui_allowed = "pc"; # pair through `ssh -L 47990:localhost:47990`
                gamepad = "x360"; # uinput, not uhid (see the top of this file)
            }
            // lib.optionalAttrs (cfg.adapter != null) { adapter_name = cfg.adapter; };
            applications.apps = [
                {
                    name = "Desktop";
                    image-path = "desktop.png";
                    auto-detach = "true";
                    prep-cmd = [ addOutput ];
                }
            ]
            ++ lib.optional (config.programs.steam.enable && hecateSteam) {
                name = "Steam";
                image-path = "steam.png";
                auto-detach = "true";
                prep-cmd = [
                    addOutput
                    {
                        do = "${hecateSteamBin} --output ${outputName}";
                        undo = "${steamStop}/bin/cakeos-stream-steam-stop";
                    }
                ];
            }
            ++ lib.optional (config.programs.steam.enable && !hecateSteam) {
                name = "Steam Big Picture";
                image-path = "steam.png";
                auto-detach = "true";
                prep-cmd = [
                    addOutput
                    {
                        do = "";
                        undo = "${steam} steam://close/bigpicture";
                    }
                ];
                # Steam is usually running already, so open Big Picture through its URL;
                # undo closes it and leaves Steam running.
                detached = [ "${pkgs.util-linux}/bin/setsid ${steam} steam://open/bigpicture" ];
            };
        };

        # Every user manager gets the unit, the greeter's included; only the primary user streams.
        systemd.user.services.sunshine.unitConfig.ConditionUser = user;
    };
}
