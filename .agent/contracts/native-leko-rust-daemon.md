# Contract: native-leko-rust-daemon

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Replace Python `src/daemon/` with a native Rust `leko-daemon` crate (`daemon/`) on `127.0.0.1:8765` using Option B (always-on `axum` + `leko-core` host at ~8-15 MB idle RAM, plus exits-when-idle `leko-glide` and `llama-server` child workers with 1 MiB OS page-cache pre-warming and parallel pre-spawn), preserving 100% HTTP/SSE compatibility with `src/blocker-extension/` and `voice/session/runtime.py`.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: `leko-daemon` serves drop-in HTTP/SSE compatibility on `127.0.0.1:8765` (overridable via `LEKO_DAEMON_PORT`) for `/health`, `/api/status`, `/api/policy`, `/api/policy-version`, `/api/policy-events` (SSE `event: version`), `/api/history`, `/api/evaluate`, `/api/block-handoff`, `/api/evaluate-chunks`, `/bridge/next`, `/bridge/hello`, `/bridge/result`, CORS `OPTIONS`, and `400 {"error":"invalid_json"}`.
  - evidence: daemon/tests/http_compat.rs "http_and_sse_endpoints_match_extension_contract"
  - breaker: a changed field name, missing CORS header, or SSE format drift breaks `src/blocker-extension/` without touching extension code.
- AC-002: `leko-daemon` evaluates v2 rules, schedules, usage limits, and passes directly in-process via `leko-core`, formats spoken block sentences matching `format_block_speech` (safety filter copy for `nsfw`, zero raw snake_case leaks, zero `"blocked for blocked"`), and atomically writes `block-handoff.json` with 3.0s debounce.
  - evidence: daemon/tests/policy_and_speech.rs "in_process_policy_and_spoken_block_copy_match_contract"
  - breaker: a blocked site leaks snake_case IDs into Maeve speech or skips `block-handoff.json`.
- AC-003: `GlideWorker` and `LlamaWorker` spawn on demand, exit completely after configurable idle timeouts (0.0 MB worker RAM when idle), pre-warm OS page cache via 1 MiB sequential reads on startup and after exit, and `GlideWorker` pre-spawns in parallel while `LlamaWorker` summarizes an uncached page.
  - evidence: daemon/tests/worker_lifecycle.rs "idle_workers_exit_prewarm_and_prespawn_in_parallel"
  - breaker: `llama-server` or `glide-eval-cli` stays resident at boot or idle, or sequential spawn adds cold-load latency to uncached page verdicts.
- AC-004: Measured idle physical footprint of `leko-daemon` after worker idle timeout stays at or below 20 MB (target ~8-15 MB) with 0.0 MB in AI worker child processes, while `shadow_mode: false` and non-overridable `nsfw` invariants hold.
  - evidence: daemon/tests/idle_footprint.rs "daemon_idle_footprint_drops_below_20mb_with_zero_worker_ram"
  - breaker: `leko-daemon` loads `libonnxruntime` in-process or leaks memory across evaluations.
- AC-005: `leko agent install` in `cli/` updates `com.leko.daemon.plist` generation to launch the native `leko-daemon` binary instead of Python `src.daemon.server`.
  - evidence: cli/tests/daily_driver_launch_agents.rs "daemon_plist_targets_native_leko_daemon_binary"
  - breaker: `leko agent install` still writes a Python `src.daemon.server` LaunchAgent after cutover.
- AC-006: `leko-daemon` CLI flags (`--port`, `--help`) and headless integration tests run with mock workers and temp directories with zero model weights, zero GPU, zero network calls, and zero port-8765 conflicts.
  - evidence: daemon/tests/cli_and_headless.rs "daemon_cli_and_headless_suite_run_without_weights_or_port_8765"
  - breaker: `cargo test -p leko-daemon` fails in offline CI or collides with the live daemon on port 8765.
- AC-007: Protected paths (`src/blocker-extension/`, `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, `voice/normalization/`) remain byte-identical to `main`, live LaunchAgents and port 8765 are untouched during tests, every new or touched file is under 350 lines, every touched directory has at most 8 immediate entries, and zero em-dashes exist anywhere.
  - evidence: daemon/tests/guardrails.rs "daemon_protected_paths_and_structure_limits_hold"
  - breaker: a protected extension/voice file changes, a file exceeds 349 lines, or an em-dash is introduced.

## Checklist coverage
- CLI-1: Wrong or missing arguments to `leko-daemon` print usage to stderr and exit non-zero -> criterion:AC-006
- CLI-2: `leko-daemon` writes startup/status JSON to stdout, errors to stderr, and sets exit code -> criterion:AC-006
- CLI-3: Running `leko-daemon --help` or handling empty `evaluations.jsonl` is safe -> criterion:AC-006
- DATA-1: `block-handoff.json` and `evaluations.jsonl` writes are atomic (temp+rename or single-line append) -> criterion:AC-002
- DATA-2: Missing or corrupt `evaluations.jsonl` or `policy_packs` files are reported plainly and never overwritten -> criterion:AC-006
- DATA-3: `block-handoff.json` keeps `"version": 1` schema compatibility -> criterion:AC-002

## Edge cases
- Invalid JSON or missing `domain` on `POST /api/evaluate` or `POST /api/block-handoff` -> criterion:AC-001
- Concurrent `POST /api/evaluate` requests for the same uncached URL deduplicate in-flight work -> criterion:AC-001
- Worker process (`glide-eval-cli` or `llama-server`) crashes mid-request -> criterion:AC-003
- `evaluations.jsonl` or `block-handoff.json` parent directory is missing or read-only -> criterion:AC-002
- `leko-daemon` port already bound in CI -> out-of-scope: tests bind ephemeral `:0` ports and never touch live port 8765

## Out of scope
- Editing `src/blocker-extension/`, `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, or `voice/normalization/`.
- Migrating `voice/session/runtime.py` or `leko-pill` (covered by Contract 3 `native-leko-rust-voice`).
- Stopping or restarting live LaunchAgents on the host during automated tests.

## Decisions
- Use Option B (always-on `axum` + `leko-core` host with exits-when-idle `leko-glide` and `llama-server` child workers) | OS reclaims 100% of AI runtime memory when idle | REVERSIBLE
- Pre-spawn `GlideWorker` in parallel while `LlamaWorker` summarizes an uncached page | hides GLiDE cold-load latency behind LFM3 summarization | REVERSIBLE
- Default macOS `GlideWorker` EP to `coreml` (`473 MB` active vs `799 MB` CPU) with `cpu` fallback on Windows/Linux | AC-005 measured lower active RAM at ~279 ms latency | REVERSIBLE
- Keep Python `src/daemon/` intact during this contract and retire it after live cutover | preserves instant rollback on `main` | REVERSIBLE
- Run `extract-single-page.mjs` and `tesseract` as on-demand subprocesses and gate `marqo-384-int8.onnx` behind `LEKO_DAEMON_VISION` | keeps idle RAM at ~8-15 MB | REVERSIBLE
