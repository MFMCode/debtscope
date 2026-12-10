//! Fechas y horas en UTC con aritmética propia (sin `chrono` ni `time`).
//!
//! Un instante es un `i64` de segundos Unix. La conversión usa el algoritmo de
//! días civiles de Howard Hinnant: sin tablas ni bucles por año.

use thiserror::Error;

/// Segundos de un día.
pub const SECONDS_PER_DAY: i64 = 86_400;

/// Fecha y hora civiles en UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// Error al interpretar una fecha.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TimeError {
    #[error("invalid date `{0}`, expected YYYY-MM-DD")]
    InvalidDate(String),
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Días desde 1970-01-01 hasta la fecha civil.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = i64::from(if month > 2 { month - 3 } else { month + 9 });
    let day_of_year = (153 * month_index + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Fecha civil `(año, mes, día)` de un número de días desde 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    // Los valores están acotados: día 1..=31 y mes 1..=12.
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

/// Descompone un instante Unix en fecha y hora civiles UTC.
pub fn civil_from_unix(timestamp: i64) -> Civil {
    let (year, month, day) = civil_from_days(timestamp.div_euclid(SECONDS_PER_DAY));
    let seconds_of_day = u32::try_from(timestamp.rem_euclid(SECONDS_PER_DAY)).unwrap_or(0);
    Civil {
        year,
        month,
        day,
        hour: seconds_of_day / 3600,
        minute: seconds_of_day % 3600 / 60,
        second: seconds_of_day % 60,
    }
}

/// Instante Unix de una fecha y hora civiles UTC.
pub fn unix_from_civil(civil: Civil) -> i64 {
    days_from_civil(civil.year, civil.month, civil.day) * SECONDS_PER_DAY
        + i64::from(civil.hour) * 3600
        + i64::from(civil.minute) * 60
        + i64::from(civil.second)
}

/// Formato `AAAA-MM-DDTHH:MM:SSZ`.
pub fn format_rfc3339(timestamp: i64) -> String {
    let c = civil_from_unix(timestamp);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        c.year, c.month, c.day, c.hour, c.minute, c.second
    )
}

/// Interpreta `AAAA-MM-DD` y devuelve las 00:00:00 UTC de ese día.
pub fn parse_date(text: &str) -> Result<i64, TimeError> {
    let invalid = || TimeError::InvalidDate(text.to_string());
    let bytes = text.as_bytes();
    let well_formed = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit());
    if !well_formed {
        return Err(invalid());
    }
    let year: i64 = text[0..4].parse().map_err(|_| invalid())?;
    let month: u32 = text[5..7].parse().map_err(|_| invalid())?;
    let day: u32 = text[8..10].parse().map_err(|_| invalid())?;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return Err(invalid());
    }
    Ok(days_from_civil(year, month, day) * SECONDS_PER_DAY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn civil(year: i64, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Civil {
        Civil {
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }

    #[test]
    fn req_06_known_instants_convert_both_ways() {
        let cases = [
            (0, civil(1970, 1, 1, 0, 0, 0)),
            (951_782_400, civil(2000, 2, 29, 0, 0, 0)),
            (4_107_542_400, civil(2100, 3, 1, 0, 0, 0)),
            (2_147_483_648, civil(2038, 1, 19, 3, 14, 8)),
            (1_796_908_931, civil(2026, 12, 10, 13, 22, 11)),
            (-1, civil(1969, 12, 31, 23, 59, 59)),
        ];
        for (timestamp, expected) in cases {
            assert_eq!(civil_from_unix(timestamp), expected, "{timestamp}");
            assert_eq!(unix_from_civil(expected), timestamp, "{expected:?}");
        }
    }

    #[test]
    fn req_06_formats_rfc3339_with_zero_padding() {
        assert_eq!(format_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_rfc3339(2_147_483_648), "2038-01-19T03:14:08Z");
        assert_eq!(format_rfc3339(1_000_000_000), "2001-09-09T01:46:40Z");
    }

    #[test]
    fn req_06_parses_valid_dates_at_midnight_utc() {
        assert_eq!(parse_date("1970-01-01"), Ok(0));
        assert_eq!(parse_date("2000-02-29"), Ok(951_782_400));
        assert_eq!(parse_date("2024-02-29"), Ok(1_709_164_800));
        assert_eq!(parse_date("2100-03-01"), Ok(4_107_542_400));
    }

    #[test]
    fn req_06_rejects_invalid_dates() {
        for text in [
            "",
            "2025-02-30",
            "2025-02-29",
            "2100-02-29",
            "2025-13-01",
            "2025-00-10",
            "2025-01-00",
            "2025-04-31",
            "25-01-01",
            "2025/01/01",
            "2025-1-01",
            "2025-01-011",
            "+025-01-01",
            "2025-01-0a",
            " 2025-01-01",
        ] {
            assert_eq!(
                parse_date(text),
                Err(TimeError::InvalidDate(text.to_string())),
                "{text:?}"
            );
        }
    }

    #[test]
    fn req_06_month_lengths_and_leap_years_follow_the_gregorian_calendar() {
        assert!(is_leap_year(2000) && is_leap_year(2024));
        assert!(!is_leap_year(1900) && !is_leap_year(2100) && !is_leap_year(2025));
        let lengths: Vec<u32> = (1..=12).map(|month| days_in_month(2025, month)).collect();
        assert_eq!(lengths, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
        assert_eq!(days_in_month(2024, 2), 29);
    }

    proptest! {
        #[test]
        fn req_06_civil_conversion_round_trips(
            // De 1970-01-01 a 2200-12-31.
            timestamp in 0i64..=7_289_654_400,
        ) {
            prop_assert_eq!(unix_from_civil(civil_from_unix(timestamp)), timestamp);
        }

        #[test]
        fn req_06_consecutive_days_are_consecutive_dates(day in 0i64..=84_000) {
            let today = civil_from_unix(day * SECONDS_PER_DAY);
            let tomorrow = civil_from_unix((day + 1) * SECONDS_PER_DAY);
            let advanced = tomorrow.day == today.day + 1 && tomorrow.month == today.month
                || tomorrow.day == 1
                    && (tomorrow.month == today.month % 12 + 1)
                    && today.day == days_in_month(today.year, today.month);
            prop_assert!(advanced, "{today:?} -> {tomorrow:?}");
        }

        #[test]
        fn req_06_parse_date_accepts_every_valid_date_and_matches_the_formatter(
            year in 1970i64..=2200,
            month in 1u32..=12,
            day_seed in 0u32..31,
        ) {
            let day = day_seed % days_in_month(year, month) + 1;
            let text = format!("{year:04}-{month:02}-{day:02}");
            let timestamp = parse_date(&text).unwrap();
            prop_assert_eq!(format_rfc3339(timestamp), format!("{text}T00:00:00Z"));
        }
    }
}
