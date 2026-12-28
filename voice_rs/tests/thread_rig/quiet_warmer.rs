//! A sound warmer for tests: it finds no devices and plays no tone, so a muted reply can be run
//! without touching the Mac's audio. A test file includes this file by path.

use std::any::Any;
use std::sync::Arc;

use leko_voice::bluetooth_output::device_lookup::{DeviceLookup, Snapshot};
use leko_voice::bluetooth_output::wake_tone::ToneOutput;
use leko_voice::bluetooth_output::warm_window::Timing;
use leko_voice::bluetooth_output::{Switches, Warmer};

struct NoDevices;
impl DeviceLookup for NoDevices {
    fn snapshot(&self) -> Snapshot {
        Snapshot::default()
    }
}

struct NoTone;
impl ToneOutput for NoTone {
    fn open(&self) -> Result<Box<dyn Any>, String> {
        Err("no tone in this test".to_string())
    }
}

/// A warmer with the mic and the warm-up switched off.
pub fn quiet_warmer() -> Warmer {
    Warmer::new(Arc::new(NoDevices), Arc::new(NoTone), Switches { mic: false, warm: false }, Timing::LIVE)
}
