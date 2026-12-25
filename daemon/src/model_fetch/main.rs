//! `leko-model-fetch <model-id>`: downloads one model from the fixed list into the models
//! folder. Exit codes: 0 ready, 2 wrong arguments, 3 no space, 4 network, 5 check failed, 6 stopped.

mod added_model {
    pub mod added_entry;
    pub mod gguf_folder;
}
mod file_fetch;
#[path = "download_disk/folder_swap.rs"]
mod folder_swap;
#[path = "download_disk/free_space.rs"]
mod free_space;
mod options;
mod progress_lines;
mod run_download;
mod stop_watch;
mod web_client;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run_download::work(args).await {
        Ok(()) => 0,
        Err(fail) => {
            eprintln!("{}", fail.line());
            fail.code()
        }
    };
    std::process::exit(code);
}
