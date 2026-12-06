use chrono::{DateTime, TimeDelta, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

pub type Hours = (u8, u8);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Pause {
    Hour,
    Tomorrow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuietUntil {
    Paused(DateTime<chrono::Utc>),
    Scheduled(u8),
}

pub fn active_pause(now: i64, paused_until: Option<i64>) -> Option<DateTime<chrono::Utc>> {
    let until = DateTime::from_timestamp(paused_until?, 0)?;
    (until.timestamp() > now).then_some(until)
}

pub fn quiet_until(
    now_local: &DateTime<impl TimeZone>,
    quiet_hours: Option<Hours>,
    paused_until: Option<i64>,
) -> Option<QuietUntil> {
    if let Some(until) = active_pause(now_local.timestamp(), paused_until) {
        return Some(QuietUntil::Paused(until));
    }

    let (start, end) = quiet_hours?;
    if start >= 24 || end >= 24 || start == end {
        return None;
    }

    let hour = now_local.hour();
    let (start_hour, end_hour) = (u32::from(start), u32::from(end));
    let quiet = if start < end {
        (start_hour..end_hour).contains(&hour)
    } else {
        hour >= start_hour || hour < end_hour
    };
    quiet.then_some(QuietUntil::Scheduled(end))
}

pub fn is_quiet(
    now_local: &DateTime<impl TimeZone>,
    quiet_hours: Option<Hours>,
    paused_until: Option<i64>,
) -> bool {
    quiet_until(now_local, quiet_hours, paused_until).is_some()
}

pub fn pause_end(now_local: &DateTime<impl TimeZone>, pause: Pause) -> Option<i64> {
    if pause == Pause::Hour {
        return now_local.timestamp().checked_add(3_600);
    }

    tomorrow_at_eight(now_local)
}

pub fn tomorrow_at_eight(now_local: &DateTime<impl TimeZone>) -> Option<i64> {
    let tomorrow = now_local.date_naive().succ_opt()?.and_hms_opt(8, 0, 0)?;
    let zone = now_local.timezone();
    // Advance to the first valid local minute if the clock skips the set time.
    (0..1_440).find_map(|minute| {
        let local = tomorrow.checked_add_signed(TimeDelta::minutes(minute))?;
        zone.from_local_datetime(&local)
            .earliest()
            .map(|time| time.timestamp())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_the_first_hour_and_ends_before_the_last_hour() -> chrono::ParseResult<()> {
        let hours = Some((0, 8));
        for (time, expected) in [
            ("2026-01-02T00:00:00+00:00", true),
            ("2026-01-02T07:59:59+00:00", true),
            ("2026-01-02T08:00:00+00:00", false),
            ("2026-01-02T23:59:59+00:00", false),
        ] {
            assert_eq!(
                is_quiet(&DateTime::parse_from_rfc3339(time)?, hours, None),
                expected
            );
        }
        Ok(())
    }

    #[test]
    fn spans_midnight_and_ignores_invalid_hours() -> chrono::ParseResult<()> {
        let hours = Some((22, 7));
        for (time, expected) in [
            ("2026-01-01T21:59:59+00:00", false),
            ("2026-01-01T22:00:00+00:00", true),
            ("2026-01-02T00:00:00+00:00", true),
            ("2026-01-02T06:59:59+00:00", true),
            ("2026-01-02T07:00:00+00:00", false),
        ] {
            let now = DateTime::parse_from_rfc3339(time)?;
            assert_eq!(is_quiet(&now, hours, None), expected);
            assert!(!is_quiet(&now, Some((27, 7)), None));
            assert!(!is_quiet(&now, Some((7, 7)), None));
        }
        Ok(())
    }

    #[test]
    fn expires_pauses_at_the_saved_instant() -> chrono::ParseResult<()> {
        let now = DateTime::parse_from_rfc3339("2026-01-02T12:00:00+00:00")?;
        assert!(is_quiet(&now, None, Some(now.timestamp() + 1)));
        assert!(!is_quiet(&now, None, Some(now.timestamp())));
        assert!(!is_quiet(&now, None, Some(i64::MAX)));
        Ok(())
    }

    #[test]
    fn daylight_saving_uses_wall_hours_for_schedules_and_elapsed_time_for_pauses()
    -> chrono::ParseResult<()> {
        let schedule = Some((22, 7));
        let before = DateTime::parse_from_rfc3339("2026-03-08T01:30:00-05:00")?;
        let after = DateTime::parse_from_rfc3339("2026-03-08T03:00:00-04:00")?;
        let end = DateTime::parse_from_rfc3339("2026-03-08T07:00:00-04:00")?;
        assert!(is_quiet(&before, schedule, None));
        assert!(is_quiet(&after, schedule, None));
        assert!(!is_quiet(&end, schedule, None));
        let pause = pause_end(&before, Pause::Hour);
        assert!(is_quiet(&after, None, pause));
        assert!(!is_quiet(
            &DateTime::parse_from_rfc3339("2026-03-08T03:30:00-04:00")?,
            None,
            pause
        ));
        let first = DateTime::parse_from_rfc3339("2026-11-01T01:30:00-04:00")?;
        let second = DateTime::parse_from_rfc3339("2026-11-01T01:30:00-05:00")?;
        assert!(is_quiet(&first, schedule, None));
        assert!(is_quiet(&second, schedule, None));
        assert!(!is_quiet(&second, None, pause_end(&first, Pause::Hour)));
        Ok(())
    }

    #[test]
    fn tomorrow_pause_targets_the_next_calendar_day() -> chrono::ParseResult<()> {
        let now = DateTime::parse_from_rfc3339("2026-12-31T05:00:00+01:00")?;
        let end = DateTime::parse_from_rfc3339("2027-01-01T08:00:00+01:00")?;
        assert_eq!(pause_end(&now, Pause::Tomorrow), Some(end.timestamp()));
        Ok(())
    }
}
