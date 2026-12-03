//! HTTP through `curl`, configured on stdin (`--config -`), so credentials (a bearer
//! token, S3 keys) never appear in a command line.

use std::time::Duration;

use crate::config::Config;
use crate::exec::{self, Cmd};

#[derive(Debug, Clone, Default)]
pub struct Request<'a> {
    pub method: &'a str,
    pub url: String,
    pub bearer: Option<&'a str>,
    pub json_body: Option<String>,
    /// `(access key, secret, region)`: sign the request as S3 (`--aws-sigv4`).
    pub s3: Option<(&'a str, &'a str, &'a str)>,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    /// The server answered.
    Http { status: u16, body: String },
    /// curl could not get an answer; `code` is curl's exit status.
    Transport { code: Option<i32>, message: String },
}

/// Quote a value for a curl config file.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn config_text(req: &Request<'_>) -> String {
    let mut c = String::new();
    let mut line = |k: &str, v: &str| {
        c.push_str(k);
        c.push_str(" = ");
        c.push_str(&quote(v));
        c.push('\n');
    };
    line("url", &req.url);
    line("proto", "=http,https");
    line(
        "request",
        if req.method.is_empty() {
            "GET"
        } else {
            req.method
        },
    );
    line("max-time", &req.timeout_secs.max(1).to_string());
    line(
        "connect-timeout",
        &req.timeout_secs.clamp(1, 10).to_string(),
    );
    line("write-out", "\\n%{http_code}");
    if let Some(t) = req.bearer {
        line("header", &format!("Authorization: Bearer {t}"));
    }
    if let Some(b) = &req.json_body {
        line("header", "Content-Type: application/json");
        line("data-binary", b);
    }
    if let Some((key, secret, region)) = req.s3 {
        line("aws-sigv4", &format!("aws:amz:{region}:s3"));
        line("user", &format!("{key}:{secret}"));
    }
    c.push_str("silent\nshow-error\n");
    c
}

pub fn send(cfg: &Config, req: &Request<'_>) -> Outcome {
    let cmd = Cmd::new("curl")
        .args(["--disable", "--config", "-"])
        .stdin(config_text(req))
        .timeout(Duration::from_secs(req.timeout_secs.max(1) + 5));
    let out = match exec::run(cfg, &cmd) {
        Ok(o) => o,
        Err(e) => {
            return Outcome::Transport {
                code: None,
                message: e.to_string(),
            };
        }
    };
    let text = out.stdout_str();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    match code.trim().parse::<u16>() {
        Ok(status) if status != 0 && out.success() => Outcome::Http {
            status,
            body: body.to_string(),
        },
        _ => Outcome::Transport {
            code: out.code,
            message: out.stderr_tail(),
        },
    }
}

/// curl's exit codes as a sentence.
pub fn transport_message(code: Option<i32>, detail: &str) -> String {
    let what = match code {
        Some(6) => "The host name could not be resolved.",
        Some(7) => "Nothing answered at that address.",
        Some(28) => "The connection timed out.",
        Some(35) | Some(60) | Some(51) | Some(58) => "The TLS connection failed.",
        _ => "The request failed.",
    };
    if detail.is_empty() {
        what.to_string()
    } else {
        format!("{what} ({detail})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_quotes_everything() {
        let req = Request {
            method: "POST",
            url: "http://127.0.0.1:8080/_api/v1/cache-config/cakeos".into(),
            bearer: Some("a.b.c"),
            json_body: Some(r#"{"x":"y\\z"}"#.into()),
            s3: None,
            timeout_secs: 10,
        };
        let c = config_text(&req);
        assert!(c.contains("header = \"Authorization: Bearer a.b.c\"\n"));
        assert!(c.contains(r#"data-binary = "{\"x\":\"y\\\\z\"}""#), "{c}");
        assert!(c.contains("proto = \"=http,https\""));
        assert_eq!(quote("a\nb\u{7}"), "\"a\\nb\"");
    }

    #[test]
    fn curl_reads_the_config() {
        // A config with an unreachable URL must make curl fail as a transport error,
        // not a parse error: proves the quoting is something curl accepts.
        if which_curl().is_none() {
            return;
        }
        let cfg = Config::default();
        let out = send(
            &cfg,
            &Request {
                method: "GET",
                url: "http://127.0.0.1:9/".into(),
                bearer: Some("x\"y"),
                timeout_secs: 2,
                ..Request::default()
            },
        );
        match out {
            Outcome::Transport { code, .. } => assert_eq!(code, Some(7)),
            other => panic!("{other:?}"),
        }
    }

    fn which_curl() -> Option<()> {
        std::process::Command::new("curl")
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|_| ())
    }
}
