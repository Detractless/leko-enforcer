//! Model folders that hold only the self-contained version 3 q8 weights file.

pub mod model_file_choice;

pub use model_file_choice::{
    choose_model_file, model_file_to_open, q8_allowed_for, q8_file_version, ModelFileChoice, FP16_FILE, Q8_FILE,
};
