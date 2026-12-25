//! The `remove` word: the entry and its key are gone afterwards, and a second run is harmless.
//! The key goes first: if the Keychain refuses, the entry stays so the user can try again. A
//! command-line tool of the user is never touched, only the entry that names it.

use leko_core::model_catalog::added_list;

use crate::fail::Fail;
use crate::options::Options;

/// Returns whether an entry was there to take off.
pub fn run(opts: &Options, id: &str) -> Result<bool, Fail> {
    if !added_list::is_valid_id(id) { return Err(Fail::new("bad_request", "that is not the id of an added model")); }
    let mut list = added_list::load(&opts.support_dir).map_err(|line| Fail { why: "list_broken", line, close: Vec::new() })?;
    opts.key_store().delete(id).map_err(|line| Fail { why: "keychain", line, close: Vec::new() })?;
    let was_there = list.remove(id);
    if was_there {
        added_list::save(&opts.support_dir, &list).map_err(|line| Fail { why: "list_save", line, close: Vec::new() })?;
    }
    Ok(was_there)
}
