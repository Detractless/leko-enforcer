//! Stand-ins for the two speech workers in thread tests: a listener that hears nothing and a
//! speaker that only records what it is asked to say. A test file includes this file by path.

use std::sync::{Arc, Mutex};

use leko_voice::workers::{SttBackend, TtsBackend};

/// A listener that is never loaded and hears nothing.
pub struct NoStt;
impl SttBackend for NoStt {
    fn transcribe_primary(&self, _samples: &[f32]) -> Result<String, String> { Ok(String::new()) }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

/// A speaker that remembers what it was asked to say and plays nothing.
#[derive(Default)]
pub struct Said(pub Arc<Mutex<Vec<String>>>);
impl TtsBackend for Said {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}
