//! The models that can be downloaded: one fixed list, `docs/spec/model_catalog.toml`, built into
//! the app. The download worker and the voice service both read it here. An empty list is valid.

pub mod added_list;
pub mod catalog_entry;
pub mod local_entry;

use std::path::PathBuf;
use std::sync::OnceLock;

pub use catalog_entry::{Catalog, CatalogEntry, CatalogFile};

const BUILT_IN: &str = include_str!("../../../docs/spec/model_catalog.toml");

/// Free space that must stay on the disk after a download, in megabytes.
pub const RESERVE_MB: u64 = 1000;

/// The built-in list. A list that cannot be read is reported in one line and counts as empty, so
/// the app still starts.
pub fn built_in() -> &'static Catalog {
    static LIST: OnceLock<Catalog> = OnceLock::new();
    LIST.get_or_init(|| {
        Catalog::parse(BUILT_IN).unwrap_or_else(|why| {
            eprintln!("[leko-core] model list: {why}; no models can be added");
            Catalog::default()
        })
    })
}

/// The folder every model folder lives in.
pub fn models_dir() -> PathBuf {
    crate::store::default_pill_config_dir().join("models")
}

/// A size as the Add model page shows it: whole MB under 1 GB, GB with one decimal from there.
/// A megabyte is 1,000,000 bytes, as in the free space rule.
pub fn size_text(bytes: u64) -> String {
    let mb = (bytes as f64 / 1_000_000.0).round() as u64;
    if mb < 1000 { format!("{mb} MB") } else { format!("{:.1} GB", bytes as f64 / 1_000_000_000.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_whole_mb_under_one_gb_and_gb_with_one_decimal_after() {
        assert_eq!(size_text(0), "0 MB");
        assert_eq!(size_text(850_400_000), "850 MB");
        assert_eq!(size_text(999_400_000), "999 MB");
        assert_eq!(size_text(999_600_000), "1.0 GB");
        assert_eq!(size_text(1_000_000_000), "1.0 GB");
        assert_eq!(size_text(1_540_000_000), "1.5 GB");
        assert_eq!(size_text(12_340_000_000), "12.3 GB");
    }

    #[test]
    fn the_models_folder_sits_under_the_settings_folder() {
        assert!(models_dir().ends_with("models"));
    }
}
