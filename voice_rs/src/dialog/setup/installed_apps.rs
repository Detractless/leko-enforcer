//! The installed apps catalog: the `.app` folders in the given Applications folders (and one
//! level of plain subfolders), with their bundle ids and whether they run. The scan happens
//! only in `refresh`, called at process start and thread open; a turn reads the last scan.

pub use crate::app_catalog::{AppCatalog, InstalledApp};
