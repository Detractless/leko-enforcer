//! The Leko window: the rule canvas page, its own file, and the hand-over of drawn rules to the
//! blocker. The page never touches a file; every rule change goes through the shared seal check.

pub mod rule_publishing;
pub mod rule_status;
pub mod rule_translation;
pub mod window;
pub mod workspace_file;
