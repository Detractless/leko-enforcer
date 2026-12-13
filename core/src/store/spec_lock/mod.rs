//! The spec lock: the capability list, the edit gate table and the policy hashes the teacher
//! playbook checks its learned entries against.

pub mod gate_table;
pub mod kinds;
pub mod policy;

pub use gate_table::{gate_rows, gate_text, GateRow, ROW_COUNT};
pub use kinds::{capability_list, part_text, Part};
pub use policy::{compiled, core_hashes, hash_text, mismatches, parse, Policy, PART_NAMES};
