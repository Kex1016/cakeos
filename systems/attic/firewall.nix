# The firewall is the rendered /run/cakeos-attic/nftables.nft: one table, inet cakeos_attic,
# input policy drop, with SSH open and atticd's port open to the reverse proxy only. It
# replaces its own table each time it is loaded, so restarting this unit (what ctl does on
# Apply) swaps the rules in place.
#
# When there is no rendered file (before setup, or a render that failed), the same table is
# loaded without the atticd rule: SSH only.
{
    pkgs,
    config,
    ...
}:
let
    cfg = config.cakeos.attic;

    fallback = pkgs.writeText "cakeos-attic-fallback.nft" ''
        table inet cakeos_attic
        delete table inet cakeos_attic

        table inet cakeos_attic {
            chain input {
                type filter hook input priority filter; policy drop;

                iifname "lo" accept
                ct state established,related accept
                ct state invalid drop

                meta l4proto { icmp, ipv6-icmp } accept

                udp sport 67 udp dport 68 accept
                udp sport 547 udp dport 546 accept

                tcp dport 22 accept
            }
        }
    '';

    load = pkgs.writeShellScript "cakeos-attic-firewall" ''
        rendered=${cfg.runDir}/nftables.nft
        if [ -s "$rendered" ] && ${pkgs.nftables}/bin/nft -f "$rendered"; then
            echo "loaded $rendered"
        else
            echo "no usable $rendered: loading the SSH-only fallback" >&2
            exec ${pkgs.nftables}/bin/nft -f ${fallback}
        fi
    '';
in
{
    systemd.services.cakeos-attic-firewall = {
        description = "CakeOS Attic firewall";
        wantedBy = [ "sysinit.target" ];
        wants = [
            "network-pre.target"
            "cakeos-attic-render.service"
        ];
        after = [
            "systemd-modules-load.service"
            "cakeos-attic-render.service"
        ];
        before = [
            "network-pre.target"
            "sysinit.target"
        ];
        unitConfig.DefaultDependencies = false;
        serviceConfig = {
            Type = "oneshot";
            RemainAfterExit = true;
            ExecStart = load;
        };
    };

    environment.systemPackages = [ pkgs.nftables ];
}