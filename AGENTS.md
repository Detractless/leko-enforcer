# Leko Enforcer: agent notes

## Words
- The one vocabulary lives in `docs/vocab/USER_VOCABULARY.md` and `docs/vocab/leko-ladder.json`. Every user-facing name, CLI flag, JSON key, dialogue line and code name follows the ladder.
- "block" is a verb only. A thing the user sets up is a rule. Never use it as a noun for a rule, a draft or an offer.
- The list of banned legacy words is enforced by `core/tests/banned_words.rs`. It is not repeated here. Read that test before adding any new name, and run it after every rename.
- Old JSON keys and old event names stay readable through serde aliases, but writers use the new names.

## Protected paths (never edit)
- `src/blocker-extension/`, `src/page-regions/regions.mjs`, `glide/src/msi/`
- The GLiDE model files: `glide/src/prompt.rs`, `types.rs`, `tokenizer.rs`, `model_store.rs`, `pass_k/prompts.rs`, `pass_k/stages.rs`, `glide_cpu_bench/manifest.rs`, `q8_gates/self_contained.rs`
- `ui/Cargo.toml` and `daemon/src/page_facts.rs`
- Live installs: `~/bin/*`, the LaunchAgents, `target/release` and the `main` branch

## Layout caps
- At most 349 lines per code file and 8 code files per folder. `python3 tools/contract-runtime/check_structure.py` checks both.
- New files use lowercase-with-dashes names (snake_case for .rs and .py) named after their one job. No em or en dashes in code.

## Targeted tests
Always build into the side folder so the live binaries are never replaced:
- `CARGO_TARGET_DIR=target/ladder cargo check -p leko-core`
- `CARGO_TARGET_DIR=target/ladder cargo test --locked -p leko-core --test banned_words`
- `CARGO_TARGET_DIR=target/ladder cargo test --locked -p leko-cli`
- `CARGO_TARGET_DIR=target/ladder cargo test --locked -p leko-voice --test ladder_guard`
- `CARGO_TARGET_DIR=target/ladder cargo test --locked -p leko-pill term_spans`
- A release build, only when asked: `CARGO_TARGET_DIR=target/ladder cargo build --release`
- Do not run the on-screen pill suites under `tests/ui/native/` unless the user asks.
