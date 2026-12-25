//! A size for a model that is only listed. Hugging Face gives the number of parameters, not bytes;
//! a Q4_K_M file is about 0.62 bytes for each parameter, so a listed size always says "about". The
//! same rules as the real add apply: at most 40 percent of the memory and 1000 MB free after it.

use leko_core::model_catalog::{size_text, RESERVE_MB};

use crate::model_hub::mac_limits;

/// Bytes a Q4_K_M file takes for each parameter, in hundredths.
const HUNDREDTHS: u128 = 62;

/// The guessed file size in bytes.
pub fn bytes_of(params: u64) -> u64 { (params as u128 * HUNDREDTHS / 100) as u64 }

/// "about 2.5 GB".
pub fn about_text(params: u64) -> String { format!("about {}", size_text(bytes_of(params))) }

/// True when a file of `bytes` fits the memory rule and the disk rule.
pub fn fits(bytes: u64, memory: u64, free: u64) -> bool {
    mac_limits::fits_memory(bytes, memory) && free >= bytes.saturating_add(RESERVE_MB * 1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_billion_parameters_are_about_two_and_a_half_gigabytes_and_fit_by_the_same_rules() {
        assert_eq!(bytes_of(4_000_000_000), 2_480_000_000);
        assert_eq!(about_text(4_000_000_000), "about 2.5 GB");
        assert!(fits(2_480_000_000, 16_000_000_000, 100_000_000_000));
        assert!(!fits(8_000_000_000, 16_000_000_000, 100_000_000_000));
        assert!(!fits(2_480_000_000, 16_000_000_000, 3_000_000_000));
    }
}
