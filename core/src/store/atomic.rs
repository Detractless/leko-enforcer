//! Whole-file saves of the rules file, under one lock that every Leko program takes. The lock is a
//! small file beside the one it guards; the system lets go of it when a program ends or crashes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::{CoreError, CoreResult};
use crate::store::native_json::NativeStore;

/// How long a save waits for another program's save before it gives up with an error.
pub const LOCK_WAIT: Duration = Duration::from_secs(2);
const LOCK_POLL: Duration = Duration::from_millis(5);

thread_local! {
    /// The locks this thread holds and how many guards share each, so a save inside a held lock
    /// never waits for itself.
    static HELD: RefCell<HashMap<PathBuf, (File, usize)>> = RefCell::new(HashMap::new());
}

/// The lock on one file, held until it is dropped. It stays on the thread that took it.
pub struct FileLock {
    lock_path: PathBuf,
    _this_thread: PhantomData<*const ()>,
}

impl Drop for FileLock {
    fn drop(&mut self) {
        HELD.with_borrow_mut(|held| {
            if let Some((_, guards)) = held.get_mut(&self.lock_path) {
                *guards -= 1;
                if *guards == 0 {
                    held.remove(&self.lock_path);
                }
            }
        });
    }
}

/// Takes the lock on `path`, waiting at most `LOCK_WAIT`. Hold it from the read to the save.
pub fn lock(path: &Path) -> CoreResult<FileLock> {
    lock_within(path, LOCK_WAIT)
}

/// `lock` with its own longest wait, for a caller that must not stand still.
pub fn lock_within(path: &Path, longest: Duration) -> CoreResult<FileLock> {
    let beside = sibling(path, "lock")?;
    // One spelling per folder, so the same file named two ways is still one lock in this thread.
    let folder = beside.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let folder = folder.canonicalize().map_err(|error| CoreError::Io(error.to_string()))?;
    let lock_path = folder.join(beside.file_name().unwrap_or_default());
    let guard = || FileLock { lock_path: lock_path.clone(), _this_thread: PhantomData };
    let shared = HELD.with_borrow_mut(|held| held.get_mut(&lock_path).map(|(_, guards)| *guards += 1).is_some());
    if shared {
        return Ok(guard());
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock_path)
        .map_err(|error| CoreError::Io(error.to_string()))?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) if started.elapsed() < longest => std::thread::sleep(LOCK_POLL),
            Err(TryLockError::WouldBlock) => {
                return Err(CoreError::Io("another Leko program is still saving, so nothing was saved; try again".to_string()));
            }
            Err(TryLockError::Error(error)) => return Err(CoreError::Io(error.to_string())),
        }
    }
    HELD.with_borrow_mut(|held| held.insert(lock_path.clone(), (file, 1)));
    Ok(guard())
}

/// The hidden file beside `path` with this ending: `.rules.json.tmp`.
fn sibling(path: &Path, ending: &str) -> CoreResult<PathBuf> {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CoreError::InvalidInput("store path has no file name".to_string()))?;
    Ok(path.with_file_name(format!(".{name}.{ending}")))
}

pub fn load(path: &Path) -> CoreResult<NativeStore> {
    if !path.exists() {
        return Ok(NativeStore::empty());
    }
    let bytes = fs::read(path).map_err(|error| CoreError::Io(error.to_string()))?;
    if bytes.is_empty() {
        return Err(CoreError::Parse("the store file is empty".to_string()));
    }
    NativeStore::from_bytes(&bytes)
}

pub fn write_temp(path: &Path, store: &NativeStore) -> CoreResult<PathBuf> {
    write_temp_bytes(path, &store.to_bytes()?)
}

/// Saves `bytes` whole or not at all: a temp file, then a rename over `path`.
pub fn save_bytes(path: &Path, bytes: &[u8]) -> CoreResult<()> {
    let temp = write_temp_bytes(path, bytes)?;
    commit_temp(&temp, path)
}

fn write_temp_bytes(path: &Path, bytes: &[u8]) -> CoreResult<PathBuf> {
    let temp = sibling(path, "tmp")?;
    let mut file = File::create(&temp).map_err(|error| CoreError::Io(error.to_string()))?;
    file.write_all(bytes)
        .map_err(|error| CoreError::Io(error.to_string()))?;
    file.sync_all()
        .map_err(|error| CoreError::Io(error.to_string()))?;
    Ok(temp)
}

pub fn commit_temp(temp: &Path, path: &Path) -> CoreResult<()> {
    fs::rename(temp, path).map_err(|error| CoreError::Io(error.to_string()))?;
    if let Some(parent) = path.parent() {
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
    }
    Ok(())
}

/// Saves the rules under the lock. A caller that read them first uses `save_over`, or holds the
/// lock from its read on.
pub fn save(path: &Path, store: &NativeStore) -> CoreResult<()> {
    let _lock = lock(path)?;
    let temp = write_temp(path, store)?;
    commit_temp(&temp, path)
}

/// Saves `after` only when the file still holds `before`, the rules `after` was made from. When
/// someone else saved in between, nothing is written and their change stays.
pub fn save_over(path: &Path, before: &NativeStore, after: &NativeStore) -> CoreResult<()> {
    let _lock = lock(path)?;
    if load(path)? != *before {
        return Err(CoreError::InvalidInput("the rules were changed by another Leko program in the meantime; nothing was saved, try again".to_string()));
    }
    save(path, after)
}
