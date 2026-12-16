use chrono_tz::Tz;
use leko_core::clock::Moment;
use leko_core::Clock;
use leko_core::io::clock_mark::system_zone;
use leko_core::io::SystemClock;

use crate::arguments::CliArgs;

pub struct CliClock {
    pub moment: Moment,
}

impl CliClock {
    /// The zone is `--zone` when given. Otherwise the real clock uses the Mac's own zone, so daily
    /// limits and schedules turn over at the user's midnight; a stated `--at` time stays in UTC.
    pub fn from_args(args: &CliArgs) -> Result<Self, String> {
        let zone: Tz = match args.flags.get("zone") {
            Some(name) => name.parse().map_err(|_| format!("The timezone {} is not known.", name))?,
            None if args.flags.contains_key("at") => Tz::UTC,
            None => system_zone(),
        };
        let moment = match args.flags.get("at") {
            Some(value) => Moment::parse(value, zone)
                .map_err(|error| format!("The timestamp {} is not valid: {}", value, error))?,
            None => SystemClock::new(zone).moment(),
        };
        Ok(CliClock { moment })
    }

    pub fn now_ms(&self) -> i64 {
        self.moment.utc.timestamp_millis()
    }

    pub fn timestamp(&self) -> String {
        self.moment.utc.to_rfc3339()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone_for(flags: &[&str]) -> Tz {
        let mut words = vec!["check-status".to_string()];
        words.extend(flags.iter().map(|word| word.to_string()));
        CliClock::from_args(&crate::arguments::parse(&words).unwrap()).unwrap().moment.zone
    }

    /// The real clock follows the Mac's zone, not UTC; `--zone` wins; a stated `--at` stays UTC.
    #[test]
    fn the_real_clock_uses_the_mac_zone_unless_a_zone_or_time_is_stated() {
        assert_eq!(zone_for(&[]), system_zone());
        assert_eq!(zone_for(&["--zone", "Asia/Tokyo"]), chrono_tz::Asia::Tokyo);
        assert_eq!(zone_for(&["--at", "2026-12-16T00:30:00Z"]), Tz::UTC);
        assert!(CliClock::from_args(&crate::arguments::parse(&["check-status".into(), "--zone".into(), "Nowhere/Land".into()]).unwrap()).is_err());
    }
}
