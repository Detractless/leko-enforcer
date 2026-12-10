use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use leko_glide::{
    evaluate_custom_rule_choice, evaluate_custom_rules, evaluate_packs_and_rules, evaluate_website, evaluate_website_for, route_turn, SafetyTrees, ChoiceRequest, CustomRuleSpec, DecisionError,
    ExecutionProvider, GlideConfig, GlideEngine, NoulRequest, Scorer,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
enum CliRequest {
    Choice {
        state: String,
        instructions: String,
        options: Vec<(String, String)>,
    },
    BatchChoice {
        items: Vec<ChoiceItem>,
    },
    Noul {
        state: String,
        instructions: String,
        true_label: Option<String>,
        false_label: Option<String>,
    },
    PassK {
        text: String,
        #[serde(default = "default_gate")]
        gate: String,
        #[serde(default)]
        question: String,
    },
    Website {
        text: String,
        /// Pack ids whose trees to run (`nsfw`, `streaming`). Left out means both.
        #[serde(default)]
        trees: Option<Vec<String>>,
    },
    CustomRule {
        text: String,
        rule: String,
        #[serde(default)]
        threshold: Option<f64>,
    },
    CustomRules {
        text: String,
        #[serde(default)]
        rules: Vec<CustomRuleSpec>,
        #[serde(default)]
        packs: Vec<String>,
    },
}

#[derive(Debug, Deserialize)]
struct ChoiceItem {
    state: String,
    instructions: String,
    options: Vec<(String, String)>,
}

fn default_gate() -> String {
    "tier1_outcome".to_string()
}

const USAGE: &str = "usage: glide-eval-cli [--model-dir PATH] [--variant int8|fp16|fp32] [--ep cpu|metal] [--no-sha]";

fn parse_args(args: &[String]) -> Result<GlideConfig, String> {
    let mut cfg = GlideConfig {
        idle_timeout: None,
        ..GlideConfig::default()
    };
    if let Ok(ep_env) = std::env::var("LEKO_GLIDE_EP") {
        cfg.execution_provider = ExecutionProvider::parse(&ep_env).map_err(|e| e.to_string())?;
    }
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err(USAGE.to_string()),
            "--model-dir" => {
                i += 1;
                let val = args.get(i).ok_or("missing value for --model-dir")?;
                cfg.model_dir = Some(PathBuf::from(val));
            }
            "--variant" => {
                i += 1;
                let val = args.get(i).ok_or("missing value for --variant")?;
                let v = leko_glide::ModelVariant::parse(val).map_err(|e| e.to_string())?;
                cfg.model_filename = Some(v.filename().to_string());
            }
            "--ep" => {
                i += 1;
                let val = args.get(i).ok_or("missing value for --ep")?;
                cfg.execution_provider = ExecutionProvider::parse(val).map_err(|e| e.to_string())?;
            }
            "--no-sha" => cfg.verify_sha256 = false,
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }
    Ok(cfg)
}

fn handle_line(engine: &GlideEngine, line: &str) -> Result<String, DecisionError> {
    let req: CliRequest = serde_json::from_str(line)
        .map_err(|e| DecisionError::InvalidInput(format!("invalid json request: {e}")))?;
    match req {
        CliRequest::Choice {
            state,
            instructions,
            options,
        } => {
            let res = engine.score_choice(&ChoiceRequest {
                state,
                instructions,
                options,
            })?;
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
        CliRequest::BatchChoice { items } => {
            let reqs: Vec<ChoiceRequest> = items
                .into_iter()
                .map(|it| ChoiceRequest {
                    state: it.state,
                    instructions: it.instructions,
                    options: it.options,
                })
                .collect();
            let res = engine.score_choice_batch(&reqs)?;
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
        CliRequest::Noul {
            state,
            instructions,
            true_label,
            false_label,
        } => {
            let res = engine.score_noul(&NoulRequest {
                state,
                instructions,
                true_label,
                false_label,
            })?;
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
        CliRequest::PassK {
            text,
            gate,
            question,
        } => {
            let res = route_turn(engine, &text, &gate, &question)?;
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
        CliRequest::Website { text, trees } => {
            let res = match trees {
                Some(ids) => evaluate_website_for(engine, &text, SafetyTrees::from_ids(&ids))?,
                None => evaluate_website(engine, &text)?,
            };
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
        CliRequest::CustomRule {
            text,
            rule,
            threshold,
        } => {
            let res = evaluate_custom_rule_choice(engine, &text, &rule, threshold)?;
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
        CliRequest::CustomRules { text, rules, packs } if packs.is_empty() => {
            let res = evaluate_custom_rules(engine, &text, &rules)?;
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
        CliRequest::CustomRules { text, rules, packs } => {
            let res = evaluate_packs_and_rules(engine, &text, &packs, &rules)?;
            serde_json::to_string(&res).map_err(|e| DecisionError::Runtime(e.to_string()))
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match parse_args(&args) {
        Ok(c) => c,
        Err(msg) => {
            let mut err = io::stderr().lock();
            if msg == USAGE {
                let _ = writeln!(err, "{USAGE}");
            } else {
                let _ = writeln!(err, "glide-eval-cli: {msg}\n{USAGE}");
            }
            return ExitCode::from(2);
        }
    };
    let engine = match GlideEngine::open(cfg) {
        Ok(e) => e,
        Err(e) => {
            let mut err = io::stderr().lock();
            let _ = writeln!(err, "error: {e}");
            return ExitCode::from(1);
        }
    };

    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    let mut processed = 0usize;
    for raw in stdin.lock().lines() {
        let Ok(line) = raw else { break };
        if line.trim().is_empty() {
            continue;
        }
        processed += 1;
        match handle_line(&engine, &line) {
            Ok(json) => {
                if writeln!(out, "{json}").is_err() || out.flush().is_err() {
                    return ExitCode::from(1);
                }
            }
            Err(e) => {
                let mut err = io::stderr().lock();
                let _ = writeln!(err, "error: {e}");
                return ExitCode::from(1);
            }
        }
    }
    if processed == 0 {
        let _ = writeln!(out, "{{\"processed\":0}}");
        let _ = out.flush();
    }
    ExitCode::SUCCESS
}
