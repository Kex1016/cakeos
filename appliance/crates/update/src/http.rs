//! The two HTTP calls the updater makes, behind a trait so tests need no network.

use std::io::Read;
use std::time::Duration;

use crate::error::{Error, Result};

/// The result of a `POST`: status and, for 429, how long Discord asks us to wait.
#[derive(Debug, Clone, PartialEq)]
pub struct Posted {
    pub status: u16,
    pub retry_after: Option<Duration>,
}

pub trait Http {
    /// `GET url`, failing on a non-2xx status or a body over `max_bytes`.
    fn get(&self, url: &str, max_bytes: usize) -> Result<Vec<u8>>;
    /// `POST` a JSON body. A non-2xx status is **not** an error here: the caller decides.
    fn post_json(&self, url: &str, body: &str) -> Result<Posted>;
}

/// `ureq` with rustls and bundled roots (the appliance may have no CA bundle worth trusting
/// beyond the system one, and this keeps the binary self-contained).
pub struct Ureq {
    agent: ureq::Agent,
}

impl Default for Ureq {
    fn default() -> Self {
        Self::new(Duration::from_secs(30))
    }
}

impl Ureq {
    pub fn new(timeout: Duration) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .user_agent("cakeos-attic-update")
            .build()
            .into();
        Ureq { agent }
    }
}

/// An error text with the URL taken out: a Discord webhook URL is a credential.
fn scrub(url: &str, err: impl std::fmt::Display) -> Error {
    let text = err.to_string().replace(url, "<url>");
    Error::Http(text)
}

impl Http for Ureq {
    fn get(&self, url: &str, max_bytes: usize) -> Result<Vec<u8>> {
        let mut resp = self.agent.get(url).call().map_err(|e| scrub(url, e))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(Error::Http(format!("{url} answered HTTP {status}")));
        }
        let mut body = Vec::new();
        resp.body_mut()
            .as_reader()
            .take(max_bytes as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|e| scrub(url, e))?;
        if body.len() > max_bytes {
            return Err(Error::Http(format!(
                "{url} is larger than {max_bytes} bytes"
            )));
        }
        Ok(body)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<Posted> {
        let resp = self
            .agent
            .post(url)
            .header("Content-Type", "application/json")
            .send(body)
            .map_err(|e| scrub(url, e))?;
        let retry_after = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s >= 0.0)
            .map(Duration::from_secs_f64);
        Ok(Posted {
            status: resp.status().as_u16(),
            retry_after,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Serve `replies` (raw HTTP responses) one per connection; return the address and a
    /// handle that yields the raw requests.
    fn serve(replies: Vec<&'static str>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for r in replies {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap();
                seen.push(String::from_utf8_lossy(&buf[..n]).into_owned());
                s.write_all(r.as_bytes()).unwrap();
            }
            seen
        });
        (addr, h)
    }

    #[test]
    fn get_ok_and_limits() {
        let (addr, h) = serve(vec![
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi",
            "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ]);
        let c = Ureq::default();
        assert_eq!(c.get(&format!("{addr}/a.json"), 100).unwrap(), b"hi");
        assert!(c.get(&format!("{addr}/b.json"), 3).is_err());
        let e = c
            .get(&format!("{addr}/c.json"), 100)
            .unwrap_err()
            .to_string();
        assert!(e.contains("404"), "{e}");
        h.join().unwrap();
    }

    #[test]
    fn post_reports_status_and_retry_after() {
        let (addr, h) = serve(vec![
            "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 1.5\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n",
        ]);
        let c = Ureq::default();
        let url = format!("{addr}/hook");
        let r = c.post_json(&url, r#"{"content":"x"}"#).unwrap();
        assert_eq!(r.status, 429);
        assert_eq!(r.retry_after, Some(Duration::from_millis(1500)));
        assert_eq!(c.post_json(&url, "{}").unwrap().status, 204);
        let seen = h.join().unwrap();
        assert!(seen[0].starts_with("POST /hook"), "{}", seen[0]);
        assert!(seen[0].to_lowercase().contains("application/json"));
    }

    #[test]
    fn transport_errors_do_not_leak_the_url() {
        // Nothing listens on this port.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/secret-token", l.local_addr().unwrap());
        drop(l);
        let e = Ureq::new(Duration::from_secs(2))
            .post_json(&url, "{}")
            .unwrap_err()
            .to_string();
        assert!(!e.contains("secret-token"), "{e}");
    }
}
