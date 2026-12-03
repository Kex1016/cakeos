//! Where the dashboard's answers come from: `cakeos-attic-ctl` over its socket, or the
//! built-in demo (screenshots, trying the UI on a desktop).
//!
//! Every call is blocking; the app runs them on gpui's background executor. A call opens its
//! own connection, so two pages can wait on ctl at once (ctl answers each connection in order).

use std::path::PathBuf;

use cakeos_attic_ctl::{
    Client,
    client::ClientError,
    error::{CtlError, ErrorCode},
    protocol::{Call, Progress},
};
use cakeos_attic_update::state::State as UpdateState;
use serde::de::DeserializeOwned;

/// What went wrong with a call, as the dashboard handles it.
#[derive(Debug, Clone)]
pub enum CallError {
    /// The socket is not there or the connection broke: ctl is (re)starting.
    Unreachable(String),
    /// ctl answered with an error.
    Ctl(CtlError),
}

impl CallError {
    pub fn message(&self) -> String {
        match self {
            CallError::Unreachable(why) => format!("cakeos-attic-ctl is not answering ({why})."),
            CallError::Ctl(e) => e.message.clone(),
        }
    }

    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            CallError::Ctl(e) => Some(e.code),
            CallError::Unreachable(_) => None,
        }
    }

    /// The session is gone (idle, a PIN change elsewhere, ctl restarted): back to the lock.
    pub fn is_locked(&self) -> bool {
        self.code() == Some(ErrorCode::Locked)
    }

    pub fn ctl(&self) -> Option<&CtlError> {
        match self {
            CallError::Ctl(e) => Some(e),
            CallError::Unreachable(_) => None,
        }
    }
}

impl From<ClientError> for CallError {
    fn from(e: ClientError) -> Self {
        match e {
            ClientError::Ctl(e) => CallError::Ctl(e),
            ClientError::Io(e) => CallError::Unreachable(e.to_string()),
            ClientError::Protocol(why) => CallError::Unreachable(why),
        }
    }
}

pub type Answer = Result<serde_json::Value, CallError>;

pub trait Backend: Send + Sync + 'static {
    /// Make one call. Progress lines go to `progress` as they arrive.
    fn call(
        &self,
        session: Option<String>,
        call: Call,
        progress: &mut dyn FnMut(Progress),
    ) -> Answer;

    /// What the updater's last check found. The file is world-readable, so this needs no
    /// session (`update-state.json`).
    fn update_state(&self) -> UpdateState;

    /// Whether this is the demo (the lock screen says so).
    fn is_demo(&self) -> bool {
        false
    }
}

/// Decode an answer into one of ctl's result types.
pub fn decode<T: DeserializeOwned>(answer: Answer) -> Result<T, CallError> {
    let value = answer?;
    serde_json::from_value(value).map_err(|e| {
        CallError::Unreachable(format!("cakeos-attic-ctl sent something unexpected: {e}"))
    })
}

/// The real thing: ctl's socket.
pub struct Ctl {
    pub socket: PathBuf,
    pub update_state: PathBuf,
}

impl Backend for Ctl {
    fn call(
        &self,
        session: Option<String>,
        call: Call,
        progress: &mut dyn FnMut(Progress),
    ) -> Answer {
        let mut client = Client::connect(&self.socket)?;
        client.set_session(session);
        Ok(client.call_raw(call, |p| progress(p.clone()))?)
    }

    fn update_state(&self) -> UpdateState {
        UpdateState::load(&self.update_state)
    }
}
