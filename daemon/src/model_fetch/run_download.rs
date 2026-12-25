//! One whole download: room check, each file into the side folder, then the folder check and
//! the rename.

use leko_core::model_catalog::{self, Catalog, CatalogEntry};

use super::file_fetch::{fetch, is_complete};
use super::folder_swap::{classify, partial_of, publish, Existing};
use super::options::{is_loopback, Options};
use super::progress_lines::{Fail, Progress};
use super::{free_space, web_client};

fn load_catalog(opts: &Options) -> Result<Catalog, Fail> {
    match &opts.catalog {
        None => Ok(model_catalog::built_in().clone()),
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| Fail::Usage(format!("cannot read the model list: {e}")))?;
            Catalog::parse(&text).map_err(Fail::Usage)
        }
    }
}

/// Reads the arguments and the model list, then downloads until done or told to stop.
pub async fn work(args: Vec<String>) -> Result<(), Fail> {
    let opts = super::options::parse(&args).map_err(|why| Fail::Usage(format!("{why}; {}", super::options::USAGE)))?;
    let entry = match &opts.added_dir {
        Some(dir) => crate::added_model::added_entry::load(dir, &opts.id)?,
        None => load_catalog(&opts)?.get(&opts.id).ok_or_else(|| Fail::Usage(format!("unknown model \"{}\"; {}", opts.id, super::options::USAGE)))?.clone(),
    };
    tokio::select! {
        done = run(&opts, &entry) => done,
        _ = super::stop_watch::stop_asked() => Err(Fail::Stopped),
    }
}

async fn run(opts: &Options, entry: &CatalogEntry) -> Result<(), Fail> {
    let final_dir = opts.models_dir.join(&entry.folder);
    let mut progress = Progress::new(&entry.id, entry.total_bytes());
    if classify(&final_dir) == Existing::Good {
        progress.report(entry.total_bytes());
        return Ok(());
    }
    let partial = partial_of(&opts.models_dir, &entry.folder);
    let have: u64 = entry.files.iter().map(|f| std::fs::metadata(partial.join(&f.name)).map(|m| m.len().min(f.bytes)).unwrap_or(0)).sum();
    if !free_space::has_room(&opts.models_dir, entry.total_bytes() - have, opts.free_mb) {
        return Err(Fail::NoSpace(format!("not enough free space: {} MB must stay free", leko_core::model_catalog::RESERVE_MB)));
    }
    let client = web_client::build(opts.base_url.as_deref().is_some_and(is_loopback)).map_err(Fail::Network)?;
    std::fs::create_dir_all(&partial).map_err(|e| Fail::Check(format!("cannot make the side folder: {e}")))?;
    let mut before = 0u64;
    for file in &entry.files {
        let url = web_client::file_url(opts.base_url.as_deref(), &entry.repo, &entry.revision, &file.name);
        let dest = partial.join(&file.name);
        if !is_complete(&dest, file.bytes, &file.sha256) {
            fetch(&client, &url, &dest, file.bytes, &file.sha256, |n| progress.report(before + n)).await?;
        }
        before += file.bytes;
        progress.report(before);
    }
    publish(&partial, &final_dir)
}
