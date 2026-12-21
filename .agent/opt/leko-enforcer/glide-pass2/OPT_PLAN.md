# Optimization plan: leko-enforcer / glide-pass2

- Project: leko-enforcer (scope: glide-pass2)
- Standard version: 1.6.0
- Layers in scope: L2 (MSI Metal GEMM kernel), L1 (batch padding)
- Follows: Pass 1 `../glide/OPT_PLAN.md` (locked, merged into `main` at `b785809`)

## Baseline

Measured on 2026-12-06 on `main` at `b785809` (release binary sha256 `7976a359...`, the binary `~/bin/glide-eval-cli` links to). Production runs `glide-eval-cli --ep metal --no-sha`.

- metric: warm request latency on the Metal path, short prompt, wall clock per request, ms (median)
- baseline: 90.74 ms
- probe command: `node ab-metal.mjs OLD_BIN NEW_BIN 8` (in this folder; both binaries stay up, requests alternate, order flips each round)
- machine: Apple M4 (Mac16,13), 10-core GPU, Metal 3, 16 GB RAM, macOS 15.6.1. LaunchAgents com.leko.daemon/enforcer/voice/pill stayed running and untouched.
- runs: 5 discarded short+long pairs per binary, then 8 rounds of 10 short, 5 long and 1 batch-8 each (80 short, 40 long, 8 batch-8 per binary).

| Case | Tokens | Median wall | Source |
|---|---|---|---|
| short (6-word state) | 1 x 113 | 90.74 ms | `../glide/opt-results.json` `interleaved_ab_metal.new` |
| long (about 190-word state) | 1 x 264 | 182.45 ms | same |
| batch-8, 4 short + 4 long | 8 x 264 padded (about 1516 real) | 1588.86 ms | same |

GPU time per stage, median, from `node gpu-stages.mjs` with `LEKO_GLIDE_GPU_STAGES=1` (`gpu-stages.json`; 15 short, 10 long, 5 batch-8 measured):

| Stage | Short | Long | Batch-8 |
|---|---|---|---|
| wi GEMM | 33.38 | 68.09 | 571.67 |
| mlp_wo GEMM | 22.94 | 37.16 | 376.50 |
| qkv GEMM | 20.57 | 40.65 | 335.96 |
| wo GEMM | 9.00 | 14.90 | 117.87 |
| attention | 4.60 | 15.99 | 81.42 |
| geglu | 0.72 | 1.64 | 18.37 |
| norms | 0.48 | 0.74 | 8.22 |
| rope | 0.38 | 0.75 | 8.14 |
| readout | 0.10 | 0.11 | 0.11 |
| total GPU ms | 92.17 | 179.96 | 1518.09 |

GEMM throughput (343.1 M weights, FLOPs = 2 x tokens x weights): short 77.5 GFLOP in 85.89 ms = 0.90 TFLOPS; long 181.2 GFLOP in 160.80 ms = 1.13 TFLOPS; batch-8 1449 GFLOP in 1402.0 ms = 1.03 TFLOPS. The M4 10-core GPU FP32 peak is about 4.1 TFLOPS (guess from public specs, not measured), so the kernel runs at 22 to 28 percent of peak.

Not measured: per-shape kernel TFLOPS (step 1 measures it), cold-start cost of a shader change (step 3 measures it).

## Flat-Kernel Diagnosis

From reading `glide/src/msi/metal/shaders.metal:118-197` and `forward.rs:196-210`. Causes are code facts; their weight is a guess until step 1 and the step 4 tile sweep measure them.

- Not the cause: the kernel already uses `simdgroup_float8x8` hardware matrix ops and a 32 x 32 `threadgroup` tile. Launch overhead is ruled out: untimed wall time (90.74 ms) is about the timed GPU sum (92.17 ms). Weight bandwidth is ruled out as the floor: one full FP16 weight read is 686 MB, about 5.7 ms at 120 GB/s.
- Small tile, low reuse: 128 threads own a 32 x 32 output tile, so each simdgroup holds only 2 x 2 accumulators and does one threadgroup load per matrix multiply.
- Scalar global loads: each thread loads 1 float and 1 half per pass, 8 passes per 32-wide K step, each with a divide, a modulo and two bounds checks. No vector loads.
- f32 staging of FP16 weights: `Bs` holds weights converted to float, doubling its threadgroup bytes and traffic. As + Bs + Cs use 12 KB of threadgroup memory, which limits threadgroups per core.
- No overlap: two barriers per 32-wide K step and no double buffering, so loads and math never run at the same time.
- Weight re-reads: each 32-row band re-reads the whole weight matrix, 4 times for short, 9 for long, 66 for batch-8 (about 45 GB if none hits cache). The grid runs column tiles first, so the same weight tile comes back only after a full sweep.
- The "linear 8.7x" on batch-8 GEMM (1402.0 vs 160.80 ms for 8x the token rows) means efficiency stays flat as M grows. A well-tiled kernel gets faster per FLOP at large M. Flat efficiency points to a per-tile limit (load and barrier bound), not occupancy or launch cost.

Floors at 100 percent of the about 4.1 TFLOPS peak (GEMM only): short 19 ms, long 45 ms, batch-8 353 ms padded or 254 ms without padding. The requested 15 ms short and 35 ms long are below these floors and cannot be reached by any GEMM kernel. Targets in Steps are realistic at 2.5 to 3.2 TFLOPS (60 to 78 percent of peak).

## Bottleneck ranking

Rank 1 and ranks 3 to 7 are shares of short-prompt GPU time. Rank 2 is a share of batch-8 wall time. All are measured.

| Rank | Stage | Share (%) | Evidence |
|---|---|---|---|
| 1 | Metal GEMM `gemm_nt_f32_f16`, 4 call sites per layer (wi 36.2, mlp_wo 24.9, qkv 22.3, wo 9.8) | 93.2 | `gpu-stages.json`: 85.89 of 92.17 ms short; 89.4 percent long; 92.4 percent batch-8; kernel at `glide/src/msi/metal/shaders.metal:118`, dispatch at `glide/src/msi/metal/forward.rs:196` |
| 2 | Batch of 8 mixed lengths: every item left-padded to the longest | 31.3 | Pass 1 baseline: batch-8 1601.30 ms vs the same 8 one by one 1100.72 ms; about 596 of 2112 token rows (28.2 percent) are padding; `glide/src/lifecycle.rs` `run_prompts`, `glide/src/tokenizer.rs:132` |
| 3 | Metal `attn_bidirectional` | 5.0 | 4.60 ms short; 8.9 percent long; `shaders.metal:227` |
| 4 | Metal `geglu_exact` | 0.8 | 0.72 ms short; `shaders.metal:291` |
| 5 | Metal layer norms | 0.5 | 0.48 ms short; `shaders.metal:69` |
| 6 | Metal `rope_qkv` | 0.4 | 0.38 ms short; `shaders.metal:199` |
| 7 | Metal readout GEMM | 0.1 | 0.10 ms short |

Ranks 3 to 7 get no step in this pass. After step 4, attention becomes about 15 to 20 percent of long-prompt time (guess) and is the likely next pass.

## Steps

Each step is its own commit on branch `opt/glide-pass2`, cut from `main` at `b785809`. Steps 1 to 3 are guards and go first. Step 4 targets rank 1, step 5 rank 2.

| # | Change | Parity | Targets rank | Checklist IDs |
|---|---|---|---|---|
| 1 | Move the GEMM dispatch closure out of `forward.rs` into new `glide/src/msi/metal/gemm.rs` (`encode_gemm`, one place for grid and threadgroup sizes), plus a private `gemm_once` that runs one GEMM on given inputs. Unit test `gemm_kernel_matches_f64_reference_on_model_and_edge_shapes` inside `gemm.rs` (contract AC-001; `glide/tests` already holds 8 files and the guardrails test fails at 9; skips without a GPU): GPU vs a CPU f64 reference on the model shapes (n,k = 3072,1024 / 1024,1024 / 5248,1024 / 1024,2624 / 255,1024; m = 113, 264, 2112) and edge shapes (m = 1, 7, 33; n = 33; k = 40). Pass: relative max-abs (max error / max reference) 1e-5 or less. With `LEKO_GLIDE_GEMM_BENCH=1` it prints GPU-timed TFLOPS per shape, median of 20. Save the old kernel's numbers to `kernel-bench-before.json`. Forward logits must stay bit-identical (max-abs 0). | M1 | 1 | MSM-02 |
| 2 | Split `forward.rs` (332 lines): move `Scratch`, `Dims`, `upload` and `RETAIN_BYTES` into new `glide/src/msi/metal/scratch.rs`, so `forward.rs` keeps only the layer loop. M3: logits bit-identical to before (max-abs 0) for short, long and batch-8, and `reused_metal_scratch_is_bit_exact_with_fresh_runner` still passes (AC-003). | M3 | 1 | MSM-02 |
| 3 | Shader-keyed binary archive: name the archive `<weights>.<16 hex of an in-crate FNV-1a 64-bit hash of SHADER_SOURCE>.metallib_archive` (no new crate), write it to a temp file and rename, and on a corrupt archive print one stderr line and rebuild. Today `engine.rs:25` names it `<weights>.metallib_archive` and `context.rs:93` writes it only when missing, so after any shader change every cold start silently recompiles. M3: logits identical with and without an archive; unit test `archive_is_keyed_by_shader_and_survives_corrupt_file` in `context.rs` (AC-004); cold start median of 5 printed before and after. | M3 | 1 | MSM-03 |
| 4 | New kernel `gemm_nt_f32_f16_simd` in new `glide/src/msi/metal/gemm_simd.metal`, joined to the library with `concat!`: 64 x 32 output tile, 128 threads, 8 `simdgroup_float8x8` FP32 accumulators per simdgroup. Both tiles are staged as half: `Bs` holds the FP16 weights as stored, and `As` holds activations converted f32 to half on load. The math is `simdgroup_half8x8` x `simdgroup_half8x8` into `simdgroup_float8x8`. Vector loads (float4 for activations, half4 for weights), bounds checks only on edge tiles. Tile sweep through function constants: 32x32, 64x32, 64x64, and row-band-first grid order so weight tiles are reused from cache. The sweep also times an f32 `As` variant, so the fallback cost is known. Keep the winner (at most one small-M and one large-M variant chosen at dispatch), then delete the old kernel. Layout follows ggml-metal `kernel_mul_mm` (MIT), checked against its source before writing. Pass, kernel check (M1): the step 1 test at 1e-5 against a CPU f64 reference fed the same half-rounded activations and weights; error against the f32-input reference is printed per shape, not gated (half rounding alone is about 5e-4 relative). Pass, accuracy (M3): `metal_parity` same top-1 on every prompt, probability max-abs 0.01 or less, every logit finite. Fallback: if M3 fails on any prompt (overflow past 65504 shows as non-finite logits), switch `As` back to f32 with the function constant and re-run both checks. `metal_parity` also asserts every logit is finite (AC-002), and `benchmark_smoke` asserts the Metal warm short median is 60 ms or less (AC-006). | M3 | 1 | MSM-02 |
| 5 | Length-bucketed batches inside `MsiSession::forward_batch_ids` (`glide/src/msi/engine.rs`, 152 lines; `lifecycle.rs` at 282 has no room): read each item's real length from the mask, sort items by token count, group greedily so padding is at most 10 percent of each group's rows, run each group, and return results in the original order. Helps the CPU batch path too. Pass: every item's top-1 equals its one-by-one result, probability max-abs 0.01 or less, output order unchanged, and a batch of 8 equal-length items still runs as one group (`metal_parity` test `length_bucketed_batch_matches_one_by_one`, AC-005). `benchmark_smoke` asserts the Metal batch of 8 is no slower than the same 8 one by one (AC-006). | M3 | 2 | none (found by the probe) |

Expected effects (guesses until measured):

- short: 90.74 ms now, 40 ms or less after step 4 (stretch 30 ms).
- long: 182.45 ms now, 95 ms or less after step 4 (stretch 80 ms).
- batch-8: 1588.86 ms now, about 750 ms after step 4, 550 ms or less after step 5 (stretch 450 ms).

Risks: half activations lose precision (10-bit mantissa) and overflow past 65504; the M3 gate and the f32 `As` fallback cover both. Apple GPUs are not expected to run FP16 matrix math faster than FP32 (guess for M4), so the gain from half `As` is half the threadgroup memory for that tile (4 KB instead of 8 KB at 64 x 32) and half its threadgroup traffic, not faster math. A larger tile may raise padded work at m = 113; the sweep keeps a small-M variant if so. Changed summation order means logits are close, not bit-identical, after step 4; the M1 and M3 gates above catch any real error.

## File and contract notes

- New gated code files: `glide/src/msi/metal/gemm.rs` (step 1) and `glide/src/msi/metal/scratch.rs` (step 2). The native glide contract is closed (`native-leko-glide-rust` status done), so the contract `.agent/contracts/glide-metal-gemm.md` (AC-001 to AC-007) must be opened with `/contract open glide-metal-gemm` before step 1, and `.agent/plans/ACTIVE.md` gets one entry per file: `gemm.rs` under AC-001, `scratch.rs` under AC-003.
- Not gated: `gemm_simd.metal` (not a code extension the gate checks). No new test file: `glide/tests` already holds 8 files, and `guardrails.rs` counts every file in every glide folder, so new tests go into `gemm.rs`, `context.rs`, `engine.rs` and the existing `metal_parity.rs` (276 lines).
- `glide/src/msi/metal/` goes from 4 files to 7. Every file stays at 350 lines or less: `forward.rs` drops to about 230, `shaders.metal` drops by about 80 when the old kernel goes, `gemm_simd.metal` about 150, `context.rs` about 255.

## Tests

Run from `~/Projects/leko-enforcer`, release builds only (disk is low). Each must pass after every step; model-dependent tests skip without the model.

- `cargo test --release -p leko-glide --lib`
- `cargo test --release -p leko-glide --test parity_math -- --nocapture`
- `cargo test --release -p leko-glide --test pass_k_parity -- --nocapture`
- `cargo test --release -p leko-glide --test metal_parity -- --nocapture`
- `cargo test --release -p leko-glide --test lifecycle`
- `cargo test --release -p leko-glide --test cli_runner`
- `cargo test --release -p leko-glide --test headless_unit`
- `cargo test --release -p leko-glide --test guardrails`
- `cargo test --release -p leko-glide --test benchmark_smoke -- --nocapture`
- `cargo build --release -p leko-glide --bin glide-eval-cli`
- `LEKO_GLIDE_GEMM_BENCH=1 cargo test --release -p leko-glide --lib gemm -- --nocapture`

After steps 4 and 5, run `node ab-metal.mjs` (main backup vs branch, 8 rounds) and `node gpu-stages.mjs`, and record every baseline row in `opt-results.json` in this folder.

## Rollback

Baseline is `main` at `b785809`. All work goes on branch `opt/glide-pass2`, one commit per step; `git revert` undoes one step and `git checkout main` undoes all. `~/bin/glide-eval-cli` links to `target/release/glide-eval-cli`, so branch builds are live for any new glide process the daemon starts. Before the first branch build, copy the main binary (5.3 MB) to `target/release/prod-glide-eval-cli-b785809`; restoring is one copy back. Delete the backup after the merge is verified. Model files are never written (M0: manifest SHA-256 unchanged); step 3 only adds a new archive file next to them, and the old `glide-0.4b-fp16.metallib_archive` (126 KB) stays until the merge.
