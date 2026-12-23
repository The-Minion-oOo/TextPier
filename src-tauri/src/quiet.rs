use jiff::{
    SignedDuration, Timestamp, ZonedDateTime,
    tz::{AmbiguousOffset, TimeZone},
};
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
    Paused(Timestamp),
    Scheduled(u8),
}

pub fn unix_seconds(time: Timestamp) -> i64 {
    // Unix seconds in settings use the preceding whole second before the epoch.
    time.as_second() - i64::from(time.subsec_nanosecond() < 0)
}

pub fn local_now() -> ZonedDateTime {
    local_time(Timestamp::now())
}

pub fn local_time(time: Timestamp) -> ZonedDateTime {
    time.to_zoned_datetime(local_time_zone())
}

#[cfg(windows)]
fn local_time_zone() -> TimeZone {
    use jiff::tz::Offset;
    use windows_sys::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation, TIME_ZONE_ID_INVALID,
    };

    let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
    // SAFETY: The API writes to a valid, initialized time zone structure.
    let status = unsafe { GetDynamicTimeZoneInformation(&mut info) };
    if status != TIME_ZONE_ID_INVALID
        && info.StandardDate.wMonth == 0
        && info.DaylightDate.wMonth == 0
        && let Some(seconds) = info.Bias.checked_mul(-60)
        && let Ok(offset) = Offset::from_seconds(seconds)
    {
        // Keep the Windows offset when the clock has no daylight saving transitions.
        return offset.to_time_zone();
    }

    // Read the current Windows zone without a process TZ override or a cached zone.
    TimeZone::try_system_with_tz_env(None).unwrap_or(TimeZone::UTC)
}

#[cfg(not(windows))]
fn local_time_zone() -> TimeZone {
    TimeZone::system()
}

// A pause or mute until tomorrow lasts at most 32 hours, plus any clock change.
const LONGEST_PAUSE: i64 = 36 * 3_600;

// An end further away was saved while the PC clock was wrong.
pub fn is_active_until(now: i64, end: i64) -> bool {
    end > now && end.saturating_sub(now) <= LONGEST_PAUSE
}

pub fn active_pause(now: i64, paused_until: Option<i64>) -> Option<Timestamp> {
    let until = Timestamp::from_second(paused_until?).ok()?;
    is_active_until(now, until.as_second()).then_some(until)
}

pub fn quiet_until(
    now_local: &ZonedDateTime,
    quiet_hours: Option<Hours>,
    paused_until: Option<i64>,
) -> Option<QuietUntil> {
    if let Some(until) = active_pause(unix_seconds(now_local.timestamp()), paused_until) {
        return Some(QuietUntil::Paused(until));
    }

    let (start, end) = quiet_hours?;
    if start >= 24 || end >= 24 || start == end {
        return None;
    }

    let hour = now_local.hour() as u8;
    let quiet = if start < end {
        (start..end).contains(&hour)
    } else {
        hour >= start || hour < end
    };
    quiet.then_some(QuietUntil::Scheduled(end))
}

pub fn is_quiet(
    now_local: &ZonedDateTime,
    quiet_hours: Option<Hours>,
    paused_until: Option<i64>,
) -> bool {
    quiet_until(now_local, quiet_hours, paused_until).is_some()
}

pub fn pause_end(now_local: &ZonedDateTime, pause: Pause) -> Option<i64> {
    if pause == Pause::Hour {
        return unix_seconds(now_local.timestamp()).checked_add(3_600);
    }

    tomorrow_at_eight(now_local)
}

pub fn tomorrow_at_eight(now_local: &ZonedDateTime) -> Option<i64> {
    let tomorrow = now_local.date().tomorrow().ok()?.at(8, 0, 0, 0);
    let zone = now_local.time_zone();
    // Advance to the first valid local minute if the clock skips 8 a.m.
    (0..1_440).find_map(|minute| {
        let local = tomorrow
            .checked_add(SignedDuration::from_mins(minute))
            .ok()?;
        let candidate = zone.to_ambiguous_timestamp(local);
        if matches!(candidate.offset(), AmbiguousOffset::Gap { .. }) {
            return None;
        }
        candidate.earlier().ok().map(unix_seconds)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_ends_saved_while_the_clock_was_wrong() -> Result<(), jiff::Error> {
        let midnight = "2026-10-24T00:00:00+02:00[Europe/Berlin]".parse::<ZonedDateTime>()?;
        let now = unix_seconds(midnight.timestamp());
        for pause in [Pause::Hour, Pause::Tomorrow] {
            let end = pause_end(&midnight, pause);
            assert_eq!(active_pause(now, end).map(Timestamp::as_second), end);
        }
        for end in [now, now - 1, now + LONGEST_PAUSE + 1, i64::MAX] {
            assert!(active_pause(now, Some(end)).is_none());
            assert!(!is_active_until(now, end));
        }
        assert!(!is_active_until(i64::MIN, i64::MAX));
        Ok(())
    }

    #[test]
    fn starts_at_the_first_hour_and_ends_before_the_last_hour() -> Result<(), jiff::Error> {
        let hours = Some((0, 8));
        for (time, expected) in [
            ("2026-01-02T00:00:00+00:00[UTC]", true),
            ("2026-01-02T07:59:59+00:00[UTC]", true),
            ("2026-01-02T08:00:00+00:00[UTC]", false),
            ("2026-01-02T23:59:59+00:00[UTC]", false),
        ] {
            assert_eq!(
                is_quiet(&time.parse::<ZonedDateTime>()?, hours, None),
                expected
            );
        }
        Ok(())
    }

    #[test]
    fn spans_midnight_and_ignores_invalid_hours() -> Result<(), jiff::Error> {
        let hours = Some((22, 7));
        for (time, expected) in [
            ("2026-01-01T21:59:59+00:00[UTC]", false),
            ("2026-01-01T22:00:00+00:00[UTC]", true),
            ("2026-01-02T00:00:00+00:00[UTC]", true),
            ("2026-01-02T06:59:59+00:00[UTC]", true),
            ("2026-01-02T07:00:00+00:00[UTC]", false),
        ] {
            let now = time.parse::<ZonedDateTime>()?;
            assert_eq!(is_quiet(&now, hours, None), expected);
            assert!(!is_quiet(&now, Some((27, 7)), None));
            assert!(!is_quiet(&now, Some((7, 7)), None));
        }
        Ok(())
    }

    #[test]
    fn expires_pauses_at_the_saved_instant() -> Result<(), jiff::Error> {
        let now = "2026-01-02T12:00:00+00:00[UTC]".parse::<ZonedDateTime>()?;
        assert!(is_quiet(&now, None, Some(now.timestamp().as_second() + 1)));
        assert!(!is_quiet(&now, None, Some(now.timestamp().as_second())));
        assert!(!is_quiet(&now, None, Some(i64::MAX)));
        Ok(())
    }

    #[test]
    fn daylight_saving_uses_wall_hours_for_schedules_and_elapsed_time_for_pauses()
    -> Result<(), jiff::Error> {
        let schedule = Some((22, 7));
        let before = "2026-03-08T01:30:00-05:00[America/New_York]".parse::<ZonedDateTime>()?;
        let after = "2026-03-08T03:00:00-04:00[America/New_York]".parse::<ZonedDateTime>()?;
        let end = "2026-03-08T07:00:00-04:00[America/New_York]".parse::<ZonedDateTime>()?;
        assert!(is_quiet(&before, schedule, None));
        assert!(is_quiet(&after, schedule, None));
        assert!(!is_quiet(&end, schedule, None));
        let pause = pause_end(&before, Pause::Hour);
        assert!(is_quiet(&after, None, pause));
        assert!(!is_quiet(
            &"2026-03-08T03:30:00-04:00[America/New_York]".parse::<ZonedDateTime>()?,
            None,
            pause
        ));
        let first = "2026-11-01T01:30:00-04:00[America/New_York]".parse::<ZonedDateTime>()?;
        let second = "2026-11-01T01:30:00-05:00[America/New_York]".parse::<ZonedDateTime>()?;
        assert!(is_quiet(&first, schedule, None));
        assert!(is_quiet(&second, schedule, None));
        assert!(!is_quiet(&second, None, pause_end(&first, Pause::Hour)));
        Ok(())
    }

    #[test]
    fn unix_seconds_keep_the_preceding_second_before_the_epoch() -> Result<(), jiff::Error> {
        assert_eq!(unix_seconds("1969-12-31T23:59:59.5Z".parse()?), -1);
        assert_eq!(unix_seconds("1970-01-01T00:00:00.5Z".parse()?), 0);
        Ok(())
    }

    #[test]
    fn tomorrow_pause_uses_the_first_valid_minute_and_the_first_repeated_time()
    -> Result<(), jiff::Error> {
        // Put both transitions close to 8 a.m. so they affect the pause deadline.
        let zone = TimeZone::posix("EST5EDT,M3.2.0/7:45,M11.1.0/9")?;
        for (start, end) in [
            ("2026-03-07T23:00:00-05:00", "2026-03-08T08:45:00-04:00"),
            ("2026-10-31T23:00:00-04:00", "2026-11-01T08:00:00-04:00"),
        ] {
            let now = start.parse::<Timestamp>()?.to_zoned_datetime(zone.clone());
            assert_eq!(
                pause_end(&now, Pause::Tomorrow),
                Some(end.parse::<Timestamp>()?.as_second())
            );
        }
        Ok(())
    }

    #[test]
    fn tomorrow_pause_targets_the_next_calendar_day() -> Result<(), jiff::Error> {
        let now = "2026-12-31T05:00:00+01:00[+01:00]".parse::<ZonedDateTime>()?;
        let end = "2027-01-01T08:00:00+01:00[+01:00]".parse::<ZonedDateTime>()?;
        assert_eq!(
            pause_end(&now, Pause::Tomorrow),
            Some(end.timestamp().as_second())
        );
        Ok(())
    }
}
