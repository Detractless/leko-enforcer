# Contract: glide-x86-avx2-gemm

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part must hold real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
On any x86_64 CPU with AVX2, FMA and F16C, `leko-glide --ep cpu` runs its matrix products through a pure-Rust (`std::arch::x86_64`, no new crate) cache-blocked GEMM with a 6x16 microkernel, picked at run time, so one portable binary is at least 8 times faster in GEMM than the recorded scalar baseline and still gives the same 12 verdicts as the Mac. Every other CPU keeps the scalar loop, and macOS keeps Accelerate.

## Domains
Domains: cli

## Acceptance criteria
- AC-001: The GEMM kernel is chosen once at run time: `avx2_fma_f16c` on x86_64 only when `is_x86_feature_detected!` reports all of `avx2`, `fma` and `f16c`; `scalar` on any other non-macOS CPU or when `LEKO_GLIDE_GEMM=scalar` is set; `accelerate` on macOS as today. The chosen name is what `glide-cpu-bench` prints as `cpu.gemm`, and the build uses no `-C target-cpu` flag.
  - evidence: glide/src/msi/tests/blocked_gemm_parity.rs "gemm_kernel_choice_follows_cpu_features_and_the_scalar_switch"
  - breaker: the AVX2 code runs on a CPU without FMA or F16C and crashes with an illegal instruction, the scalar switch is ignored, the Mac path changes, or the report says `scalar` while the fast kernel ran.
- AC-002: The cache-blocked driver (MC x KC and KC x NC panels, zero-padded tails) gives the same result as the scalar reference for any M, N, K when run with a plain-Rust 6x16 microkernel, so the packing and blocking code is tested on every OS including this Mac. Shapes: 1x1x1, 5x17x33, 6x16x256, 7x33x129, 113x768x768, 264x2304x768, 264x768x2304 and a zero-size case; inputs in -1..1; largest absolute error under 1e-4; guard values placed around the output stay untouched.
  - evidence: glide/src/msi/tests/blocked_gemm_parity.rs "blocked_gemm_with_the_plain_microkernel_matches_scalar_on_edge_shapes"
  - breaker: a tail row, tail column or a K that is not a multiple of KC is dropped, doubled or written outside the output.
- AC-003: The AVX2 + FMA + F16C 6x16 microkernel (12 YMM sums, 2 YMM for the B values, broadcasts of A, no spills) matches the scalar reference on the same shapes with largest absolute error under 1e-4, with inputs that are not 32-byte aligned and with guard values around the output untouched. On x86_64 the test fails, and does not skip, when the three CPU features are present but the fast kernel was not used; it prints `X86_GEMM_KERNEL_TESTED=avx2_fma_f16c` when it really ran.
  - evidence: glide/src/msi/tests/blocked_gemm_parity.rs "avx2_microkernel_matches_scalar_on_edge_and_real_shapes"
  - breaker: the kernel reads or writes past a panel, mixes up row and column order, needs aligned memory, or the test passes on the runner without ever running the AVX2 code.
- AC-004: Packing turns the FP16 weights into NR=16 `f32` micro-panels once per panel with `_mm256_cvtph_ps`, and every packed value is equal to the bit to the `half` crate conversion, including zero, subnormal, infinite and largest values and row counts that are not multiples of 8 or 16; padding is zero.
  - evidence: glide/src/msi/tests/blocked_gemm_parity.rs "f16c_panel_packing_matches_software_conversion_bit_for_bit"
  - breaker: a tail of fewer than 8 values is read past the end of the weights, converted wrong, or left holding old scratch data.
- AC-005: Work is split with `rayon` over outer blocks; each thread owns a scratch area whose size depends only on the block constants and not on M, N or K, and the output is the same to the bit at 1, 2 and 4 threads.
  - evidence: glide/src/msi/tests/blocked_gemm_parity.rs "blocked_gemm_gives_the_same_bits_at_1_2_and_4_threads_with_bounded_scratch"
  - breaker: two threads write the same output cell, scratch grows with the prompt length, or the result depends on how many threads ran.
- AC-006: `glide-cpu-bench parity --limit X` uses X as the largest allowed score difference (default stays 0.02) and `glide-cpu-bench bench --max-ms SHAPE=MS` (may be given more than once) exits 1 when that shape's median is over MS, after printing the normal lines; a bad or unknown value prints the usage line and exits 2.
  - evidence: glide/tests/cli_runner.rs "cpu_bench_limit_flags_fail_the_run_when_a_score_or_a_time_is_over"
  - breaker: a run that is too slow or too far from the reference still exits 0, or a typo in a limit is silently ignored.
- AC-007: `.github/workflows/x86-parity-and-bench.yml` stays manual-only and, on `ubuntu-latest` and `windows-latest`, fails unless the unit-test log holds `X86_GEMM_KERNEL_TESTED=avx2_fma_f16c`, runs parity with `--limit 0.001` on the fast kernel and once more with `LEKO_GLIDE_GEMM=scalar`, and runs the all-vCPU bench with `--max-ms short=1000` on Linux and `--max-ms short=1500` on Windows.
  - evidence: glide/tests/guardrails.rs "x86_workflow_gates_avx2_parity_and_speed"
  - breaker: the workflow goes green while the runner used the scalar loop, the speed limit is missing on one OS, or the workflow starts on every push.
- AC-008: The JSON summaries of one green GitHub run on both systems are saved in `glide/tests/data/x86_avx2_gemm_ci_report.json` next to the scalar baseline of run 47959201994, and they show on each system: kernel `avx2_fma_f16c`, 12 of 12 verdicts, largest difference 0.001 or less against the Mac M4 reference, 1x113 median under 1,000 ms on Linux and under 1,500 ms on Windows at 4 vCPUs, GEMM stage time on 1x113 at least 8 times lower than the baseline (5,426 ms Linux, 10,162 ms Windows), and the new GEMM, attention and other split for all four shapes.
  - evidence: glide/tests/guardrails.rs "recorded_x86_run_meets_the_parity_and_speed_targets"
  - breaker: the contract is closed with numbers that were never measured on real x86 hardware, or with a target missed on one system.

## Checklist coverage
- CLI-1: Wrong or missing arguments print a usage line and exit with a non-zero code -> criterion:AC-006
- CLI-2: Results go to stdout, errors go to stderr, and the exit code says which happened -> criterion:AC-006
- CLI-3: Running the command twice, or on empty input, is safe and says what it did -> out-of-scope: no command that writes files is added or changed; `manifest` is untouched

## Derived checklist
- D-1: The Mac `--ep cpu` scores do not change by one bit (Accelerate path untouched) -> criterion:AC-001
- D-2: No new crate and no build flag tied to one CPU -> criterion:AC-001
- D-3: All `unsafe` SIMD code sits behind the run-time feature check and `#[target_feature]` -> criterion:AC-003
- D-4: Raw pointers are used only on packed scratch panels whose sizes are checked first; the weights and activations are read through checked slices -> criterion:AC-004
- D-5: The scalar loop stays in the code and is still tested on x86 -> criterion:AC-007
- D-6: No weights, tokenizer or packed model enter git; the saved CI report holds numbers only -> criterion:AC-008
- D-7: The live `glide-eval-cli` and `leko-daemon` request and reply formats do not change -> criterion:AC-001

## Edge cases
- M below 6, N below 16, K below KC, or any of them 0 -> AC-002
- N or K not a multiple of 8 or 16, so the last FP16 load would run past the weights -> AC-004
- An x86_64 CPU with AVX2 but no FMA or no F16C, or an older CPU with none of them -> AC-001
- Linux or Windows on ARM -> AC-001
- Input slices that are not 32-byte aligned -> AC-003
- A thread pool of 1 thread, or more threads than outer blocks -> AC-005
- An infinite or not-a-number value in the weights or the input: zero padding must not leak into real output cells -> AC-002
- FMA rounds differently from the scalar loop, so scores move a little -> AC-007
- The runner lands on a different CPU model than the baseline run did -> AC-008
- A bench cut short by the time limit while a `--max-ms` limit is set -> AC-006
- Packing B takes a visible share of the time on short prompts -> out-of-scope: it is measured in the new stage split and tuned in Pass 2 if it matters

## Out of scope
- `W8A8` INT8, AVX-512, AVX-VNNI and any AVX-512 FP16 kernel: Pass 2.
- Changing GELU on Windows to the real `erff`: Pass 2.
- Making attention, norms, RoPE or GeGLU faster; only their share is reported.
- Keeping converted `f32` weights between calls (a pre-packed weight cache), and any NEON kernel for ARM Linux or Windows.
- The Metal path and the Accelerate path on macOS.
- Editing `tools/glide-export/pack_weights.py`, `glide/tests/metal_parity.rs`, the existing tests, LaunchAgent plists, or adding any Python file.

## Decisions
- New code goes in `glide/src/msi/gemm_blocked/` (`mod.rs` for kernel choice and the block loops, `panel_packing.rs`, `avx2_microkernel.rs`, `plain_microkernel.rs`), tests in the existing `glide/src/msi/tests/` folder | `layers.rs` is at 296 lines and `glide/tests` already holds 8 code files | REVERSIBLE
- The block loops take the microkernel as a function, with a plain-Rust 6x16 one beside the AVX2 one | this Mac cannot run x86 code, so packing and blocking need a path that is tested locally | REVERSIBLE
- Tails are handled by zero-padded panels and a 6x16 scratch tile that is copied into the output | the hot loop never needs a bounds branch and never touches memory outside the output | REVERSIBLE
- Start with KC=256, MC=72, NC=1024 and tune on the first runs | L1 and L2 sizes of the two runner CPUs differ; the numbers are a starting guess | REVERSIBLE
- `LEKO_GLIDE_GEMM=scalar` forces the old loop | CI can keep testing the fallback on CPUs that have AVX2, and a bad kernel can be switched off without a new build | REVERSIBLE
- The speed gate is the 1x113 wall limit (1,000 ms Linux, 1,500 ms Windows) plus 8 times on the GEMM stage, not 8 times on the whole run | attention and other take 148 ms on Linux and do not get faster here, so 8 times on the whole run would need 698 ms and would clash with the 1,000 ms target | REVERSIBLE
- Only the all-vCPU bench has a limit; the 2-core numbers are reported | shared runners are noisy and the user's targets are written for 2 cores / 4 vCPUs together | REVERSIBLE
- The contract is closed only after a green GitHub run on the pushed feature branch, and its report is saved in the repo | the AVX2 kernel cannot be proven on this Mac | REVERSIBLE
