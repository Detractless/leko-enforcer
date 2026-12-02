# Contract: native-leko-glide-rust

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Deliver a shared, Python-free Rust crate (`leko-glide` at `glide/`) running exported stock `fastino/GLiDE-0.4B` via ONNX Runtime (`ort`) and `tokenizers` with Handy-style ~0 MB idle unload plus 1 MiB sequential OS page-cache pre-warming, serving both future `leko-voice` routing and `leko-daemon` website verdicts with verified parity.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: Offline export tooling outside the shipped Rust runtime exports stock `fastino/GLiDE-0.4B` (`ModernBertModel`, last-minus-one pooling, `[255, 1024]` readout) to ONNX (comparing FP16 vs INT8), checks available disk space before writing, and deletes FP32 intermediates cleanly when disk headroom is tight.
  - evidence: tools/glide-export/tests/test_export.py "test_disk_guard_cleans_fp32_intermediates"
  - breaker: exporting FP32 + FP16 + INT8 concurrently exhausts the ~9.1 GiB free disk or leaves unverified weights behind.
- AC-002: `leko-glide` formats `choice` and `noul` prompts identically to stock `GLiDE-0.4B` (`quick-empty-think-medium-v1`), tokenizes via `tokenizer.json` with middle truncation (`max_len=7999`, `trunc_head=1024`) and left padding (`pad_id=50283`), and computes temperature-scaled softmax probabilities and top-1 minus top-2 margin matching PyTorch `GLiDE-0.4B` within tolerance (`max |prob_diff| <= 0.01`).
  - evidence: glide/tests/parity_math.rs "choice_and_noul_prompt_tokenization_and_scoring_match_reference"
  - breaker: wrong chat wrapper, right-padding, wrong pooling index, or softmax precision drift flips marginal GLiDE verdicts.
- AC-003: Full 328-case Pass K voice parity passes on the untouched, SHA-256 verified `/Users/calibro/.t3/scratch/glide-eval/` datasets (36/36 Tier 1, 0/20 Tier 1 FPs, 0/64 dangerous stress actions, 12/12 multi-flip reversals, 4/4 immediate weak-moment aborts) and website-verdict parity matches `src/daemon/decision_engine.py` (`TUNED_TREE` streaming and nsfw 3-tier trees plus policy packs).
  - evidence: glide/tests/pass_k_parity.rs "pass_k_and_website_verdict_parity_hold"
  - breaker: ONNX quantization or Rust stage logic drops Pass K gates or mismatches daemon ALLOW/BLOCK verdicts.
- AC-004: `GlideEngine` unloads its `ort::Session` after a configurable idle timeout (or explicit `unload()`), dropping measured process physical footprint back near baseline (~0 MB model RAM), and triggers a background 1 MiB sequential file read to pre-warm the OS page cache at startup and after unload.
  - evidence: glide/tests/lifecycle.rs "idle_unload_frees_session_and_triggers_page_cache_prewarm"
  - breaker: dropping the session leaks ONNX Runtime allocations, blocks the caller thread during pre-warm, or buffers the entire model file in heap RAM.
- AC-005: Cold load, warm OS page-cache reload, active RSS, idle RSS after unload, and warm inference latency (CPU EP vs CoreML EP) are measured and recorded in a reproducible benchmark report.
  - evidence: glide/tests/benchmark_smoke.rs "benchmark_runner_emits_rss_load_and_ep_latencies"
  - breaker: warm reload fails to improve over cold load or EP regressions go unmeasured.
- AC-006: Headless unit tests using synthetic fixtures and a mock scorer pass in CI with zero model weights, zero GPU, and zero network calls.
  - evidence: glide/tests/headless_unit.rs "headless_suite_runs_without_weights_gpu_or_network"
  - breaker: `cargo test -p leko-glide` fails in offline CI when the local ONNX directory is absent.
- AC-007: The `glide-eval-cli` JSON-lines runner reads requests on stdin, writes structured JSON verdicts to stdout, emits errors to stderr with non-zero exit codes on bad args or corrupt/missing model files without overwriting anything, and handles empty stdin safely.
  - evidence: glide/tests/cli_runner.rs "cli_runner_handles_valid_empty_and_invalid_inputs"
  - breaker: malformed CLI arguments or missing weights panic, write partial stdout JSON, or leave broken files on disk.
- AC-008: Protected paths (`src/daemon/`, `src/blocker-extension/`, `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, `voice/normalization/`) remain byte-identical to `main`; live LaunchAgents, `/Users/calibro/Projects/leko-enforcer` runtime services, and port 8765 are untouched; every new or touched file is under 350 lines, every touched directory has at most 8 immediate entries, zero em-dashes exist anywhere, and `shadow_mode: false` and non-overridable `nsfw` invariants hold.
  - evidence: glide/tests/guardrails.rs "protected_paths_structure_and_policy_invariants_hold"
  - breaker: a protected daemon/voice file is altered, a file exceeds 349 lines, a directory exceeds 8 entries, or an em-dash or shadow/nsfw override slips in.

## Checklist coverage
- CLI-1: Wrong or missing arguments to `glide-eval-cli` print usage to stderr and exit non-zero -> criterion:AC-007
- CLI-2: `glide-eval-cli` writes JSON verdicts to stdout, errors to stderr, and sets exit code accordingly -> criterion:AC-007
- CLI-3: Running `glide-eval-cli` twice or on empty stdin is safe and exits cleanly with summary -> criterion:AC-007
- DATA-1: Offline ONNX export and benchmark reports write via temp file and atomic rename so crashes never leave corrupt files -> criterion:AC-001
- DATA-2: Missing, empty, or SHA-256-mismatched ONNX model/tokenizer/config files fail closed with a plain error and never overwrite disk files -> criterion:AC-007
- DATA-3: Model manifest includes `format_version` so incompatible future ONNX exports report upgrade instructions -> out-of-scope: no prior Rust ONNX manifest version exists before v1

## Edge cases
- Empty or whitespace-only stdin line or empty `options` map passed to `choice` or `glide-eval-cli` -> criterion:AC-007
- Configured `LEKO_GLIDE_ONNX_DIR` is missing, unreadable, or fails SHA-256 verification -> criterion:AC-007
- Input prompt exceeds 7997 ModernBERT tokens so middle truncation (`trunc_head=1024`) must preserve head and tail including `Answer: (` -> criterion:AC-002
- Disk free space drops below threshold mid-export after FP32 graph generation -> criterion:AC-001
- Inference request arrives concurrently with or right after idle-timeout session unload -> criterion:AC-004
- Direct CoreML EP unavailable on Linux or Windows CI runners -> out-of-scope: CPU EP is the cross-platform baseline and CoreML is macOS-gated

## Out of scope
- Fine-tuning, LoRA, distillation, or modifying stock `fastino/GLiDE-0.4B` behavior.
- Rewriting `leko-daemon` or `leko-voice` services (covered by subsequent contracts `native-leko-rust-daemon` and `native-leko-rust-voice`).
- Exporting or migrating TTS (`ptts`), VAD (`SileroVAD` / `ten-vad`), STT (`Kroko` / `Parakeet`), or speaker isolation (`alkove`).
- Modifying any protected path, LaunchAgent, live service, or port 8765.
- Downloading models from Hugging Face at runtime inside the Rust crate.

## Decisions
- Export both FP16 and INT8 ONNX offline with FP32 cleanup on tight disk, preferring INT8 if all parity gates pass and FP16 otherwise | disk has ~9.1 GiB free and INT8 halves page-cache size (~400 MB vs ~790 MB) | REVERSIBLE
- Store permanent ONNX artifacts in app-support `models/glide-0.4b-onnx` overridable by `LEKO_GLIDE_ONNX_DIR` with SHA-256 manifest | keeps weights out of git and prevents runtime HF network calls | REVERSIBLE
- Default to ONNX Runtime CPUExecutionProvider cross-platform with CoreML opt-in pending cold-reload + inference benchmark | avoids CoreML per-load compilation stalls after Handy-style idle unload while keeping macOS/Windows/Linux parity | REVERSIBLE
- Place shared crate at workspace root `glide/` (`leko-glide`) and exporter at `tools/glide-export/` | keeps every crate directory at or below 8 entries and lets future daemon and voice crates depend on `leko-glide` cleanly | REVERSIBLE
- Support both `choice` and `noul` question types inside `leko-glide` | `leko-voice` uses `choice` while `decision_engine.py` uses `noul` for `n1` and `choice` for `n2`/`n3` | REVERSIBLE
