// SPDX-License-Identifier: Apache-2.0
//! Calendar helpers. Timestamps are i64 microseconds since the Unix epoch, always UTC.

pub const MICROS_PER_SEC: i64 = 1_000_000;
pub const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SEC;

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// (year, month, day, hour, minute, second, microsecond)
fn split(micros: i64) -> (i64, i64, i64, i64, i64, i64, i64) {
    let days = micros.div_euclid(MICROS_PER_DAY);
    let rem = micros.rem_euclid(MICROS_PER_DAY);
    let (y, m, d) = civil_from_days(days);
    let secs = rem / MICROS_PER_SEC;
    let us = rem % MICROS_PER_SEC;
    (y, m, d, secs / 3600, (secs % 3600) / 60, secs % 60, us)
}

pub fn format_day(micros: i64) -> String {
    let (y, m, d, ..) = split(micros);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYY-MM-DDTHH:MM:SSZ`
pub fn format_iso_secs(micros: i64) -> String {
    let (y, m, d, hh, mm, ss, _) = split(micros);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// `YYYY-MM-DDTHH:MM:SS.ffffffZ`
pub fn format_iso_micros(micros: i64) -> String {
    let (y, m, d, hh, mm, ss, us) = split(micros);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}.{us:06}Z")
}

fn two(r: &[u8], i: &mut usize) -> Option<i64> {
    if *i + 2 > r.len() || !r[*i].is_ascii_digit() || !r[*i + 1].is_ascii_digit() {
        return None;
    }
    let v = i64::from(r[*i] - b'0') * 10 + i64::from(r[*i + 1] - b'0');
    *i += 2;
    Some(v)
}

fn digits(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// ISO-8601 subset: `YYYY-MM-DD[(T| )HH:MM[:SS[.f+]][Z|+HH[:MM]|-HH[:MM]]]`. Naive means UTC.
pub fn parse_iso(input: &str) -> Option<i64> {
    let s = input.trim();
    if !s.is_ascii() || s.len() < 10 {
        return None;
    }
    let b = s.as_bytes();
    if b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y = digits(&s[0..4])?;
    let mo = digits(&s[5..7])?;
    let d = digits(&s[8..10])?;
    if !(1..=9999).contains(&y) || !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) {
        return None;
    }
    let (mut hh, mut mm, mut ss, mut us, mut off_min) = (0i64, 0i64, 0i64, 0i64, 0i64);
    let rest = &s[10..];
    if !rest.is_empty() {
        let first = rest.as_bytes()[0];
        if first != b'T' && first != b't' && first != b' ' {
            return None;
        }
        let t = &rest[1..];
        let r = t.as_bytes();
        let mut i = 0usize;
        hh = two(r, &mut i)?;
        if i >= r.len() || r[i] != b':' {
            return None;
        }
        i += 1;
        mm = two(r, &mut i)?;
        if i < r.len() && r[i] == b':' {
            i += 1;
            ss = two(r, &mut i)?;
            if i < r.len() && (r[i] == b'.' || r[i] == b',') {
                i += 1;
                let start = i;
                while i < r.len() && r[i].is_ascii_digit() {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                let mut frac: String = t[start..i].chars().take(6).collect();
                while frac.len() < 6 {
                    frac.push('0');
                }
                us = frac.parse().ok()?;
            }
        }
        if i < r.len() {
            match r[i] {
                b'Z' | b'z' => i += 1,
                b'+' | b'-' => {
                    let sign = if r[i] == b'-' { -1 } else { 1 };
                    i += 1;
                    let oh = two(r, &mut i)?;
                    let mut om = 0;
                    if i < r.len() && r[i] == b':' {
                        i += 1;
                        om = two(r, &mut i)?;
                    } else if i < r.len() && r[i].is_ascii_digit() {
                        om = two(r, &mut i)?;
                    }
                    if oh >= 24 || om >= 60 {
                        return None;
                    }
                    off_min = sign * (oh * 60 + om);
                }
                _ => return None,
            }
        }
        if i != r.len() {
            return None;
        }
        if hh > 23 || mm > 59 || ss > 59 {
            return None;
        }
    }
    let days = days_from_civil(y, mo, d);
    let secs = days * 86_400 + hh * 3600 + mm * 60 + ss - off_min * 60;
    Some(secs * MICROS_PER_SEC + us)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_known_values() {
        assert_eq!(parse_iso("2026-01-01T00:00:00Z"), Some(1_767_225_600 * MICROS_PER_SEC));
        assert_eq!(parse_iso("2026-01-01T05:30:00+05:30"), parse_iso("2026-01-01T00:00:00"));
        assert_eq!(
            format_iso_micros(1_767_225_600 * MICROS_PER_SEC),
            "2026-01-01T00:00:00.000000Z"
        );
        assert_eq!(format_day(parse_iso("2026-02-28T23:59:59Z").unwrap()), "2026-02-28");
        assert!(parse_iso("2026-02-30").is_none());
        assert!(parse_iso("yesterday").is_none());
        assert_eq!(
            parse_iso("2026-01-01T00:00:00.5Z"),
            Some(1_767_225_600 * MICROS_PER_SEC + 500_000)
        );
    }
}
