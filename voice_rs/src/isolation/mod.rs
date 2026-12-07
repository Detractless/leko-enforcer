//! Speaker isolation for each push-to-talk turn. Step 1 keeps today's Python spawn as the only
//! path; later steps add the native `leko-voice --isolation-worker` and route turns here.

pub mod oneshot;

pub use oneshot::{isolate_and_verify_speaker, isolate_and_verify_speaker_cancellable};
