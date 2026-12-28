//! Dates as a person writes them for a machine: `2026-12-28 17:30`, in the time of this Mac.

/// The system counts seconds from 2001, C from 1970.
const FROM_1970_TO_2001: f64 = 978_307_200.0;

/// A time of the system, in seconds since 1970.
pub fn time_told(at: i64) -> String {
    told(at as f64 - FROM_1970_TO_2001).unwrap_or_default()
}

type Fields = (i32, i32, i32, i32, i32);

fn fields(at: f64) -> Option<Fields> {
    let seconds = (at + FROM_1970_TO_2001).floor() as libc::time_t;
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    let done = unsafe { libc::localtime_r(&raw const seconds, &raw mut tm) };
    let date = (
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
    );
    (!done.is_null()).then_some(date)
}

pub fn told(at: f64) -> Option<String> {
    let (y, m, d, h, min) = fields(at)?;
    Some(format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}"))
}

/// `now` with the day, the time or both put in. `None` for what is no date, such as the 31st
/// of February.
pub fn meant(text: &str, now: f64) -> Option<f64> {
    let (mut y, mut m, mut d, mut h, mut min) = fields(now)?;
    for word in text.split_whitespace() {
        let numbers = |by: char| -> Option<Vec<i32>> {
            let parts = word.split(by).map(|n| n.parse().ok().filter(|n| *n >= 0));
            parts.collect()
        };
        match (numbers('-').as_deref(), numbers(':').as_deref()) {
            (Some([year, month, day]), _) => (y, m, d) = (*year, *month, *day),
            (_, Some([hour, minute])) => (h, min) = (*hour, *minute),
            _ => return None,
        }
    }
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    (tm.tm_year, tm.tm_mon, tm.tm_mday) = (y - 1900, m - 1, d);
    (tm.tm_hour, tm.tm_min, tm.tm_isdst) = (h, min, -1);
    let at = unsafe { libc::mktime(&raw mut tm) } as f64 - FROM_1970_TO_2001;
    // C makes the 3rd of March out of the 31st of February.
    (!text.trim().is_empty() && fields(at)? == (y, m, d, h, min)).then_some(at)
}

/// Whether a date that is told holds all that was asked: a day, a time or both.
pub fn holds(told: &str, asked: &str) -> bool {
    let mut asked = asked.split_whitespace().peekable();
    asked.peek().is_some() && asked.all(|word| told.split(' ').any(|w| w == word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_and_a_time_are_put_in_and_the_rest_stays() {
        let now = meant("2026-12-28 17:30", 0.0).unwrap();
        assert_eq!(told(now).unwrap(), "2026-12-28 17:30");
        let day = told(meant("2027-01-05", now).unwrap()).unwrap();
        assert_eq!(day, "2027-01-05 17:30");
        assert_eq!(
            told(meant("09:05", now).unwrap()).unwrap(),
            "2026-12-28 09:05"
        );
        for odd in ["", "tomorrow", "2026-02-31", "25:00", "28.12.2026", "12-28"] {
            assert_eq!(meant(odd, now), None, "{odd}");
        }
        assert!(holds("2026-12-28 17:30", "2026-12-28") && holds("2026-12-28 17:30", "17:30"));
        assert!(!holds("2026-12-28 17:30", "2026-12-29") && !holds("2026-12-28 17:30", ""));
    }
}
