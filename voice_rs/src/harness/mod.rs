//! The harness: a picked cloud model answers in its own words and may ask for tools from a fixed
//! list. The app owns the loop. It checks every value the model sends, runs each tool on the same
//! guarded paths Instant uses, and tells the user what really happened. The model never runs
//! anything itself and never answers a seal.

pub mod chat_loop;
pub mod chat_prompt;
pub mod model_reply;
pub mod rule_lines;
pub mod talk_memory;
pub mod tool_run;
