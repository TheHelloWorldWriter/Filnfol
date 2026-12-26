//! Sizes, numbers, dates and times as text, in the user's Windows format.

use std::time::SystemTime;

use jiff::civil::Weekday;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    DATE_LONGDATE, GetDateFormatEx, GetLocaleInfoEx, GetNumberFormatEx, GetTimeFormatEx,
    LOCALE_IFIRSTDAYOFWEEK, LOCALE_SDECIMAL, LOCALE_SGROUPING, LOCALE_SSHORTDATE, LOCALE_STHOUSAND,
    LOCALE_STIMEFORMAT, NUMBERFMTW, TIME_FORMAT_FLAGS,
};
use windows::Win32::UI::Shell::{
    SFBS_FLAGS_TRUNCATE_UNDISPLAYED_DECIMAL_DIGITS, StrFormatByteSizeEx,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::{times, win32};

/// The locale name that stands for the user's own settings.
const USER_DEFAULT: PCWSTR = PCWSTR::null();

/// Room for any text that Windows formats here.
const BUFFER_LENGTH: usize = 256;

/// A size such as `157 MB (164,737,388 bytes)`, or only `512 bytes` below 1,024 bytes.
pub fn size(bytes: u64) -> String {
    if bytes < 1024 {
        exact_size(bytes)
    } else {
        format!("{} ({})", short_size(bytes), exact_size(bytes))
    }
}

/// A size such as `157 MB`, or `512 bytes` below 1,024 bytes.
pub fn short_size(bytes: u64) -> String {
    if bytes < 1024 {
        return exact_size(bytes);
    }
    let mut buffer = [0; BUFFER_LENGTH];
    // Explorer cuts the digits off instead of rounding them.
    let flags = SFBS_FLAGS_TRUNCATE_UNDISPLAYED_DECIMAL_DIGITS;
    // SAFETY: the buffer is passed with its length.
    match unsafe { StrFormatByteSizeEx(bytes, flags, &mut buffer) } {
        Ok(()) => win32::text(&buffer),
        Err(_) => exact_size(bytes),
    }
}

/// A whole number such as `164,737,388`.
pub fn number(value: u64) -> String {
    number_in(USER_DEFAULT, value)
}

/// Long date and time in local time, such as `Thursday, October 23, 1997 8:58:09 AM`.
///
/// `None` when the date is outside the range that can be shown.
pub fn date_time(time: SystemTime) -> Option<String> {
    let time = times::to_local(time)?;
    let time = SYSTEMTIME {
        wYear: time.year().try_into().ok()?,
        wMonth: time.month().try_into().ok()?,
        wDay: time.day().try_into().ok()?,
        wHour: time.hour().try_into().ok()?,
        wMinute: time.minute().try_into().ok()?,
        wSecond: time.second().try_into().ok()?,
        ..Default::default()
    };
    date_time_in(USER_DEFAULT, &time)
}

/// Whether the user's Windows shows times with a 24-hour clock.
pub fn uses_24_hour_clock() -> bool {
    has_24_hours(&locale_info(USER_DEFAULT, LOCALE_STIMEFORMAT))
}

/// The user's short date format, written the way `strftime` expects it, such as `%-m/%-d/%Y`.
pub fn short_date_format() -> String {
    strftime_format(&locale_info(USER_DEFAULT, LOCALE_SSHORTDATE))
}

/// The day on which the user's calendar weeks begin.
pub fn first_day_of_week() -> Weekday {
    let day = locale_info(USER_DEFAULT, LOCALE_IFIRSTDAYOFWEEK).parse().ok();
    day.and_then(|day| Weekday::from_monday_zero_offset(day).ok()).unwrap_or(Weekday::Monday)
}

/// Translates a Windows date format, such as `d.M.yyyy`. Names of months become numbers, because
/// `strftime` only knows them in English.
fn strftime_format(format: &str) -> String {
    let mut result = String::new();
    for (index, part) in format.split('\'').enumerate() {
        // Every second part was in quotes and is plain text.
        if index % 2 == 1 {
            result.push_str(&part.replace('%', "%%"));
            continue;
        }
        let units: Vec<char> = part.chars().collect();
        for run in units.chunk_by(|a, b| a == b) {
            match (run[0], run.len()) {
                ('d', 1) => result.push_str("%-d"),
                ('d', 2) => result.push_str("%d"),
                ('d', _) => result.push_str("%a"),
                ('M', 1) => result.push_str("%-m"),
                ('M', _) => result.push_str("%m"),
                // The year is always complete, as a file can be from another century.
                ('y', _) => result.push_str("%Y"),
                ('g', _) => {}
                ('%', length) => result.push_str(&"%%".repeat(length)),
                (other, length) => result.extend(std::iter::repeat_n(other, length)),
            }
        }
    }
    result
}

/// A size in bytes, such as `164,737,388 bytes`.
fn exact_size(bytes: u64) -> String {
    let unit = if bytes == 1 { "byte" } else { "bytes" };
    format!("{} {unit}", number(bytes))
}

/// [`number`] for any locale.
fn number_in(locale: PCWSTR, value: u64) -> String {
    let decimal_separator = HSTRING::from(locale_info(locale, LOCALE_SDECIMAL));
    let thousands_separator = HSTRING::from(locale_info(locale, LOCALE_STHOUSAND));
    // Without a format of our own, Windows would add decimals.
    let format = NUMBERFMTW {
        NumDigits: 0,
        LeadingZero: 1,
        Grouping: grouping(&locale_info(locale, LOCALE_SGROUPING)),
        lpDecimalSep: PWSTR(decimal_separator.as_ptr().cast_mut()),
        lpThousandSep: PWSTR(thousands_separator.as_ptr().cast_mut()),
        NegativeOrder: 1,
    };
    let digits = value.to_string();
    let text = filled(|buffer| {
        // SAFETY: all texts end with a null and outlive the call, which does not change the
        // separators, and the buffer is passed with its length.
        unsafe {
            GetNumberFormatEx(
                locale,
                0,
                &HSTRING::from(&digits),
                Some(&raw const format),
                Some(buffer),
            )
        }
    });
    text.unwrap_or(digits)
}

/// The digit grouping of a locale, such as `3;0`, as the number that Windows expects.
///
/// The final 0 repeats the last group in one form and prevents that in the other.
fn grouping(setting: &str) -> u32 {
    let digits: String = setting.split(';').collect();
    let digits = match digits.strip_suffix('0') {
        Some(repeating) => repeating.to_owned(),
        None => digits + "0",
    };
    digits.parse().unwrap_or(0)
}

/// [`date_time`] for any locale and a time that is already local.
fn date_time_in(locale: PCWSTR, time: &SYSTEMTIME) -> Option<String> {
    let date = filled(|buffer| {
        // SAFETY: `time` outlives the call, and the buffer is passed with its length.
        unsafe {
            GetDateFormatEx(
                locale,
                DATE_LONGDATE,
                Some(time),
                PCWSTR::null(),
                Some(buffer),
                PCWSTR::null(),
            )
        }
    })?;
    let time = filled(|buffer| {
        // SAFETY: `time` outlives the call, and the buffer is passed with its length.
        unsafe {
            GetTimeFormatEx(locale, TIME_FORMAT_FLAGS(0), Some(time), PCWSTR::null(), Some(buffer))
        }
    })?;
    Some(format!("{date} {time}"))
}

/// Whether a time format, such as `h:mm:ss tt`, has 24 hours. Quoted text does not count.
fn has_24_hours(time_format: &str) -> bool {
    time_format.split('\'').step_by(2).any(|unquoted| unquoted.contains('H'))
}

/// One setting of a locale, or an empty text if there is no such setting.
fn locale_info(locale: PCWSTR, setting: u32) -> String {
    // SAFETY: the buffer is passed with its length.
    filled(|buffer| unsafe { GetLocaleInfoEx(locale, setting, Some(buffer)) }).unwrap_or_default()
}

/// The text a Windows function writes, or `None` if it returns 0 for failure.
fn filled(write: impl FnOnce(&mut [u16]) -> i32) -> Option<String> {
    let mut buffer = [0; BUFFER_LENGTH];
    (write(&mut buffer) != 0).then(|| win32::text(&buffer))
}

#[cfg(test)]
mod tests {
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
}
