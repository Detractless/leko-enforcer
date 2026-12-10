//! A file's bytes, mapped read-only where the platform has a map call (clean pages the system can drop, not heap), read into a Vec elsewhere.

use std::fs::File;
use std::io;
use std::ops::Deref;
use std::path::Path;

pub enum Bytes {
    Heap(Vec<u8>),
    #[cfg(any(all(unix, target_pointer_width = "64"), windows))]
    Map(*const u8, usize),
}

// Safety: a read-only private mapping nobody writes through this process; the pointer is only read.
unsafe impl Send for Bytes {}
unsafe impl Sync for Bytes {}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Heap(v) => v,
            // Safety: a live mapping of exactly this many bytes, unmapped only on drop.
            #[cfg(any(all(unix, target_pointer_width = "64"), windows))]
            Bytes::Map(p, n) => unsafe { std::slice::from_raw_parts(*p, *n) },
        }
    }
}

#[cfg(all(unix, target_pointer_width = "64"))]
mod sys {
    use std::ffi::c_void;

    pub const PROT_READ: i32 = 1;
    pub const MAP_PRIVATE: i32 = 2;

    extern "C" {
        pub fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut c_void;
        pub fn munmap(addr: *mut c_void, len: usize) -> i32;
    }
}

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;

    pub const PAGE_READONLY: u32 = 2;
    pub const FILE_MAP_READ: u32 = 4;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateFileMappingW(file: *mut c_void, attrs: *mut c_void, protect: u32, high: u32, low: u32, name: *const u16) -> *mut c_void;
        pub fn MapViewOfFile(mapping: *mut c_void, access: u32, high: u32, low: u32, bytes: usize) -> *mut c_void;
        pub fn UnmapViewOfFile(base: *const c_void) -> i32;
        pub fn CloseHandle(h: *mut c_void) -> i32;
    }
}

#[cfg(all(unix, target_pointer_width = "64"))]
fn map(f: &File, len: usize) -> Option<Bytes> {
    use std::os::unix::io::AsRawFd;
    // Safety: a fresh read-only private mapping of a file we hold open; the mapping outlives the descriptor.
    let p = unsafe { sys::mmap(std::ptr::null_mut(), len, sys::PROT_READ, sys::MAP_PRIVATE, f.as_raw_fd(), 0) };
    (p as isize != -1).then_some(Bytes::Map(p as *const u8, len))
}

#[cfg(windows)]
fn map(f: &File, len: usize) -> Option<Bytes> {
    use std::os::windows::io::AsRawHandle;
    // Safety: the handle is the open file's; the mapping object is closed once the view holds it.
    unsafe {
        let m = sys::CreateFileMappingW(f.as_raw_handle(), std::ptr::null_mut(), sys::PAGE_READONLY, 0, 0, std::ptr::null());
        if m.is_null() {
            return None;
        }
        let p = sys::MapViewOfFile(m, sys::FILE_MAP_READ, 0, 0, len);
        sys::CloseHandle(m);
        (!p.is_null()).then_some(Bytes::Map(p as *const u8, len))
    }
}

#[cfg(not(any(all(unix, target_pointer_width = "64"), windows)))]
fn map(_: &File, _: usize) -> Option<Bytes> {
    None
}

impl Drop for Bytes {
    fn drop(&mut self) {
        #[cfg(any(all(unix, target_pointer_width = "64"), windows))]
        if let Bytes::Map(p, _n) = self {
            // Safety: the pointer and length of the mapping made in `map`, dropped once.
            unsafe {
                #[cfg(unix)]
                sys::munmap(*p as *mut _, *_n);
                #[cfg(windows)]
                sys::UnmapViewOfFile(*p as *const _);
            }
        }
    }
}

pub fn open(path: &Path) -> io::Result<Bytes> {
    let f = File::open(path)?;
    let len = f.metadata()?.len();
    // a file of 2^31 bytes or more is no .alk file (every offset fits 31 bits): refused before a byte of it is read
    if len > i32::MAX as u64 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "2^31 bytes or more: not an .alk file"));
    }
    // an empty file cannot be mapped
    if len > 0 {
        if let Some(b) = map(&f, len as usize) {
            return Ok(b);
        }
    }
    std::fs::read(path).map(Bytes::Heap)
}

#[cfg(test)]
mod tests {
    use super::open;

    #[test]
    fn the_mapping_holds_the_bytes_of_the_file() {
        let path = std::env::temp_dir().join(format!("alkove-mapped-{}.bin", std::process::id()));
        // more than a few pages, and not a whole number of them
        let want: Vec<u8> = (0..70_001u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        std::fs::write(&path, &want).unwrap();
        assert_eq!(&open(&path).unwrap()[..], &want[..]);
        std::fs::write(&path, b"").unwrap();
        assert!(open(&path).unwrap().is_empty());
        std::fs::remove_file(&path).unwrap();
        assert!(open(&path).is_err());
    }
}
