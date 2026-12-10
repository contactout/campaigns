use laravel::time::{Timestamp, ToSpan, ZonedDateTime};

use crate::models::CampaignSettings;

/// How many days the search will walk before giving up.
///
/// A week is enough to reach any allowed weekday; the extra day absorbs a window whose opening hour
/// does not exist on a DST transition day.
const MAX_DAYS_AHEAD: u8 = 8;

/// Moves a computed send time onto the campaign's allowed sending window.
///
/// A campaign can restrict sending to certain weekdays and to an end-exclusive hour range within the
/// day. The window is evaluated in the recipient's effective timezone, so "09:00 on a weekday" means
/// 09:00 for the person receiving the email rather than for the server.
#[derive(Clone, Copy, Debug, Default)]
pub struct SendingWindow;

impl SendingWindow {
    /// Push the scheduled time forward to the next instant the campaign may send.
    pub fn next_allowed_at(&self, scheduled: Timestamp, timezone: &str, settings: &CampaignSettings) -> Timestamp {
        if settings.is_unrestricted_by_hour() && settings.sending_days == CampaignSettings::ALL_DAYS {
            return scheduled;
        }

        let mut local = match scheduled.in_tz(timezone) {
            Ok(local) => local,
            Err(_) => return scheduled,
        };

        for _ in 0..MAX_DAYS_AHEAD {
            if !settings.allows_weekday(local.weekday().to_monday_one_offset() as u8) {
                local = self.next_day_opening(&local, settings);

                continue;
            }

            if settings.is_unrestricted_by_hour() {
                return local.timestamp();
            }

            // Before the window opens, wait for it rather than skipping a day.
            if (local.hour() as u8) < settings.sending_hour_from {
                local = Self::at_hour(&local, settings.sending_hour_from);
            }

            // Re-check after setting the hour: an opening hour that does not exist on a DST
            // transition day is normalised, which can land outside the window and needs another day.
            if settings.allows_hour(local.hour() as u8) {
                return local.timestamp();
            }

            local = self.next_day_opening(&local, settings);
        }

        local.timestamp()
    }

    /// Move to the opening of the next day, keeping the time when no hour window applies.
    fn next_day_opening(&self, local: &ZonedDateTime, settings: &CampaignSettings) -> ZonedDateTime {
        let next = local.checked_add(1.day()).unwrap_or_else(|_| local.clone());

        if settings.is_unrestricted_by_hour() {
            next
        } else {
            Self::at_hour(&next, settings.sending_hour_from)
        }
    }

    /// The same local day at `hour:00:00`.
    fn at_hour(local: &ZonedDateTime, hour: u8) -> ZonedDateTime {
        local
            .with()
            .hour(hour as i8)
            .minute(0)
            .second(0)
            .subsec_nanosecond(0)
            .build()
            .unwrap_or_else(|_| local.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(timestamp: &str) -> Timestamp {
        timestamp.parse().unwrap()
    }

    fn settings(days: &[u8], from: u8, to: u8) -> CampaignSettings {
        CampaignSettings {
            sending_days: days.to_vec(),
            sending_hour_from: from,
            sending_hour_to: to,
            ..CampaignSettings::default()
        }
    }

    #[test]
    fn an_unrestricted_window_keeps_the_time() {
        let scheduled = at("2026-01-05T09:00:00Z");

        assert_eq!(
            SendingWindow.next_allowed_at(scheduled, "UTC", &CampaignSettings::default()),
            scheduled
        );
    }

    #[test]
    fn a_weekday_window_skips_the_weekend() {
        // 2026-01-03 is a Saturday; the next allowed weekday is Monday 2026-01-05.
        let next = SendingWindow.next_allowed_at(at("2026-01-03T09:00:00Z"), "UTC", &settings(&[1, 2, 3, 4, 5], 0, 0));

        assert_eq!(next, at("2026-01-05T09:00:00Z"));
    }

    #[test]
    fn an_hour_window_waits_for_the_opening_hour() {
        let next = SendingWindow.next_allowed_at(
            at("2026-01-05T06:00:00Z"),
            "UTC",
            &settings(&[1, 2, 3, 4, 5, 6, 7], 9, 17),
        );

        assert_eq!(next, at("2026-01-05T09:00:00Z"));
    }

    #[test]
    fn a_send_after_the_window_moves_to_the_next_day() {
        let next = SendingWindow.next_allowed_at(
            at("2026-01-05T18:00:00Z"),
            "UTC",
            &settings(&[1, 2, 3, 4, 5, 6, 7], 9, 17),
        );

        assert_eq!(next, at("2026-01-06T09:00:00Z"));
    }

    #[test]
    fn a_23_to_0_window_only_allows_the_last_hour() {
        let next = SendingWindow.next_allowed_at(
            at("2026-01-05T09:00:00Z"),
            "UTC",
            &settings(&[1, 2, 3, 4, 5, 6, 7], 23, 0),
        );

        assert_eq!(next, at("2026-01-05T23:00:00Z"));
    }

    #[test]
    fn the_window_is_evaluated_in_the_recipient_timezone() {
        // 09:00 UTC on Sunday 2026-01-04 is 04:00 in New York, still a Sunday, so the weekday window
        // pushes it to Monday and keeps its local time of day.
        let next = SendingWindow.next_allowed_at(
            at("2026-01-04T14:00:00Z"),
            "America/New_York",
            &settings(&[1, 2, 3, 4, 5], 0, 0),
        );

        assert_eq!(next, at("2026-01-05T14:00:00Z"));
    }
}
