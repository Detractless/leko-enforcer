//! Reads the worker's command line: one model id plus four options that only tests need.

use std::path::PathBuf;

pub const USAGE: &str = "usage: leko-model-fetch <model-id> [--models-dir DIR] [--base-url http://127.0.0.1:PORT --catalog FILE] [--free-mb N] [--added-dir DIR]";

#[derive(Debug)]
pub struct Options {
    pub id: String,
    pub models_dir: PathBuf,
    /// Only a loopback address is accepted here; none means the real Hugging Face.
    pub base_url: Option<String>,
    pub catalog: Option<PathBuf>,
    /// Pretend this many megabytes are free (a test seam for the 1000 MB reserve).
    pub free_mb: Option<u64>,
    /// The folder of added-models.json: the id is then an added model, not a listed one.
    pub added_dir: Option<PathBuf>,
}

/// True for `http://` followed by 127.0.0.1, localhost or [::1].
pub fn is_loopback(base: &str) -> bool {
    match url::Url::parse(base) {
        Ok(u) => u.scheme() == "http" && matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]" | "::1")),
        Err(_) => false,
    }
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut id: Option<String> = None;
    let (mut models_dir, mut base_url, mut catalog, mut free_mb, mut added_dir) = (None, None, None, None, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--models-dir" | "--base-url" | "--catalog" | "--free-mb" | "--added-dir" => {
                let value = it.next().ok_or_else(|| format!("{arg} needs a value"))?;
                match arg.as_str() {
                    "--added-dir" => added_dir = Some(PathBuf::from(value)),
                    "--models-dir" => models_dir = Some(PathBuf::from(value)),
                    "--base-url" => base_url = Some(value.trim_end_matches('/').to_string()),
                    "--catalog" => catalog = Some(PathBuf::from(value)),
                    _ => free_mb = Some(value.parse::<u64>().map_err(|_| "--free-mb needs a whole number".to_string())?),
                }
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            _ if id.is_some() => return Err("only one model id is allowed".to_string()),
            _ => id = Some(arg.clone()),
        }
    }
    let id = id.ok_or_else(|| "a model id is needed".to_string())?;
    if let Some(base) = &base_url {
        if !is_loopback(base) { return Err("--base-url must be a loopback address".to_string()); }
    }
    if catalog.is_some() && base_url.is_none() { return Err("--catalog needs a loopback --base-url".to_string()); }
    Ok(Options { id, models_dir: models_dir.unwrap_or_else(leko_core::model_catalog::models_dir), base_url, catalog, free_mb, added_dir })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> { list.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn only_loopback_addresses_are_taken_as_a_base_url() {
        assert!(parse(&args(&["tiny", "--base-url", "http://127.0.0.1:8080"])).is_ok());
        assert!(parse(&args(&["tiny", "--base-url", "https://example.com"])).is_err());
        assert!(parse(&args(&["tiny", "--catalog", "x.toml"])).is_err());
        assert!(parse(&args(&[])).is_err());
        assert!(parse(&args(&["a", "b"])).is_err());
    }
}
