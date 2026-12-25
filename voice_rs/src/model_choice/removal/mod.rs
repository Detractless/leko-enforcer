//! `remove_model_<id>`: takes a model off the list. A built-in model (Instant, Claude, Gemini,
//! Codex) is remembered in `removedModels` and nothing of it is touched. A downloaded model is
//! stopped, then its whole folder goes to the Trash through the one Trash step passed in, and it is
//! offered in Add model again. `get_model_<id>` of a removed built-in model brings it back.
//!
//! The order is fixed: the settings file is read first, the lists change only after the Trash step
//! worked, so a failure leaves the list and the folder agreeing.

pub mod folder_move;
pub mod removed_list;

use std::path::Path;

use leko_core::model_catalog::Catalog;
use serde_json::{json, Value};

use super::chosen_model::{read_object, write_key};
use super::downloads::add_models::{ListExtras, SharedActivity};
use super::model_actions::keep_pick_in;
use super::model_list::{build, config_ok, device_ready, ids_of, refresh_with_extras, shown_ready, Entry, HIDDEN, SIGNED_OUT};
use super::picked_model::{set_wanted, wanted, Where};
use crate::settings_exit::app_exit::BarSink;
use folder_move::{folder_of, move_folder, plain_id, TrashStep};

/// Everything a remove reads from outside, so tests can give it stand-ins.
pub struct Ctx<'a> {
    pub settings: &'a Path,
    pub catalog: &'a Catalog,
    pub models_dir: &'a Path,
    pub instant_dir: &'a Path,
    pub look: &'a dyn Fn(&str) -> bool,
    pub activity: &'a SharedActivity,
}

impl Ctx<'_> {
    /// Looks at every model again and saves the lists; returns the list as shown.
    fn refresh(&self) -> Vec<Entry> {
        let activity = self.activity.lock().map(|a| a.clone()).unwrap_or_default();
        let extras = ListExtras::build(self.catalog, self.models_dir, &activity);
        refresh_with_extras(self.settings, self.instant_dir, self.look, &extras)
    }

    /// How many models are ready and shown, with `removed` taken off the list and the downloaded
    /// model `skip` left out.
    fn shown_count(&self, cfg: &Value, removed: &[String], skip: Option<&str>) -> usize {
        let hidden = ids_of(cfg, HIDDEN);
        let built = removed_list::drop_removed(build(self.instant_dir, self.look, &ids_of(cfg, SIGNED_OUT)), removed);
        let added = self.catalog.entries.iter().filter(|e| Some(e.id.as_str()) != skip && !hidden.contains(&e.id));
        let added = added.filter(|e| folder_of(self.catalog, self.models_dir, &e.id).is_some_and(|dir| device_ready(&dir)));
        shown_ready(&built, &hidden).len() + added.count() + super::picked_model::ready_own(cfg).len()
    }

    fn place(&self) -> Where {
        Where { catalog: self.catalog.clone(), models_dir: self.models_dir.to_path_buf(), instant_dir: self.instant_dir.to_path_buf() }
    }

    /// Forgets that a download of `id` ran or waits, so the model is offered again.
    fn forget(&self, id: &str) {
        if let Ok(mut a) = self.activity.lock() {
            a.loading.retain(|l| l != id);
            a.tried.retain(|t| t != id);
        }
    }
}

/// Carries out `remove_model_<id>`. `stop` ends a waiting or running download of the id and returns
/// when its worker is gone. Every refusal prints one plain line and changes nothing.
pub fn remove(ctx: &Ctx, id: &str, trash: TrashStep, stop: &dyn Fn(&str)) {
    let built_in = removed_list::is_built_in(id);
    let folder = if built_in { None } else { folder_of(ctx.catalog, ctx.models_dir, id) };
    if !plain_id(id) || (!built_in && folder.is_none()) {
        eprintln!("[leko-voice] model: {:?} is not in the list, nothing changes", id.chars().take(40).collect::<String>());
        return;
    }
    if !config_ok(ctx.settings) {
        return;
    }
    let cfg = read_object(ctx.settings).unwrap_or_else(|| json!({}));
    let removed = removed_list::read(ctx.settings);
    if built_in && removed.iter().any(|r| r == id) {
        return;
    }
    let mut after = removed.clone();
    if built_in {
        after.push(id.to_string());
    }
    let skip = (!built_in).then_some(id);
    if ctx.shown_count(&cfg, &removed, None) > 0 && ctx.shown_count(&cfg, &after, skip) == 0 {
        eprintln!("[leko-voice] model: {id} is the last model that is ready, it stays on the list");
        return;
    }
    match folder {
        None => {
            if let Err(why) = removed_list::save(ctx.settings, &after) {
                eprintln!("[leko-voice] model: {} was not saved: {why}", ctx.settings.display());
                return;
            }
            let hidden: Vec<String> = ids_of(&cfg, HIDDEN).into_iter().filter(|h| h != id).collect();
            if hidden.len() != ids_of(&cfg, HIDDEN).len() {
                let _ = write_key(ctx.settings, HIDDEN, json!(hidden));
            }
        }
        Some(folder) => {
            stop(id);
            let loaded = wanted().as_ref() == Some(&folder);
            if loaded {
                set_wanted(None);
            }
            if let Err(line) = move_folder(&folder, trash) {
                eprintln!("{line}");
                if loaded {
                    set_wanted(Some(folder));
                }
                ctx.refresh();
                return;
            }
            ctx.forget(id);
        }
    }
    let entries = ctx.refresh();
    keep_pick_in(ctx.settings, &entries, &ctx.place());
}

/// `get_model_<id>` for a built-in id: a removed one comes back in its fixed place and nothing is
/// downloaded. Returns true when the id is a built-in one (it is never a download).
pub fn bring_back(ctx: &Ctx, id: &str) -> bool {
    if !removed_list::is_built_in(id) {
        return false;
    }
    let mut removed = removed_list::read(ctx.settings);
    if removed.iter().any(|r| r == id) && config_ok(ctx.settings) {
        removed.retain(|r| r != id);
        match removed_list::save(ctx.settings, &removed) {
            Ok(()) => { ctx.refresh(); }
            Err(why) => eprintln!("[leko-voice] model: {} was not saved: {why}", ctx.settings.display()),
        }
    }
    true
}

/// The real Trash step, the only place the app names it.
#[cfg(target_os = "macos")]
pub(crate) fn real_trash(folder: &Path) -> Result<(), String> {
    leko_platform_macos::trash_move::move_to_trash(folder)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn real_trash(_: &Path) -> Result<(), String> {
    Err("the Trash needs macOS".to_string())
}

/// Carries out one `remove_model_<id>` word of the running service.
pub fn apply(word: &str, sink: &BarSink, settings: &Path) {
    if let Some(id) = word.strip_prefix("remove_model_") {
        let downloads = super::downloads::live(sink, settings);
        if super::add_model::added_forget::forget(settings, id, &|id| downloads.stop_and_wait(id)) {
            return;
        }
        downloads.remove(id, &real_trash);
    }
}
