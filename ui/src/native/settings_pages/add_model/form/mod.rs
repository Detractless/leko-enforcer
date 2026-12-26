//! The forms of the Add model page: a cloud model by API key or a command-line tool, a local model
//! by Hugging Face name or by a file on this Mac.

pub mod field_box;
pub mod file_window;
pub mod form_fields;
pub mod form_lines;
pub mod form_send;
pub mod form_state;
pub mod local_forms;
#[path = "typing_fields/key_box.rs"]
pub mod key_box;
