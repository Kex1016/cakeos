//! A systemd-networkd `.network` file.
//!
//! DHCP never sets the host name (the settings own it). A static gateway outside the
//! address's subnet (and not an IPv6 link-local one) gets `GatewayOnLink=yes`, otherwise
//! networkd would refuse the route.

use std::net::IpAddr;

use super::BANNER;
use crate::net::Cidr;
use crate::validate::{Parsed, ParsedNetwork};

pub(super) fn render(p: &Parsed) -> String {
    let mut out = format!("# {BANNER}\n\n[Match]\n");
    let (ParsedNetwork::Dhcp { interface } | ParsedNetwork::Static { interface, .. }) = &p.network;
    match interface {
        Some(name) => out.push_str(&format!("Name={name}\n")),
        None => out.push_str("Type=ether\n"),
    }
    out.push_str("\n[Network]\n");

    match &p.network {
        ParsedNetwork::Dhcp { .. } => {
            out.push_str("DHCP=yes\n\n[DHCPv4]\nUseHostname=no\n\n[DHCPv6]\nUseHostname=no\n");
        }
        ParsedNetwork::Static {
            address,
            prefix,
            gateway,
            dns,
            ..
        } => {
            out.push_str("DHCP=no\n");
            out.push_str(&format!("Address={address}/{prefix}\n"));
            for d in dns {
                out.push_str(&format!("DNS={d}\n"));
            }
            if let Some(gw) = gateway {
                out.push_str("\n[Route]\n");
                out.push_str(&format!("Gateway={gw}\n"));
                if !on_link(*address, *prefix, *gw) {
                    out.push_str("GatewayOnLink=yes\n");
                }
            }
        }
    }
    out
}

fn on_link(address: IpAddr, prefix: u8, gateway: IpAddr) -> bool {
    let subnet = Cidr {
        addr: crate::net::mask(address, prefix),
        prefix,
    };
    let v6_link_local = matches!(gateway, IpAddr::V6(g) if g.segments()[0] & 0xffc0 == 0xfe80);
    subnet.contains(&gateway) || v6_link_local
}
