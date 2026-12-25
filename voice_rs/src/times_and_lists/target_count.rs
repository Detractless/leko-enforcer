//! Many names as the first one and a count: "youtube.com +20". Two names read "cnn.com +1", one
//! name reads as itself. Every card and the spoken delete question use this one form.

/// The first name and how many more there are.
pub fn first_and_count(names: &[String]) -> String {
    match names.split_first() {
        None => String::new(),
        Some((first, [])) => first.clone(),
        Some((first, rest)) => format!("{first} +{}", rest.len()),
    }
}

/// What a list of names is called in the title of its list: "websites", "apps" or "targets".
pub fn noun(sites: usize, apps: usize) -> &'static str {
    match (sites > 0, apps > 0) {
        (true, false) => "websites",
        (false, true) => "apps",
        _ => "targets",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_reads_as_the_first_name_and_a_count() {
        let names = |count: usize| (0..count).map(|n| format!("site{n}.com")).collect::<Vec<_>>();
        assert_eq!(first_and_count(&names(0)), "");
        assert_eq!(first_and_count(&names(1)), "site0.com");
        assert_eq!(first_and_count(&names(2)), "site0.com +1");
        assert_eq!(first_and_count(&names(21)), "site0.com +20");
        assert_eq!((noun(3, 0), noun(0, 2), noun(1, 1), noun(0, 0)), ("websites", "apps", "targets", "targets"));
    }
}
