//! A self-contained nftables ruleset for the appliance: drop everything inbound except
//! loopback, replies, ICMP, DHCP replies, SSH, and the atticd port from the proxy.
//!
//! It is a whole table of its own with `policy drop`, so the NixOS firewall must be off
//! (`networking.firewall.enable = false`) or the two will disagree about what is open.
//! Loading it again replaces the table (`delete table` first), so it is safe to re-run.

use super::BANNER;
use crate::validate::Parsed;

pub(super) fn render(p: &Parsed) -> String {
    let family = if p.allowed_proxy.addr.is_ipv4() {
        "ip"
    } else {
        "ip6"
    };
    format!(
        "#!/usr/bin/env -S nft -f\n\
         # {BANNER}\n\
         \n\
         table inet cakeos_attic\n\
         delete table inet cakeos_attic\n\
         \n\
         table inet cakeos_attic {{\n\
         \tchain input {{\n\
         \t\ttype filter hook input priority filter; policy drop;\n\
         \n\
         \t\tiifname \"lo\" accept\n\
         \t\tct state established,related accept\n\
         \t\tct state invalid drop\n\
         \n\
         \t\t# Ping, and IPv6 neighbour and router discovery.\n\
         \t\tmeta l4proto {{ icmp, ipv6-icmp }} accept\n\
         \n\
         \t\t# Replies to this machine's own DHCP requests.\n\
         \t\tudp sport 67 udp dport 68 accept\n\
         \t\tudp sport 547 udp dport 546 accept\n\
         \n\
         \t\t# SSH.\n\
         \t\ttcp dport 22 accept\n\
         \n\
         \t\t# atticd, from the reverse proxy and nothing else.\n\
         \t\t{family} saddr {proxy} tcp dport {port} accept\n\
         \t}}\n\
         }}\n",
        proxy = p.allowed_proxy,
        port = p.listen_port,
    )
}
