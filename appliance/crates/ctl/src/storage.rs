//! "Test" beside the storage fields: one signed `ListObjectsV2` (`max-keys=1`) against
//! the bucket, through `curl --aws-sigv4`. It proves the endpoint answers, the bucket
//! exists in that region, and the keys may list it.

use cakeos_attic_settings::{Secrets, Settings, ValidationErrors};

use crate::apply::patch_secrets;
use crate::config::Config;
use crate::curl::{self, Outcome, Request};
use crate::error::CtlResult;
use crate::protocol::{StorageTest, StorageTestArgs};

pub fn test(cfg: &Config, args: &StorageTestArgs) -> CtlResult<StorageTest> {
    let mut settings = Settings::load_or_default(&cfg.settings_path())?;
    if let Some(s) = &args.storage {
        settings.storage = s.clone();
    }
    let secrets = patch_secrets(
        Secrets::load_or_default(&cfg.secrets_path())?,
        &args.secrets,
    );
    test_with(cfg, &settings, &secrets)
}

/// Test `settings.storage` with the S3 keys in `secrets`. Only the storage fields and the
/// two keys are validated (the rest of the form may still be unfinished).
pub fn test_with(cfg: &Config, settings: &Settings, secrets: &Secrets) -> CtlResult<StorageTest> {
    let mut errors = ValidationErrors::default();
    if let Err(e) = settings.validate() {
        errors
            .0
            .extend(e.into_iter().filter(|f| f.field.starts_with("storage.")));
    }
    if let Err(e) = secrets.validate_for_attic() {
        errors
            .0
            .extend(e.into_iter().filter(|f| f.field.starts_with("secrets.s3_")));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }
    let st = &settings.storage;
    let endpoint = st.endpoint.trim_end_matches('/');
    let key = secrets.s3_access_key_id.as_deref().unwrap_or_default();
    let secret = secrets.s3_secret_access_key.as_deref().unwrap_or_default();
    let out = curl::send(
        cfg,
        &Request {
            method: "GET",
            url: format!("{endpoint}/{}?list-type=2&max-keys=1", st.bucket),
            s3: Some((key, secret, st.region.as_str())),
            timeout_secs: 15,
            ..Request::default()
        },
    );
    Ok(interpret(out, &st.bucket))
}

/// The S3 error `<Code>` in an XML body.
fn s3_code(body: &str) -> Option<&str> {
    let start = body.find("<Code>")? + "<Code>".len();
    let len = body[start..].find("</Code>")?;
    Some(&body[start..start + len]).filter(|c| c.len() < 64)
}

pub fn interpret(out: Outcome, bucket: &str) -> StorageTest {
    let (ok, message, http_status) = match out {
        Outcome::Http { status: 200, .. } => (
            true,
            format!("Connected: {bucket} is reachable and the keys can list it."),
            Some(200),
        ),
        Outcome::Http { status, body } => {
            let code = s3_code(&body).unwrap_or("");
            let message = match (status, code) {
                (_, "NoSuchBucket") | (404, _) => {
                    format!("There is no bucket named {bucket} at this endpoint.")
                }
                (_, "InvalidAccessKeyId") => "The access key is not known to this endpoint.".into(),
                (_, "SignatureDoesNotMatch") => {
                    "The secret key does not match the access key.".into()
                }
                (_, "AuthorizationHeaderMalformed") | (301, _) | (_, "PermanentRedirect") => {
                    "The bucket is in another region, or the endpoint is wrong.".into()
                }
                (_, "AccessDenied") | (403, _) => {
                    "The keys work, but may not list this bucket.".into()
                }
                _ if code.is_empty() => format!("The endpoint answered with HTTP {status}."),
                _ => format!("The endpoint answered with HTTP {status} ({code})."),
            };
            (false, message, Some(status))
        }
        Outcome::Transport { code, message } => {
            (false, curl::transport_message(code, &message), None)
        }
    };
    StorageTest {
        ok,
        message,
        http_status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(status: u16, body: &str) -> Outcome {
        Outcome::Http {
            status,
            body: body.into(),
        }
    }

    #[test]
    fn answers() {
        assert!(interpret(http(200, "<ListBucketResult/>"), "b").ok);
        let t = interpret(
            http(403, "<Error><Code>SignatureDoesNotMatch</Code></Error>"),
            "b",
        );
        assert!(!t.ok);
        assert!(t.message.contains("secret key"), "{}", t.message);
        assert!(
            interpret(http(404, "<Code>NoSuchBucket</Code>"), "cache")
                .message
                .contains("cache")
        );
        assert!(
            interpret(http(400, "<Code>AuthorizationHeaderMalformed</Code>"), "b")
                .message
                .contains("region")
        );
        let t = interpret(
            Outcome::Transport {
                code: Some(6),
                message: String::new(),
            },
            "b",
        );
        assert_eq!(t.http_status, None);
        assert!(t.message.contains("resolved"));
    }

    #[test]
    fn form_errors_only_for_storage() {
        let cfg = Config::default();
        let e = test_with(&cfg, &Settings::default(), &Secrets::default()).unwrap_err();
        let fields: Vec<_> = e.fields.iter().map(|f| f.field.as_str()).collect();
        assert!(fields.contains(&"storage.bucket"), "{fields:?}");
        assert!(fields.contains(&"secrets.s3_access_key_id"), "{fields:?}");
        assert!(
            !fields.iter().any(|f| f.starts_with("attic.")),
            "{fields:?}"
        );
        assert!(!fields.contains(&"secrets.attic_rs256_secret_base64"));
    }
}
