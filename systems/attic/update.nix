# The update check. Every hour the timer runs `cakeos-attic-update check --notify`, which
# skips itself while the last check is younger than settings' updates.check_interval_hours
# (the interval is a runtime setting, the timer can't follow it without a rebuild). A newer
# appliance build is announced on Discord and shown in the dashboard; nothing is applied.
# Applying is the dashboard's button (through ctl) or `cakeos-attic-update apply` over SSH.
#
# Off until the update crate has a Nix file (options.nix).
{
    config,
    lib,
    ...
}:
let
    cfg = config.cakeos.attic;
    update = cfg.packages.update;
in
lib.mkIf (update != null) {
    systemd.services.cakeos-attic-update = {
        description = "Check for a CakeOS Attic update";
        wants = [ "network-online.target" ];
        after = [
            "network-online.target"
            "cakeos-attic-render.service"
        ];
        path = [ config.nix.package ];
        serviceConfig = {
            Type = "oneshot";
            ExecStart = "${lib.getExe' update "cakeos-attic-update"} check --notify";
            # It keeps /var/lib/cakeos-attic/update-state.json (0644, no secrets: the
            # dashboard reads it) and reads secrets.env for the webhook, so it runs as root.
        };
    };

    systemd.timers.cakeos-attic-update = {
        wantedBy = [ "timers.target" ];
        timerConfig = {
            OnBootSec = "10min";
            OnUnitActiveSec = "1h";
            Persistent = true;
            RandomizedDelaySec = "5min";
        };
    };

    environment.systemPackages = [ update ];
}