//! Wall-clock helpers: Unix seconds and RFC 3339 text (UTC).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `2026-12-02T23:09:27Z`
pub fn rfc3339(secs: u64) -> String {
    humantime::format_rfc3339_seconds(UNIX_EPOCH + Duration::from_secs(secs)).to_string()
}

/// Parse an RFC 3339 timestamp (`Z` or a numeric offset) into Unix seconds.
pub fn parse_rfc3339(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.len() > 40 {
        return None;
    }
    if let Ok(t) = humantime::parse_rfc3339(s) {
        return t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs());
    }
    // humantime only takes `Z`; handle `+hh:mm` / `-hh:mm` ourselves.
    let (base, sign, off) = split_offset(s)?;
    let t = humantime::parse_rfc3339(&format!("{base}Z")).ok()?;
    let secs = t.duration_since(UNIX_EPOCH).ok()?.as_secs();
    if sign > 0 {
        secs.checked_sub(off)
    } else {
        secs.checked_add(off)
    }
}

fn split_offset(s: &str) -> Option<(&str, i8, u64)> {
    if s.len() < 6 {
        return None;
    }
    let (base, off) = s.split_at(s.len() - 6);
    let b = off.as_bytes();
    let sign = match b[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    if b[3] != b':' {
        return None;
    }
    let h: u64 = off[1..3].parse().ok()?;
    let m: u64 = off[4..6].parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some((base, sign, h * 3600 + m * 60))
}

/// atticd's SQLite timestamps (`2026-12-02 23:09:27.123456789 UTC`, or already RFC 3339)
/// as RFC 3339, when they can be read.
pub fn normalise_db_timestamp(s: &str) -> Option<String> {
    let s = s.trim();
    let s = s.strip_suffix(" UTC").unwrap_or(s);
    let s = s.strip_suffix("+00:00").unwrap_or(s);
    let s = s.strip_suffix('Z').unwrap_or(s);
    let mut t = s.replacen(' ', "T", 1);
    if let Some(dot) = t.find('.') {
        t.truncate(dot);
    }
    parse_rfc3339(&format!("{t}Z")).map(rfc3339)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        let t = parse_rfc3339("2026-12-02T23:09:27Z").unwrap();
        assert_eq!(rfc3339(t), "2026-12-02T23:09:27Z");
        assert_eq!(parse_rfc3339("2026-12-03T00:09:27+01:00"), Some(t));
        assert_eq!(parse_rfc3339("2026-12-02T22:09:27-01:00"), Some(t));
        assert_eq!(parse_rfc3339("2026-12-02"), None);
        assert_eq!(parse_rfc3339("yesterday"), None);
    }

    #[test]
    fn db_timestamps() {
        assert_eq!(
            normalise_db_timestamp("2026-12-02 23:09:27.123456789 UTC").as_deref(),
            Some("2026-12-02T23:09:27Z")
        );
        assert_eq!(
            normalise_db_timestamp("2026-12-02T23:09:27.5+00:00").as_deref(),
            Some("2026-12-02T23:09:27Z")
        );
        assert_eq!(normalise_db_timestamp("garbage"), None);
    }
}
