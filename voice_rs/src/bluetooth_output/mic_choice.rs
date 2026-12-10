//! Which mic a press records from. Opening a Bluetooth headset's own mic drops the headset
//! into low quality call mode, and the reply then starts late. So when one headset is both
//! the default mic and the default speaker, the built-in mic is used. Every other setup keeps
//! the system default mic.

use cpal::traits::{DeviceTrait, HostTrait};

use super::device_lookup::{Snapshot, Transport};

/// The name of the built-in mic to record from, or `None` to keep the system default mic.
pub fn choose_mic(snapshot: &Snapshot) -> Option<String> {
    let mic = snapshot.default_input.as_ref()?;
    let speaker = snapshot.default_output.as_ref()?;
    let one_headset = mic.transport == Transport::Bluetooth && speaker.transport == Transport::Bluetooth && mic.name == speaker.name;
    if !one_headset {
        return None;
    }
    snapshot.inputs.iter().find(|d| d.transport == Transport::BuiltIn).map(|d| d.name.clone())
}

/// The recording device with this name, only when it exists and can record right now.
pub fn open_named_input(name: &str) -> Option<cpal::Device> {
    cpal::default_host()
        .input_devices()
        .ok()?
        .find(|device| device.name().map(|n| n == name).unwrap_or(false))
        .filter(|device| device.default_input_config().is_ok())
}
