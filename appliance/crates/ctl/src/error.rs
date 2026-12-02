//! The one error type every call returns, and how it crosses the socket.

use serde::{Deserialize, Serialize};

use cakeos_attic_settings::{Error as SettingsError, ValidationErrors};

/// What kind of failure, so a client can react without parsing the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The request was malformed or an argument failed validation outside a settings form.
    BadRequest,
    /// The call needs an unlocked PIN session (send `pin.unlock` first).
    Locked,
    /// The PIN was wrong. `retry_after_secs` is set when further tries are delayed.
    PinWrong,
    /// Too many wrong PINs: no check is made until `retry_after_secs` have passed.
    PinThrottled,
    /// No PIN has been set; `cakeos-attic-ctl pin reset` over SSH sets one.
    PinNotSet,
    /// Settings or secrets failed validation; `fields` says which, for the form.
    Validation,
    /// Another changing operation is running; try again when it has finished.
    Busy,
    /// Only root may do this.
    Forbidden,
    /// The thing asked for does not exist (a generation, a cache).
    NotFound,
    /// The request was fine but doing it failed (a command, a file, the network).
    Failed,
}

/// One field problem, as `cakeos_attic_settings::FieldError` but also deserialisable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct CtlError {
    pub code: ErrorCode,
    /// A sentence fit to show to the person.
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Field>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u64>,
}

impl CtlError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            fields: Vec::new(),
            retry_after_secs: None,
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadRequest, message)
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Failed, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    /// A single-field validation error.
    pub fn field(field: impl Into<String>, message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            code: ErrorCode::Validation,
            message: message.clone(),
            fields: vec![Field {
                field: field.into(),
                message,
            }],
            retry_after_secs: None,
        }
    }

    pub fn validation(errors: ValidationErrors) -> Self {
        let fields: Vec<Field> = errors
            .into_iter()
            .map(|e| Field {
                field: e.field,
                message: e.message,
            })
            .collect();
        let message = match fields.len() {
            1 => fields[0].message.clone(),
            n => format!("{n} fields need attention."),
        };
        Self {
            code: ErrorCode::Validation,
            message,
            fields,
            retry_after_secs: None,
        }
    }
}

impl From<SettingsError> for CtlError {
    fn from(e: SettingsError) -> Self {
        match e {
            SettingsError::Validation(v) => CtlError::validation(v),
            SettingsError::PinNotSet(_) => CtlError::new(
                ErrorCode::PinNotSet,
                "No PIN has been set. Set one over SSH with `cakeos-attic-ctl pin reset`.",
            ),
            other => CtlError::failed(other.to_string()),
        }
    }
}

impl From<ValidationErrors> for CtlError {
    fn from(e: ValidationErrors) -> Self {
        CtlError::validation(e)
    }
}

pub type CtlResult<T> = Result<T, CtlError>;
