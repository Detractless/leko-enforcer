//! What a picked model may ask the app to show: the rules table, one rule's card or the usage card.
//! The model's words are dropped; the reply is the app's own short line with the card.

//!
//! A change a picked model asks for is first a draft or a question: `draft_calls` opens the card or
//! the question, `waiting_edit` holds what the edit card keeps waiting, and nothing is saved before
//! the user says yes.

pub mod draft_calls;
pub mod draft_merge;
pub mod show_asked;
pub mod show_run;
pub mod shown_card;
pub mod waiting_edit;
pub mod waiting_state;
