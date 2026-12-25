//! A listed on-device model picked in the bar's model list, like Instant. The pick is saved as the
//! raw id in `chosenModel`; the four built-in names keep their old meaning. Only a model that is
//! ready in `modelList` (and whose files pass the check now) can be picked. The worker is started on
//! the picked model's folder through its `--model-dir` option, and a pick of another on-device model
//! stops the running worker, so one model is loaded at most.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, Weak};

use leko_core::model_catalog::{self, Catalog};
use serde_json::{json, Value};

use super::chosen_model::{read_object, write_key, INSTANT, KEY, NAMES};
use super::model_list::{self, device_dir, device_ready, ids_of, HIDDEN};
use crate::workers::GlideWorker;

/// Where the catalog, the models folder and the Instant folder are. Tests swap it for temp folders.
#[derive(Clone, Debug)]
pub struct Where {
    pub catalog: Catalog,
    pub models_dir: PathBuf,
    pub instant_dir: PathBuf,
}

static OVERRIDE: Mutex<Option<Where>> = Mutex::new(None);
static WANTED: Mutex<Option<PathBuf>> = Mutex::new(None);
static WATCHED: Mutex<Vec<Weak<GlideWorker>>> = Mutex::new(Vec::new());

/// Swaps the places for a test; `None` brings the real ones back.
pub fn use_where(place: Option<Where>) {
    *OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()) = place;
}

/// The places in use: the built-in list and the real folders, unless a test swapped them.
pub fn here() -> Where {
    let swapped = OVERRIDE.lock().unwrap_or_else(|p| p.into_inner()).clone();
    swapped.unwrap_or_else(|| Where { catalog: model_catalog::built_in().clone(), models_dir: model_catalog::models_dir(), instant_dir: device_dir() })
}

/// A listed model that is ready: its id, its shown name and its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    pub id: String,
    pub name: String,
    pub dir: PathBuf,
}

/// The on-device model that answers a turn. Instant has no folder of its own to hand over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub dir: Option<PathBuf>,
}

impl Choice {
    fn instant() -> Choice {
        Choice { id: INSTANT.to_string(), name: "Instant".to_string(), dir: None }
    }
}

impl From<Added> for Choice {
    fn from(a: Added) -> Choice {
        Choice { id: a.id, name: a.name, dir: Some(a.dir) }
    }
}

/// The folder the worker should run on now; none means the default one.
pub fn wanted() -> Option<PathBuf> {
    WANTED.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Remembers a worker so a pick of another model can stop it.
pub fn watch(worker: Weak<GlideWorker>) {
    let mut kept = WATCHED.lock().unwrap_or_else(|p| p.into_inner());
    kept.retain(|w| w.strong_count() > 0);
    kept.push(worker);
}

/// Sets the wanted folder; a running worker on another folder is stopped at once.
pub fn set_wanted(dir: Option<PathBuf>) {
    *WANTED.lock().unwrap_or_else(|p| p.into_inner()) = dir.clone();
    let workers: Vec<_> = WATCHED.lock().unwrap_or_else(|p| p.into_inner()).iter().filter_map(Weak::upgrade).collect();
    for w in workers {
        w.stop_unless(&dir);
    }
}

/// The saved choice as an id: any saved text, or Instant when there is none.
pub fn load_id(path: &Path) -> String {
    read_object(path).and_then(|cfg| cfg.get(KEY).and_then(Value::as_str).map(str::to_string)).unwrap_or_else(|| INSTANT.to_string())
}

/// The listed on-device models that are ready and shown, in list order. A folder that no longer
/// passes the file check is left out, whatever the saved row says.
pub fn ready_added(cfg: &Value, place: &Where) -> Vec<Added> {
    let hidden = ids_of(cfg, HIDDEN);
    let rows = cfg.get(model_list::KEY).and_then(Value::as_array).cloned().unwrap_or_default();
    rows.iter().filter_map(|r| {
        let id = r.get("id")?.as_str()?;
        let on_device = r.get("group").and_then(Value::as_str) == Some("device") && r.get("state").and_then(Value::as_str) == Some("ready");
        let entry = place.catalog.get(id).filter(|_| on_device && id != INSTANT && !hidden.iter().any(|h| h == id))?;
        let dir = place.models_dir.join(&entry.folder);
        let name = r.get("name").and_then(Value::as_str).unwrap_or(&entry.name).to_string();
        device_ready(&dir).then(|| Added { id: id.to_string(), name, dir })
    }).collect()
}

/// The ids of the models the user added (a cloud model or a command-line tool) that are ready in
/// the saved list. They have no folder; the helper program answers for them.
pub fn ready_own(cfg: &Value) -> Vec<String> {
    let rows = cfg.get(model_list::KEY).and_then(Value::as_array).cloned().unwrap_or_default();
    let ready = |r: &Value| r.get("kind").is_some() && r.get("state").and_then(Value::as_str) == Some("ready");
    rows.iter().filter(|r| ready(r)).filter_map(|r| r.get("id")?.as_str().filter(|id| id.starts_with("own-")).map(str::to_string)).collect()
}

/// True for the four built-in names and for a ready listed model.
pub fn can_pick(cfg: &Value, id: &str, place: &Where) -> bool {
    NAMES.contains(&id) || ready_added(cfg, place).iter().any(|a| a.id == id) || ready_own(cfg).iter().any(|a| a == id)
}

/// Who answers a turn that needs an on-device model: the picked one when it is on-device and ready,
/// else Instant when it is ready, else the first ready listed model, else nobody.
pub fn choose_device(path: &Path, place: &Where) -> Option<Choice> {
    let cfg = read_object(path).unwrap_or_else(|| json!({}));
    let added = ready_added(&cfg, place);
    let raw = load_id(path);
    if let Some(a) = added.iter().find(|a| a.id == raw) {
        return Some(a.clone().into());
    }
    if !model_list::device_missing(path, &place.instant_dir) {
        return Some(Choice::instant());
    }
    added.into_iter().next().map(Choice::from)
}

/// Sets the folder the worker runs on from the saved pick: a ready listed model's, else the default.
pub fn sync(path: &Path) {
    let cfg = read_object(path).unwrap_or_else(|| json!({}));
    let raw = load_id(path);
    set_wanted(ready_added(&cfg, &here()).into_iter().find(|a| a.id == raw).map(|a| a.dir));
    super::local_runner::follow(path);
}

/// A pick of `id` from the bar: refused with one line unless it is a ready listed model.
/// A refusal prints its one line and returns it; nothing else is changed.
pub fn pick(path: &Path, id: &str) -> Result<(), String> {
    let cfg = read_object(path).unwrap_or_else(|| json!({}));
    if ready_own(&cfg).iter().any(|a| a == id) {
        write_key(path, KEY, json!(id)).inspect_err(|why| eprintln!("[leko-voice] pill-config: {why}"))?;
        set_wanted(None);
        model_list::refresh(path);
        super::local_runner::follow(path);
        return Ok(());
    }
    let Some(found) = ready_added(&cfg, &here()).into_iter().find(|a| a.id == id) else {
        let line = format!("[leko-voice] model: {id} is not ready, the choice stays");
        eprintln!("{line}");
        return Err(line);
    };
    write_key(path, KEY, json!(id)).inspect_err(|why| eprintln!("[leko-voice] pill-config: {why}"))?;
    set_wanted(Some(found.dir));
    model_list::refresh(path);
    super::local_runner::follow(path);
    Ok(())
}

/// At start: a saved pick that is not ready, or not known, moves to the first shown ready model and
/// is saved by rename; an unreadable file is left as it is. Sets the folder the worker will use.
pub fn settle(path: &Path) -> Option<String> {
    let place = here();
    let cfg = read_object(path)?;
    let (raw, added) = (load_id(path), ready_added(&cfg, &place));
    let builtin = NAMES.contains(&raw.as_str());
    let rows = cfg.get(model_list::KEY).and_then(Value::as_array).cloned().unwrap_or_default();
    let hidden = ids_of(&cfg, HIDDEN);
    // A listed model counts as ready only when its folder passes the check now.
    let ready = |id: &str| {
        let row = rows.iter().any(|r| r["id"] == id && r["state"] == "ready");
        row && !hidden.iter().any(|h| h == id) && (place.catalog.get(id).is_none() || added.iter().any(|a| a.id == id))
    };
    let first = rows.iter().filter_map(|r| r["id"].as_str()).find(|id| ready(id)).map(str::to_string);
    let instant_gone = raw == INSTANT && model_list::device_missing(path, &place.instant_dir) && !added.is_empty();
    let target = match () {
        _ if added.iter().any(|a| a.id == raw) => None,
        _ if builtin && !instant_gone => None,
        _ if !builtin && ready_own(&cfg).contains(&raw) => None,
        _ if builtin => added.first().map(|a| a.id.clone()),
        _ => first,
    };
    let moved = target.filter(|target| write_key(path, KEY, json!(target)).inspect_err(|why| eprintln!("[leko-voice] pill-config: {why}")).is_ok());
    let line = moved.map(|target| format!("[leko-voice] model: {raw} is not ready, moved to {target}"));
    if let Some(line) = &line {
        eprintln!("{line}");
    }
    sync(path);
    line
}
