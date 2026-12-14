//! The local day files: add each tick to the day it belongs to, roll over at midnight, keep 35
//! days, and set aside a day file that cannot be read.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Duration, NaiveDate};

use super::atomic_write::write_atomic;
use super::day_record::{AppDay, DayFile, SiteDay};
use crate::error::{CoreError, CoreResult};

/// Day files kept: today and the 34 days before it. The 36th day back is deleted at rollover.
pub const KEEP_DAYS: i64 = 35;

/// The usage folder next to the rules file: `usage-days/` in the Leko support folder.
pub fn days_dir(store_path: &Path) -> PathBuf {
    store_path.with_file_name("usage-days")
}

/// One tick of use, filed under the local date of that tick.
pub struct DayTick<'a> {
    pub date: NaiveDate,
    /// Unix seconds now, used only to name a corrupt file.
    pub unix: i64,
    /// The front app: bundle id and display name.
    pub app: Option<(&'a str, &'a str)>,
    /// The site in the front browser, already normalized.
    pub site: Option<&'a str>,
    pub seconds: u64,
    pub app_opened: bool,
    pub site_opened: bool,
}

pub struct DayStore {
    dir: PathBuf,
    current: Option<(NaiveDate, DayFile)>,
    dirty: bool,
    notices: Vec<String>,
}

impl DayStore {
    pub fn new(dir: PathBuf) -> Self {
        DayStore { dir, current: None, dirty: false, notices: Vec::new() }
    }

    pub fn day_path(&self, date: NaiveDate) -> PathBuf {
        self.dir.join(format!("{}.json", date.format("%Y-%m-%d")))
    }

    /// Problems found so far (a set aside file, a failed write), one line each, newest last.
    pub fn notices(&self) -> &[String] {
        &self.notices
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The day in memory, if any tick has been added or loaded.
    pub fn current(&self) -> Option<(NaiveDate, &DayFile)> {
        self.current.as_ref().map(|(date, file)| (*date, file))
    }

    /// Read a day from disk without changing anything. A missing or unreadable file gives `None`.
    pub fn read_day(&self, date: NaiveDate) -> Option<DayFile> {
        let bytes = fs::read(self.day_path(date)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Add a tick. A tick from a different date than the day in memory saves that day, starts the
    /// tick's day and deletes day files that are too old.
    pub fn add(&mut self, tick: &DayTick) -> CoreResult<()> {
        let mut saved = Ok(());
        if self.current.as_ref().is_none_or(|(date, _)| *date != tick.date) {
            saved = self.flush();
            let file = self.load_or_fresh(tick.date, tick.unix);
            self.current = Some((tick.date, file));
            self.dirty = false;
            self.prune(tick.date);
        }
        let (_, file) = self.current.as_mut().expect("the day is loaded above");
        if let Some((bundle, name)) = tick.app {
            let app = file.apps.entry(bundle.to_string()).or_insert_with(AppDay::default);
            if !name.is_empty() {
                app.name = name.to_string();
            }
            app.seconds += tick.seconds;
            app.opens += u32::from(tick.app_opened);
        }
        if let Some(site) = tick.site {
            let entry = file.sites.entry(site.to_string()).or_insert_with(SiteDay::default);
            entry.seconds += tick.seconds;
            entry.opens += u32::from(tick.site_opened);
        }
        self.dirty = true;
        saved
    }

    /// Write the day in memory if it changed.
    pub fn flush(&mut self) -> CoreResult<()> {
        self.flush_via(write_atomic)
    }

    /// Like `flush`, with the writer chosen by the caller. A failed write keeps the day dirty and
    /// the file on disk as it was.
    pub fn flush_via(&mut self, write: impl FnOnce(&Path, &[u8]) -> CoreResult<()>) -> CoreResult<()> {
        let Some((date, file)) = self.current.as_ref().filter(|_| self.dirty) else {
            return Ok(());
        };
        let bytes = serde_json::to_vec_pretty(file).map_err(|error| CoreError::Parse(error.to_string()))?;
        let path = self.day_path(*date);
        match write(&path, &bytes) {
            Ok(()) => {
                self.dirty = false;
                Ok(())
            }
            Err(error) => {
                let line = format!("usage-days: could not write {}: {error}", path.display());
                eprintln!("{line}");
                self.notices.push(line);
                Err(error)
            }
        }
    }

    fn load_or_fresh(&mut self, date: NaiveDate, unix: i64) -> DayFile {
        let path = self.day_path(date);
        let problem = match fs::read(&path) {
            Ok(bytes) if bytes.is_empty() => "the file is empty".to_string(),
            Ok(bytes) => match serde_json::from_slice::<DayFile>(&bytes) {
                Ok(file) => return file,
                Err(error) => format!("is not valid JSON: {error}"),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return DayFile::default(),
            Err(error) => format!("cannot be read: {error}"),
        };
        self.set_aside(&path, unix, &problem);
        DayFile::default()
    }

    /// Rename a bad day file to `<name>.corrupt-<unixtime>`, say so once, and start a fresh file.
    fn set_aside(&mut self, path: &Path, unix: i64, problem: &str) {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("day.json");
        let aside = path.with_file_name(format!("{name}.corrupt-{unix}"));
        let line = match fs::rename(path, &aside) {
            Ok(()) => format!("usage-days: {name} {problem}; kept as {}", aside.display()),
            Err(error) => format!("usage-days: {name} {problem}; could not set it aside: {error}"),
        };
        eprintln!("{line}");
        self.notices.push(line);
        if let Err(error) = write_atomic(path, br#"{"apps":{},"sites":{}}"#) {
            self.notices.push(format!("usage-days: could not start a fresh {name}: {error}"));
        }
    }

    /// Delete day files whose date is `KEEP_DAYS` or more days before `today`.
    fn prune(&self, today: NaiveDate) {
        let Ok(entries) = fs::read_dir(&self.dir) else { return };
        let oldest_kept = today - Duration::days(KEEP_DAYS - 1);
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(stem) = name.strip_suffix(".json") else { continue };
            let Ok(date) = NaiveDate::parse_from_str(stem, "%Y-%m-%d") else { continue };
            if date < oldest_kept {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}
