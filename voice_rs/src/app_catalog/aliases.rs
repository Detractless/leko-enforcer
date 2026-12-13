//! The spoken names and everyday words in `voice_rs/dialogue/app-aliases.toml`, compiled in and
//! read once. Both tables are kept in the plain form `normalize` gives.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::name_match::normalize;

const SOURCE: &str = include_str!("../../dialogue/app-aliases.toml");

#[derive(Deserialize, Default)]
struct Raw {
    #[serde(default)]
    aliases: BTreeMap<String, String>,
    #[serde(default)]
    everyday: Everyday,
}

#[derive(Deserialize, Default)]
struct Everyday {
    #[serde(default)]
    words: Vec<String>,
}

/// What people say for an app, and the app names that need the cue "app" in a sentence.
#[derive(Debug, Default)]
pub struct Aliases {
    /// Spoken name -> app name, both normalized.
    said: BTreeMap<String, String>,
    everyday: Vec<String>,
}

impl Aliases {
    fn parse(source: &str) -> Aliases {
        let raw: Raw = toml::from_str(source).unwrap_or_else(|why| {
            eprintln!("[leko-voice] app-aliases.toml could not be read ({why}); no aliases are used");
            Raw::default()
        });
        Aliases {
            said: raw.aliases.iter().map(|(said, app)| (normalize(said), normalize(app))).collect(),
            everyday: raw.everyday.words.iter().map(|w| normalize(w)).collect(),
        }
    }

    /// The compiled in tables.
    pub fn standard() -> &'static Aliases {
        static TABLES: OnceLock<Aliases> = OnceLock::new();
        TABLES.get_or_init(|| Aliases::parse(SOURCE))
    }

    /// The app name `said` stands for, if it is an alias.
    pub fn app_for(&self, said: &str) -> Option<&str> {
        self.said.get(said).map(String::as_str)
    }

    /// Every alias as (spoken name, app name).
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.said.iter().map(|(said, app)| (said.as_str(), app.as_str()))
    }

    /// True when the app named `name` is an everyday word that needs the cue "app" in a sentence.
    /// A name told apart by folder ("notes in applications") counts by its first part.
    pub fn needs_cue(&self, name: &str) -> bool {
        let base = name.split(" in ").next().unwrap_or(name);
        self.everyday.iter().any(|word| word == base)
    }
}
