//! A client for the socket, for the dashboard, the setup app, the updater and the CLI.
//!
//! ```no_run
//! use cakeos_attic_ctl::{Client, protocol::{Call, Hello}};
//! let mut c = Client::connect(cakeos_attic_ctl::config::SOCKET)?;
//! let hello: Hello = c.call(Call::Hello, |_| {})?;
//! # Ok::<(), cakeos_attic_ctl::client::ClientError>(())
//! ```

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use serde::de::DeserializeOwned;

use crate::error::CtlError;
use crate::protocol::{Call, MAX_LINE, Progress, Request, Response};

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("cannot reach cakeos-attic-ctl: {0}")]
    Io(#[from] std::io::Error),
    #[error("cakeos-attic-ctl sent something unexpected: {0}")]
    Protocol(String),
    /// The daemon answered with an error.
    #[error("{0}")]
    Ctl(CtlError),
}

pub struct Client {
    writer: UnixStream,
    reader: BufReader<UnixStream>,
    next_id: u64,
    session: Option<String>,
}

impl Client {
    pub fn connect(path: impl AsRef<Path>) -> Result<Client, ClientError> {
        let stream = UnixStream::connect(path)?;
        let reader = BufReader::new(stream.try_clone()?);
        Ok(Client {
            writer: stream,
            reader,
            next_id: 1,
            session: None,
        })
    }

    /// Send this session with every request (from `pin.unlock`).
    pub fn set_session(&mut self, session: Option<String>) {
        self.session = session;
    }

    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    /// Make a call and wait for its result, passing progress lines to `on_progress`.
    pub fn call<T: DeserializeOwned>(
        &mut self,
        call: Call,
        on_progress: impl FnMut(&Progress),
    ) -> Result<T, ClientError> {
        let v = self.call_raw(call, on_progress)?;
        serde_json::from_value(v).map_err(|e| ClientError::Protocol(e.to_string()))
    }

    /// Like [`Client::call`], returning the result as plain JSON.
    pub fn call_raw(
        &mut self,
        call: Call,
        mut on_progress: impl FnMut(&Progress),
    ) -> Result<serde_json::Value, ClientError> {
        let id = self.next_id;
        self.next_id += 1;
        let req = Request {
            id,
            session: self.session.clone(),
            call,
        };
        let mut line =
            serde_json::to_vec(&req).map_err(|e| ClientError::Protocol(e.to_string()))?;
        line.push(b'\n');
        self.writer.write_all(&line)?;
        loop {
            let mut buf = Vec::new();
            let n = (&mut self.reader)
                .take(MAX_LINE as u64 + 1)
                .read_until(b'\n', &mut buf)?;
            if n == 0 {
                return Err(ClientError::Protocol("the connection was closed".into()));
            }
            if buf.last() != Some(&b'\n') {
                return Err(ClientError::Protocol("a reply was too long".into()));
            }
            let resp: Response =
                serde_json::from_slice(&buf).map_err(|e| ClientError::Protocol(e.to_string()))?;
            // Id 0 is the daemon refusing the connection itself (not in the group, too
            // many connections, an unreadable line).
            if resp.id == 0 {
                if let Some(e) = resp.error {
                    return Err(ClientError::Ctl(e));
                }
            }
            if resp.id != id {
                return Err(ClientError::Protocol(format!(
                    "a reply for request {} arrived while waiting for {id}",
                    resp.id
                )));
            }
            if let Some(p) = &resp.progress {
                on_progress(p);
                continue;
            }
            return match (resp.ok, resp.result, resp.error) {
                (Some(true), Some(v), _) => Ok(v),
                (Some(false), _, Some(e)) => Err(ClientError::Ctl(e)),
                _ => Err(ClientError::Protocol(
                    "a reply had neither result nor error".into(),
                )),
            };
        }
    }
}
