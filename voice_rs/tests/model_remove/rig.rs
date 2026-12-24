//! The temporary world of the remove tests: the made-up model list and folders of the pick lab, a
//! download service on the same folders, a settings file, and a stand-in Trash step that moves a
//! folder into a temporary folder of this world. Nothing here reaches the real Trash, the real
//! models folder or the home folder.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use leko_voice::model_choice::downloads::add_models::Activity;
use leko_voice::model_choice::downloads::{Config, Downloads};
use leko_voice::model_choice::model_actions::apply_with;
use leko_voice::model_choice::picked_model::{here, load_id};
use serde_json::{json, Value};

use crate::lab::Pick;
use crate::stand_in::script;

pub struct World {
    pub pick: Pick,
    pub downloads: Downloads,
    pub activity: Arc<Mutex<Activity>>,
    /// The folders the stand-in Trash was given, oldest first.
    pub trashed: Arc<Mutex<Vec<PathBuf>>>,
    pub trash_fails: Arc<AtomicBool>,
    found: &'static [&'static str],
}

impl World {
    /// A world where only the tools in `found` are found and `worker` is the download worker.
    pub fn new(found: &'static [&'static str], worker: PathBuf) -> World {
        World::build(found, |_| worker)
    }

    /// A world whose download worker is the shell script `body` (`$1` is the model id, and the
    /// script's own folder holds `models/`).
    pub fn with_worker(found: &'static [&'static str], body: &str) -> World {
        World::build(found, |root| script(root, "fetch.sh", body))
    }

    fn build(found: &'static [&'static str], worker: impl FnOnce(&Path) -> PathBuf) -> World {
        let pick = Pick::new();
        let worker = worker(pick.root.path());
        let place = here();
        let activity = Arc::new(Mutex::new(Activity::default()));
        let downloads = Downloads::new(Config {
            worker,
            catalog: place.catalog,
            settings: pick.config.clone(),
            models_dir: place.models_dir,
            device_dir: place.instant_dir,
            look: Box::new(move |tool| found.contains(&tool)),
            emit: Box::new(|_| {}),
            activity: activity.clone(),
        });
        let trashed = Arc::new(Mutex::new(Vec::new()));
        World { pick, downloads, activity, trashed, trash_fails: Arc::new(AtomicBool::new(false)), found }
    }

    /// A plain settings file of an older version: no list and no removed list.
    pub fn plain_config(&self, chosen: &str) {
        std::fs::write(&self.pick.config, json!({"theme": "dark", "muteVoice": true, "chosenModel": chosen, "custom": {"keep": 1}}).to_string()).unwrap();
    }

    pub fn instant_dir(&self) -> PathBuf {
        self.pick.root.path().join("instant")
    }

    /// `remove_model_<id>` with the stand-in Trash.
    pub fn remove(&self, id: &str) {
        self.downloads.remove(id, &self.trash());
    }

    /// A word of the model actions (check, hide, show) on this world's settings file.
    pub fn word(&self, word: &str) {
        let found = self.found;
        apply_with(word, &self.pick.config, &self.instant_dir(), &move |tool: &str| found.contains(&tool));
    }

    /// The saved choice as an id.
    pub fn chosen(&self) -> String {
        load_id(&self.pick.config)
    }

    /// The stand-in Trash: moves the folder into `trash/` of this world, or fails when told to.
    pub fn trash(&self) -> impl Fn(&Path) -> Result<(), String> {
        let (bin, seen, fails) = (self.pick.root.path().join("trash"), self.trashed.clone(), self.trash_fails.clone());
        move |folder: &Path| {
            if fails.load(Ordering::SeqCst) {
                return Err("the stand-in Trash was told to fail".to_string());
            }
            std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
            seen.lock().unwrap().push(folder.to_path_buf());
            std::fs::rename(folder, bin.join(folder.file_name().unwrap())).map_err(|e| e.to_string())
        }
    }

    /// The names of the folders in this world's stand-in Trash.
    pub fn in_trash(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.pick.root.path().join("trash")).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }

    pub fn disk(&self) -> Value {
        self.pick.disk()
    }

    /// The ids of `modelList` in order.
    pub fn list_ids(&self) -> Vec<String> {
        self.ids_of("modelList")
    }

    /// The ids of the Add model offers in order.
    pub fn offer_ids(&self) -> Vec<String> {
        self.ids_of("addModels")
    }

    fn ids_of(&self, key: &str) -> Vec<String> {
        self.disk()[key].as_array().map(|a| a.iter().filter_map(|e| e["id"].as_str().map(str::to_string)).collect()).unwrap_or_default()
    }
}
