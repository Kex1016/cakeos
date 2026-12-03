# Boot-time render: /var/lib/cakeos-attic (settings.toml + secrets.env) -> /run/cakeos-attic.
# Every service that depends on a setting reads its file from /run, so changing a setting
# never needs a rebuild. cakeos-attic-ctl does the same render on Apply and restarts this
# unit for the parts that live outside /run/cakeos-attic (network link, host name).
#
# Before setup has written the state (or when it is incomplete) the render exits 3 and
# writes nothing: atticd and Litestream, which require it, stay down, while SSH and the
# network come up on the fallbacks (99-cakeos-attic-fallback.network, the fallback firewall).
{
    config,
    lib,
    pkgs,
    ...
}:
let
    cfg = config.cakeos.attic;
    settingsBin = lib.getExe' cfg.packages.settings "cakeos-attic-settings";

    # What render can't do by itself: files outside --out and the running host name.
    publish = pkgs.writeShellScript "cakeos-attic-publish" ''
        set -eu
        run=${cfg.runDir}
        install -d -m 0755 /run/systemd/network
        ln -sfn "$run/10-cakeos-attic.network" /run/systemd/network/10-cakeos-attic.network
        if [ -s "$run/hostname" ]; then
            name=$(${pkgs.coreutils}/bin/head -n1 "$run/hostname")
            printf '%s' "$name" > /proc/sys/kernel/hostname
        fi
        # At boot networkd starts after this and reads the link itself; on Apply it is
        # already running and has to be told.
        if ${pkgs.systemd}/bin/systemctl -q is-active systemd-networkd.service; then
            ${pkgs.systemd}/bin/networkctl reload
        fi
    '';
in
{
    systemd.tmpfiles.rules = [
        "d ${cfg.stateDir} 0755 root root -"
        # atticd's SQLite database, which Litestream replicates. SQLite needs the directory
        # writable, not only the file, so the directory belongs to atticd.
        "d ${cfg.stateDir}/atticd 0750 atticd atticd -"
        # The setup app writes the database as root before the first boot; hand it to atticd
        # even if the installed system's users did not exist yet at that point.
        "Z ${cfg.stateDir}/atticd - atticd atticd -"
        # Present but harmless when nothing is there yet: render refuses a looser mode.
        "z ${cfg.stateDir}/secrets.env 0600 root root -"
        "z ${cfg.stateDir}/pin.hash 0600 root root -"
    ];

    systemd.services.cakeos-attic-render = {
        description = "Render CakeOS Attic configs into ${cfg.runDir}";
        wantedBy = [ "sysinit.target" ];
        after = [
            "local-fs.target"
            "systemd-tmpfiles-setup.service"
        ];
        before = [
            "sysinit.target"
            "systemd-networkd.service"
            "network-pre.target"
            "cakeos-attic-firewall.service"
            "nix-daemon.service"
        ];
        unitConfig.DefaultDependencies = false;
        serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            ExecStartPre = "${pkgs.coreutils}/bin/install -d -m 0755 ${cfg.runDir}";
            ExecStart = lib.escapeShellArgs [
                settingsBin
                "render"
                "--settings"
                "${cfg.stateDir}/settings.toml"
                "--secrets"
                "${cfg.stateDir}/secrets.env"
                "--state-dir"
                cfg.stateDir
                "--out"
                cfg.runDir
            ];
            ExecStartPost = publish;
        };
    };

    environment.systemPackages = [ cfg.packages.settings ];
}