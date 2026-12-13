//! The Teacher's settings: the policy tables with the support folder's `teacher.toml` laid over
//! them (the file wins, then the backend table, then the `[teacher]` table). A missing file means
//! the policy defaults. An empty or broken file, an unknown backend, an unlisted effort, a refused
//! flag or a key of the wrong type is a reason text and the Teacher stays off. The file is never
//! written.

use std::fs;
use std::path::Path;

use toml::{Table, Value};

use super::policy::PolicyData;

pub const FILE_NAME: &str = "teacher.toml";
/// The reason text of a Teacher that was turned off on purpose; it is not a problem to report.
pub const DISABLED: &str = "the teacher is turned off";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputKind {
    JsonField,
    LastFile,
    StreamResult,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub backend: String,
    pub command: String,
    pub search_dirs: Vec<String>,
    /// A search path set in `teacher.toml`; None means the process path.
    pub path: Option<String>,
    /// True when `teacher.toml` named a command, folders or a path itself.
    pub explicit_search: bool,
    pub args: Vec<String>,
    pub args_tail: Vec<String>,
    pub live_extra_args: Vec<String>,
    pub grader_extra_args: Vec<String>,
    pub output: OutputKind,
    pub output_key: String,
    pub output_file: String,
    pub output_event: String,
    pub stdin_template: String,
    pub system_prompt: String,
    pub live_model: String,
    pub grader_model: String,
    pub live_effort: String,
    pub grader_effort: String,
    pub live_timeout_ms: u64,
    pub grade_timeout_ms: u64,
    pub daily_live_cap: u64,
    pub daily_grade_cap: u64,
    pub pause_after_failures: u32,
    pub pause_minutes: u64,
    pub grader_idle_ms: u64,
    pub confident_route: f64,
    pub max_output_bytes: usize,
    pub env_allow: Vec<String>,
    pub logged_out: Vec<String>,
    pub prompt: String,
}

/// What the Teacher can do on a turn: run with these settings, or stay off for this reason.
#[derive(Clone, Debug)]
pub enum Loaded {
    Ready(std::sync::Arc<Settings>),
    Off(String),
}

/// Reads `teacher.toml`. Ok(None) is a missing file; an empty or broken file is the problem text.
pub fn read_file(path: &Path) -> Result<Option<Table>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    if text.trim().is_empty() {
        return Err("the file is empty".to_string());
    }
    toml::from_str::<Table>(&text).map(Some).map_err(|e| e.message().to_string())
}

struct Layers<'a> {
    file: Option<&'a Table>,
    backend: &'a Table,
    teacher: &'a Table,
}

impl Layers<'_> {
    fn get(&self, key: &str) -> Option<&Value> {
        self.file.and_then(|t| t.get(key)).or_else(|| self.backend.get(key)).or_else(|| self.teacher.get(key))
    }

    fn text(&self, key: &str) -> Result<Option<String>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(format!("{key} must be text")),
        }
    }

    fn text_or(&self, key: &str) -> Result<String, String> {
        Ok(self.text(key)?.unwrap_or_default())
    }

    fn number(&self, key: &str) -> Result<Option<u64>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Integer(n)) if *n >= 0 => Ok(Some(*n as u64)),
            Some(_) => Err(format!("{key} must be a whole number")),
        }
    }

    fn list(&self, key: &str) -> Result<Vec<String>, String> {
        match self.get(key) {
            None => Ok(Vec::new()),
            Some(Value::Array(items)) => {
                items.iter().map(|item| item.as_str().map(str::to_string).ok_or_else(|| format!("{key} must be a list of text"))).collect()
            }
            Some(_) => Err(format!("{key} must be a list of text")),
        }
    }
}

fn is_refused(arg: &str, refused: &[String]) -> bool {
    refused.iter().any(|r| arg == r || arg.strip_prefix(r.as_str()).is_some_and(|rest| rest.starts_with('=')))
}

/// Lays `file` over the policy and checks it.
pub fn resolve(policy: &PolicyData, file: Option<&Table>) -> Result<Settings, String> {
    let empty = Table::new();
    let top = Layers { file, backend: &empty, teacher: &policy.teacher };
    let backend = top.text("cli_backend")?.unwrap_or_default();
    let backend_table = match policy.backends.get(&backend) {
        Some(Value::Table(table)) => table,
        _ => return Err(format!("unknown backend \"{backend}\"")),
    };
    let l = Layers { file, backend: backend_table, teacher: &policy.teacher };
    let n = |key: &str, default: u64| -> Result<u64, String> { Ok(l.number(key)?.unwrap_or(default)) };
    let output = match l.text_or("output")?.as_str() {
        "json_field" => OutputKind::JsonField,
        "last_file" => OutputKind::LastFile,
        "stream_result" => OutputKind::StreamResult,
        other => return Err(format!("unknown output shape \"{other}\"")),
    };
    let efforts = l.list("efforts")?;
    let (live_effort, grader_effort) = (l.text_or("live_effort")?, l.text_or("grader_effort")?);
    for effort in [&live_effort, &grader_effort] {
        if !efforts.is_empty() && !efforts.contains(effort) {
            return Err(format!("effort \"{effort}\" is not in the backend's list"));
        }
    }
    let refused = l.list("refused_args")?;
    let (args, args_tail) = (l.list("args")?, l.list("args_tail")?);
    let (live_extra_args, grader_extra_args) = (l.list("live_extra_args")?, l.list("grader_extra_args")?);
    if let Some(bad) = [&args, &args_tail, &live_extra_args, &grader_extra_args].into_iter().flatten().find(|a| is_refused(a, &refused)) {
        return Err(format!("the argument \"{bad}\" is refused"));
    }
    let confident_route = match l.get("confident_route") {
        Some(Value::Float(f)) => *f,
        Some(Value::Integer(i)) => *i as f64,
        _ => 0.85,
    };
    Ok(Settings {
        explicit_search: file.is_some_and(|t| ["command", "search_dirs", "path"].iter().any(|k| t.contains_key(*k))),
        command: l.text_or("command")?,
        search_dirs: l.list("search_dirs")?,
        path: file.and_then(|t| t.get("path")).map(|v| v.as_str().map(str::to_string).ok_or("path must be text")).transpose()?,
        backend,
        args,
        args_tail,
        live_extra_args,
        grader_extra_args,
        output,
        output_key: l.text_or("output_key")?,
        output_file: l.text_or("output_file")?,
        output_event: l.text_or("output_event")?,
        stdin_template: l.text_or("stdin_template")?,
        system_prompt: l.text_or("system_prompt")?,
        live_model: l.text_or("live_model")?,
        grader_model: l.text_or("grader_model")?,
        live_effort,
        grader_effort,
        live_timeout_ms: n("live_timeout_ms", 8000)?,
        grade_timeout_ms: n("grade_timeout_ms", 30000)?,
        daily_live_cap: n("daily_live_cap", 200)?,
        daily_grade_cap: n("daily_grade_cap", 50)?,
        pause_after_failures: n("pause_after_failures", 3)? as u32,
        pause_minutes: n("pause_minutes", 10)?,
        grader_idle_ms: n("grader_idle_ms", 3000)?,
        confident_route,
        max_output_bytes: n("max_output_bytes", 262_144)? as usize,
        env_allow: l.list("env_allow")?,
        logged_out: l.list("logged_out")?.into_iter().map(|p| p.to_lowercase()).collect(),
        prompt: policy.prompt.clone(),
    })
    .and_then(|s| if file.and_then(|t| t.get("enabled")).or_else(|| policy.teacher.get("enabled")).is_some_and(|v| v.as_bool() == Some(false)) { Err(DISABLED.to_string()) } else { Ok(s) })
}
