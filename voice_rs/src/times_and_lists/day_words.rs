//! Days of a routine in words: "Weekdays", "Weekends", "Every day", else short names in week order.
//! Day 1 is Monday and day 7 is Sunday; a 0 is read as Sunday.

const SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub fn day_names(days: &[u32]) -> String {
    let mut seen = [false; 7];
    for day in days {
        seen[(*day as usize + 6) % 7] = true;
    }
    let named: Vec<&str> = SHORT.iter().zip(seen).filter(|(_, on)| *on).map(|(name, _)| *name).collect();
    match seen {
        [true, true, true, true, true, true, true] => "Every day".to_string(),
        [true, true, true, true, true, false, false] => "Weekdays".to_string(),
        [false, false, false, false, false, true, true] => "Weekends".to_string(),
        _ => named.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_names_in_week_order() {
        assert_eq!(day_names(&[1, 2, 3, 4, 5]), "Weekdays");
        assert_eq!(day_names(&[7, 6]), "Weekends");
        assert_eq!(day_names(&[1, 2, 3, 4, 5, 6, 7]), "Every day");
        assert_eq!(day_names(&[5, 1, 3, 3]), "Mon, Wed, Fri");
        assert_eq!(day_names(&[0, 1]), "Mon, Sun");
        assert_eq!(day_names(&[1, 2, 3, 4, 5, 6]), "Mon, Tue, Wed, Thu, Fri, Sat");
        assert_eq!(day_names(&[]), "");
    }
}
