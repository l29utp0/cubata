use chrono::{Datelike, NaiveDate};

const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
/// dd-MM-yyyy, strictly zero-padded (TryParseExact equivalent).
pub fn parse_prefix(stem: &str) -> Option<NaiveDate> {
    let b = stem.as_bytes();
    if b.len() < 10 {
        return None;
    }
    let digits = |r: &[u8]| r.iter().all(|c| c.is_ascii_digit());
    if !(digits(&b[..2]) && b[2] == b'-' && digits(&b[3..5]) && b[5] == b'-' && digits(&b[6..10])) {
        return None;
    }
    NaiveDate::parse_from_str(&stem[..10], "%d-%m-%Y").ok()
}

/// dd-MM-yyyy (the date format used in archive lists)
pub fn short(date: NaiveDate) -> String {
    format!("{:02}-{:02}-{}", date.day(), date.month(), date.year())
}

/// "d MMMM yyyy" in pt-PT
pub fn display(date: NaiveDate) -> String {
    format!(
        "{} {} {}",
        date.day(),
        MONTHS[(date.month() - 1) as usize],
        date.year()
    )
}

/// "ddd, dd MMM yyyy HH:mm:ss +0000" — RSS 2.0 expects English RFC 822 names.
pub fn rss_pub(date: NaiveDate) -> String {
    format!("{} 00:00:00 +0000", date.format("%a, %d %b %Y"))
}

/// lastBuildDate
pub fn rss_now() -> String {
    chrono::Utc::now()
        .format("%a, %d %b %Y %H:%M:%S +0000")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn parses_strictly_zero_padded_prefixes() {
        assert_eq!(parse_prefix("03-10-2025-post"), Some(date(2025, 10, 3)));
        assert_eq!(parse_prefix("03-10-2025"), Some(date(2025, 10, 3)));
        assert_eq!(parse_prefix("3-10-2025-post"), None);
        assert_eq!(parse_prefix("03-1-2025-post"), None);
        assert_eq!(parse_prefix("03-10-25-post"), None);
        assert_eq!(parse_prefix("32-10-2025-post"), None);
        assert_eq!(parse_prefix("29-02-2023-post"), None);
        assert_eq!(parse_prefix("short"), None);
    }

    #[test]
    fn formats_short_and_long_dates() {
        assert_eq!(short(date(2025, 10, 3)), "03-10-2025");
        assert_eq!(display(date(2025, 10, 3)), "3 outubro 2025");
        assert_eq!(display(date(2025, 12, 25)), "25 dezembro 2025");
    }

    #[test]
    fn formats_rss_pub_date_as_midnight_utc() {
        assert_eq!(rss_pub(date(2025, 3, 9)), "Sun, 09 Mar 2025 00:00:00 +0000");
    }
}
