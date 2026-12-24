//! Dates as the records write them: `2026-12-24`.

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn part(date: &str, range: std::ops::Range<usize>) -> Option<usize> {
    date.get(range)?.parse().ok()
}

/// The month of a date, as a heading: "December 2026".
pub(crate) fn month_title(date: &str) -> String {
    let name = part(date, 5..7).and_then(|month| MONTHS.get(month.checked_sub(1)?));
    match (name, date.get(..4)) {
        (Some(name), Some(year)) => format!("{name} {year}"),
        _ => date.to_owned(),
    }
}

/// `2026-12`, the month as a URL writes it.
pub(crate) fn month(date: &str) -> &str {
    date.get(..7).unwrap_or(date)
}

/// The month after `2026-12`: `2027-01`.
pub(crate) fn next_month(month: &str) -> String {
    let year = part(month, 0..4).unwrap_or_default();
    match part(month, 5..7) {
        Some(number @ 1..=11) => format!("{year:04}-{:02}", number + 1),
        _ => format!("{:04}-01", year + 1),
    }
}

/// A count of days, to tell how far apart two dates are. The year starts in March, so the
/// day that some years add is the last one.
pub(crate) fn day_number(date: &str) -> Option<usize> {
    let (year, month, day) = (part(date, 0..4)?, part(date, 5..7)?, part(date, 8..10)?);
    if year == 0 || !(1..=12).contains(&month) {
        return None;
    }
    let year = if month <= 2 { year - 1 } else { year };
    let month = (month + 9) % 12;
    Some(year * 365 + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_across_months_and_leap_years() {
        let between = |from, to| day_number(to).unwrap() - day_number(from).unwrap();
        assert_eq!(between("2026-12-24", "2026-12-25"), 1);
        assert_eq!(between("2026-02-28", "2026-03-01"), 1);
        assert_eq!(between("2028-02-28", "2028-03-01"), 2);
        assert_eq!(between("2026-01-01", "2027-01-01"), 365);
        assert_eq!(between("2026-09-06", "2026-12-24"), 109);
        assert_eq!(day_number("2026-13-01"), None);
        assert_eq!(day_number("soon"), None);
    }

    #[test]
    fn a_month_has_a_title_and_a_name_for_its_url() {
        assert_eq!(month_title("2026-12-24"), "December 2026");
        assert_eq!(month_title("2026-01"), "January 2026");
        assert_eq!(month_title("soon"), "soon");
        assert_eq!(month("2026-12-24"), "2026-12");
        assert_eq!(next_month("2026-09"), "2026-10");
        assert_eq!(next_month("2026-12"), "2027-01");
    }
}
