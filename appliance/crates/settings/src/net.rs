//! Small parsers for addresses and URLs. Hand-rolled on purpose: the schema only needs
//! http(s) origins and CIDRs, and every function says in plain words what is wrong.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// An address with a prefix length, normalised to its network address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    pub addr: IpAddr,
    pub prefix: u8,
}

impl Cidr {
    pub fn max_prefix(addr: &IpAddr) -> u8 {
        if addr.is_ipv4() { 32 } else { 128 }
    }

    /// Parse `addr` or `addr/prefix`. A bare address is a host (/32 or /128).
    /// Host bits are cleared, so `10.0.0.5/24` becomes `10.0.0.0/24`.
    pub fn parse(s: &str) -> Result<Cidr, String> {
        let (addr_s, prefix_s) = match s.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (s, None),
        };
        let addr: IpAddr = addr_s.trim().parse().map_err(|_| {
            "Enter an IPv4 or IPv6 address, or a CIDR such as 203.0.113.0/24.".to_string()
        })?;
        let max = Self::max_prefix(&addr);
        let prefix = match prefix_s {
            None => max,
            Some(p) => p
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|p| *p <= max)
                .ok_or_else(|| format!("The prefix length must be a number from 0 to {max}."))?,
        };
        Ok(Cidr {
            addr: mask(addr, prefix),
            prefix,
        })
    }

    pub fn contains(&self, other: &IpAddr) -> bool {
        match (self.addr, other) {
            (IpAddr::V4(_), IpAddr::V4(_)) | (IpAddr::V6(_), IpAddr::V6(_)) => {
                mask(*other, self.prefix) == self.addr
            }
            _ => false,
        }
    }
}

impl fmt::Display for Cidr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.addr, self.prefix)
    }
}

/// Clear every bit of `addr` past the first `prefix`.
pub fn mask(addr: IpAddr, prefix: u8) -> IpAddr {
    match addr {
        IpAddr::V4(a) => {
            let bits = u32::from(a);
            let m = if prefix == 0 {
                0
            } else {
                u32::MAX << (32 - u32::from(prefix.min(32)))
            };
            IpAddr::V4(Ipv4Addr::from(bits & m))
        }
        IpAddr::V6(a) => {
            let bits = u128::from(a);
            let m = if prefix == 0 {
                0
            } else {
                u128::MAX << (128 - u32::from(prefix.min(128)))
            };
            IpAddr::V6(Ipv6Addr::from(bits & m))
        }
    }
}

/// A parsed `http://` or `https://` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpUrl {
    pub https: bool,
    pub host: String,
    pub port: Option<u16>,
    /// Always starts with `/` and has no query or fragment.
    pub path: String,
}

impl HttpUrl {
    /// Parse a URL with scheme, host and optional port and path. No credentials, query
    /// or fragment. `allow_path` false means a bare origin (a lone `/` is fine).
    pub fn parse(s: &str, allow_path: bool) -> Result<HttpUrl, String> {
        let (https, rest) = if let Some(r) = s.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = s.strip_prefix("http://") {
            (false, r)
        } else {
            return Err("The address must start with https:// (or http://).".into());
        };
        if rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("The address must not contain spaces.".into());
        }
        if rest.contains(['?', '#']) {
            return Err("The address must not have a query or fragment.".into());
        }
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if authority.contains('@') {
            return Err("The address must not contain a user name or password.".into());
        }
        if !allow_path && path != "/" {
            return Err("The address must be just a host, without a path.".into());
        }
        if path.contains("//") || path.split('/').any(|seg| seg == "." || seg == "..") {
            return Err("The path is not valid.".into());
        }
        if !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/-._~".contains(&b))
        {
            return Err("The path may only use letters, digits and - . _ ~ /".into());
        }

        let (host, port) = split_host_port(authority)?;
        Ok(HttpUrl {
            https,
            host,
            port,
            path: path.to_string(),
        })
    }

    pub fn scheme(&self) -> &'static str {
        if self.https { "https" } else { "http" }
    }

    /// `scheme://host[:port]`
    pub fn origin(&self) -> String {
        match self.port {
            Some(p) => format!("{}://{}:{p}", self.scheme(), self.host),
            None => format!("{}://{}", self.scheme(), self.host),
        }
    }

    /// The URL with exactly one trailing slash on its path, as atticd's `api-endpoint`
    /// requires.
    pub fn with_trailing_slash(&self) -> String {
        let mut p = self.path.clone();
        if !p.ends_with('/') {
            p.push('/');
        }
        format!("{}{p}", self.origin())
    }
}

fn split_host_port(authority: &str) -> Result<(String, Option<u16>), String> {
    if authority.is_empty() {
        return Err("The address needs a host name.".into());
    }
    let (host, port_s) = if let Some(rest) = authority.strip_prefix('[') {
        let (h, after) = rest
            .split_once(']')
            .ok_or("The IPv6 address is missing its closing bracket.")?;
        h.parse::<Ipv6Addr>()
            .map_err(|_| "The IPv6 address is not valid.".to_string())?;
        let port = match after {
            "" => None,
            a => Some(
                a.strip_prefix(':')
                    .ok_or("Unexpected text after the address.")?,
            ),
        };
        (format!("[{h}]"), port)
    } else {
        let (h, p) = match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        };
        if !valid_dns_name(h) {
            return Err("The host name is not valid.".into());
        }
        (h.to_ascii_lowercase(), p)
    };
    let port = match port_s {
        None => None,
        Some(p) => Some(
            p.parse::<u16>()
                .ok()
                .filter(|p| *p != 0)
                .ok_or("The port must be a number from 1 to 65535.")?,
        ),
    };
    Ok((host, port))
}

/// A DNS name or IPv4 literal: dot-separated labels of letters, digits and hyphens.
pub fn valid_dns_name(s: &str) -> bool {
    if s.is_empty() || s.len() > 253 {
        return false;
    }
    s.trim_end_matches('.').split('.').all(valid_label)
}

/// One RFC 1123 label.
pub fn valid_label(l: &str) -> bool {
    !l.is_empty()
        && l.len() <= 63
        && !l.starts_with('-')
        && !l.ends_with('-')
        && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cidr_normalises_host_bits() {
        assert_eq!(
            Cidr::parse("10.0.0.5/24").unwrap().to_string(),
            "10.0.0.0/24"
        );
        assert_eq!(
            Cidr::parse("203.0.113.9").unwrap().to_string(),
            "203.0.113.9/32"
        );
        assert_eq!(
            Cidr::parse("2001:db8::1").unwrap().to_string(),
            "2001:db8::1/128"
        );
        assert_eq!(
            Cidr::parse("2001:db8:1:2::5/48").unwrap().to_string(),
            "2001:db8:1::/48"
        );
        assert_eq!(Cidr::parse("1.2.3.4/0").unwrap().to_string(), "0.0.0.0/0");
    }

    #[test]
    fn cidr_rejects_nonsense() {
        for bad in [
            "",
            "foo",
            "10.0.0.1/33",
            "10.0.0.1/x",
            "::1/129",
            "10.0.0/24",
        ] {
            assert!(Cidr::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn cidr_contains() {
        let c = Cidr::parse("192.168.1.0/24").unwrap();
        assert!(c.contains(&"192.168.1.77".parse().unwrap()));
        assert!(!c.contains(&"192.168.2.1".parse().unwrap()));
        assert!(!c.contains(&"::1".parse().unwrap()));
    }

    #[test]
    fn urls() {
        let u = HttpUrl::parse("https://Attic.Haiiro.moe", true).unwrap();
        assert_eq!(u.with_trailing_slash(), "https://attic.haiiro.moe/");
        let u = HttpUrl::parse("https://domain.tld/attic", true).unwrap();
        assert_eq!(u.with_trailing_slash(), "https://domain.tld/attic/");
        let u = HttpUrl::parse("http://127.0.0.1:9000/", false).unwrap();
        assert_eq!(u.origin(), "http://127.0.0.1:9000");
        let u = HttpUrl::parse("http://[::1]:9000", false).unwrap();
        assert_eq!(u.origin(), "http://[::1]:9000");
    }

    #[test]
    fn bad_urls() {
        for (bad, path) in [
            ("ftp://x.y", true),
            ("attic.haiiro.moe", true),
            ("https://", true),
            ("https://a b.c", true),
            ("https://u:p@host/", true),
            ("https://host/?x=1", true),
            ("https://host/path", false),
            ("https://host:0/", true),
            ("https://host:99999/", true),
            ("https://-bad-.example/", true),
            ("https://host/a/../b", true),
        ] {
            assert!(HttpUrl::parse(bad, path).is_err(), "{bad}");
        }
    }
}
