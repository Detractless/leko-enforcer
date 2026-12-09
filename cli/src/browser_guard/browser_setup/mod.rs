//! Browser setup: finding the browsers on this Mac and writing the native host manifest into
//! every browser data root so the Leko extension can reach leko-nmh.

pub mod browser_discovery;
pub mod host_install;
