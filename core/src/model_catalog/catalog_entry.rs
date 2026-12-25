//! One entry of the fixed model list and the checks that refuse a bad list. A list that fails any
//! check is refused whole, with one line that names the entry and the field.

use toml::Value;

/// Ids the bar already uses for its own models and tools.
const RESERVED: [&str; 4] = ["instant", "claude", "gemini", "codex"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogFile {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub repo: String,
    /// A 40 character commit id, so the files behind it cannot change.
    pub revision: String,
    pub folder: String,
    pub kind: String,
    pub files: Vec<CatalogFile>,
}

impl CatalogEntry {
    /// The bytes of every file.
    pub fn total_bytes(&self) -> u64 { self.files.iter().map(|f| f.bytes).sum() }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    pub entries: Vec<CatalogEntry>,
}

pub(super) fn is_hex(text: &str, len: usize) -> bool { text.len() == len && text.chars().all(|c| c.is_ascii_hexdigit()) }

/// A file or folder name that stays inside its folder: no slash, no backslash, no two dots.
pub(super) fn is_plain_name(text: &str) -> bool { !text.is_empty() && !text.contains(['/', '\\']) && !text.contains("..") && text != "." }

fn text_of(table: &toml::Table, key: &str, who: &str) -> Result<String, String> {
    match table.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.clone()),
        Some(_) => Err(format!("{who}: {key} must be text")),
        None => Err(format!("{who}: {key} is missing")),
    }
}

fn file_of(value: &Value, who: &str) -> Result<CatalogFile, String> {
    let table = value.as_table().ok_or_else(|| format!("{who}: file must be a table"))?;
    let name = text_of(table, "name", &format!("{who} file"))?;
    let who = format!("{who} file \"{name}\"");
    if !is_plain_name(&name) { return Err(format!("{who}: name must have no slash and no two dots")); }
    let bytes = match table.get("bytes") {
        Some(Value::Integer(n)) if *n >= 0 => *n as u64,
        Some(_) => return Err(format!("{who}: bytes must be a whole number")),
        None => return Err(format!("{who}: bytes is missing")),
    };
    let sha256 = text_of(table, "sha256", &who)?;
    if !is_hex(&sha256, 64) { return Err(format!("{who}: sha256 must be 64 hex characters")); }
    Ok(CatalogFile { name, bytes, sha256: sha256.to_ascii_lowercase() })
}

fn entry_of(value: &Value, n: usize) -> Result<CatalogEntry, String> {
    let table = value.as_table().ok_or_else(|| format!("model {n}: must be a table"))?;
    let label = match table.get("id") { Some(Value::String(id)) if !id.is_empty() => format!("model \"{id}\""), _ => format!("model {n}") };
    let id = text_of(table, "id", &label)?;
    let id_ok = id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !id_ok { return Err(format!("{label}: id must be lowercase letters, digits, - and _")); }
    if RESERVED.contains(&id.as_str()) { return Err(format!("{label}: id is already used by the bar")); }
    let name = text_of(table, "name", &label)?;
    let repo = text_of(table, "repo", &label)?;
    let revision = text_of(table, "revision", &label)?;
    if !is_hex(&revision, 40) { return Err(format!("{label}: revision must be 40 hex characters")); }
    let folder = text_of(table, "folder", &label)?;
    if !is_plain_name(&folder) || folder.ends_with(".partial") { return Err(format!("{label}: folder must have no slash and no two dots")); }
    let kind = text_of(table, "kind", &label)?;
    if kind != "route" { return Err(format!("{label}: kind must be route")); }
    let list = match table.get("file") { Some(Value::Array(a)) if !a.is_empty() => a, _ => return Err(format!("{label}: file is missing")) };
    let files = list.iter().map(|f| file_of(f, &label)).collect::<Result<Vec<_>, _>>()?;
    let mut names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    names.sort_unstable();
    if let Some(pair) = names.windows(2).find(|p| p[0] == p[1]) { return Err(format!("{label}: file \"{}\" is listed twice", pair[0])); }
    Ok(CatalogEntry { id, name, repo, revision: revision.to_ascii_lowercase(), folder, kind, files })
}

impl Catalog {
    /// Reads and checks a list. An empty text is an empty list.
    pub fn parse(text: &str) -> Result<Catalog, String> {
        let root: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("model list: cannot be read ({})", e.message()))?;
        let items = match root.get("model") { None => return Ok(Catalog::default()), Some(Value::Array(a)) => a, Some(_) => return Err("model list: model must be a list of entries".to_string()) };
        let entries = items.iter().enumerate().map(|(i, v)| entry_of(v, i + 1)).collect::<Result<Vec<_>, _>>()?;
        for (i, e) in entries.iter().enumerate() {
            if entries[..i].iter().any(|o| o.id == e.id) { return Err(format!("model \"{}\": id is used twice", e.id)); }
            if entries[..i].iter().any(|o| o.folder == e.folder) { return Err(format!("model \"{}\": folder is used twice", e.id)); }
        }
        Ok(Catalog { entries })
    }

    pub fn get(&self, id: &str) -> Option<&CatalogEntry> { self.entries.iter().find(|e| e.id == id) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const REV: &str = "89abcdef0123456789abcdef0123456789abcdef";

    /// One complete made-up entry; `edit` changes it before it is read.
    fn entry(id: &str, edit: &dyn Fn(String) -> String) -> String {
        edit(format!("[[model]]\nid = \"{id}\"\nname = \"Tiny\"\nrepo = \"owner/tiny\"\nrevision = \"{REV}\"\nfolder = \"{id}-route\"\nkind = \"route\"\n[[model.file]]\nname = \"model.onnx\"\nbytes = 1234\nsha256 = \"{SHA}\"\n"))
    }

    fn same(text: String) -> String { text }

    #[test]
    fn the_built_in_catalog_loads_and_every_entry_is_complete() {
        let built = super::super::built_in();
        for e in &built.entries {
            assert!(!e.id.is_empty() && !e.name.is_empty() && !e.repo.is_empty() && !e.folder.is_empty(), "{}", e.id);
            assert!(is_hex(&e.revision, 40) && e.kind == "route" && !e.files.is_empty(), "{}", e.id);
            assert!(e.files.iter().all(|f| is_hex(&f.sha256, 64) && is_plain_name(&f.name)), "{}", e.id);
        }
        // A complete entry loads with every field, and the sizes add up.
        let two = format!("{}{}", entry("tiny", &same), entry("small", &same).replace("bytes = 1234", "bytes = 10"));
        let cat = Catalog::parse(&two).unwrap();
        let tiny = cat.get("tiny").unwrap();
        assert_eq!((tiny.name.as_str(), tiny.repo.as_str(), tiny.revision.as_str(), tiny.folder.as_str(), tiny.kind.as_str()), ("Tiny", "owner/tiny", REV, "tiny-route", "route"));
        assert_eq!((tiny.files[0].name.as_str(), tiny.files[0].bytes, tiny.files[0].sha256.as_str()), ("model.onnx", 1234, SHA));
        assert_eq!((cat.entries.len(), tiny.total_bytes(), cat.get("small").unwrap().total_bytes(), cat.get("none").is_none()), (2, 1234, 10, true));
    }

    #[test]
    fn a_bad_catalog_entry_is_refused_with_the_entry_and_field_named() {
        let bad = |edit: &dyn Fn(String) -> String| Catalog::parse(&entry("tiny", edit)).unwrap_err();
        let cases: [(&str, Box<dyn Fn(String) -> String>, &str); 11] = [
            ("a branch name", Box::new(|t| t.replace(REV, "main")), "revision must be 40 hex"),
            ("a short commit", Box::new(|t| t.replace(REV, &REV[..39])), "revision must be 40 hex"),
            ("a file with dots", Box::new(|t| t.replace("model.onnx", "../../x")), "name must have no slash"),
            ("a file with a slash", Box::new(|t| t.replace("model.onnx", "a/b")), "name must have no slash"),
            ("a folder with dots", Box::new(|t| t.replace("tiny-route", "a..b")), "folder must have no slash"),
            ("a folder with a slash", Box::new(|t| t.replace("tiny-route", "a/b")), "folder must have no slash"),
            ("no size", Box::new(|t| t.replace("bytes = 1234\n", "")), "bytes is missing"),
            ("no checksum", Box::new(|t| t.replace(&format!("sha256 = \"{SHA}\"\n"), "")), "sha256 is missing"),
            ("a short checksum", Box::new(|t| t.replace(SHA, "abcd")), "sha256 must be 64 hex"),
            ("another kind", Box::new(|t| t.replace("kind = \"route\"", "kind = \"speech\"")), "kind must be route"),
            ("no name", Box::new(|t| t.replace("name = \"Tiny\"\n", "")), "name is missing"),
        ];
        for (what, edit, field) in &cases {
            let why = bad(edit.as_ref());
            assert!(why.contains("\"tiny\"") && why.contains(field), "{what}: {why}");
            assert!(!why.contains('\n'), "{what}: one line");
        }
        for reserved in ["claude", "gemini", "codex", "instant"] {
            let why = Catalog::parse(&entry(reserved, &same)).unwrap_err();
            assert!(why.contains(reserved) && why.contains("id is already used"), "{why}");
        }
        let twice = format!("{}{}", entry("tiny", &same), entry("tiny", &same).replace("tiny-route", "other"));
        assert!(Catalog::parse(&twice).unwrap_err().contains("id is used twice"));
        let same_folder = format!("{}{}", entry("tiny", &same), entry("small", &same).replace("small-route", "tiny-route"));
        assert!(Catalog::parse(&same_folder).unwrap_err().contains("folder is used twice"));
        assert!(Catalog::parse("[[model]]\nname = \"x\"\n").unwrap_err().starts_with("model 1: id is missing"));
        assert!(Catalog::parse("model = [").unwrap_err().contains("cannot be read"));
    }

    #[test]
    fn an_empty_catalog_is_valid() {
        assert_eq!(Catalog::parse("").unwrap(), Catalog::default());
        assert_eq!(Catalog::parse("# only a note\n").unwrap().entries.len(), 0);
        // The list shipped in the app has no address yet, so it is empty and still loads.
        assert!(super::super::built_in().entries.is_empty());
    }
}
