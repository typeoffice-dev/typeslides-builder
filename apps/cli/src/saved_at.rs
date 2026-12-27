//! The time a command states a package it writes was saved at: the one `--saved-at` gives, else
//! the time on the system's clock. A build reads no clock (`docs/design/architecture.md`,
//! 「기본 원칙」), so the commands that write a package hand it over.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use typeslides_pptx::SavedAt;

/// The option that gives the time.
pub const OPTION: &str = "--saved-at";

/// The time `given` states, which is one in UTC to the second as a package holds it
/// (`2026-01-02T03:04:05Z`) and in no other form, or the time now without one.
///
/// # Errors
///
/// The text given, when it is no such time; with none given, a clock at a time no package can state.
pub fn saved_at(given: Option<&str>) -> Result<SavedAt, String> {
    match given {
        Some(text) => text.parse().map_err(|_| text.to_owned()),
        None => {
            let now = Timestamp::now();
            in_utc(now).ok_or_else(|| now.to_string())
        }
    }
}

fn in_utc(at: Timestamp) -> Option<SavedAt> {
    let at = at.to_zoned_datetime(TimeZone::UTC).datetime();
    let small = |n: i8| u8::try_from(n).ok();
    SavedAt::new(
        (
            u16::try_from(at.year()).ok()?,
            small(at.month())?,
            small(at.day())?,
        ),
        (small(at.hour())?, small(at.minute())?, small(at.second())?),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_given_is_taken_in_the_form_a_package_holds_alone() {
        let given = "2026-01-02T03:04:05Z";
        assert_eq!(
            saved_at(Some(given)).map(|at| at.to_string()),
            Ok(given.to_owned())
        );
        for refused in ["2026-01-02T03:04:05+09:00", "2026-01-02", "now", ""] {
            assert_eq!(saved_at(Some(refused)), Err(refused.to_owned()));
        }
    }

    #[test]
    fn without_one_the_clock_states_it_in_utc_to_the_second() {
        assert!(saved_at(None).is_ok());
        let at: Timestamp = "2026-01-02T03:04:05.9+09:00".parse().expect("a time");
        let stated = in_utc(at).map(|at| at.to_string());
        assert_eq!(stated.as_deref(), Some("2026-01-01T18:04:05Z"));
    }
}
