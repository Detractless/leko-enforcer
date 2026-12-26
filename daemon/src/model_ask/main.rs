//! `leko-model-ask add | ask <id> | remove <id>`: the one program that touches an added model's
//! key, its list or a model service. Results are one JSON line on the output; a failure is one
//! plain line on the error output. Exit codes: 0 done, 1 failed, 2 wrong words.

mod add_word;
mod ask_word;
mod fail;
mod options;
mod remove_word;
mod stdin_text;

mod local_runner {
    pub mod local_chat;
    pub mod runner_find;
    pub mod runner_launch;
    pub mod runner_record;
    pub mod serve_word;
}
mod model_hub {
    pub mod add_local;
    pub mod gguf_check;
    pub mod hub_answer;
    pub mod look_word;
    pub mod mac_limits;
}
mod model_search {
    pub mod about_word;
    pub mod fit_guess;
    pub mod hub_fetch;
    pub mod model_facts;
    pub mod net_text;
    pub mod readme_text;
    pub mod search_word;
}
mod model_keys {
    pub mod key_rules;
    pub mod key_store;
}
mod model_services {
    pub mod model_names;
    pub mod service_call;
    pub mod service_table;
}
mod model_tools {
    pub mod tool_find;
    pub mod tool_run;
}

use fail::Fail;
use options::Word;

fn end_with(fail: Fail, show_why: bool) -> ! {
    eprintln!("{}", fail.line);
    if show_why {
        let mut said = serde_json::json!({ "ok": false, "why": fail.why, "close": fail.close });
        if let Some(bytes) = fail.bytes { said["bytes"] = serde_json::json!(bytes); said["size"] = serde_json::json!(leko_core::model_catalog::size_text(bytes)); }
        println!("{said}");
    }
    std::process::exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match options::parse(&args) {
        Ok(o) => o,
        Err(why) => {
            eprintln!("{why}\n{}", options::USAGE);
            std::process::exit(2);
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(r) => r,
        Err(_) => end_with(Fail::new("service_error", "the program could not start"), false),
    };
    match &opts.word {
        Word::Add => match runtime.block_on(add_word::run(&opts)) {
            Ok(added) => println!("{}", added.line()),
            Err(fail) => end_with(fail, true),
        },
        Word::Ask(id) => match runtime.block_on(ask_word::run(&opts, id)) {
            Ok(line) => println!("{line}"),
            Err(fail) => end_with(fail, false),
        },
        Word::Remove(id) => match remove_word::run(&opts, id) {
            Ok(was_there) => println!("{}", serde_json::json!({ "ok": true, "removed": was_there })),
            Err(fail) => end_with(fail, true),
        },
        Word::Look(name) => match runtime.block_on(model_hub::look_word::run(&opts, name)) {
            Ok(line) => println!("{line}"),
            Err(fail) => end_with(fail, true),
        },
        Word::Search(words) => match runtime.block_on(model_search::search_word::run(&opts, words.as_deref())) {
            Ok(line) => println!("{line}"),
            Err(fail) => end_with(fail, true),
        },
        Word::About(name) => match runtime.block_on(model_search::about_word::run(&opts, name)) {
            Ok(line) => println!("{line}"),
            Err(fail) => end_with(fail, true),
        },
        Word::Serve(id) => {
            if let Err(fail) = local_runner::serve_word::run(&opts, id) { end_with(fail, true); }
        }
        Word::Sweep => println!("{}", serde_json::json!({ "ok": true, "ended": local_runner::runner_record::sweep(&opts.support_dir) })),
    }
}
