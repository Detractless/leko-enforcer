# Contract: glide-v3-standalone-asset

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Leko, the daemon, the voice worker and every GLiDE command start and answer when the model folder holds only the self-contained version 3 `glide-0.4b-fp16.glidem-q8` file plus `tokenizer.json`, `decision_config.json` and `manifest.json`, so the 790 MB FP16 `glide-0.4b-fp16.glidem` file can be deleted after the queue merges. A version 2 q8 file still needs the FP16 file and says so, and no test opens or changes the live model folder.

## Domains
Domains: data, cli
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: `GlideEngine::open` on a folder that holds only the v3 q8 file, `tokenizer.json`, `decision_config.json` and `manifest.json` (no FP16 file) opens on both the Metal and the CPU execution provider, and on each provider all 12 recorded verdict cases give verdicts and probabilities bit for bit equal to the same q8 file opened on that provider in a folder that also holds the FP16 file.
  - evidence: glide/tests/standalone_v3/main.rs "a folder with only the v3 q8 file opens and gives the same answers on metal and cpu"
  - breaker: The outer check in `glide/src/model_store.rs:234` still demands the FP16 file before the q8 loader runs, so the open fails with "missing model asset", or only the CPU path is fixed while the Metal path that the live daemon and voice use still reaches for the FP16 file, or it opens but reads a different file and the answers drift.
- AC-002: A folder that holds a version 2 q8 file and no FP16 file is refused with one plain error that names `glide-0.4b-fp16.glidem` and says the q8 file is version 2 and needs it; the same error is given when a setting forces the FP16 path while only the v3 file exists.
  - evidence: glide/tests/standalone_v3/main.rs "a v2 q8 file without the fp16 file is refused and the fp16 file is named"
  - breaker: The relaxed check treats any q8 file as enough, so a v2 file is opened without its FP16 tensors and the worker crashes later or loads garbage.
- AC-003: A folder with neither model file gives one plain error naming both accepted files; a v3 q8 file that is empty, cut short, has a wrong magic, an unknown version or a stored length that differs from the file size is refused with an error that names the q8 file and the reason. In every case the folder's file list and every file's bytes are the same after the call as before.
  - evidence: glide/tests/standalone_v3/main.rs "an empty folder and a broken v3 file each give one plain error and nothing is changed"
  - breaker: A broken file panics the process, is reported only as "missing model asset" with no file name, or a recovery step deletes or rewrites it.
- AC-004: A `manifest.json` written before this contract (no entry for the q8 file, an FP16 entry whose file is absent) still loads when a v3 q8 file is present, and `tokenizer.json` and `decision_config.json` are still checked against it. When the manifest does list the q8 file, its size is always checked and its SHA-256 is checked when checking is on, and a mismatch is an error that names the file. A folder with no `manifest.json` is still refused and the error names `manifest.json`.
  - evidence: glide/tests/standalone_v3/main.rs "an old manifest still loads and a listed q8 file is checked"
  - breaker: The live folder's manifest stops loading after the change, or dropping the FP16 check also drops the tokenizer and decision_config checks, or a q8 entry with the wrong size is accepted.
- AC-005: `glide-eval-cli --model-dir FOLDER --ep metal` and `glide-eval-cli --model-dir FOLDER --ep cpu` on a v3-only folder each start, answer one `choice` request with one JSON line on stdout and exits 0 when stdin closes. On a folder it cannot open it prints one `error:` line to stderr, prints nothing to stdout and exits 1. An unknown argument or a missing value prints the usage line to stderr and exits with a non-zero code.
  - evidence: glide/tests/standalone_v3/main.rs "glide eval cli starts and answers on a v3 only folder on metal and cpu"
  - breaker: The CLI has its own copy of the FP16 check, exits 0 after an error, or writes the error to stdout where the daemon reads it as an answer.
- AC-006: `glide-cpu-bench manifest` on a v3-only folder writes a `manifest.json` that lists `tokenizer.json`, `decision_config.json` and the q8 file, through a temporary file in the same folder that is renamed at the end, and a second run writes the same bytes. `glide-cpu-bench bench` and `glide-cpu-bench parity` run to the end on that folder.
  - evidence: glide/tests/standalone_v3/main.rs "the bench manifest bench and parity commands accept a v3 only folder"
  - breaker: `glide_cpu_bench/manifest.rs:21-33` and `bench.rs:55-56` still require the FP16 file, or a killed manifest run leaves a half-written `manifest.json` under its real name.
- AC-007: `glide-cpu-bench pack-q8` and `glide-cpu-bench calib-stats` run without the FP16 file print one line to stderr that says the FP16 file is needed for this command, write nothing and exit with a non-zero code.
  - evidence: glide/tests/standalone_v3/main.rs "pack q8 and calib stats say plainly that they need the fp16 file"
  - breaker: The two commands that truly need FP16 fail with a raw file-system error, or write an empty output file first.
- AC-008: One function in `leko-glide` returns the model file the loader will open for a folder (the v3 q8 file when it is usable, otherwise the FP16 file), and the daemon worker and the voice worker both use it for their warm-up read, so neither skips warm-up nor reads a file that is not there.
  - evidence: glide/tests/standalone_v3/main.rs "the warm file is the file the loader will open"
  - breaker: `daemon/src/workers.rs:93-94` and `voice_rs/src/main.rs:109` keep the FP16 name, so with a v3-only folder warm-up is silently skipped and the first answer is slow, or warm-up reads 790 MB that will never be used.
- AC-009: With `LEKO_GLIDE_MSI_DIR` set to a v3-only folder, the daemon's GLiDE worker starts and answers one evaluation. When the worker cannot open its model, the worker's `error:` line appears in the daemon's error output with the folder path, instead of being dropped.
  - evidence: daemon/tests/worker_lifecycle.rs "the glide worker starts on a v3 only folder and a failed start is logged with its reason"
  - breaker: The worker's stderr goes to null (`daemon/src/workers.rs:206-230`), so a failed open shows only as an end of input and the cause is never visible, which is how this bug hid.
- AC-010: With `LEKO_GLIDE_MSI_DIR` set to a v3-only folder, the voice GLiDE worker starts inside its 12 second start limit and answers one `choice` request. When it cannot open its model, the worker's `error:` line is written to the voice log.
  - evidence: voice_rs/tests/worker_prespawn.rs "the voice glide worker starts on a v3 only folder and reports a failed start"
  - breaker: The voice side passes or assumes the FP16 path, or swallows the start error so Maeve just stays silent.
- AC-011: The LaunchAgent that `leko agent install` writes for the pill sets `LEKO_KROKO_MODEL_DIR` to the folder that holds `kroko-asr-xl-en.krokom` (the `models` folder inside the pill config folder), not to the removed `kroko-asr-xl-en-offline` folder.
  - evidence: cli/tests/launch_agent_paths.rs "the pill launch agent points kroko at the folder that holds the krokom file"
  - breaker: `cli/src/daily_driver/mod.rs:96-98` still returns the old sherpa folder, so the next agent install breaks dictation and the old 150 MB folder can never be deleted.
- AC-012: An FP16-only folder still opens through the FP16 path, and a v2 q8 file next to its FP16 file still opens through the q8 path, with all existing `q8_gates` tests passing unchanged.
  - evidence: glide/tests/standalone_v3/main.rs "the fp16 only folder and the two file q8 folder still open as before"
  - breaker: The new selection order breaks the two setups that work today.
- AC-013: Every real-model test this contract adds takes its model files from the folder named by `LEKO_GLIDE_Q8_GATES_DIR`, builds its own model folder in a temporary folder with links, refuses to run when either folder is inside `~/Library/Application Support/Leko/models/`, and leaves the live folder's file names, sizes and change times the same after the run as before. When the variable is set and a needed file is missing the test fails; when it is not set the test prints one `NOT RUN: no GLiDE model folder` line.
  - evidence: glide/tests/standalone_v3/main.rs "the live model folder is never opened or changed by these tests"
  - breaker: A test falls back to `resolve_model_dir(None)`, opens the live folder and writes a Metal shader archive there, or skips without a word and the contract closes on tests that never ran.
- AC-014: Every code file this contract adds or changes has at most 349 lines, a snake_case name for new Rust files, at most 8 code files in its folder and no em or en dash; `daemon/src/page_facts.rs` and `src/blocker-extension/` have no change on the branch; no file ending in `.glidem`, `.glidem-q8`, `.krokom`, `.onnx` or `.alk` is tracked.
  - evidence: glide/tests/standalone_v3/main.rs "changed files keep the layout rules and protected paths are untouched"
  - breaker: The new test is added as a ninth file in `glide/tests/`, `cli/tests/arguments.rs` (349 lines today) is pushed over the cap, or a model file is committed.

## Checklist coverage
- CLI-1 -> criterion:AC-005
- CLI-2 -> criterion:AC-005
- CLI-3 -> criterion:AC-006
- DATA-1 -> criterion:AC-006
- DATA-2 -> criterion:AC-003
- DATA-3 -> criterion:AC-004

## Edge cases
- Only a v2 `.glidem-q8` exists and the FP16 file is gone -> AC-002
- The folder is empty or holds only `tokenizer.json` and `decision_config.json` -> AC-003
- The v3 file is cut off halfway through a copy (stored length differs from the file size) -> AC-003
- `manifest.json` still lists the FP16 file with its size and hash after the FP16 file was deleted -> AC-004
- `manifest.json` is missing -> AC-004
- Both a good v3 file and the FP16 file exist (today's live folder) -> AC-012
- The Metal shader archive is not in the folder yet, so the session builds it in the temporary test folder -> AC-001
- The worker is started with no `--model-dir` and no `LEKO_GLIDE_MSI_DIR` (the default live folder) -> out-of-scope: tests never open the live folder; this path is checked by hand once at the live swap after the queue merges
- A v3 file whose inner tensors are damaged but whose header and length are right -> out-of-scope: the format stores no whole-file hash that the loader checks; the manifest size and hash check in AC-004 covers a listed file, and adding a new hash to the format is not part of this contract

## Out of scope
- Deleting the live `glide-0.4b-fp16.glidem` file, its second hard link in `~/.t3/scratch/leko-glide-msi/weights-q8/`, or the old `kroko-asr-xl-en-offline/` folder. Those are steps for the user to approve after the queue merges.
- Any change to the q8 file format, to `pack-q8` output, or to model speed. No speed or memory gate is added.
- Pointing the older real-model tests (`glide/tests/lifecycle.rs`, `benchmark_smoke.rs`, `metal_parity.rs`, `parity_math/main.rs`, `cli_runner.rs`) away from the live folder. They are listed on the decision page as a follow-up.
- Any change to `daemon/src/page_facts.rs`, `src/blocker-extension/`, or the Speed Lab repos.
- Touching live binaries, the live model folder or `main`.

## Decisions
- `manifest.json` stays required, but its FP16 entry is only checked when the FP16 file is the one the loader will open | it still guards `tokenizer.json` and `decision_config.json`, and the live manifest keeps working with no rewrite | REVERSIBLE
- A q8 entry in the manifest is optional: checked when present, header and length checks only when absent | today's live folder has no q8 entry and must keep working without a repack | REVERSIBLE
- `glide-cpu-bench manifest` keeps writing `selected_variant: msi_fp16` | the value names the model family the tokenizer and weights belong to; changing it would break older readers for no gain | REVERSIBLE
- The warm-up file comes from one shared function in `leko-glide` | two copies of the file name in the daemon and in voice is how the warm-up went stale | REVERSIBLE
- The Kroko LaunchAgent path fix rides in this contract | it is the same kind of bug (a start-up path pointing at a model file that is gone) and it blocks deleting the old 150 MB folder | REVERSIBLE
- New real-model tests live in `glide/tests/standalone_v3/` and use `LEKO_GLIDE_Q8_GATES_DIR` | `glide/tests/` already has 8 files, and the lab folder `target/glide-lab-model/` already holds a v3 file made by the last queue | REVERSIBLE
- A worker's start-up error is passed on to the daemon and voice logs | a silent end of input is why the "missing model asset" failure took a live check to find | REVERSIBLE
