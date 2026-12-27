//! Tests of the `format` module.

use windows::Win32::Globalization::LOCALE_NAME_INVARIANT;
use windows::core::w;

use super::*;

/// Digits only, because separators depend on the settings of the PC.
fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Whole numbers are grouped and have no decimals.
#[test]
fn numbers() {
    assert_eq!(number_in(LOCALE_NAME_INVARIANT, 0), "0");
    assert_eq!(number_in(LOCALE_NAME_INVARIANT, 999), "999");
    assert_eq!(number_in(LOCALE_NAME_INVARIANT, 164_737_388), "164,737,388");
    assert_eq!(number_in(LOCALE_NAME_INVARIANT, u64::MAX), "18,446,744,073,709,551,615");
    assert_eq!(digits(&number(164_737_388)), "164737388");
}

/// Every form of the grouping setting is understood.
#[test]
fn groupings() {
    let cases = [("3;0", 3), ("3;2;0", 32), ("3", 30), ("0", 0), ("0;0", 0), ("", 0)];
    for (setting, expected) in cases {
        assert_eq!(grouping(setting), expected, "{setting}");
    }
}

/// The usual short date formats are translated, with quoted text left alone.
#[test]
fn short_date_formats() {
    let cases = [
        ("M/d/yyyy", "%-m/%-d/%Y"),
        ("dd.MM.yyyy", "%d.%m.%Y"),
        ("yyyy-MM-dd", "%Y-%m-%d"),
        ("d MMM yy", "%-d %m %Y"),
        ("d.M.yyyy 'd.'", "%-d.%-m.%Y d."),
    ];
    for (format, expected) in cases {
        assert_eq!(strftime_format(format), expected, "{format}");
    }
    let date = jiff::civil::date(2026, 3, 7).strftime(&short_date_format()).to_string();
    assert!(date.contains("2026") && date.contains('3') && date.contains('7'), "{date}");
}

/// Small sizes are exact, and larger ones have both forms.
#[test]
fn sizes() {
    assert_eq!(size(0), "0 bytes");
    assert_eq!(size(1), "1 byte");
    assert_eq!(size(512), "512 bytes");
    assert_eq!(short_size(1), "1 byte");
    assert!(digits(&short_size(164_737_388)).starts_with("157"));
    let expected = format!("{} ({} bytes)", short_size(164_737_388), number(164_737_388));
    assert_eq!(size(164_737_388), expected);
    assert!(size(1024).contains('('));
    assert!(digits(&short_size(u64::MAX)).starts_with("15"));
}

/// The date comes first, with the names of the weekday and the month, then the time.
#[test]
fn dates() {
    let time = SYSTEMTIME {
        wYear: 1997,
        wMonth: 10,
        wDay: 23,
        wHour: 8,
        wMinute: 58,
        wSecond: 9,
        ..Default::default()
    };
    let text = date_time_in(LOCALE_NAME_INVARIANT, &time);
    assert_eq!(text.as_deref(), Some("Thursday, 23 October 1997 08:58:09"));
    assert!(date_time(SystemTime::now()).is_some());
}

/// The clock is recognized from the time format.
#[test]
fn clocks() {
    assert!(has_24_hours("HH:mm:ss"));
    assert!(has_24_hours("H'h'mm"));
    assert!(!has_24_hours("h:mm:ss tt"));
    assert!(!has_24_hours("'H' h:mm tt"));
    assert!(has_24_hours(&locale_info(LOCALE_NAME_INVARIANT, LOCALE_STIMEFORMAT)));
    assert_eq!(locale_info(w!("not a locale"), LOCALE_STIMEFORMAT), "");
}

/// Small shares get more decimals, and are not shown as nothing when they are tiny.
#[test]
fn percents() {
    let point = locale_info(USER_DEFAULT, LOCALE_SDECIMAL);
    let cases = [
        (0, 100, "0%"),
        (83, 10_000, "0.83%"),
        (19, 1000, "1.9%"),
        (444, 1000, "44%"),
        (5, 5, "100%"),
        (0, 0, "0%"),
    ];
    for (part, whole, expected) in cases {
        assert_eq!(percent(part, whole), Some(expected.replace('.', &point)));
    }
    assert_eq!(percent(1, 1_000_000), None);
}
