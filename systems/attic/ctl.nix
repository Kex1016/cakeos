# cakeos-attic-ctl: the only privileged piece the dashboard talks to. Socket-activated on
# /run/cakeos-attic-ctl/ctl.sock (group cakeos-attic, 0660); the daemon takes the socket as
# fd 3 and binds the path itself when started by hand. It keeps its own state in
# /var/lib/cakeos-attic/ctl (it creates that, 0700).
#
# Off until the ctl crate has a Nix file (options.nix).
{
    config,
    lib,
    pkgs,
    ...
}:
let
    cfg = config.cakeos.attic;
    ctl = cfg.packages.ctl;
in
lib.mkIf (ctl != null) {
    systemd.sockets.cakeos-attic-ctl = {
        description = "CakeOS Attic control socket";
        wantedBy = [ "sockets.target" ];
        socketConfig = {
            ListenStream = "/run/cakeos-attic-ctl/ctl.sock";
            SocketUser = "root";
            SocketGroup = "cakeos-attic";
            SocketMode = "0660";
            DirectoryMode = "0755";
            Accept = false;
        };
    };

    systemd.services.cakeos-attic-ctl = {
        description = "CakeOS Attic control daemon";
        requires = [ "cakeos-attic-ctl.socket" ];
        after = [
            "cakeos-attic-ctl.socket"
            "cakeos-attic-render.service"
        ];
        # What it runs: systemctl for Apply and power, nix for updates, openssl for the token
        # secret, sqlite3 and litestream for restore, curl for the bucket test, atticadm for
        # tokens.
        path = [
            config.systemd.package
            config.nix.package
            pkgs.openssl
            pkgs.sqlite
            pkgs.curl
            pkgs.litestream
            pkgs.coreutils
            "/run/current-system/sw"
        ]
        ++ lib.optional (cfg.packages.update != null) cfg.packages.update;
        # ctl runs switch-to-configuration itself (through systemd-run --wait) and reports on
        # it: the switch must not restart or stop the daemon doing the reporting.
        restartIfChanged = false;
        stopIfChanged = false;
        serviceConfig = {
            ExecStart = "${lib.getExe' ctl "cakeos-attic-ctl"} serve";
            Restart = "on-failure";
            RestartSec = 2;
        };
    };

    # First boot after setup: create the public cache, write its key into settings.toml and
    # re-render nix.conf. Idempotent, so it runs at every boot once atticd is up; atticd only
    # starts when the render (complete settings) succeeded. Until it has run, update apply
    # refuses: there is no key to check signatures against.
    systemd.services.cakeos-attic-bootstrap = {
        description = "Create the CakeOS Attic cache and record its key";
        wantedBy = [ "multi-user.target" ];
        requires = [ "atticd.service" ];
        after = [
            "atticd.service"
            "cakeos-attic-ctl.socket"
        ];
        wants = [ "cakeos-attic-ctl.socket" ];
        path = config.systemd.services.cakeos-attic-ctl.path;
        # Each try mints an admin token: give up after a while (bad S3 credentials, say)
        # rather than loop forever; the next boot or a settings Apply tries again.
        startLimitIntervalSec = 600;
        startLimitBurst = 20;
        serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            ExecStart = "${lib.getExe' ctl "cakeos-attic-ctl"} bootstrap";
            # atticd may still be opening its port.
            Restart = "on-failure";
            RestartSec = 10;
        };
    };

    environment.systemPackages = [ ctl ];
}