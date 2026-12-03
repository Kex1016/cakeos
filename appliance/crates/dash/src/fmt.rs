//! Numbers, times and store paths as the dashboard writes them.

/// Unix seconds now.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `41.8 GiB`, `512 KiB`, `0 B`: binary units, one decimal under 100.
pub fn bytes(n: u64) -> String {
    let (value, unit) = bytes_parts(n);
    format!("{value} {unit}")
}

/// [`bytes`] as the number and the unit, for a stat tile.
pub fn bytes_parts(n: u64) -> (String, &'static str) {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if n < 1024 {
        return (n.to_string(), "B");
    }
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    let text = if value < 100. {
        format!("{value:.1}")
    } else {
        format!("{value:.0}")
    };
    (text, UNITS[unit])
}

/// A length of time in the largest unit that fits: `40 s`, `12 min`, `5 h`, `12 days`.
pub fn duration(secs: u64) -> String {
    let (value, unit) = duration_parts(secs);
    format!("{value} {unit}")
}

/// [`duration`] as the number and the unit.
pub fn duration_parts(secs: u64) -> (String, &'static str) {
    match secs {
        0..=59 => (secs.to_string(), "s"),
        60..=3599 => ((secs / 60).to_string(), "min"),
        3600..=172_799 => ((secs / 3600).to_string(), "h"),
        _ => {
            let days = secs / 86_400;
            (days.to_string(), if days == 1 { "day" } else { "days" })
        }
    }
}

/// How long ago a Unix time was: `just now`, `12 min ago`; `never` for 0.
pub fn ago(then: u64, now: u64) -> String {
    if then == 0 {
        return "never".into();
    }
    let secs = now.saturating_sub(then);
    if secs < 60 {
        "just now".into()
    } else {
        format!("{} ago", duration(secs))
    }
}

/// Unix seconds of an RFC 3339 time in UTC or with an offset (`2026-12-02T23:09:30Z`,
/// `2026-12-02 23:09:30+01:00`, fractions allowed). `None` when it is not one.
pub fn parse_rfc3339(text: &str) -> Option<u64> {
    let text = text.trim();
    let b = text.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> { text.get(r)?.parse().ok() };
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hour, min, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') {
        return None;
    }
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let mut rest = &text[19..];
    if let Some(frac) = rest.strip_prefix('.') {
        let digits = frac.bytes().take_while(u8::is_ascii_digit).count();
        rest = &frac[digits..];
    }
    let offset = match rest {
        "" | "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let h: i64 = rest.get(1..3)?.parse().ok()?;
            let m: i64 = rest.get(4..6)?.parse().ok()?;
            sign * (h * 3600 + m * 60)
        }
    };
    // days from the civil date (Howard Hinnant's algorithm)
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let t = days * 86_400 + hour * 3600 + min * 60 + sec - offset;
    u64::try_from(t).ok()
}

/// The civil date and time of Unix seconds, in UTC: `2026-12-02 23:09`.
pub fn date_time(t: u64) -> String {
    let days = (t / 86_400) as i64;
    let secs = t % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60
    )
}

/// The date of an RFC 3339 time (`2026-12-02`), or the text as it came.
pub fn date(text: &str) -> String {
    match parse_rfc3339(text) {
        Some(t) => date_time(t)[..10].to_string(),
        None => text.to_string(),
    }
}

/// An RFC 3339 time as `12 min ago`, or the text as it came.
pub fn ago_rfc3339(text: &str, now: u64) -> String {
    match parse_rfc3339(text) {
        Some(t) => ago(t, now),
        None => text.to_string(),
    }
}

/// `/nix/store/<hash>-nixos-system-cakeos-attic-26.05.20261202.e713fda` →
/// `26.05.20261202.e713fda`; anything else is shortened to its hash's first 8 characters.
pub fn system_version(store_path: &str) -> String {
    let base = store_path.rsplit('/').next().unwrap_or(store_path);
    let (hash, name) = base.split_once('-').unwrap_or((base, ""));
    if let Some(rest) = name.strip_prefix("nixos-system-") {
        // the version is what follows the host name: its first part starting with a digit
        if let Some(ix) = rest
            .match_indices('-')
            .map(|(i, _)| i + 1)
            .find(|&i| rest[i..].starts_with(|c: char| c.is_ascii_digit()))
        {
            // Two builds of the same nixpkgs share the version: the store hash tells them apart.
            return format!(
                "{} · {}",
                &rest[ix..],
                hash.chars().take(7).collect::<String>()
            );
        }
    }
    hash.chars().take(8).collect()
}

/// A git revision's first 7 characters.
pub fn short_rev(rev: &str) -> &str {
    rev.get(..7).unwrap_or(rev)
}

/// `5 s`, `1 min 20 s`: a countdown.
pub fn countdown(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} s")
    } else if secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{} min {} s", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1024), "1.0 KiB");
        assert_eq!(bytes(44_882_408_243), "41.8 GiB");
        assert_eq!(bytes(200 * 1024 * 1024), "200 MiB");
    }

    #[test]
    fn durations() {
        assert_eq!(duration(5), "5 s");
        assert_eq!(duration(125), "2 min");
        assert_eq!(duration(7200), "2 h");
        assert_eq!(duration(86_400 * 12 + 5), "12 days");
        assert_eq!(duration(86_400 * 2), "2 days");
        assert_eq!(ago(0, 100), "never");
        assert_eq!(ago(90, 100), "just now");
        assert_eq!(ago(100, 100 + 3600 * 5), "5 h ago");
        assert_eq!(countdown(20), "20 s");
        assert_eq!(countdown(80), "1 min 20 s");
        assert_eq!(countdown(900), "15 min");
    }

    #[test]
    fn rfc3339() {
        assert_eq!(parse_rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_rfc3339("2026-12-02T23:09:30Z"), Some(1_796_252_970));
        assert_eq!(
            parse_rfc3339("2026-12-03T00:09:30.123+01:00"),
            Some(1_796_252_970)
        );
        assert_eq!(parse_rfc3339("2026-12-02 23:09:30"), Some(1_796_252_970));
        assert_eq!(parse_rfc3339("yesterday"), None);
        assert_eq!(parse_rfc3339("2026-13-02T23:09:30Z"), None);
        assert_eq!(date_time(1_796_252_970), "2026-12-02 23:09");
        assert_eq!(date("2026-12-02T23:09:30Z"), "2026-12-02");
        assert_eq!(date("soon"), "soon");
    }

    #[test]
    fn versions() {
        assert_eq!(
            system_version(
                "/nix/store/0c4m3yd3pbxl2v9m4sl1d4bkjql4c5rx-nixos-system-cakeos-attic-26.05.20261202.e713fda"
            ),
            "26.05.20261202.e713fda · 0c4m3yd"
        );
        assert_eq!(
            system_version("/nix/store/0c4m3yd3pbxl2v9m4sl1d4bkjql4c5rx-something"),
            "0c4m3yd3"
        );
        assert_eq!(short_rev("e713fda5ec9fad59317d"), "e713fda");
    }
}
