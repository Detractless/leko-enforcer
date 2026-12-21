# Contract: glide-metal-gemm

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Make warm glide requests on the Metal path about twice as fast by replacing the GEMM kernel that takes 93 percent of GPU time with a better-tiled half-precision `simdgroup_matrix` kernel, and stop mixed-length batches from wasting work on padding, while every answer stays within today's parity tolerance. Plan: `.agent/opt/leko-enforcer/glide-pass2/OPT_PLAN.md`.

## Domains
Domains: data

## Acceptance criteria
- AC-001: The Metal GEMM kernel matches a CPU f64 reference fed the same half-rounded inputs within 1e-5 relative max-abs, on every model shape (m = 113, 264, 2112 by the 5 weight shapes) and on edge shapes (m = 1, 7, 33; n = 33; k = 40).
  - evidence: glide/src/msi/metal/gemm.rs "gemm_kernel_matches_f64_reference_on_model_and_edge_shapes"
  - breaker: an edge-tile bounds bug, wrong stride or wrong transpose that corrupts rows or columns past a tile boundary.
- AC-002: The full Metal forward gives the same top-1 as the CPU path on every parity and probe prompt, with probability max-abs 0.01 or less and every logit finite.
  - evidence: glide/tests/metal_parity.rs "metal_full_forward_matches_cpu_batch1_and_batch3"
  - breaker: half activations overflow past 65504 into inf or NaN, or half rounding flips a close verdict.
- AC-003: After the GEMM dispatch moves to `gemm.rs` and the scratch buffers move to `scratch.rs`, a reused Metal runner still gives logits bit-identical to a fresh runner for short, long and short-again requests.
  - evidence: glide/tests/metal_parity.rs "reused_metal_scratch_is_bit_exact_with_fresh_runner"
  - breaker: the split breaks grow-on-demand sizing or buffer offsets, so a second request reads stale data from the first.
- AC-004: The shader binary archive is named by a hash of the shader source, so a changed shader writes a fresh archive on its first cold start and loads it after that; a missing, stale or corrupt archive never stops start-up, and a new archive is written to a temp file and renamed.
  - evidence: glide/src/msi/metal/context.rs "archive_is_keyed_by_shader_and_survives_corrupt_file"
  - breaker: the archive name ignores the shader, so a stale archive is reused and every cold start silently recompiles, or a half-written archive breaks the next start.
- AC-005: A batch of mixed-length prompts returns, for every item and in the original order, the same top-1 as running that item alone, with probability max-abs 0.01 or less, and each length group is padded at most 10 percent.
  - evidence: glide/tests/metal_parity.rs "length_bucketed_batch_matches_one_by_one"
  - breaker: results come back in the wrong order, or a re-padded group shifts positions so pooling reads the wrong token.
- AC-006: On the Metal path the warm short-prompt median is 60 ms or less (was 90.74 ms), and a mixed batch of 8 is no slower than the same 8 run one by one (was 1601 vs 1101 ms); the benchmark asserts both when the model and a GPU are present.
  - evidence: glide/tests/benchmark_smoke.rs "benchmark_runner_emits_rss_load_and_ep_latencies"
  - breaker: a kernel that is correct but not faster, or bucketing that adds overhead, ships unnoticed.
- AC-007: Every glide file stays at 349 lines or less, every glide folder at 8 files or less, and no glide file has an em or en dash.
  - evidence: glide/tests/guardrails.rs "protected_paths_structure_and_policy_invariants_hold"
  - breaker: a 9th file lands in `glide/tests`, or `forward.rs` or `context.rs` grows past 349 lines.

## Checklist coverage
- DATA-1: Saving is atomic: the archive is serialized to a temp file and renamed, so a crash leaves either the old archive or none -> criterion:AC-004
- DATA-2: A missing, empty or corrupt archive is reported in one stderr line, shaders compile from source, and a fresh archive replaces it through temp file and rename; model files are never written -> criterion:AC-004
- DATA-3: The archive written by an earlier version (`glide-0.4b-fp16.metallib_archive`, no hash in its name) is never loaded for the new shader and needs no user action; it is a cache that rebuilds itself -> criterion:AC-004

## Edge cases
- Activations above 65504 overflow when converted to half -> AC-002
- m = 1, m not a multiple of the tile, n = 33, k = 40 -> AC-001
- A batch of one prompt, or 8 prompts of the same length, runs as one group exactly as today -> AC-005
- An empty batch (0 items) returns an empty result without a GPU call -> AC-005
- The process crashes half-way through writing the archive -> AC-004
- No Metal device (CI or Linux) -> out-of-scope: the CPU path is unchanged and the Metal tests skip without a GPU
- A batch request arrives while the session is unloading -> out-of-scope: lifecycle locking is unchanged and covered by native-leko-glide-rust AC-004

## Out of scope
- The attention, GeGLU, layer norm and RoPE kernels (ranks 3 to 7 of the plan).
- Packed variable-length execution inside the kernels; this feature only groups items by length.
- Changing model weights, the export tooling, or the CPU GEMM path.
- Reaching 15 ms short or 35 ms long, which is below the M4 compute floor.
- Touching LaunchAgents, the daemon or voice services, or saving work online.

## Decisions
- Stage both GEMM tiles as half with FP32 accumulate; use an f32 activation tile only if AC-002 fails | the user's choice, half the threadgroup memory, matches ggml-metal | REVERSIBLE
- Key the archive with an in-crate FNV-1a 64-bit hash of the shader source | glide has no sha2 crate, and a cache key only has to change when the source changes | REVERSIBLE
- Put the AC-001 kernel test inside `gemm.rs` as a unit test; per-shape TFLOPS print only with `LEKO_GLIDE_GEMM_BENCH=1` | `glide/tests` already holds 8 files and the guardrails test fails at 9 | REVERSIBLE
- Group by length inside `MsiSession::forward_batch_ids` (`glide/src/msi/engine.rs`, 152 lines), not `run_prompts` (`lifecycle.rs`, 282 lines) | room under 349 lines, and both the CPU and Metal paths get it | REVERSIBLE
- Speed bar in the test is 60 ms short and batch no slower than one by one; 40, 95 and 550 ms stay plan goals | a margin of about a third over the goal keeps the test steady on a busy machine | REVERSIBLE
