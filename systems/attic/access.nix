# Who can get in. SSH as root with the keys from settings.toml (rendered to
# /run/cakeos-attic/authorized_keys), nothing else: no passwords anywhere, so the Proxmox
# console only ever shows the PIN-locked dashboard and the getty on tty2+ can't log anyone in.
# A forgotten PIN is `cakeos-attic-ctl pin reset` over SSH.
{ config, ... }:
let
    cfg = config.cakeos.attic;
in
{
    users = {
        mutableUsers = false;
        users.root.hashedPassword = "!";
        # The keys are runtime state (settings.toml), which this check can't see.
        allowNoPasswordLogin = true;

        # Members may talk to cakeos-attic-ctl's socket (the dashboard's user).
        groups.cakeos-attic = { };
    };

    services.openssh = {
        enable = true;
        openFirewall = false; # firewall.nix opens 22
        authorizedKeysInHomedir = false;
        # root-owned 0644 in a root-owned directory, which StrictModes accepts.
        authorizedKeysFiles = [ "${cfg.runDir}/authorized_keys" ];
        settings = {
            PermitRootLogin = "prohibit-password";
            PasswordAuthentication = false;
            KbdInteractiveAuthentication = false;
            AllowUsers = [ "root" ];
        };
    };

    security.sudo.enable = false;
}