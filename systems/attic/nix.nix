# Nix on the appliance. Updates arrive as a store path CI already built and pushed to this
# appliance's own cache, so nix.conf includes the rendered /run/cakeos-attic/nix.conf
# (our cache and its public key, once setup knows it). `!include` skips a missing file, so a
# boot before the first render still works. nix-daemon reads it at start: it is ordered after
# the render, and ctl restarts it when the file changes.
#
# No system.autoUpgrade: applying an update is always a person's call (cakeos-attic-update).
{ config, pkgs, ... }:
let
    cfg = config.cakeos.attic;

    # Keep the last few system generations (what Roll back goes to) and drop the rest. Not
    # nix.gc's --delete-older-than: after an update the previous generation is as old as the
    # last update, and it is the one rollback needs.
    gc = pkgs.writeShellScript "cakeos-attic-gc" ''
        set -eu
        ${config.nix.package}/bin/nix-env -p /nix/var/nix/profiles/system --delete-generations +5
        exec ${config.nix.package}/bin/nix-store --gc
    '';
in
{
    nix = {
        channel.enable = false;
        settings = {
            experimental-features = [
                "nix-command"
                "flakes"
            ];
            trusted-users = [ "root" ];
            # Only root talks to the daemon (updates run as root); the kiosk user does not.
            allowed-users = [ "root" ];
            auto-optimise-store = true;
        };
        extraOptions = ''
            !include ${cfg.runDir}/nix.conf
        '';
    };

    systemd.services.cakeos-attic-gc = {
        description = "Drop old system generations and collect garbage";
        serviceConfig = {
            Type = "oneshot";
            ExecStart = gc;
            Nice = 19;
            IOSchedulingClass = "idle";
        };
    };
    systemd.timers.cakeos-attic-gc = {
        wantedBy = [ "timers.target" ];
        timerConfig = {
            OnCalendar = "weekly";
            Persistent = true;
            RandomizedDelaySec = "1h";
        };
    };
}