# Contract: x86-parity-bench-baseline

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part must hold real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
A manual GitHub Actions run on `ubuntu-latest` and `windows-latest` builds `leko-glide` and `leko-daemon`, runs their tests, checks the 12 facts-blob pages against saved Mac M4 CPU scores, and reports warm CPU speed with a stage breakdown, so we know how today's scalar `--ep cpu` path behaves on an average x86_64 CPU before any x86 kernel is written. No model weights enter git.

## Domains
Domains: cli

## Acceptance criteria
- AC-001: Every file in `daemon/tests` that uses `std::os::unix` is compiled only on unix, so `cargo test -p leko-daemon` compiles on Windows and the mock-worker tests still run on Mac and Linux.
  - evidence: daemon/tests/guardrails.rs "unix_only_test_code_is_gated_for_windows"
  - breaker: a new or existing daemon test imports `std::os::unix` without a unix gate and breaks the Windows build again.
- AC-002: The idle-memory test runs only where memory can be read (macOS and Linux) and fails if the reading is 0, so it can never pass without measuring.
  - evidence: daemon/tests/idle_footprint.rs "daemon_idle_footprint_drops_below_20mb_with_zero_worker_ram"
  - breaker: on a platform where `process_phys_footprint_bytes` returns 0 the test passes and hides a daemon that is really over 20 MB.
- AC-003: `glide-cpu-bench manifest --model-dir DIR` writes a `manifest.json` (format version 1, byte size and sha256 of each file) for a folder holding the packed `.glidem`, `tokenizer.json` and `decision_config.json`, and the normal loader accepts that folder with the sha256 check on.
  - evidence: glide/tests/lifecycle.rs "cpu_bench_manifest_is_accepted_by_the_model_loader_with_sha_check"
  - breaker: the written manifest has a wrong size, hash, file name or version and the loader rejects the model on the runner, or accepts a folder with a missing file.
- AC-004: `glide-cpu-bench bench --runs N --threads physical|all|4` (a word or a plain number) runs 1 warm-up pass and N timed passes (default 3) over the short probe (1x113 tokens), the long probe (1x264 tokens), a batch of 8 and the 12 regression pages on `--ep cpu`, prints and flushes one JSON line per pass, then one summary line with median and p95 per shape, the thread count used, and the CPU features found (AVX2, AVX-VNNI, AVX-512, FMA, F16C).
  - evidence: glide/tests/cli_runner.rs "cpu_bench_prints_one_line_per_pass_then_a_summary_for_all_four_shapes"
  - breaker: output is held back until the end so a timed-out run shows nothing, `--runs` or `--threads` is ignored, or a shape is silently dropped or has the wrong token length.
- AC-005: With `LEKO_GLIDE_CPU_STAGES=1` the CPU forward pass reports time spent in GEMM, attention and norms/other, the three parts add up to within 5 percent of the whole pass, and with the variable unset the logits are the same to the bit as with it set.
  - evidence: glide/tests/benchmark_smoke.rs "cpu_stage_timers_add_up_and_do_not_change_logits"
  - breaker: the timers change the math or the thread layout, miss a stage so the parts do not add up, or cost time when switched off.
- AC-006: `glide/tests/data/facts_blob_m4_cpu_reference.json` holds the full-precision M4 `--ep cpu` probability for each of the 12 regression pages, and `glide-cpu-bench parity` prints each page's verdict and absolute difference from that file, exits 0 only when all 12 verdicts match and every difference is 0.02 or less, and exits non-zero otherwise.
  - evidence: glide/tests/cli_runner.rs "cpu_bench_parity_passes_on_the_m4_reference_and_fails_on_a_changed_score"
  - breaker: the reference is rounded or out of step with the pages file, or parity reports success when a score moved past the limit or a verdict flipped.
- AC-007: `.github/workflows/x86-parity-and-bench.yml` starts only by hand (`workflow_dispatch`), has inputs `runs` (default '3') and `include_windows` (default true), runs on `ubuntu-latest` and `windows-latest`, logs CPU details, checks out full history with a local `main`, uses `Swatinem/rust-cache@v2`, packs the model once and keeps it with `actions/cache`, runs the unit tests with no model folder set so real-model and Metal tests skip, then runs parity and bench at physical-core and all-vCPU thread counts and uploads the JSON, with `HF_TOKEN` optional.
  - evidence: glide/tests/guardrails.rs "x86_workflow_is_manual_only_with_runs_and_windows_inputs"
  - breaker: the workflow starts on every push, needs a secret to run, drops Windows with no switch, runs slow real-model tests inside the unit-test step, or loses the full checkout that the guardrail tests need.

## Checklist coverage
- CLI-1: Wrong or missing arguments print a usage line and exit with a non-zero code -> criterion:AC-004
- CLI-2: Results go to stdout, errors go to stderr, and the exit code says which happened -> criterion:AC-006
- CLI-3: Running the command twice, or on empty input, is safe and says what it did -> criterion:AC-003

## Derived checklist
- D-1: No weight file, tokenizer file or packed model is added to git -> criterion:AC-007
- D-2: The live `glide-eval-cli` and `leko-daemon` request and reply formats do not change -> criterion:AC-005
- D-3: `glide-cpu-bench` never opens Metal, on any OS -> criterion:AC-004
- D-4: The thread count that was really used is printed, not just the one asked for -> criterion:AC-004
- D-5: The reference file and the pages file are matched by domain and rule, and a mismatch is an error -> criterion:AC-006
- D-6: Nothing on the runner needs a secret or the user's name, email or paths -> criterion:AC-007

## Edge cases
- No model folder, or a folder with no `manifest.json` -> AC-004
- `--runs 0`, a negative number, or `--threads` larger than the machine has -> AC-004
- `manifest` run twice on the same folder gives the same file -> AC-003
- A model folder missing `tokenizer.json` or `decision_config.json` when the manifest is written -> AC-003
- The run is cancelled or times out half-way through a bench -> AC-004
- The reference file lists 11 pages, or a page the pages file does not have -> AC-006
- A score that is not a number (NaN or infinite) from the x86 path -> AC-006
- Windows scores differ slightly because GELU uses a polynomial stand-in for `erff` there -> AC-006
- The idle-memory reading on Linux is over 20 MB on the first run -> out-of-scope: it is reported as a finding, the limit is not raised without the user's word
- The Hugging Face download is rate-limited or fails -> out-of-scope: the run fails with a clear step name; `HF_TOKEN` can be added as a repo secret later

## Out of scope
- Any x86 kernel (AVX2, AVX-VNNI, AVX-512), any change to the scalar GEMM loop, and any speed limit that fails the run: this contract only measures.
- Changing GELU on Windows to call the real `erff`; decide after the first numbers.
- Building or testing `voice_rs`, `ui`, `audio` or the platform crates on CI; the un-gated `dlopen` in `voice_rs/src/dictation/sherpa_ffi.rs` stays.
- Editing `tools/glide-export/pack_weights.py` or adding any Python file to the repo.
- Running the workflow: it needs the work saved online, which only the user decides. The first green run is checked after that, not by this contract.
- Changing `glide/tests/metal_parity.rs` or the existing tests in `glide/tests/benchmark_smoke.rs`: both already skip Metal off Apple Silicon (`metal_parity.rs:104-108`, `benchmark_smoke.rs:153-156,178`).
- Editing LaunchAgent plists, live binaries' behavior, or the `~/Library` default paths.

## Decisions
- Write the manifest in Rust as a `glide-cpu-bench manifest` command, not in `pack_weights.py` | the repo rule is no new Python, the loader's own types check the result, and the test runs under `cargo test`; the workflow still calls the unchanged `pack_weights.py --snapshot --out` | REVERSIBLE
- One binary `glide-cpu-bench` with three commands (`manifest`, `parity`, `bench`), laid out as `glide/src/bin/glide_cpu_bench/` with one file per command | each file stays under 350 lines and `glide/tests` already holds 8 code files, so new tests go into existing test files | REVERSIBLE
- Parity limit 0.02 absolute on the probability, the same on Linux and Windows | Accelerate and the scalar loop add numbers in a different order and Windows uses a GELU stand-in accurate to about 1e-7, so zero difference is not expected; the smallest gap to the 0.70 cut in the set is 0.165 | REVERSIBLE
- The unit-test step runs with no model folder set; only the parity and bench steps set `LEKO_GLIDE_MSI_DIR` | with a model present, `benchmark_runner_emits_rss_load_and_ep_latencies` would run its full CPU bench on the scalar loop and could use up the time limit | REVERSIBLE
- Bench reports numbers and never fails on speed | this is a baseline of a path known to be slow; limits come with the x86 kernel contract | REVERSIBLE
- "Physical cores" on Linux comes from `lscpu` and on Windows from `NumberOfCores`, passed to `--threads` by the workflow | no new crate is needed and no download happens on this Mac | REVERSIBLE
- The M4 reference is made once on this Mac with `glide-cpu-bench parity --write-reference` using `--ep cpu` | the saved `score_when_picked` values are rounded to 3 decimals | REVERSIBLE
- Work on branch `feat/x86-parity-bench-baseline`, local release builds with `--offline`, live binaries copied aside and put back as in the last contract | `~/bin` links point into the shared `target/release` | REVERSIBLE
