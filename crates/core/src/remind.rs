//! When to say that something planned is due.
use crate::date::minutes;

/// What was missed longer ago than this, while the computer slept, is no news any more.
const LATE: i64 = 3600;

/// Which of these starts are worth a word now. `since` is when somebody looked last, `ahead` how many
/// seconds before the start they want to know. All in local seconds.
pub fn due(starts: impl IntoIterator<Item = i64>, since: i64, now: i64, ahead: i64) -> Vec<usize> {
    let since = since.max(now - LATE);
    starts.into_iter().enumerate().filter(|(_, s)| (since + 1..=now).contains(&(s - ahead))).map(|x| x.0).collect()
}
/// An event of one's own without a time is written down as midnight.
pub fn timed(start: i64) -> bool {
    minutes(start) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_is_told_once_and_on_time() {
        let starts = [1000, 1060, 1060, 5000];
        assert_eq!(due(starts, 940, 1000, 0), [0]);
        assert_eq!(due(starts, 1000, 1060, 0), [1, 2], "not the one from a minute ago");
        assert!(due(starts, 1060, 1060, 0).is_empty(), "a second look in the same minute");
        assert_eq!(due(starts, 4340, 4400, 600), [3], "ten minutes ahead");
        assert!(due(starts, 4940, 5000, 600).is_empty());
    }
    #[test]
    fn after_a_sleep_only_what_is_recent() {
        assert_eq!(due([10_000, 50_000], 0, 50_900, 0), [1]);
        assert!(due([10_000], 20_000, 10_000, 0).is_empty(), "the clock went back");
    }
    #[test]
    fn midnight_means_no_time() {
        let day = crate::date::Date::new(2026, 12, 24);
        assert!(!timed(day.at(0)) && timed(day.at(1)));
    }
}
