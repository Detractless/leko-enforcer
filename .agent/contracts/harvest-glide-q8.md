# Contract: harvest-glide-q8

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The Speed Lab's q8 GLiDE work (`origin/lab/glide-supersonic` at `21f2ff3`) becomes part of Leko, and `pack-q8` can write one self-contained `.glidem-q8` file that also holds the leftover FP16 tensors, so the q8 path no longer needs the 790 MB FP16 `.glidem` next to it. Verdicts stay 12 of 12 with a max probability difference of 0.015 or less, the Facts Blob is never trimmed, and no model file enters git.

## Domains
Domains: data, cli
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: The queue branch holds commit `21f2ff3469d6cd78a03a40cafe55be3a37caa437` as an ancestor, merged without conflicts, and every existing `leko-glide` test still passes after the merge.
  - evidence: glide/tests/harvest_q8.rs "the lab q8 commit is part of this build"
  - breaker: The lab branch is copied by hand or partly merged, so lab fixes are missing or a file is half from each side.
- AC-002: With a two-file q8 setup (v2 `.glidem-q8` next to the FP16 `.glidem`), all 12 recorded verdict cases give the same verdict as the FP16 path and every class probability differs by 0.015 or less.
  - evidence: glide/src/msi/tests/q8_gates/self_contained.rs "two file q8 matches fp16 on all twelve verdicts"
  - breaker: A q8 kernel or scale bug flips a verdict or moves a probability by more than 0.015.
- AC-003: `pack-q8 --self-contained` writes a version 3 `.glidem-q8` that also stores the FP16 token embeddings, embedding norm, final norm, readout and every norm the q8 path reads, and both a Mac Metal session and a CPU session open and answer from that one file when no FP16 `.glidem` exists in the folder.
  - evidence: glide/src/msi/tests/q8_gates/self_contained.rs "a self contained q8 file answers on metal and cpu with no fp16 file in the folder"
  - breaker: The CPU or the Metal loader still reaches for the FP16 file (missing tensor, header check, path or GPU buffer), so it fails or silently loads FP16, and deleting the FP16 file later breaks Metal.
- AC-004: For all 12 verdict cases the self-contained file gives verdicts and probabilities bit for bit equal to the two-file q8 setup, on Mac Metal and on CPU, each compared with the two-file setup on the same backend.
  - evidence: glide/src/msi/tests/q8_gates/self_contained.rs "self contained and two file q8 give the same bits on metal and cpu"
  - breaker: A tensor is packed in the wrong order, rounded, or converted, or the Metal path reads a different buffer, so results drift from the two-file path on one backend.
- AC-005: `pack-q8` with a missing or wrong argument prints its usage line to stderr and exits 2; a good run prints the output path, size and SHA-256 to stdout and exits 0; packing the same input twice gives byte-identical files.
  - evidence: glide/tests/harvest_q8.rs "pack q8 checks its arguments and packs the same bytes twice"
  - breaker: Bad arguments panic or exit 0, errors go to stdout, or packing is not deterministic.
- AC-006: The loader picks a self-contained v3 file first, then a v2 file with its FP16 file, then FP16 alone; a truncated, corrupt or unknown-version q8 file is named in a plain log line, never overwritten, and Leko falls back to the FP16 path when it exists or returns a plain error when nothing usable is left.
  - evidence: glide/src/msi/tests/q8_gates/self_contained.rs "a bad q8 file is reported and the loader falls back safely"
  - breaker: A corrupt file crashes the worker, loads garbage, or a v2 file stops loading after the change.
- AC-007: `pack-q8` writes through a temporary file in the same folder and renames it at the end; when writing fails halfway (disk full or killed) no file with the final name exists and no temporary file is left.
  - evidence: glide/tests/harvest_q8.rs "a failed pack leaves no partial q8 file"
  - breaker: A half-written `.glidem-q8` is left under its real name and is loaded next time.
- AC-008: On the q8 path (two-file and self-contained) the website verdict prompt carries the whole Facts Blob line: for every `facts_blob_*` fixture the prompt text and token count equal the FP16 path, with 0 characters trimmed.
  - evidence: glide/src/msi/tests/q8_gates/self_contained.rs "the facts blob reaches the q8 model whole"
  - breaker: The q8 path uses a shorter context and cuts the Facts Blob, so verdicts lose page facts.
- AC-009: No model file is tracked: `.gitignore` covers `*.glidem`, `*.glidem-q8`, `*.krokom`, `*.onnx` and `*.alk`, and no tracked file has one of those endings or is larger than 2 MiB (2,097,152 bytes; the largest tracked file today, `tests/fixtures/dictation-corpus/03-long.wav`, is 2,023,564 bytes).
  - evidence: glide/tests/harvest_q8.rs "no model file is tracked in git"
  - breaker: A packed model or a large weight dump is committed by accident.
- AC-010: `pack-q8` refuses to write into the live Leko model folder (`~/Library/Application Support/Leko/models/`, or the folder `LEKO_GLIDE_MSI_DIR` points at when it is that folder) and says so; the live FP16 `.glidem` keeps its SHA-256 through the whole contract.
  - evidence: glide/tests/harvest_q8.rs "pack q8 refuses the live model folder"
  - breaker: A test or a packer run replaces or deletes the live FP16 file that Leko runs on today.
- AC-011: The FP16 path is unchanged by this contract: `glide-cpu-bench parity --threads 4 --limit 0.001` passes on the FP16 file.
  - evidence: glide/tests/harvest_q8.rs "the fp16 path keeps its parity"
  - breaker: Shared loader or kernel changes move FP16 results.
- AC-012: Every code file this contract adds or changes has at most 350 lines, a lowercase snake_case name for new Rust files, at most 8 code files in its folder, and no em or en dash.
  - evidence: glide/tests/harvest_q8.rs "changed glide files keep the layout rules"
  - breaker: The container code is piled into `q8_weights.rs` (347 lines today) or a folder grows past 8 files.

## Checklist coverage
- CLI-1 -> criterion:AC-005
- CLI-2 -> criterion:AC-005
- CLI-3 -> criterion:AC-005
- DATA-1 -> criterion:AC-007
- DATA-2 -> criterion:AC-006
- DATA-3 -> criterion:AC-006

## Edge cases
- Only a v2 `.glidem-q8` exists and the FP16 file is gone -> AC-006
- A self-contained file is cut short by a full disk -> AC-007
- A v3 file from a newer packer with an unknown version number -> AC-006
- Packing into the live model folder by mistake -> AC-010
- Int8 token embeddings (51.4 MB smaller, max diff 0.0092) -> out-of-scope: not approved, keeps FP16 embeddings
- The Windows `leko-cli` compile error in the x86 workflow -> out-of-scope: outside GLiDE and older than this work

## Out of scope
- Deleting or replacing the live FP16 `.glidem` or putting a q8 file in the live model folder; that is a separate step the user approves after the queue.
- Int8 token embeddings.
- Any speed target; the Speed Lab owns model speed and no criterion here gates on time.
- The Windows `leko-cli` compile error.

## Decisions
- Merge the lab branch as is, including its 36 files under `glide/src/msi/` | the q8 work lives there; this contract lifts the "do not touch glide/src/msi/" rule for this merge and the container code only | REVERSIBLE
- Lab model folder `target/glide-lab-model/` with the live FP16 file linked in read only (no copy) | saves 790 MB of disk and keeps the live folder untouched | REVERSIBLE
- The self-contained file is a new version 3 of the existing `GLIDEQ82` layout, written only with `--self-contained` | v2 files keep working and the default output does not change | REVERSIBLE
- Keep FP16 token embeddings in the container | same bits as today; int8 needs its own approval | REVERSIBLE
