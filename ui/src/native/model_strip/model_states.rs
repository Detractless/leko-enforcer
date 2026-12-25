//! The models the bar knows and what the settings file says about them: the chosen one, the
//! list the voice service writes (`modelList`, one state each) and the ones the user hid
//! (`hiddenModels`). Plain data with no drawing. A file with no `modelList` is an older one: every
//! model is shown and its rows are built from `modelTools` until the first list arrives.

use super::strip_lists::Icon;
pub use crate::native::settings_pages::add_model::fetch_state::Fetches;

/// A model the strip can show. Instant answers on this Mac; the other three are outside tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model { #[default] Instant, Claude, Gemini, Codex }

/// The fixed order of the list.
pub const ALL: [Model; 4] = [Model::Instant, Model::Claude, Model::Gemini, Model::Codex];

impl Model {
    pub fn name(self) -> &'static str {
        match self { Model::Instant => "Instant", Model::Claude => "Claude", Model::Gemini => "Gemini", Model::Codex => "Codex" }
    }

    /// The plain action word a pick sends, the way `mute_on` does.
    pub fn word(self) -> &'static str {
        match self { Model::Instant => "model_instant", Model::Claude => "model_claude", Model::Gemini => "model_gemini", Model::Codex => "model_codex" }
    }

    /// The value `chosenModel` and `modelTools` hold; anything else is not a model.
    pub fn parse(text: &str) -> Option<Model> {
        ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(text.trim()) && m.name().len() == text.trim().len())
    }

    pub fn is_tool(self) -> bool { self != Model::Instant }

    /// The id the list and the switch words use.
    pub fn id(self) -> String { self.name().to_ascii_lowercase() }

    /// Instant has its bolt and each tool its own mark.
    pub fn icon(self) -> Icon {
        match self { Model::Instant => Icon::Bolt, Model::Claude => Icon::Claude, Model::Gemini => Icon::Gemini, Model::Codex => Icon::Codex }
    }
}

/// How one model stands: ready to use, its files not on this Mac, or its tool not found or signed out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Ready, Missing, Connect, Loading }

/// How a cloud model the user added is reached: by an API key or by a command-line tool of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Via { #[default] Nothing, Key, Tool }

/// One entry of the written list; `via` is set only for a cloud model the user added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry { pub id: String, pub name: String, pub device: bool, pub state: State, pub via: Via, pub about: About }

/// What the model's page can say about it. Every field is optional: a fact that is not known is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub maker: String, pub author: String, pub since: String, pub license: String, pub description: String,
    /// The Hugging Face name, the file name, the file's place on this Mac and the company of a cloud model.
    pub repo: String, pub file: String, pub path: String, pub service: String,
    /// The full model name a cloud model asks for, and whether Leko has tried the model.
    pub model: String, pub tested: bool,
    pub bytes: u64,
}

/// A listed model with no row yet, as `addModels` names it; `size` is the text to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddModel { pub id: String, pub name: String, pub size: String }

/// What `pill-config.json` says about the models.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelChoice {
    pub chosen: Model,
    /// A saved pick that is not one of the four built-in models: the id of an added model.
    pub chosen_id: Option<String>,
    pub tools: Vec<Model>,
    /// The written list; none in an older file.
    pub list: Option<Vec<Entry>>,
    pub hidden: Vec<String>,
    /// The settings file could not be read, so the page says so and shows no switch.
    pub unreadable: bool,
    /// The listed models that can be added, and what the bar knows of each download.
    pub add_models: Vec<AddModel>,
    pub fetch: Fetches,
    /// `localRunner` says llama.cpp is not on this Mac (never true for an older file).
    pub runner_missing: bool,
}

impl ModelChoice {
    /// Reads `chosenModel`, `modelTools`, `modelList` and `hiddenModels`. Missing keys, a wrong kind
    /// of value or an unknown name mean Instant, no tool set up and no list.
    pub fn from_value(value: &serde_json::Value) -> Self {
        let chosen = value.get("chosenModel").and_then(|v| v.as_str()).and_then(Model::parse).unwrap_or_default();
        let tools = value.get("modelTools").and_then(|v| v.as_array())
            .map(|list| list.iter().filter_map(|v| v.as_str().and_then(Model::parse)).filter(|m| m.is_tool()).collect())
            .unwrap_or_default();
        let list = value.get("modelList").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(entry_of).collect());
        let hidden = value.get("hiddenModels").and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let add_models = value.get("addModels").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(add_of).collect()).unwrap_or_default();
        let chosen_id = value.get("chosenModel").and_then(|v| v.as_str()).filter(|s| !s.is_empty() && Model::parse(s).is_none()).map(str::to_string);
        let runner_missing = value.get("localRunner").and_then(|v| v.as_bool()) == Some(false);
        ModelChoice { chosen, chosen_id, tools, list, hidden, unreadable: false, add_models, fetch: Fetches::default(), runner_missing }
    }

    /// Every entry: the written list, or one built from the tools for an older file.
    pub fn entries(&self) -> Vec<Entry> {
        self.list.clone().unwrap_or_else(|| ALL.iter().map(|m| {
            let state = if !m.is_tool() || self.tools.contains(m) { State::Ready } else { State::Connect };
            Entry { id: m.id(), name: m.name().to_string(), device: !m.is_tool(), state, via: Via::Nothing, about: About::default() }
        }).collect())
    }

    /// True when `id` is ready and not hidden: the bar's list may offer it.
    pub fn is_id_offered(&self, id: &str) -> bool {
        !self.hidden.iter().any(|h| h == id) && self.entries().iter().any(|e| e.id == id && e.state == State::Ready)
    }

    /// A model that can be used: ready and not hidden. An older file has no list, so there Instant
    /// is always ready and a tool is ready when `modelTools` names it.
    pub fn is_set_up(&self, model: Model) -> bool {
        if self.list.is_none() { return !model.is_tool() || self.tools.contains(&model); }
        self.is_id_offered(&model.id())
    }

    /// The models the bar lists, in their fixed order: every model for an older file, else the
    /// ready ones that are not hidden.
    pub fn offered(&self) -> Vec<Model> {
        if self.list.is_none() { return ALL.to_vec(); }
        ALL.into_iter().filter(|m| self.is_set_up(*m)).collect()
    }

    /// True when a list was written and no model in it is ready and shown.
    pub fn none_ready(&self) -> bool { self.list.is_some() && !self.entries().iter().any(|e| self.is_id_offered(&e.id)) }

    /// At most one model is shown (never true for an older file), so the strip has no list to open.
    pub fn lone(&self) -> bool { self.offered().len() + self.added_offered().len() <= 1 }

    /// The added models the bar may offer: on-device entries and added cloud ones that are not built in, ready and not hidden.
    pub fn added_offered(&self) -> Vec<&Entry> {
        let Some(list) = &self.list else { return Vec::new() };
        list.iter().filter(|e| (e.device || e.via != Via::Nothing) && ALL.iter().all(|m| m.id() != e.id) && self.is_id_offered(&e.id)).collect()
    }

    /// `want` when it is offered, else the first model that is, else Instant.
    pub fn resolve(&self, want: Model) -> Model {
        if self.is_set_up(want) { want } else { ALL.into_iter().find(|m| self.is_set_up(*m)).unwrap_or_default() }
    }

    /// The model the strip shows: the chosen one, or the first offered when it is not.
    pub fn shown(&self) -> Model { self.resolve(self.chosen) }
}

fn entry_of(v: &serde_json::Value) -> Option<Entry> {
    let id = v.get("id")?.as_str()?.to_string();
    let name = v.get("name").and_then(|n| n.as_str()).unwrap_or(&id).to_string();
    let state = match v.get("state").and_then(|s| s.as_str()) { Some("ready") => State::Ready, Some("connect") => State::Connect, Some("loading") => State::Loading, _ => State::Missing };
    let kind = v.get("kind").and_then(|k| k.as_str());
    let via = match kind { Some("key") => Via::Key, Some("tool") => Via::Tool, _ => Via::Nothing };
    // A model file or a Hugging Face download added by the user runs on this Mac, like Instant.
    let local = matches!(kind, Some("file" | "hub"));
    Some(Entry { name, device: local || v.get("group").and_then(|g| g.as_str()) == Some("device"), state, id, via, about: about_of(v) })
}

/// The facts a row carries; a missing or wrong kind of value is a fact left out.
pub fn about_of(v: &serde_json::Value) -> About {
    let text = |from: &serde_json::Value, key: &str| from.get(key).and_then(|s| s.as_str()).unwrap_or("").to_string();
    let facts = v.get("about").cloned().unwrap_or_default();
    About {
        maker: text(&facts, "maker"), author: text(&facts, "author"), since: text(&facts, "since"), license: text(&facts, "license"), description: text(&facts, "description"),
        repo: text(v, "repo"), file: text(v, "file"), path: text(v, "path"), service: text(v, "service"), model: text(v, "model"), tested: facts.get("tested").and_then(|t| t.as_bool()).unwrap_or(false),
        bytes: v.get("bytes").and_then(|b| b.as_u64()).unwrap_or(0),
    }
}

fn add_of(v: &serde_json::Value) -> Option<AddModel> {
    let text = |key: &str| v.get(key).and_then(|s| s.as_str()).map(str::to_string);
    let id = text("id")?;
    Some(AddModel { name: text("name").unwrap_or_else(|| id.clone()), size: text("size").unwrap_or_default(), id })
}
