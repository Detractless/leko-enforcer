//! One read of the Mac's sound devices: the default mic, the default speaker and how each
//! device is connected. Nothing is opened and nothing is cached. Any failed read gives an
//! empty answer, which the callers treat as "not Bluetooth".

/// How a sound device is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Bluetooth,
    BuiltIn,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDevice {
    pub name: String,
    pub transport: Transport,
}

/// What one check saw. `inputs` lists every device that can record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub default_input: Option<AudioDevice>,
    pub default_output: Option<AudioDevice>,
    pub inputs: Vec<AudioDevice>,
}

impl Snapshot {
    pub fn speaker_is_bluetooth(&self) -> bool {
        self.default_output.as_ref().is_some_and(|d| d.transport == Transport::Bluetooth)
    }
}

/// The source of a snapshot. The voice service uses `SystemAudio`; tests pass their own.
pub trait DeviceLookup: Send + Sync {
    fn snapshot(&self) -> Snapshot;
}

/// A four letter CoreAudio code as a number, for example `fourcc(b"blue")`.
pub const fn fourcc(code: &[u8; 4]) -> u32 {
    ((code[0] as u32) << 24) | ((code[1] as u32) << 16) | ((code[2] as u32) << 8) | (code[3] as u32)
}

/// Classic Bluetooth is `blue`, Bluetooth LE is `blea`, the laptop's own devices are `bltn`.
pub fn transport_from_code(code: u32) -> Transport {
    if code == fourcc(b"blue") || code == fourcc(b"blea") {
        Transport::Bluetooth
    } else if code == fourcc(b"bltn") {
        Transport::BuiltIn
    } else {
        Transport::Other
    }
}

/// The real devices of this Mac.
pub struct SystemAudio;

impl DeviceLookup for SystemAudio {
    fn snapshot(&self) -> Snapshot {
        read_snapshot()
    }
}

#[cfg(not(target_os = "macos"))]
fn read_snapshot() -> Snapshot {
    Snapshot::default()
}

#[cfg(target_os = "macos")]
fn read_snapshot() -> Snapshot {
    let default_of = |selector: &[u8; 4]| core_audio::read_u32(core_audio::SYSTEM, selector).and_then(core_audio::describe);
    Snapshot {
        default_input: default_of(b"dIn "),
        default_output: default_of(b"dOut"),
        inputs: core_audio::device_ids()
            .into_iter()
            .filter(|&id| core_audio::has_input(id))
            .filter_map(core_audio::describe)
            .collect(),
    }
}

/// The few CoreAudio reads this feature needs, declared by hand so no new package is added.
#[cfg(target_os = "macos")]
mod core_audio {
    use super::{fourcc, transport_from_code, AudioDevice};
    use std::ffi::{c_char, c_void, CStr};

    pub const SYSTEM: u32 = 1;
    const UTF8: u32 = 0x0800_0100;
    const MAX_DEVICES: usize = 64;

    #[repr(C)]
    struct Address {
        selector: u32,
        scope: u32,
        element: u32,
    }

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(id: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32) -> i32;
        fn AudioObjectGetPropertyData(id: u32, address: *const Address, qualifier_size: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringGetCString(string: *const c_void, buffer: *mut c_char, buffer_size: isize, encoding: u32) -> u8;
        fn CFRelease(object: *const c_void);
    }

    fn global(selector: &[u8; 4]) -> Address {
        Address { selector: fourcc(selector), scope: fourcc(b"glob"), element: 0 }
    }

    /// Reads one 32 bit property. Device id 0 means "no device" and reads as `None`.
    pub fn read_u32(id: u32, selector: &[u8; 4]) -> Option<u32> {
        if id == 0 {
            return None;
        }
        let address = global(selector);
        let mut value = 0u32;
        let mut size = 4u32;
        // SAFETY: `value` is 4 writable bytes and `size` says so; the address outlives the call.
        let status = unsafe { AudioObjectGetPropertyData(id, &address, 0, std::ptr::null(), &mut size, (&mut value as *mut u32).cast()) };
        (status == 0 && size == 4).then_some(value)
    }

    fn read_name(id: u32) -> Option<String> {
        let address = global(b"lnam");
        let mut string: *const c_void = std::ptr::null();
        let mut size = std::mem::size_of::<*const c_void>() as u32;
        // SAFETY: the property is one CFString pointer, which fits `string`; we own it after the call.
        let status = unsafe { AudioObjectGetPropertyData(id, &address, 0, std::ptr::null(), &mut size, (&mut string as *mut *const c_void).cast()) };
        if status != 0 || string.is_null() {
            return None;
        }
        let mut buffer = [0 as c_char; 512];
        // SAFETY: `string` is a live CFString; the buffer length is passed and the result is NUL ended.
        let copied = unsafe { CFStringGetCString(string, buffer.as_mut_ptr(), buffer.len() as isize, UTF8) };
        // SAFETY: the property read gave us one reference, released exactly once here.
        unsafe { CFRelease(string) };
        if copied == 0 {
            return None;
        }
        // SAFETY: CFStringGetCString wrote a NUL ended string into `buffer`.
        let name = unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().into_owned();
        (!name.is_empty()).then_some(name)
    }

    /// The name and transport of a device, or `None` when either read fails.
    pub fn describe(id: u32) -> Option<AudioDevice> {
        let transport = transport_from_code(read_u32(id, b"tran")?);
        Some(AudioDevice { name: read_name(id)?, transport })
    }

    pub fn device_ids() -> Vec<u32> {
        let address = global(b"dev#");
        let mut size = 0u32;
        // SAFETY: only the byte size of the device list is written to `size`.
        if unsafe { AudioObjectGetPropertyDataSize(SYSTEM, &address, 0, std::ptr::null(), &mut size) } != 0 {
            return Vec::new();
        }
        let mut ids = vec![0u32; (size as usize / 4).min(MAX_DEVICES)];
        let mut size = (ids.len() * 4) as u32;
        if ids.is_empty() {
            return ids;
        }
        // SAFETY: `ids` holds `size` writable bytes; CoreAudio writes at most that many.
        if unsafe { AudioObjectGetPropertyData(SYSTEM, &address, 0, std::ptr::null(), &mut size, ids.as_mut_ptr().cast()) } != 0 {
            return Vec::new();
        }
        ids.truncate(size as usize / 4);
        ids
    }

    /// True when the device has at least one recording stream.
    pub fn has_input(id: u32) -> bool {
        let address = Address { selector: fourcc(b"stm#"), scope: fourcc(b"inpt"), element: 0 };
        let mut size = 0u32;
        // SAFETY: only the byte size of the stream list is written to `size`.
        let status = unsafe { AudioObjectGetPropertyDataSize(id, &address, 0, std::ptr::null(), &mut size) };
        status == 0 && size >= 4
    }
}
