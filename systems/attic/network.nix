# systemd-networkd, configured at runtime: the rendered 10-cakeos-attic.network is linked into
# /run/systemd/network by cakeos-attic-render. Until there is one (before setup), the
# fallback below gets an address by DHCP on every Ethernet interface, so SSH is reachable.
# networkd uses the first file in lexical order that matches, so 10- wins over 99-.
{ ... }:
{
    networking = {
        # Empty: the host name comes from settings.toml (cakeos-attic-render sets it).
        hostName = "";
        useNetworkd = true;
        useDHCP = false;
        # The rendered nftables table is the whole firewall (firewall.nix).
        firewall.enable = false;
    };

    systemd.network = {
        enable = true;
        networks."99-cakeos-attic-fallback" = {
            matchConfig.Type = "ether";
            networkConfig.DHCP = "yes";
            dhcpV4Config.UseHostname = false;
            dhcpV6Config.UseHostname = false;
        };
        # One VirtIO NIC: don't hold boot for links that will never come up.
        wait-online.anyInterface = true;
    };

    services.resolved.enable = true;
}