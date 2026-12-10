# Contract: glide-speed-wave3a-q8

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part must hold real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The glide CPU path gets faster and uses less RAM on every device, with no mode switch. It reads a pre-packed W8A8 file (`.glidem-q8`): the 112 encoder linear matrices (28 layers x Wqkv, Wo, Wi, MlpWo) are stored as symmetric per-output-channel `i8` with `f32` scales and `i32` column sums, in micro-panel order. Every forward pass runs in one reusable workspace, with zero heap allocations per layer. On the same x86 runner it is clearly faster than the FP16 AVX2 path, and it still gives the same 12 verdicts as the Mac, with a largest probability difference of 0.015 or less.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: `glide-cpu-bench pack-q8 --input FP16_PATH --output Q8_PATH` (an FP16 `.glidem` in, a `.glidem-q8` out) is pure Rust. It writes the q8 file to a temp file and renames it into place. It keeps the embeddings, every LayerNorm weight and the 255-way readout in FP16 unchanged to the bit. It quantizes each of the 112 encoder matrices per output channel (`scale = max|w| / 127`, round half away from zero, clamp to -127..127) and stores, in `KC x NR` panel order, the `i8` panels, the `f32` scales and the `i32` column sums. Packing the same input twice gives byte-identical files.
  - evidence: glide/src/msi/tests/q8_kernel_parity.rs "pack_q8_is_deterministic_keeps_fp16_tensors_and_matches_the_reference_quantizer"
  - breaker: a matrix is transposed or padded wrong, the readout or the embeddings get quantized, a column sum disagrees with its panel, or two runs give different bytes.
- AC-002: A `pack-q8` run with a missing, short or corrupt input, an input that is already q8, an input with an infinite or NaN weight, or missing or unknown arguments prints a usage line or a plain error on stderr and exits 2. It never leaves a partial output file, and an existing output stays unchanged until a complete new file replaces it.
  - evidence: glide/tests/q8_gates/main.rs "pack_q8_refuses_bad_input_and_never_leaves_a_partial_file"
  - breaker: a crash or a bad input leaves a truncated `.glidem-q8` that the engine later loads.
- AC-003: A separate `Q8Weights` loader memory-maps the q8 file, so the weights stay clean, file-backed pages. It checks the magic, version, table of contents and every tensor size before use, and it returns an error, never a panic, for a truncated, corrupt or wrong-model file. `PackedWeights::open` for FP16 files stays byte-for-byte unchanged, and the Metal path still reads only the FP16 `.glidem`.
  - evidence: glide/src/msi/tests/q8_forward_parity.rs "q8_loader_rejects_corrupt_files_and_leaves_the_fp16_loader_untouched"
  - breaker: a corrupt q8 file makes the engine panic or read past the mapping, or the FP16 loader starts accepting q8 files.
- AC-004: Activations are quantized once per row as symmetric `i8` with an `f32` scale, the same on every CPU. A portable Rust `q8` GEMM computes exact `i32` dot products, then `i32 * a_scale * w_scale (+ bias)` in `f32`. On shapes 1x1x1, 5x17x33, 6x16x256, 7x33x129, 113x3072x1024, 264x1024x2624 and a zero-size case, it equals a naive triple loop to the bit in `i32`, and guard values around the output stay untouched.
  - evidence: glide/src/msi/tests/q8_kernel_parity.rs "portable_q8_gemm_matches_the_naive_i32_loop_on_edge_and_real_shapes"
  - breaker: a tail row or column, or a K that is not a multiple of KC, is dropped, doubled or written outside the output.
- AC-005: Every SIMD q8 kernel gives the same `i32` sums, to the bit, as the portable kernel, including the worst case: every activation at +127 or -127, every weight at +127 or -127, and K=4096. The kernels are: x86 `avx512_vnni` (`_mm512_dpbusd_epi32`, target features `avx512vnni,avx512vl,avx512bw,avx512f`) and `avx_vnni` (`_mm256_dpbusd_avx_epi32`, target feature `avxvnni`), both `vpdpbusd` on `a + 128` minus `128 * colsum(w)`; plain `avx2` using only exact `i16` widening (`_mm256_cvtepi8_epi16` + `_mm256_madd_epi16`), with no `_mm256_maddubs_epi16` anywhere in the crate; and `aarch64` `dotprod` `sdot` on `i8 x i8` directly. Each kernel test prints `Q8_KERNEL_TESTED=` plus that kernel name only when that kernel really ran. On this Mac the test fails, and does not skip, unless `dotprod` ran.
  - evidence: glide/src/msi/tests/q8_kernel_parity.rs "simd_q8_kernels_match_portable_bit_for_bit_at_the_saturation_limits"
  - breaker: a saturating `maddubs` or a missing `128 * colsum` fix gives wrong sums on large activations, or a test passes without the kernel ever running.
- AC-006: The q8 kernel is chosen once at run time: `avx512_vnni`, then `avx_vnni`, then `avx2`, then `dotprod`, then `portable`, each only when `is_x86_feature_detected!` or `is_aarch64_feature_detected!` reports it. There is no environment variable, setting or flag for q8. `glide-cpu-bench` prints the chosen kernel as `cpu.gemm_q8`.
  - evidence: glide/src/msi/tests/q8_kernel_parity.rs "q8_kernel_choice_follows_cpu_features_with_no_switch"
  - breaker: a VNNI kernel runs on a CPU without VNNI and crashes, or the report names a kernel that did not run.
- AC-007: The CPU engine uses the q8 file automatically when a `.glidem-q8` whose header matches the FP16 model sits next to it, and otherwise uses FP16 as today. On the 12 reference pages, the q8 CPU forward on this Mac gives 12 of 12 matching verdicts against the Mac M4 reference, with a largest probability difference of 0.015 or less.
  - evidence: glide/src/msi/tests/q8_forward_parity.rs "q8_cpu_forward_keeps_12_of_12_verdicts_within_0_015"
  - breaker: quantization error flips a verdict, the engine silently runs FP16 while claiming q8, or a q8 file built from a different model is used.
- AC-008: One workspace holds all forward buffers. It is ping-pong for hidden and norm, plus fixed slots for QKV, attention, MLP row-chunks, quantized activations and GEMM panels, and it is reused across layers and across calls. After one warm-up call, a forward at the long shape (1x264) makes 0 heap allocations inside the layer loop, measured by a counting allocator. The workspace is 16 MiB or less at 1x264. Running the q8 path makes 0 bytes of runtime weight packing.
  - evidence: glide/src/msi/tests/q8_forward_parity.rs "forward_reuses_one_workspace_with_no_per_layer_allocations_under_16_mib"
  - breaker: a per-layer `Vec` or per-head score vector still allocates, the workspace grows with every call, or the q8 path still packs weights at run time.
- AC-009: The workspace never carries data between calls. For both FP16 and q8, a forward at 1x264, then a 1x113 forward, then the 1x264 forward again gives the same bits on both 1x264 runs, at 1, 2 and 4 threads. The FP16 CPU path still passes the existing parity tests at their current limits.
  - evidence: glide/src/msi/tests/q8_forward_parity.rs "reused_workspace_gives_identical_bits_across_shapes_and_threads"
  - breaker: stale values from a longer earlier call leak into a shorter one, or the FP16 scores move once the buffers are shared.
- AC-010: `.github/workflows/x86-parity-and-bench.yml` stays manual-only, keeps every current FP16 step and limit, and adds these steps:
  - It builds the q8 file with `pack-q8` in the `model` job, caching it under a key that includes a hash of the q8 packer source.
  - It fails unless the test log holds `Q8_KERNEL_TESTED=avx2`.
  - It runs q8 parity with `--limit 0.015` and 12 of 12 verdicts.
  - It runs a same-job `compare` of q8 against FP16 AVX2, with limits picked from the `cpu.gemm_q8` that the bench reports on that runner: `--max-ratio pages12.gemm=0.45 --max-ratio pages12.total=0.70` when it is `avx512_vnni` or `avx_vnni`, and `--max-ratio pages12.gemm=0.60 --max-ratio pages12.total=0.78` when it is plain `avx2`. Any other value (such as `portable`) fails the job.
  - It logs `df -k` before and after packing.
  - evidence: glide/tests/q8_gates/main.rs "x86_workflow_gates_q8_parity_speed_and_disk"
  - breaker: the workflow goes green while the runner used FP16 or the portable q8 kernel, a VNNI runner is held only to the looser plain-AVX2 limits, a ratio limit is missing, or the q8 cache key ignores packer changes.
- AC-011: The JSON summaries of one green GitHub run on Linux and Windows are saved in `glide/tests/data/`. On each system they show: q8 kernel name, 12 of 12 verdicts, largest difference 0.015 or less against the Mac M4 reference, q8/FP16 ratios that meet the AC-010 limits for that runner's `cpu.gemm_q8` tier, the q8 file size, and the free disk before and after packing.
  - evidence: glide/tests/q8_gates/main.rs "recorded_x86_q8_run_meets_parity_speed_and_disk_targets"
  - breaker: the contract closes with numbers never measured on real x86 hardware, or with a target missed on one system.
- AC-012: `gemm_simd.metal`, `shaders.metal` and the Metal Rust files keep the same SHA-256 as on `main` at open time. No file under the top-level `src/` changes. Every new or edited glide file stays under 350 lines (349 max) with 8 files or fewer per folder, and the existing glide guardrails pass.
  - evidence: glide/tests/q8_gates/main.rs "metal_files_and_top_level_src_are_untouched_and_layout_limits_hold"
  - breaker: Mac Metal math is changed by accident, or a q8 file breaks the line or folder limit.

## Checklist coverage
- CLI-1: Wrong or missing arguments print a usage line and exit with a non-zero code -> criterion:AC-002
- CLI-2: Results go to stdout, errors go to stderr, and the exit code says which happened -> criterion:AC-002
- CLI-3: Running the command twice, or on empty input, is safe and says what it did -> criterion:AC-001
- DATA-1: Saving is atomic: a crash half-way leaves the old data readable, never a broken file -> criterion:AC-002
- DATA-2: A missing, empty or corrupt data file is reported plainly and nothing is overwritten -> criterion:AC-003
- DATA-3: Data written by an earlier version still loads, or the user is told how to convert it -> criterion:AC-003

## Edge cases
- An all-zero weight row (scale 0) or an all-zero activation row -> AC-004
- Every activation and weight at the +127 or -127 limit, with K=4096, so a saturating kernel would show -> AC-005
- M below 6, N below 16, K below KC, N or K not a multiple of 16, or a zero size -> AC-004
- An x86 CPU with AVX2 but no VNNI, or with `avx_vnni` but no AVX-512 -> AC-006
- A q8 file packed from a different FP16 model, or truncated part-way -> AC-003
- The disk fills up while `pack-q8` writes -> AC-002
- A short call right after a long call reusing the same workspace -> AC-009
- An infinite or NaN weight in the FP16 input -> AC-002
- Shared runners land on different CPUs between jobs -> AC-010
- A runner without VNNI, so the VNNI kernels run only where the hardware has them -> out-of-scope: AC-005 bit-exactness covers them wherever they run; there is no local x86 to force them

## Out of scope
- Metal reading `.glidem-q8`, a single file for every device, and i8 dequant inside `gemm_simd.metal`: these move to wave 3b.
- Quantizing embeddings, LayerNorms, the readout or attention (`QK^T`, `softmax V`). Attention stays `f32`.
- The `dev_45_en` page-count check named in the spec, which needs the frozen manifest: the user runs it later.
- The `aarch64` `i8mm` kernel (`smmla` or `usdot`): its intrinsics are still unstable in Rust 1.98.1 (measured, error E0658), and inline `asm!` belongs to W3.4.
- W4 or q4 (W3.2), alkove (W3.3) and hand-written `asm!` (W3.4).
- Changing the live `glide-eval-cli` and `leko-daemon` request and reply formats, LaunchAgent plists, or the live models folder.
- Editing `tools/glide-export/pack_weights.py`, `glide/tests/metal_parity.rs` or `glide/tests/guardrails.rs`, any file under the top-level `src/`, or adding any Python file.

## Decisions
- Metal stays on the FP16 `.glidem` in 3a, and the one-file merge waits for 3b | Metal reads the FP16 file zero-copy and is not bandwidth bound, and edits to `gemm_simd.metal` have cost 1.5x before | REVERSIBLE
- Embeddings, norms and the readout stay FP16, so the q8 file is about 450 MB, not 395 MB | quantizing the 103 MB embedding table risks accuracy for a small saving | REVERSIBLE
- One activation format (`i8` per row) on every CPU, with exact `i16` widening on plain AVX2 instead of `u7` | every kernel then gives the same bits as the portable one, so a test on any machine proves them all | REVERSIBLE
- `aarch64` uses `dotprod` `sdot` (stable in Rust 1.98.1), not `i8mm` | activations are already `i8`, so `sdot` is exact with no `a - 128` fix; `i8mm` needs unstable intrinsics or `asm!` | REVERSIBLE
- The q8 file is chosen by being present next to the FP16 file, with no flag or setting | the "no modes" rule; shipping the file is the only switch | REVERSIBLE
- The MLP runs in row-chunks (a multiple of MC rows) inside the workspace | the `Wi` output alone is 5.5 MB at 1x264; chunking keeps the workspace near L3 size and under 16 MiB | REVERSIBLE
- New code goes in `glide/src/msi/gemm_q8/` and `glide/src/msi/{q8_weights,workspace}.rs`, `pack-q8` goes in `glide/src/bin/glide_cpu_bench/pack_q8.rs`, unit tests go in `glide/src/msi/tests/`, and the gate tests go in a new `glide/tests/q8_gates/` folder | `glide/src` and `glide/tests` already hold 8 files, and `guardrails.rs` is at 348 lines | REVERSIBLE
- Speed gates are same-job ratios of q8 against FP16 AVX2, by kernel tier: VNNI `pages12.gemm` 0.45 or less (at least 2.2x) and `pages12.total` 0.70 or less; plain `avx2` 0.60 and 0.78 | plain-AVX2 Zen 3 (EPYC 7763, the wave 1a Linux runner) has no VNNI, and exact `vpmaddwd` tops out near 2x its FMA rate, so an 80% kernel lands around 0.48 to 0.56; Zen 4 (EPYC 9V45, the Windows runner) has `avx512vnni` | REVERSIBLE
- The VNNI and widening intrinsics are stable in Rust 1.98.1: `_mm512_dpbusd_epi32`, `_mm256_dpbusd_epi32` (avx512vl), `_mm256_dpbusd_avx_epi32` (avxvnni), `_mm256_cvtepi8_epi16` and `_mm256_madd_epi16` compiled for `x86_64-apple-darwin` with no E0658 (measured) | no nightly or `asm!` is needed for the x86 tiers | REVERSIBLE
- `glide/tests/q8_gates/main.rs` is allowed | `glide/tests/guardrails.rs` and `tools/contract-runtime/check_structure.py` count only files per folder (a subfolder is not counted), and `glide/Cargo.toml` keeps cargo's automatic test discovery, which finds `tests/NAME/main.rs` | REVERSIBLE
- While the branch is open, the q8 file is built in the scratch weights folder, not the live models folder | the live app and free disk (7.8 GB now) stay safe until merge | REVERSIBLE
- The contract closes only after a green GitHub run on the pushed branch, with its report saved | the x86 kernels cannot run on this Mac | REVERSIBLE
