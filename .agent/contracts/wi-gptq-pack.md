# Contract: wi-gptq-pack

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
Implement deterministic pure-Rust `Wi`-only batched GPTQ (`K=1024, N=5248, B=128, damp=0.01`) in `glide/src/msi/q8_cpu/` behind an optional `--wi-gptq` flag in `glide-cpu-bench pack-q8`, producing one staged self-contained v3 `.glidem-q8` candidate verified on Metal and full CPU W8A8 with real SHA-256 checks.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: `pack-q8` without `--wi-gptq` reproduces the deployed RTN v3 `.glidem-q8` payload and SHA-256 bit-for-bit.
  - evidence: glide/src/msi/q8_cpu/wi_gptq/tests.rs "rtn_default_path_untouched"
  - breaker: any byte or SHA-256 difference in default RTN `.glidem-q8` output when `--wi-gptq` is omitted.
- AC-002: Captures 28-layer smoothed `Wi` GEMM-input Grams (`11,779` rows/layer across 48 calibration fixtures, hooked after folded `mlp_norm = gamma / s_in`, 56.1 MiB packed upper-triangle) and solves `Wi` (`B=128, damp=0.01`) in Rust emitting exact `q8_pack.rs` `colsums`, matching `4a9c27c` on Metal (`0/705` eval score diffs, `0/134` safety diffs).
  - evidence: glide/src/msi/q8_cpu/wi_gptq/tests.rs "wi_gptq_packed_colsums_match_codes"
  - breaker: hooking unsmoothed activations, wrong `colsums`, or any Metal score drift vs `4a9c27c`.
- AC-003: Writes the staged v3 `.glidem-q8` and staged manifest outside `/Users/calibro/Library/Application Support/Leko/models/` and passes `glide-eval-cli` without `--no-sha` (`model_store.rs` SHA-256, header, and size checks).
  - evidence: glide/src/bin/glide_cpu_bench/pack_q8.rs:92
  - breaker: requiring `--no-sha` or writing inside `/Users/calibro/Library/Application Support/Leko/models/`.
- AC-004: Passes full `--ep metal` and full `--ep cpu` W8A8 evaluation (real SHA check enabled) on all 104 corrected eval requests and 68 safety requests with `0` verdict/policy/crossing changes vs FP16, Metal Independent `mean at most 0.000640`, `max at most 0.014`, `outliers over 0.010 at most 2`, and records full CPU W8A8 mean/max/verdict comparison vs FP16 and Metal.
  - evidence: glide/src/msi/q8_cpu/wi_gptq/mod.rs:1
  - breaker: any verdict/policy/crossing change on Metal or CPU, or Metal Independent `max > 0.014`.
- AC-005: Measures cold end-to-end Rust conversion wall time and peak RSS after checking `df -h`, keeping total new disk `<= 550 MiB` (only the single ~467.3 MiB staged `.glidem-q8` plus compact evidence, with zero leftover transient `.bin` dumps or model clones).
  - evidence: glide/src/msi/q8_cpu/q8_pack.rs:212
  - breaker: net new disk exceeding 550 MiB or leaving uncleaned Gram dumps or model clones.
- AC-006: `cargo test` passes >=3 edge-case unit tests covering non-multiple-`B` tail clamping (`i2 = min(i1 + B, K)`), zero/rank-deficient Gram diagonal damping fallback with zero `NaN`/`Inf` and valid `colsums`, and invalid Gram header/layer/`K != 1024` rejection.
  - evidence: glide/src/msi/q8_cpu/wi_gptq/tests.rs "wi_gptq_tail_clamping_non_multiple_b"
  - breaker: missing tail clamping, `NaN`/`Inf` on zero/singular diagonal, or accepting malformed Gram buffers.

## Checklist coverage
- CLI-1 -> criterion:AC-003
- CLI-2 -> criterion:AC-003
- CLI-3 -> criterion:AC-001
- DATA-1 -> criterion:AC-002
- DATA-2 -> criterion:AC-006
- DATA-3 -> criterion:AC-005

## Edge cases
- Non-multiple-`B` matrix width (`K=192, B=128`) tail clamping via `i2 = min(i1 + B, K)` -> AC-006
- Zero or rank-deficient Gram diagonal triggers damping fallback with zero `NaN`/`Inf` and exact `colsums` -> AC-006
- Invalid Gram header magic, wrong layer count, or `K != 1024` is rejected with an explicit error -> AC-006
- Missing `--calib` file or calibration fixture yielding 0 rows fails cleanly and removes the temp output file -> AC-005
- Attempting to write output inside `/Users/calibro/Library/Application Support/Leko/models/` is refused -> AC-003
- `Wqkv`/`Wo`/`MlpWo` GPTQ, Swift sidecars, live model overwrite, threshold edits -> out-of-scope: explicitly excluded from this contract.

## Out of scope
- GPTQ for `Wqkv`, `Wo`, or `MlpWo` (they remain deployed RTN).
- Swift sidecars or non-Rust solver binaries in `leko-enforcer`.
- Modifying `/Users/calibro/Library/Application Support/Leko/models/` or LaunchAgents.
- Editing decision thresholds or policy tree logic.

## Decisions
- Subfolder `glide/src/msi/q8_cpu/wi_gptq/` with 3 files (`mod.rs`, `solver.rs`, `tests.rs`) | `q8_cpu/` already has 8 non-test files, so a subfolder keeps folder hygiene compliant | REVERSIBLE
- Capture smoothed `Wi` Grams in-process on the staged RTN v3 `.glidem-q8` via `calib_observer` (`mat == 2` after folded `mlp_norm`) | Guarantees exact smoothed inputs matching `4a9c27c` with zero transient Gram files on disk | REVERSIBLE
- Optional macOS Accelerate `cblas_ssyrk`/`cblas_sgemm`/`spotrf_`/`spotri_` with portable pure-Rust fallback | Matches `4a9c27c` speed and numerical precision on Apple Silicon while keeping non-macOS builds portable | REVERSIBLE
- Keep default `pack-q8` path completely untouched when `--wi-gptq` is absent | Guarantees bit-identical RTN output (`AC-001`) | REVERSIBLE
