//! Whether this Mac shows 24-hour time. An answer only ever reads the last value kept in memory;
//! one background thread asks the Mac again every few seconds, so a changed Mac setting is noticed
//! while Leko runs and a missing or slow answer from the Mac never holds up a turn.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;
use std::time::Duration;

/// Regions whose usual clock has AM and PM. An unlisted region reads 24-hour.
const TWELVE_HOUR_REGIONS: [&str; 13] = ["US", "CA", "AU", "NZ", "IN", "PH", "PK", "BD", "EG", "SA", "CO", "MX", "MY"];

const REFRESH: Duration = Duration::from_secs(5);

static KEPT_24H: AtomicBool = AtomicBool::new(false);
static WATCHING: Once = Once::new();

/// The Mac's choice from its values: the 24-hour switch wins, then the 12-hour switch, then the
/// region of the locale, else 12-hour. `read` gives one global value or None.
pub fn decide(read: &dyn Fn(&str) -> Option<String>) -> bool {
    let on = |key: &str| read(key).is_some_and(|value| matches!(value.trim(), "1" | "true" | "YES"));
    if on("AppleICUForce24HourTime") {
        return true;
    }
    if on("AppleICUForce12HourTime") {
        return false;
    }
    let locale = read("AppleLocale").unwrap_or_default();
    let region = locale.trim().rsplit_once('_').map(|(_, region)| region.split('@').next().unwrap_or(""));
    region.is_some_and(|region| !region.is_empty() && !TWELVE_HOUR_REGIONS.contains(&region))
}

fn read_global(key: &str) -> Option<String> {
    let out = Command::new("/usr/bin/defaults").args(["read", "-g", key]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The last value read from the Mac; 12-hour until the first read has finished.
pub fn mac_is_24h() -> bool {
    KEPT_24H.load(Ordering::Relaxed)
}

/// Starts the background reads, once. Called when the service starts, never from a test.
pub fn watch() {
    WATCHING.call_once(|| {
        std::thread::spawn(|| loop {
            KEPT_24H.store(decide(&read_global), Ordering::Relaxed);
            std::thread::sleep(REFRESH);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |key| pairs.iter().find(|(name, _)| *name == key).map(|(_, value)| value.to_string())
    }

    #[test]
    fn the_force_switches_win_then_the_region_then_twelve_hour() {
        assert!(decide(&mac(&[("AppleICUForce24HourTime", "1"), ("AppleLocale", "en_US")])));
        assert!(!decide(&mac(&[("AppleICUForce12HourTime", "1"), ("AppleLocale", "de_DE")])));
        assert!(decide(&mac(&[("AppleLocale", "de_DE")])));
        assert!(decide(&mac(&[("AppleLocale", "en_GB@rg=frzzzz")])));
        assert!(!decide(&mac(&[("AppleLocale", "en_US")])));
        assert!(!decide(&mac(&[])), "no value at all reads 12-hour");
        assert!(!decide(&mac(&[("AppleLocale", "en")])), "a locale with no region reads 12-hour");
    }

    #[test]
    fn a_changed_mac_value_gives_a_changed_answer_on_the_next_read() {
        assert!(!decide(&mac(&[("AppleLocale", "en_US")])));
        assert!(decide(&mac(&[("AppleLocale", "en_US"), ("AppleICUForce24HourTime", "1")])));
    }
}
