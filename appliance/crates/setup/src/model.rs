//! What setup collects, and which step each problem belongs to.
//!
//! The window and the headless `--answers` mode both fill a [`Form`] and check it with the
//! same functions, so a file of answers is held to exactly the rules the screens are.

use std::fmt;

use cakeos_attic_settings::{FieldError, Secrets, Settings, ValidationErrors, pin};

/// The steps, in order. The window shows them as the rail on the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    Welcome,
    Disk,
    Network,
    Storage,
    Restore,
    Attic,
    Updates,
    Access,
    Review,
    Install,
    Done,
}

impl Step {
    pub const ALL: [Step; 11] = [
        Step::Welcome,
        Step::Disk,
        Step::Network,
        Step::Storage,
        Step::Restore,
        Step::Attic,
        Step::Updates,
        Step::Access,
        Step::Review,
        Step::Install,
        Step::Done,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Step::Welcome => "welcome",
            Step::Disk => "disk",
            Step::Network => "network",
            Step::Storage => "storage",
            Step::Restore => "restore",
            Step::Attic => "attic",
            Step::Updates => "updates",
            Step::Access => "access",
            Step::Review => "review",
            Step::Install => "install",
            Step::Done => "done",
        }
    }

    pub fn index(self) -> usize {
        Step::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn from_index(ix: usize) -> Step {
        Step::ALL[ix.min(Step::ALL.len() - 1)]
    }

    pub fn from_name(name: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|s| s.name() == name)
    }

    pub fn next(self) -> Step {
        Step::from_index(self.index() + 1)
    }

    pub fn prev(self) -> Step {
        Step::from_index(self.index().saturating_sub(1))
    }

    /// The field names (as the settings crate spells them) this step asks for.
    fn owns(self, field: &str) -> bool {
        let prefixes: &[&str] = match self {
            Step::Disk => &["disk"],
            Step::Network => &["hostname", "network."],
            Step::Storage => &["storage.", "secrets.s3_"],
            Step::Restore => &["backup.", "restore"],
            Step::Attic => &["attic."],
            Step::Updates => &["updates.", "secrets.discord_webhook_url"],
            Step::Access => &["ssh.", "pin", "ui."],
            _ => &[],
        };
        prefixes.iter().any(|p| field.starts_with(p))
    }

    /// The step that asks for `field`, for sending the person back to it from the review.
    pub fn owning(field: &str) -> Step {
        Step::ALL
            .into_iter()
            .find(|s| s.owns(field))
            .unwrap_or(Step::Review)
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Everything setup asks for. The settings and secrets are the files the appliance reads;
/// the rest only matters while installing.
#[derive(Clone, Debug)]
pub struct Form {
    /// The disk to erase and install to (`/dev/sda`).
    pub disk: Option<String>,
    /// The person agreed to erase it.
    pub erase: bool,
    pub settings: Settings,
    /// S3 keys and the Discord webhook. The token signing key is made while installing.
    pub secrets: Secrets,
    pub pin: String,
    pub pin_again: String,
    /// Restore the database from the Litestream backup in the bucket.
    pub restore: bool,
    /// Restore to this point in time (RFC 3339) instead of the latest.
    pub restore_timestamp: Option<String>,
    /// Make a CI push token valid this long; 0 makes none.
    pub ci_token_days: u32,
    /// Problems found while reading the screens (a number that is not one).
    pub extra_errors: Vec<FieldError>,
}

/// How long the CI push token shown on the Done screen lasts.
pub const CI_TOKEN_DAYS: u32 = 365;

impl Default for Form {
    fn default() -> Self {
        Self {
            disk: None,
            erase: false,
            settings: Settings::default(),
            secrets: Secrets::default(),
            pin: String::new(),
            pin_again: String::new(),
            restore: false,
            restore_timestamp: None,
            ci_token_days: CI_TOKEN_DAYS,
            extra_errors: Vec::new(),
        }
    }
}

impl Form {
    /// Every problem with the answers, each under its field name.
    pub fn errors(&self) -> ValidationErrors {
        let mut errs = ValidationErrors::default();
        if self.disk.as_deref().is_none_or(str::is_empty) {
            errs.push("disk", "Pick the disk to install to.");
        } else if !self.erase {
            errs.push(
                "disk.erase",
                "Everything on this disk is erased. Turn this on to go on.",
            );
        }
        if let Err(e) = self.settings.validate() {
            errs.0.extend(e);
        }
        if let Err(e) = self.secrets.validate_for_attic() {
            // The signing key is made while installing; it is never the person's to give.
            errs.0.extend(
                e.into_iter()
                    .filter(|f| f.field != "secrets.attic_rs256_secret_base64"),
            );
        }
        if let Err(m) = pin::check_format(&self.pin) {
            errs.push("pin", m);
        } else if self.pin != self.pin_again {
            errs.push("pin_again", "The two PINs differ. Type the same one twice.");
        }
        if let Some(t) = &self.restore_timestamp {
            if !self.restore {
                errs.push(
                    "restore_timestamp",
                    "A restore time only means something when restoring.",
                );
            } else if !looks_like_rfc3339(t) {
                errs.push(
                    "restore_timestamp",
                    "Give the time as RFC 3339, like 2026-12-01T04:00:00Z.",
                );
            }
        }
        if self.ci_token_days > 3650 {
            errs.push(
                "attic.ci_token_days",
                "A CI token can last at most 3650 days.",
            );
        }
        errs.0.extend(self.extra_errors.iter().cloned());
        errs
    }

    /// The problems that belong to one step.
    pub fn errors_for(&self, step: Step) -> ValidationErrors {
        ValidationErrors(
            self.errors()
                .into_iter()
                .filter(|f| step.owns(&f.field))
                .collect(),
        )
    }

    /// The first step with a problem, if any.
    pub fn first_bad_step(&self) -> Option<Step> {
        let errs = self.errors();
        errs.iter().map(|f| Step::owning(&f.field)).min()
    }
}

/// A cheap shape check; ctl checks the real thing before Litestream sees it.
fn looks_like_rfc3339(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() >= 20
        && b[4] == b'-'
        && b[7] == b'-'
        && b[10] == b'T'
        && b[13] == b':'
        && b[16] == b':'
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-:.+Z".contains(c))
}

/// Parse a number typed into a field; a problem is recorded under `field`.
pub fn number<T: std::str::FromStr>(
    text: &str,
    field: &str,
    what: &str,
    errors: &mut Vec<FieldError>,
) -> Option<T> {
    let t = text.trim();
    if t.is_empty() {
        errors.push(FieldError::new(field, format!("Enter {what}.")));
        return None;
    }
    match t.parse() {
        Ok(v) => Some(v),
        Err(_) => {
            errors.push(FieldError::new(
                field,
                format!("That is too large for {what}."),
            ));
            None
        }
    }
}

/// DNS servers as typed: separated by spaces or commas.
pub fn split_list(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// `1.5 GiB`, `20 GiB`, `512 MiB`.
pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024. && u < UNITS.len() - 1 {
        v /= 1024.;
        u += 1;
    }
    if u == 0 || v >= 10. || (v - v.round()).abs() < 0.05 {
        format!("{:.0} {}", v, UNITS[u])
    } else {
        format!("{:.1} {}", v, UNITS[u])
    }
}

/// An RFC 3339 time the way the design system writes dates: `2 Dec 2026, 04:00 UTC`. Anything
/// unreadable is shown as it came.
pub fn when(rfc3339: &str) -> String {
    let Some(secs) = cakeos_attic_ctl::time::parse_rfc3339(rfc3339) else {
        return rfc3339.to_string();
    };
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{day} {} {year}, {:02}:{:02} UTC",
        MONTHS[(month - 1) as usize],
        rem / 3600,
        rem % 3600 / 60
    )
}

/// Just the date of [`when`].
pub fn date(rfc3339: &str) -> String {
    let w = when(rfc3339);
    w.split_once(',').map_or(w.clone(), |(d, _)| d.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cakeos_attic_settings::HetznerRegion;

    pub(crate) fn complete() -> Form {
        let mut f = Form {
            disk: Some("/dev/vda".into()),
            erase: true,
            pin: "246810".into(),
            pin_again: "246810".into(),
            ..Form::default()
        };
        f.settings.storage = cakeos_attic_settings::Storage::hetzner(HetznerRegion::Fsn1, "attic");
        f.settings.attic.allowed_proxy = "10.0.0.2".into();
        f.secrets.s3_access_key_id = Some("KEY".into());
        f.secrets.s3_secret_access_key = Some("SECRET".into());
        f
    }

    #[test]
    fn a_complete_form_passes() {
        let f = complete();
        assert!(f.errors().is_empty(), "{:?}", f.errors());
        assert_eq!(f.first_bad_step(), None);
    }

    #[test]
    fn errors_go_to_their_step() {
        let mut f = complete();
        f.settings.storage.bucket = "No Such".into();
        f.pin_again = "111111".into();
        f.erase = false;
        assert_eq!(f.first_bad_step(), Some(Step::Disk));
        assert!(
            f.errors_for(Step::Storage)
                .for_field("storage.bucket")
                .is_some()
        );
        assert!(f.errors_for(Step::Access).for_field("pin_again").is_some());
        assert!(f.errors_for(Step::Network).is_empty());
        assert!(f.errors_for(Step::Disk).for_field("disk.erase").is_some());
    }

    #[test]
    fn the_signing_key_is_never_asked_for() {
        let f = complete();
        assert!(f.secrets.attic_rs256_secret_base64.is_none());
        assert!(
            f.errors()
                .for_field("secrets.attic_rs256_secret_base64")
                .is_none()
        );
    }

    #[test]
    fn missing_keys_are_storage_problems() {
        let mut f = complete();
        f.secrets.s3_access_key_id = None;
        assert_eq!(f.first_bad_step(), Some(Step::Storage));
    }

    #[test]
    fn steps_round_trip() {
        for s in Step::ALL {
            assert_eq!(Step::from_name(s.name()), Some(s));
            assert_eq!(Step::from_index(s.index()), s);
        }
        assert_eq!(Step::Done.next(), Step::Done);
        assert_eq!(Step::Welcome.prev(), Step::Welcome);
    }

    #[test]
    fn small_helpers() {
        assert_eq!(
            split_list("1.1.1.1, 9.9.9.9  8.8.8.8"),
            ["1.1.1.1", "9.9.9.9", "8.8.8.8"]
        );
        assert_eq!(human_bytes(20 * 1024 * 1024 * 1024), "20 GiB");
        assert_eq!(human_bytes(1536 * 1024 * 1024), "1.5 GiB");
        let mut e = Vec::new();
        assert_eq!(
            number::<u16>("8080", "attic.listen_port", "a port", &mut e),
            Some(8080)
        );
        assert_eq!(
            number::<u16>("99999", "attic.listen_port", "a port", &mut e),
            None
        );
        assert_eq!(e.len(), 1);
        assert!(looks_like_rfc3339("2026-12-01T04:00:00Z"));
        assert_eq!(when("2026-12-02T04:00:12Z"), "2 Dec 2026, 04:00 UTC");
        assert_eq!(when("2024-02-29T23:59:00Z"), "29 Feb 2024, 23:59 UTC");
        assert_eq!(date("2027-01-01T00:00:00Z"), "1 Jan 2027");
        assert_eq!(when("soon"), "soon");
        assert!(!looks_like_rfc3339("yesterday"));
    }
}
