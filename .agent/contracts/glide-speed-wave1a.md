# Contract: glide-speed-wave1a

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part must hold real text. `/contract open <feature>` refuses a contract that is not complete.

Spec: `.agent/plans/SPEED_MASTER_SPEC.md` items W1.1 to W1.4 (W1.5 Metal Pass 3 goes to `glide-speed-wave1b`).
Probe facts behind this draft (2026-12-08, main 41997c1):
- The `avx2_microkernel::tile_6x16` K-loop uses ymm0-ymm14 (12 sums, 2 B loads, 1 broadcast) with 0 stack spills.
- CPU (`layers.rs:215-218`) and Metal (`shaders.metal:171-172`) already clamp local keys to |i-j| <= 64. Global layers are 0,3,...,27.
- Time split on x86 Pass 1 (CI run 47988037698). Attention is 21-22% (1x113), 32-33% (1x264) and 40-42% (pages12); other is 3-6%.
- website_mode runs 2 sequential forward passes on an ALLOW page and 4 to 6 on a BLOCK page.

## Goal
On Linux, Windows and Mac CPUs, `leko-glide --ep cpu` runs attention (QK, softmax, PV) and GeGLU through runtime-chosen SIMD code (AVX2+FMA on x86_64, auto-vectorized safe Rust elsewhere), so the 12-page x86 attention stage takes at most 0.40 of the scalar time on the same runner with the same 12 verdicts. website_mode can score its two independent root questions in one batched forward pass with unchanged answers. The release profile is set from a measured A/B test, not a guess.

## Domains
Domains: cli

## Acceptance criteria
- AC-001: The root `[profile.release]` is chosen by a same-Mac A/B test of three variants:
  - The variants are: Cargo defaults; `lto = "thin"` + `codegen-units = 1`; `lto = "fat"` + `codegen-units = 1`.
  - Each variant runs `--ep cpu` and `--ep metal` on 1x113 and 1x264, 8 alternating rounds each, with build seconds recorded.
  - A variant is adopted only if it is at least 2% faster on one shape and no shape is more than 1% slower. When two variants are within 1%, the shorter build wins. Otherwise the defaults stay.
  - The numbers and the choice are saved in `glide/tests/data/speed_wave1a_mac_report.json`, and `Cargo.toml` matches the choice.
  - evidence: glide/tests/guardrails.rs "release_profile_follows_the_recorded_ab_choice"
  - breaker: LTO or codegen settings are added without a measurement, the adopted variant is slower on a shape, or `Cargo.toml` differs from the recorded choice.
- AC-002: Local layers use exactly the keys with |i-j| <= 64 (inclusive, symmetric), and global layers use all keys.
  - Windowed attention (scalar, and the SIMD kernel of AC-006) matches a full 0..seq_len masked reference written in the test, within 1e-6 absolute.
  - Inputs: 64 and 320 tokens, plus 129 and 130 tokens at the window edge, with left padding in a batch of 3.
  - evidence: glide/src/msi/tests/attention_parity.rs "local_window_attention_matches_full_masked_reference"
  - breaker: the window is off by one (|i-j| < 64 or <= 65), one-sided, or ignored by the SIMD path on local layers.
- AC-003: With batching on, website_mode scores the streaming and nsfw root questions in one batched forward round (B = 2). It then scores only the follow-up questions that were triggered, batched when both trees continue.
  - Prompt strings, options, the 0.50 cuts and category precedence stay byte-for-byte the same.
  - Rounds per page: 1 on an ALLOW page where both roots say no, at most 3 on any page. Today it is 2 forwards on that ALLOW page and up to 6 on any page.
  - `LEKO_GLIDE_WEBSITE=sequential` brings back today's one-question-at-a-time order.
  - A scorer error in any round returns that error with no partial verdict.
  - evidence: glide/tests/pass_k_parity.rs "website_mode_batches_both_roots_into_one_forward_round"
  - breaker: two questions are merged into one softmax, a follow-up runs for a root that said no, a round is skipped or repeated, or an error yields a verdict.
- AC-004: On the 12 pages in `glide/tests/data/facts_blob_regression_pages.json`, with real weights on Mac `--ep cpu` and `--ep metal`, batched website_mode matches the sequential mode:
  - same verdict and category on 12 of 12 pages, and every question probability within 1e-4;
  - the test prints `WEBSITE_BATCH_PARITY_PAGES=12` only when the weights were really used.
  - evidence: glide/tests/pass_k_parity.rs "batched_website_mode_matches_sequential_on_regression_pages"
  - breaker: padding the shorter root prompt changes its probability, or the batch returns the rows in the wrong order.
- AC-005: The attention and GeGLU kernel is chosen once at run time, and `glide-cpu-bench` prints the chosen name as `cpu.ops`. The build uses no `-C target-cpu` flag.
  - `avx2_fma` on x86_64 only when `is_x86_feature_detected!` reports both `avx2` and `fma`.
  - `portable` on every other CPU, including aarch64 Mac, Linux and Windows on ARM. This is 8-lane safe Rust with no `unsafe`.
  - `scalar` when `LEKO_GLIDE_OPS=scalar` is set.
  - evidence: glide/src/msi/tests/ops_simd_parity.rs "ops_kernel_choice_follows_cpu_features_and_the_scalar_switch"
  - breaker: AVX2 code runs on a CPU without FMA and crashes, the scalar switch is ignored, or the bench reports a kernel that did not run.
- AC-006: The SIMD attention (no S x S matrix and no heap allocation per query row) matches the scalar attention within 1e-4 absolute.
  - Shapes: seq 1, 7, 64, 129, 130, 320 and 558; batches of 1 to 3 with left padding; local and global layers; input slices that are not 32-byte aligned.
  - On x86_64 with AVX2+FMA the test fails, and does not skip, if `avx2_fma` did not run. It prints `X86_OPS_KERNEL_TESTED=avx2_fma` when it did.
  - evidence: glide/src/msi/tests/attention_parity.rs "simd_attention_matches_scalar_on_windows_padding_and_tails"
  - breaker: a tail of fewer than 8 values, a padded key inside the window, or a fully padded query row gives a wrong or non-zero result, or the test passes on CI without running the AVX2 code.
- AC-007: The vectorized `exp` and `erf` have bounded error, and GeGLU gives the same numbers on every OS.
  - `exp`: relative error at most 3e-7 on [-87, 88]. It returns 0 below -88 and never NaN for finite input.
  - `erf`: absolute error at most 1e-6 on [-6, 6], and it is odd: erf(-x) = -erf(x).
  - GeGLU: the AVX2, portable and scalar kernels all use this one `erf` and stay within 1e-6 of an f64 reference. Libm `erff` and the Windows-only Abramowitz-Stegun fallback are removed (`layers.rs:276-285`).
  - evidence: glide/src/msi/tests/ops_simd_parity.rs "exp_and_erf_polynomials_stay_within_bounds_and_geglu_matches_f64"
  - breaker: a large negative score gives NaN or garbage instead of 0, erf flips sign, or Windows GeGLU differs from Mac.
- AC-008: `glide-cpu-bench compare --base A.json --new B.json --max-ratio SHAPE.STAGE=R` checks each ratio:
  - It may be given more than once. STAGE is one of gemm, attention, other or total.
  - It prints one line per ratio and exits 1 when any new/base median ratio is over R.
  - A missing file, an unknown shape or stage, or a bad number prints the usage line and exits 2.
  - evidence: glide/src/bin/glide_cpu_bench/compare.rs "compare_fails_when_a_ratio_is_over_and_rejects_bad_limits"
  - breaker: a slower run exits 0, or a typo in a limit is silently ignored.
- AC-009: `.github/workflows/x86-parity-and-bench.yml` stays manual-only. On `ubuntu-latest` and `windows-latest` it fails unless every step below passes:
  - the unit-test log holds `X86_OPS_KERNEL_TESTED=avx2_fma`;
  - parity runs with `--limit 0.001` on the SIMD ops and again with `LEKO_GLIDE_OPS=scalar`;
  - the bench runs in both modes in the same job;
  - `compare` passes `--max-ratio pages12.attention=0.40 --max-ratio pages12.total=0.85`;
  - the earlier `--max-ms short=1000` (Linux) and `short=1500` (Windows) gates are kept.
  - evidence: glide/tests/guardrails.rs "x86_workflow_gates_simd_ops_parity_and_ratios"
  - breaker: the workflow goes green while the runner used scalar ops, a ratio gate or a parity mode is missing on one OS, or the workflow starts on every push.
- AC-010: The JSON summaries of one green run on both systems are saved in `glide/tests/data/x86_speed_wave1a_ci_report.json`, next to Pass 1 run 47988037698. On each system they show:
  - ops `avx2_fma`, and 12 of 12 verdicts with largest difference <= 0.001 in both modes;
  - a pages12 attention ratio <= 0.40 and a total ratio <= 0.85 against the same job's scalar-ops run;
  - the gemm, attention and other split for all four shapes in both modes.
  - evidence: glide/src/msi/tests/recorded_speed_reports.rs "recorded_x86_wave1a_run_meets_parity_and_ratio_targets"
  - breaker: the contract closes on numbers never measured on x86 hardware, or with a gate missed on one system.
- AC-011: `glide/tests/data/speed_wave1a_mac_report.json` records three measurements, each on the same Mac with 8 alternating rounds:
  - Mac `--ep cpu`: the 1x264 attention stage with `portable` ops is at most 0.60 of the `LEKO_GLIDE_OPS=scalar` time, and the 12-page parity against the M4 reference is <= 0.001 with 12 of 12 verdicts.
  - Mac `--ep metal`: the median website_mode time for batched vs sequential over the 12 pages.
  - The default website mode is batched only if that ratio is <= 0.97 on Metal and on CPU. Otherwise sequential stays the default, and batching stays behind `LEKO_GLIDE_WEBSITE=batched`.
  - evidence: glide/src/msi/tests/recorded_speed_reports.rs "recorded_mac_wave1a_run_meets_speed_and_parity_targets"
  - breaker: the batched mode becomes the default without being faster, or the Mac CPU kernel is slower than scalar.

## Checklist coverage
- CLI-1: Wrong or missing arguments print a usage line and exit with a non-zero code -> criterion:AC-008
- CLI-2: Results go to stdout, errors go to stderr, and the exit code says which happened -> criterion:AC-008
- CLI-3: Running the command twice, or on empty input, is safe and says what it did -> out-of-scope: `compare` only reads two files and writes nothing; no command that writes files is added or changed

## Derived checklist
- D-1: Mac `--ep metal` forward math is untouched; only the order of website_mode calls changes -> criterion:AC-004
- D-2: No new crate and no build flag tied to one CPU -> criterion:AC-005
- D-3: All `unsafe` SIMD code sits behind the run-time feature check and `#[target_feature]`; the portable path has no `unsafe` -> criterion:AC-006
- D-4: Hot loops check slice lengths once up front (`assert!` + `chunks_exact`), so there are no bounds-check branches per key -> criterion:AC-006
- D-5: The scalar loops stay in the code and are still tested on x86 through `LEKO_GLIDE_OPS=scalar` -> criterion:AC-009
- D-6: No weights, tokenizer or packed model enter git; saved reports hold numbers only -> criterion:AC-010
- D-7: The live `glide-eval-cli` and `leko-daemon` request and reply formats do not change -> criterion:AC-003

## Edge cases
- A prompt shorter than the window (64 tokens), at its edge (129, 130), or longer (320, 558) -> AC-002
- A single-token prompt, or a fully padded query row in a batch -> AC-006
- Very large or very negative attention scores (exp overflow or underflow) -> AC-007
- An x86_64 CPU with AVX2 but no FMA, or one without either -> AC-005
- The two root prompts have different token lengths, so the shorter one is padded -> AC-004
- The scorer fails in the second round of a batched page check -> AC-003
- A CI runner with a different CPU model than the last run (seen: Xeon, EPYC 7763, EPYC 9V74) -> AC-009
- Fat LTO takes too long or uses too much memory to build on this Mac -> AC-001

## Out of scope
- W1.5 Metal Pass 3 (double-buffered GEMM, fused epilogues, simdgroup attention): contract `glide-speed-wave1b`.
- Any `core::arch::asm!`. The 6x16 microkernel has 0 spills (15 of 16 YMM in use), so the Tier-3 precondition is not met.
- Vectorized LayerNorm and RoPE. The whole "other" stage, which includes GeGLU, norms, RoPE and readout, is 3.2-6.0% of x86 time.
- Batching custom rules in the daemon (W2.3), removing the node subprocess (W2.1), and int8/int4 packs (Wave 3).
- A new Metal window test. The Metal kernel already clamps the window, and wave1b rewrites that kernel.

## Decisions
- Split Wave 1 into wave1a (CPU and shared) and wave1b (Metal) | they are proven on different hardware with different tools, and W1.5's payoff rests on Metal GEMM (81-86% of GPU time) | REVERSIBLE
- W1.2 becomes a regression test only | both CPU and Metal already skip keys outside the window, so its savings are already in place | REVERSIBLE
- aarch64 uses 8-lane safe Rust that LLVM turns into NEON, not NEON intrinsics | NEON is always present on aarch64, and safe Rust (Tier 1) comes before intrinsics (Tier 2) | REVERSIBLE
- One shared `erf` polynomial for GeGLU on every OS | the same numbers on Mac, Linux and Windows, and the Windows-only fallback goes away | REVERSIBLE
- Speed gates are same-runner ratios, kept beside the earlier absolute limits | CI runner CPUs change between runs, so comparing across runs is noisy | REVERSIBLE
- Batched website_mode and the release profile become defaults only when measured faster | the estimated gains are small (0-10% for batching, 0-5% for the profile), so a measurement decides | REVERSIBLE
- The CI budget is 3 manual runs | the same budget as glide-x86-avx2-gemm | REVERSIBLE
