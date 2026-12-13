//! The Teacher's policy as plain data, read from the compiled policy file. Nothing here names a
//! tool, a model or a flag: the file does, and a test can feed its own text to `parse_policy`.

use toml::{Table, Value};

/// The policy tables: the `[teacher]` defaults, every backend table and the prompt text.
#[derive(Clone, Debug)]
pub struct PolicyData {
    pub teacher: Table,
    pub backends: Table,
    pub prompt: String,
}

fn table_of(root: &mut Table, key: &str) -> Table {
    match root.remove(key) {
        Some(Value::Table(table)) => table,
        _ => Table::new(),
    }
}

/// Reads policy text. Unknown tables are ignored, so the hash tables and future tables are safe.
pub fn parse_policy(text: &str) -> Result<PolicyData, String> {
    let mut root: Table = toml::from_str(text).map_err(|e| e.message().to_string())?;
    let teacher = table_of(&mut root, "teacher");
    let backends = table_of(&mut root, "backends");
    let prompt = match table_of(&mut root, "prompt").remove("text") {
        Some(Value::String(text)) => text,
        _ => String::new(),
    };
    if teacher.is_empty() || backends.is_empty() {
        return Err("the policy has no teacher or backends table".to_string());
    }
    Ok(PolicyData { teacher, backends, prompt })
}

/// The policy that ships with the program.
pub fn compiled() -> &'static PolicyData {
    static COMPILED: std::sync::OnceLock<PolicyData> = std::sync::OnceLock::new();
    COMPILED.get_or_init(|| {
        parse_policy(leko_core::spec_lock::policy::POLICY_TEXT).unwrap_or_else(|problem| {
            eprintln!("[leko-voice] teacher policy: {problem}");
            PolicyData { teacher: Table::new(), backends: Table::new(), prompt: String::new() }
        })
    })
}
