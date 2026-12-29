# Steam's own "Check for updates" in the gamescope session updates CakeOS
# (hecate's programs.hecate.gaming.steamSession.update). Steam's sandbox can't become
# root, so the update is this unit, and polkit lets the primary user start it (and only
# start it) without a password. It takes nothing from Steam or the user: always the
# latest CakeOS, always for the next restart (`--mode boot`), never into the running
# system. The shell then asks to restart, over Steam.
{
  config,
  lib,
  options,
  pkgs,
  ...
}:
let
  unit = "cakeos-steam-update.service";
  dir = "/run/cakeos-steam-update";
  updater = "${lib.getExe pkgs.nushell} ${../../../scripts/update-cakeos}";

  # 0: there is an update, 7: there is none, 1: couldn't tell.
  check = pkgs.writeShellScript "cakeos-steam-update-check" ''
    export PATH=${
      lib.makeBinPath [
        pkgs.coreutils
        pkgs.git
        config.nix.package
      ]
    }
    status=$(${updater} check --json) || exit 1
    # `behind` is null when the installed version is unknown: that is an update too.
    case $(${lib.getExe pkgs.jq} -r 'if has("behind") then .behind // "unknown" else "error" end' <<<"$status") in
    0) exit 7 ;;
    "" | error) exit 1 ;;
    esac
  '';
in
{
  # Guarded until the locked hecate has the option.
  config =
    lib.optionalAttrs
      (lib.hasAttrByPath [ "programs" "hecate" "gaming" "steamSession" "update" ] options)
      (
        lib.mkIf (config.cakeos.desktop == "hecate" && builtins.elem "gaming" config.cakeos.groups) {
          programs.hecate.gaming.steamSession.update = {
            inherit check unit;
            log = "${dir}/log";
            # What update-cakeos prints before nixos-rebuild.
            begins = "==> Rebuilding";
          };

          systemd.tmpfiles.rules = [ "d ${dir} 0755 root root -" ];

          systemd.services.${lib.removeSuffix ".service" unit} = {
            description = "Install the latest CakeOS for the next restart (asked for in Steam)";
            restartIfChanged = false;
            unitConfig.X-StopOnRemoval = false;
            serviceConfig = {
              Type = "oneshot";
              # A game may be running.
              CPUWeight = 20;
              IOWeight = 20;
            };
            environment =
              config.nix.envVars
              // config.networking.proxy.envVars
              // {
                HOME = "/root";
              };
            path = [
              pkgs.git
              pkgs.rsync
              config.nix.package
              "/run/current-system/sw"
            ];
            # The journal keeps it, and the user's side reads how far it is from the log.
            script = ''
              set -o pipefail
              ${updater} apply --mode boot 2>&1 | tee ${dir}/log
            '';
          };

          security.polkit.enable = true;
          security.polkit.extraConfig = ''
            // Steam's "Check for updates" (modules/desktops/hecate/steam-update.nix)
            polkit.addRule(function (action, subject) {
                if (subject.user == "${config.cakeos.primaryUser}" &&
                    action.id == "org.freedesktop.systemd1.manage-units" &&
                    action.lookup("unit") == "${unit}" &&
                    action.lookup("verb") == "start")
                    return polkit.Result.YES;
                return polkit.Result.NOT_HANDLED;
            });
          '';
        }
      );
}
