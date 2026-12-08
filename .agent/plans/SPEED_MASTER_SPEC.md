# Leko & GLiDE-0.4B Master Speed Specification (Mac, Linux, Windows, & Low-End PCs)

Self-contained multi-wave engineering specification and status ledger for `leko-enforcer`.
Every speed contract MUST read this file before drafting and update `[ ]` -> `[x]` with measured numbers + CI run IDs when merged.

## 1. Recorded Ground-Truth Baselines (Do Not Guess — Compare Against These)

### A. Model & Architecture Constants (`fastino/GLiDE-0.4B`, rev `6bda7ab9...`)
- Backbone: 28-layer ModernBERT-large bidirectional encoder (`hidden_size = 1024`, `num_attention_heads = 16`, `head_dim = 64`, GeGLU MLP, RoPE) + `255`-way decision readout (`~0.40B` params total).
- Attention pattern: **10 global full-attention layers** + **18 local sliding-window layers** (verify exact layer indices & window radius `w` from `config.json` / `packed_weights.rs`).
- Packed weights today: `.glidem` (`16 KiB`-aligned little-endian FP16, `~686 MB` on disk, zero-copy `mmap`).

### B. Measured Engine Latency Baselines (Warm Median ms)
| Platform & Path | Short (`1x113`) | Long (`1x264`) | Batch-8 (`1,512` tok) | 12 Regression Pages (`4,944` tok) | Source |
|---|---:|---:|---:|---:|---|
| Mac M4 GPU (`--ep metal`, Pass 2) | `45.05 ms` (`~48 ms` busy) | `108.85 ms` (`~120 ms` busy) | `546.40 ms` (`~611 ms` busy) | `website_mode`: `311-459 ms` med | `glide-pass2` & `fbgv` |
| Mac M4 CPU (`--ep cpu`, Accelerate, 4 thr) | `143-146 ms` | `339-377 ms` | `1,623-1,680 ms` | `9,150 ms` | CI ref & `glide-pass2` |
| Linux x86 Scalar Baseline (4 vCPU Xeon) | `5,576 ms` (GEMM `5,426`) | `13,123 ms` | `75,221 ms` | `253,714 ms` | CI run `47959201994` |
| Windows x86 Scalar Baseline (4 vCPU EPYC 7763) | `10,343 ms` (GEMM `10,162`) | `24,149 ms` | `136,924 ms` | `456,872 ms` | CI run `47959201994` |
| Linux x86 Pass 1 `AVX2+FMA+F16C` (4 vCPU EPYC 9V74) | `574 ms` (GEMM `419`, 2-core `660`) | `1,498 ms` | `8,150 ms` | `31,894 ms` (Attn `12,900` = `40.4%`!) | CI run `47988037698` |
| Windows x86 Pass 1 `AVX2+FMA+F16C` (4 vCPU EPYC 9V74) | `543 ms` (GEMM `399`, 2-core `785`) | `1,398 ms` | `7,609 ms` | `30,227 ms` | CI run `47988037698` |

### C. Live Daemon End-to-End & Footprint Baselines (`facts-blob-glide-verdict`)
- Live 1-step path (`node extract_page_facts` + `website_mode` + 1 custom rule on Metal): warm median `643 ms`, p95 `867 ms` (`website_mode` alone: `311 ms` med / `641 ms` p95; 1 custom rule: `153 ms` med / `244 ms` p95; `node` spawn accounts for the remaining `~150-180 ms` on M4 and `400-900 ms` on low-end Windows PCs).
- Memory: `leko-daemon` idle `5.7 MB` on Mac (`2.78 MB` on Linux, limit `< 20 MB`); `glide-eval-cli` peak RSS `43.8 MB` on Mac; `0` Python / `0` `llama-server` processes.
- Accuracy reference: `12/12` on `glide/tests/data/facts_blob_regression_pages.json` (M4 full-precision CPU reference in `facts_blob_m4_cpu_reference.json`; Linux/Windows AVX2 max diff `7.5e-7`); `dev_45_en` (`45` pages): `43/45` (`0` missed `BLOCK`s) with `link4` per-area wording, `41/45` (`42/45` with `website_mode`) under general `g1` wording at `DEFAULT_CUSTOM_RULE_THRESHOLD = 0.70`.

## 2. Codebase Map & `/contract` Hygiene Constraints (Check Before Every Wave)
1. **Folder & File Caps (`/contract` Placement Rules R1-R5):**
   - `<= 8` non-test code files per directory; `<= 350` lines per file; lowercase `kebab-case` / `snake_case` matching crate style.
   - **Banned R2 catch-all names:** `utils`, `util`, `helpers`, `helper`, `misc`, `common`, `stuff`, `temp`, `tmp`, `new`, `final`, `old`, `copy`, `v2`, `v3`, `lib2`, `general`, `other`, `things`, `shared`, `manager`.
   - **Watch tight files:**
     - `glide/tests/` ALREADY has **8 test files** -> add new integration tests inside existing test files (`benchmark_smoke.rs`, `metal_parity.rs`, `headless_unit.rs`, `cli_runner.rs`, `guardrails.rs`, `lifecycle.rs`) or unit tests under `glide/src/msi/tests/`.
     - `glide/src/website_verdict.rs` is `~341` lines (13 lines under the `350`-line cap!) -> split cleanly into a submodule if adding logic.
     - `glide/src/msi/layers.rs` is `~296` lines -> put new SIMD attention/norm kernels in a dedicated `glide/src/msi/` submodule (e.g., `attn_simd/` or `ops_simd/`).
2. **Live Binary Symlink Protection & Disk Floor:**
   - All 5 `~/bin/*` binaries (`leko-daemon`, `glide-eval-cli`, `leko`, `leko-pill`, `leko-voice`) symlink directly into shared `target/release/`. Always back up live `target/release` binaries before branch builds/tests and restore them afterward until the user approves merging into `main`.
   - Keep free Mac SSD `>= 5 GB` at all times (delete `target/debug` if an accidental non-release command creates it; always pass `--release`).

## 3. Non-Negotiable Architecture, Accuracy, & Assembly Rules (NEVER Violate)
1. **Keep Every Quiz Question 100% Separate (NO Merged Multi-Way Gatekeeper):**
   - **Why banned:** A single `GLiDE` `choice` call applies ONE softmax ($\sum_k p_k = 1.0$) over its options. Combining separate questions (e.g., *Streaming?*, *NSFW?*, *Custom Rule A?*, *Custom Rule B?*) into one option list makes independent violations compete for probability mass (e.g., `nutaku.net` is BOTH NSFW and Online Games -> splitting `0.46 + 0.46` drops both below `0.70`!) and destroys the binary `Yes`/`No` contrast (`g1`) that lifted accuracy from `29/45 -> 41-43/45`.
   - **Approved alternative (`BatchChoice`):** Keep every question's exact prompt string, option descriptions, and threshold 100% unchanged, and pass independent questions together as a batch (`B = 2..8`) into one forward pass so weights are read once from RAM/VRAM while producing **mathematically identical** per-question probabilities (within `<= 1e-5` padding tolerance).
2. **Physics-Rejected Traps (Do Not Propose or Build):**
   - **No cross-question KV-caching on `GLiDE-0.4B`:** Bidirectional encoder — its 10 global layers allow `[CLS]` and `state` tokens to attend forward into the question and option tokens at the end of the prompt.
   - **No splitting a single forward pass across Mac CPU + Metal GPU simultaneously:** Shared `120 GB/s` Unified Memory bus + synchronization barriers make single-request latency slower.
   - **No un-grouped 4-bit quantization:** Any `W4` format MUST use `group_size = 32` scales (keeping embeddings, norms, and the `255`-way readout head in FP16/FP32) and pass parity gates.
3. **3-Tier Rust-to-Assembly Superoptimization Discipline:**
   - **Tier 1 (Safe-Rust Exhaustion FIRST):** `lto`, `codegen-units = 1`, zero heap allocations in hot loops, contiguous slices, upfront length `assert!`s + `chunks_exact` to eliminate `panic_bounds_check` branches.
   - **Tier 2 (`core::arch` Runtime-Dispatched SIMD Intrinsics SECOND):** Break past the Scalar Ceiling (`addss`/`mulss` -> `vfmadd231ps` / `vpdpbusd` / `vpmaddubsw` / ARM NEON) with L1/L2 cache blocking (`gemm_blocked`) and portable runtime feature checks (`is_x86_feature_detected!`, NO `-C target-cpu=native` in portable builds).
   - **Tier 3 (Surgical `core::arch::asm!` THIRD — Only When Proven by Roofline + Spill/Port Audit):**
     - Never dump or edit full-program `.s` files.
     - Apply `core::arch::asm!` ONLY inside an isolated `<= 150`-line microkernel file after inspecting emitted assembly (`rustc --emit=asm` / `cargo asm` / `llvm-mca`) proves L1-resident compute with real stack spills (`[rsp+...]` / `[rbp-...]`) or execution-port stalls, AND current Tier-2 throughput is `< 80%` of single-core Roofline peak.
     - **CRITICAL Windows x86-64 ABI Trap:** On Linux System V ABI, `xmm0..xmm15`/`ymm0..ymm15` are caller-saved scratch; on **Windows x86-64 ABI, `xmm6..xmm15` are CALLEE-SAVED (non-volatile)**! Raw assembly touching `ymm6..ymm15` without declaring explicit `out("ymm6") _, ..., out("ymm15") _` operands to `rustc` passes Linux CI and **silently corrupts the Rust caller on Windows**. Every `asm!` kernel MUST declare all clobbered vector/GPR registers via `rustc` `asm!` operands AND pass a dedicated Windows+Linux **ABI Register-Poisoning Canary Test** + `10,000+` randomized shape equivalence tests against `plain_microkernel.rs`.
4. **Strict Input/Output Invariance (NEVER trim, deduplicate, or alter `Facts Blob` inputs or model outputs to chase speed):**
   - Every speed change must keep the exact `Facts Blob` text the model sees (format, field order, content, and the existing cap) and the exact prompts, options, thresholds, and output probabilities/verdicts. No heuristic boilerplate trimming, line dedupe, token dropping, or output rounding to cut FLOPs.
   - Speed comes only from doing the same math faster (kernels, batching, caching an identical result for identical inputs and rules), proven by parity gates against the unchanged path.

---

## 4. Detailed 4-Wave Engineering Roadmap

### WAVE 1 — Engine Speed Omnibus (`glide-speed-wave1`, or `wave1a` CPU/Shared + `wave1b` Mac Metal)

- [x] **W1.1 Tier-1 Safe-Rust Release Profile & Pass-1 Assembly Spill Audit:**
  - **Where:** Root `Cargo.toml` (`[profile.release]`), `glide/src/msi/layers.rs`, `glide/src/msi/gemm_blocked/avx2_microkernel.rs`.
  - **What:**
    1. Audit `[profile.release]`: test `lto = "thin"` (and evaluate `"fat"` compile-time/RAM trade-off) + `codegen-units = 1` + `opt-level = 3`.
    2. Strip hidden `panic_bounds_check` jumps inside hot loops in `layers.rs` / `gemm_blocked` via upfront `assert!`s and `chunks_exact` / `chunks_exact_mut`.
    3. Emit x86_64 assembly locally (`cargo rustc -p leko-glide --release --offline --target x86_64-apple-darwin -- --emit=asm`) for `avx2_microkernel.rs` and verify whether the inner `K`-loop has `0` stack spills (`(%rsp)` / `(%rbp)`) across its 12 `YMM` accumulators + 2 `B` `YMM` loads + `A` broadcasts (fix register lifetime/clobber ordering in Tier-2 Rust if any spill exists).
  - **Done (`glide-speed-wave1a`, Apple M4, 8-round release A/B, warm median ms, main / cargo defaults / thin / fat):**
    - CPU `1x113`: `181.693 / 164.526 / 161.294 / 165.891`; CPU `1x264`: `393.726 / 333.037 / 325.989 / 324.574`.
    - Metal `1x113`: `66.074 / 65.471 / 66.082 / 65.031`; Metal `1x264`: `171.319 / 170.759 / 167.317 / 171.944`.
    - Mean ratio vs cargo defaults: thin `0.9871`, fat `0.9958`; build time `24 s / 30 s / 39 s`. **Adopted `lto = "thin"` + `codegen-units = 1`** (recorded in `glide/tests/data/speed_wave1a_mac_report.json`, AC-001).
    - Spill audit: **`0` stack spills in `tile_6x16`** (15 of 16 `YMM` registers live), so no Tier-2 register fix was needed.

- [x] **W1.2 Strict Local Sliding-Window Key Skip (`w = 128`) on CPU & Metal:**
  - **Where:** `glide/src/msi/layers.rs` (`182-268`), `glide/src/msi/engine.rs`, `glide/src/msi/metal/shaders.metal`.
  - **What:** On ModernBERT's 18 local-attention layers, verify exact window bounds `(j_start, j_end)` against the existing mask logic (`|i - j| <= half_w`, checking asymmetric/symmetric convention in `config.json` / `packed_weights.rs` so it matches 100%). Clamp the inner key loop `j` directly to `j_start..j_end` for $QK^T$, softmax max/sum, and $PV$ instead of computing full `0..seq_len` dot products and masking to `-inf` afterward.
  - **Payoff & Gate:** `~3x-5x` fewer local-attention FLOPs on long `Facts Blob` inputs (`264-512` tokens) across Mac Metal, Mac CPU, Linux, and Windows. Must prove `max_abs_diff <= 1e-6` against full-loop masked attention on prompts both shorter (`64` tok) and longer (`300+` tok) than `w = 128`.
  - **Done (`glide-speed-wave1a`):** Probe showed **both CPU and Metal already clamp the key loop to `|i - j| <= 64`** (half of `w = 128`), so no kernel change was needed; AC-002 locks it with `local_window_attention_matches_full_masked_reference` (`glide/src/msi/tests/attention_parity.rs`).

- [x] **W1.3 Separate-Question `BatchChoice` in `website_mode` (`website_verdict.rs`):**
  - **Where:** `glide/src/website_verdict.rs` (extract tree helper submodule if needed to stay under `350` lines), `glide/src/msi/engine.rs`.
  - **What:** Keep every streaming and nsfw tree prompt and `0.50` cut 100% separate and unchanged, but evaluate independent Tier-1 root checks together in a single `BatchChoice` call (`B = 2`), then evaluate only triggered Tier-2 follow-up checks (batched if both roots triggered). Ensure `engine.rs` length-bucketing (`13-44`) groups them in one forward pass rather than splitting buckets unnecessarily. Preserve exact category precedence and `AC-004` (`custom_rules` run ONLY when `website_mode` returns `ALLOW`).
  - **Payoff & Gate:** Cuts live `website_mode` page-check latency `~1.6x-2.0x` on Mac Metal and x86 CPU; exact verdict/category parity + probability diff `<= 1e-4` vs. sequential tree evaluation.
  - **Done (`glide-speed-wave1a`, Apple M4, 12 regression pages, 8 sweeps, median ms):** Metal sequential `5863.223` vs batched `5777.648` (`0.9854`); CPU `13100.526` vs `12263.041` (`0.9361`); `12/12` verdicts match on both. The default stays sequential (gain under the `1.6x` target).
  - **Zero-regression `gemm_simd.metal` edge-tile fix (approved D-1 exception):** edge tiles now start their sums from the bias/residual exactly like full tiles (each lane loads its two elements straight into registers: no scratch, no barrier), so a row's result no longer depends on where batching places it. Batched vs sequential Metal: `3.453e-4 -> 0.000e0`; CPU `4.523e-7`; `metal_parity` `6/6`. Interleaved 8-round A/B vs live build: short `48.57 -> 49.09 ms` (`1.011x`), long `119.0 -> 119.6 ms` (`1.005x`), batch-8 `607.56 -> 594.26 ms` (`0.978x`); Metal warm short test `44.65 ms` (`< 60`). A first version with a threadgroup scratch and barriers was `1.5x` slower on every shape and was rejected.

- [x] **W1.4 Vectorized CPU Attention, Online Softmax, LayerNorm, RoPE, & Unified GeGLU (`AVX2+FMA` + ARM `NEON`):**
  - **Where:** New submodule `glide/src/msi/ops_simd/` (`mod.rs`, `attn_avx2.rs`, `norms_geglu_avx2.rs`, optional `neon.rs`) called from `glide/src/msi/layers.rs`.
  - **Why:** In CI run `47988037698`, Attention alone took `12.9 s` of `31.9 s` (`40.4%`) on 12 pages because everything outside GEMM is still scalar (`addss`/`mulss`).
  - **Exact Kernel Design:**
    1. **`QK^T` & `PV` (`head_dim = 64`):** `64` `f32`s fit cleanly into **8 `YMM` registers (`8 x 8 f32`)** on AVX2 (or **16 `float32x4_t` registers** on ARM NEON) with zero spills! Pin query `q_i` in 8 `YMM`s, unroll 4 keys `j..j+4` across `j_start..j_end` with `_mm256_fmadd_ps`. Use online softmax (running max `m_i`, running sum `l_i`, rescaled 8-`YMM` output accumulator `o0..o7` per FlashAttention-2 CPU algorithm) OR vectorized `exp_ps` over `j_start..j_end` scratch so no `S x S` matrix is allocated.
    2. **Fast Vectorized `exp_ps`:** Range-reduced polynomial `exp(x) = 2^n * poly(r)` in AVX2+FMA (clamped for `x < -88.0`, `< 2 ULP` error).
    3. **Vectorized LayerNorm, RoPE, & Unified GeGLU:** Vectorize mean/variance reductions in LayerNorm, rotary pairs in RoPE, and GeGLU (`gate * gelu(up)`) using a shared high-accuracy vectorized `erf`/`tanh` minimax polynomial (`< 1e-6` error) across Linux, Windows, and Mac — which also eliminates Windows scalar `erff` discrepancy (`B4`).
    4. **Dispatch & Fallback:** Runtime `is_x86_feature_detected!("avx2")` + `"fma"` on `x86_64` (`aarch64` NEON on Mac CPU); `LEKO_GLIDE_OPS=scalar` env switch forces old scalar loops for CI A/B parity testing.
  - **Payoff & Gate:** Cuts non-GEMM CPU time `4x-8x` (pushing 12-page x86 time from `~31 s` down toward `~16-19 s` before `W8A8`, and `1x113` from `543-574 ms` toward `~380-430 ms`); layer parity `< 1e-4`, 12-page M4 reference parity `<= 0.001` (`12/12` verdicts) on both Linux and Windows CI.
  - **Done (`glide-speed-wave1a`, x86 CI run `48139808812`, 4 threads, total / attention median ms, SIMD vs scalar in the same job):**
    - Linux (EPYC 7763): short `518.21 / 26.757` vs `618.533 / 117.875`; long `1240.157 / 139.386` vs `1632.502 / 520.137`; batch-8 `6983.939 / 648.183` vs `8907.769 / 2597.944`; 12 pages `25204.281 / 4539.87` vs `35229.586 / 14368.577` (**attention `0.316x`, total `0.715x`**); parity SIMD `1.18e-6`, scalar `7.58e-7`.
    - Windows (EPYC 9V45): short `376.564 / 17.5` vs `419.358 / 63.983`; long `892.394 / 67.138` vs `1052.377 / 250.247`; batch-8 `4971.561 / 361.865` vs `5692.389 / 1239.738`; 12 pages `17293.992 / 1862.047` vs `21397.548 / 6519.102` (**attention `0.286x`, total `0.808x`**); parity SIMD `1.09e-6`, scalar `1.05e-6`.
    - Pass 1 before (run `47988037698`): Linux 12 pages `31893.656 / 12900.708`, short `574.116 / 120.223`; Windows 12 pages `30226.453 / 12596.213`, short `542.671 / 116.985`.
    - Mac M4 CPU (10 threads, 8 rounds x 3 runs, scalar vs portable): short `176.209 / 40.463` vs `153.452 / 19.67`; long `380.938 / 139.674` vs `299.976 / 58.03` (attention `0.4155x`); batch-8 `1707.282 / 552.571` vs `1346.476 / 237.904`; 12 pages `7565.28 / 3548.597` vs `5482.601 / 1477.927`; parity `12/12`, `8.95e-7`.
    - Probe facts: the RoPE table is built once per forward (bit-identical); the 4-row portable kernel is bit-identical to the one-row kernel (200 cases).

- [ ] **W1.5 Mac M4 Metal Pass 3 (`--ep metal`: Double-Buffered GEMM + Fused Epilogues + `simdgroup` FlashAttention):**
  - **Where:** `glide/src/msi/metal/shaders.metal`, `gemm.rs`, `context.rs`.
  - **What:**
    1. **Double-Buffered GEMM + Fused Epilogues:** Overlap next-tile Unified Memory loads with `simdgroup_multiply_accumulate` (`half8x8 x half8x8 -> float8x8`) while keeping threadgroup shared memory `<= 12-16 KB` to preserve occupancy on M4's `32 KB`/core limit; fuse bias + residual add (and GeGLU where clean) into GEMM epilogue stores to cut memory round-trips.
    2. **Metal `simdgroup` FlashAttention (`head_dim = 64`):** Online tiled softmax in threadgroup memory incorporating `W1.2`'s `w = 128` local window bounds so `B x H x S x S` never round-trips through Unified Memory (attention is currently `15%` = `17 ms` of `1x264` and `87 ms` of `batch-8`).
    3. Verify FNV-1a shader-keyed `.metallib_archive` auto-invalidates and caches cleanly.
  - **Payoff & Gate:** Target `1x113` `45 ms -> ~28-35 ms`, `1x264` `109 ms -> ~65-80 ms`, `batch-8` `546 ms -> ~340-430 ms` (verified by 8-round `ab-metal.mjs`), M1/M3 parity `<= 0.002` (`12/12` regression match).

---

### WAVE 2 — Live App Wiring, Zero-Node, & Low-End Overhead Removal (`live-app-rules-zeronode-wave2`)

- [x] **W2.1 Kill Per-Page `node` Subprocess (`extract_page_facts`):**
  - **Where:** `src/blocker-extension/` (content script + `background.js`), `daemon/src/evaluate.rs`, `daemon/tests/worker_lifecycle.rs`.
  - **Why:** Spawning `node` on every uncached page burns `~150-180 ms` on M4 and `400-900 ms` + `~60 MB` RAM on budget dual-core Windows laptops (with Windows Defender scanning each new `node.exe` process).
  - **What:**
    1. Extract structured page facts (`Page type`, `Title`, `Description`, `Price`, `Breadcrumbs`, `Headings`, `Navigation`, `Text` snippet) directly inside the browser extension content script in `< 2 ms` and send it in `/api/evaluate` (backward-compatible request field).
    2. Build a pure-Rust zero-Node HTML/text facts extractor fallback inside `leko-daemon` for direct HTTP callers/tests that send raw `html`/`text` without pre-extracted facts.
    3. Delete the `node` subprocess call in `evaluate.rs` and tighten the child-process guardrail test so **zero `node`, zero `python`, and zero `llama-server` processes** ever spawn during `/api/evaluate`!
  - **Gate (Section 3 rule 4):** The replacement for `node` (`extract_page_facts`) must produce a byte-identical `Facts Blob` (same fields, order, wording, whitespace, and cap) to the current `node` extractor on every regression page, with **zero heuristic boilerplate trimming or dedupe**.
  - **Done (`live-app-rules-zeronode-wave2`, Apple M4, release):** Decision 3 kept `src/blocker-extension/` untouched. The pure-Rust extractor `daemon/src/page_facts.rs` matches node's JSON stdout line byte for byte on all `43` golden cases (`daemon/tests/data/page_facts_golden.json`, pinned to the `extract-single-page.mjs` sha256). 150k page: Rust `0.602 ms` median (min `0.558 ms`) vs `node` spawn + extract `22.13 ms`. AC-004 runs the real daemon with marker `node`/`python`/`llama` binaries first on `PATH`: `0` spawns.
  - **Measured live `/api/evaluate` (wave1a vs wave2 binaries, 42 html golden pages x 3 rounds, `force_evaluate`):** first request `635.99` -> `427.87 ms`; median `150.5` -> `131.28 ms`; p90 `161.72` -> `137.96 ms`; the 150k page stays glide-bound (`741.18` vs `741.65 ms`).

- [x] **W2.3 Wire Live User `rules.json` Custom Rules Into `/api/evaluate` via `BatchChoice`:**
  - **Where:** `daemon/src/policy.rs`, `daemon/src/evaluate.rs`, `daemon/src/server.rs`, `glide/src/website_verdict.rs`, `src/blocker-extension/background.js`.
  - **Why:** Blind Spot #1 from `leko_facts_blob_glide_upgrade_plan.md`: `background.js` currently sends no `custom_rules`, so custom rules never run during live browsing!
  - **What:**
    1. Have `leko-daemon` auto-load active free-text user rules from `rules.json` (hot-reloading via `mtime` + file-size stat check in `< 0.01 ms`, merging/honoring explicit caller-supplied `custom_rules` cleanly).
    2. When `website_mode` returns `ALLOW` and $R \ge 1$ custom rules are active, score all $R$ separate `g1` custom-rule questions in **one single `BatchChoice` forward pass** (`DEFAULT_CUSTOM_RULE_THRESHOLD = 0.70`) rather than $R$ sequential process/model calls!
    3. Support optional per-rule stored `yes_description` / `no_description` fields in `rules.json` (defaulting to `g1` when absent) so rich streaming rules can recover `link4`'s `43/45` (`0` missed `BLOCK`s) with zero runtime LLM.
  - **Done (`live-app-rules-zeronode-wave2`):** New `CustomWebsiteRule` target in `rules.json`. `daemon/src/custom_rules/` hot-loads active file rules (mtime + size stat), merges them after caller `custom_rules`, and scores all R rules in one `BatchChoice` call (none after a `BLOCK`, via `glide/src/website_speed/custom_rules/`). Optional `yes_description` / `no_description` replace only the option text. Batched vs sequential worst prob diff: CPU `1.405e-6`, Metal `0`. Missing, corrupt and old rules files are safe and never written.

- [x] **W2.4 Pure-Rust Rule-Hash + Content-Deviation Cache (`< 0.05 ms`):**
  - **Where:** New module `daemon/src/verdict_cache.rs` wired into `daemon/src/evaluate.rs`.
  - **Requirement:** Repeat visits to a domain MUST skip GLiDE **unless** (a) active rules changed, OR (b) page content deviated significantly from what was cached before.
  - **Exact Design:**
    1. **Structure:** Bounded two-level LRU: up to `512` domains, up to `8` distinct page-signature slots per domain, `1 hour` TTL.
    2. **Rule invalidation (`rules_hash: u64`):** Hash over built-in tree policy state + sorted active custom rules `(text, yes/no overrides, threshold)`. Any rule edit/add/toggle changes `rules_hash` and invalidates stale hits immediately.
    3. **Fast path (`exact_hash: u64`):** Exact hash of normalized `[title | domain] facts` + `rules_hash` -> instant `< 0.005 ms` hit.
    4. **Fuzzy Content-Deviation Check (`< 0.05 ms`, zero heap allocs on check):**
       - Normalize `[title | domain] facts` by lowercasing and stripping volatile pure-number tokens/timestamps (so `"Updated 3m ago"` or `"106,723,405 listeners"` counter churn doesn't bust cache) into two sorted/fixed-capacity `u64` token+bigram hash sets: `title_set` and `body_set`.
       - Compute Jaccard overlap $J(A, B) = |A \cap B| / |A \cup B|$ against each of the domain's `<= 8` cached slots:
       - **CACHE HIT** if and only if `slot.rules_hash == current_rules_hash` AND **$J(\text{title}) \ge 0.75$** AND **$J(\text{body}) \ge 0.78$**.
       - **CACHE MISS (re-run GLiDE & insert/LRU-evict slot)** if the user navigates to a new video/article/product/SPA view ($J(\text{title}) < 0.75$) or the body topic shifts ($J(\text{body}) < 0.78$).
    5. **In-flight dedupe key:** Key in-flight coalescing by `(domain, exact_hash, rules_hash)` so concurrent tabs to *different* subpages on `reddit.com` or `nintendo.com` never receive each other's verdict.
    6. **Unit tests:** Test minor timestamp/counter churn (HIT), new subpage/video/store product on same domain (MISS), rule added/toggled (MISS), SPA body swap with generic title (MISS), and LRU eviction bounds.
  - **Done (`live-app-rules-zeronode-wave2`, Apple M4, release):** Lives in `daemon/src/live_cache/` (not `verdict_cache.rs`) and replaces the 1-hour domain-only cache. Full `512 x 8` cache: lookup `3.21 µs` median, key build `4.83 µs`, heap `5.51 MB`. Empty or numeric-only token sets give Jaccard `0.0`, so stub pages hit only by `exact_hash`. `rules_hash` covers built-in policy state, caller rules + threshold, and each file rule's text, yes/no text and threshold.
  - **Measured live:** a repeat 150k page cache hit costs `0.97 ms` (was `0.45 ms`; it now extracts and hashes before the lookup), and a new page on the same domain is no longer served the old page's verdict.

---

### WAVE 3 — Low-End PC Quantization, `alkove` AVX2, & Post-Compiler `asm!` (`lowend-quant-and-asm-wave3`)

- [ ] **W3.1 Pre-Packed `W8A8` INT8 `.glidem-q8` (`~343 MB`, Pure-Rust Packer + 4-Tier SIMD):**
  - **Where:** `glide/src/bin/glide_cpu_bench/` (`pack-q8` subcommand in pure Rust — zero new Python!), `glide/src/msi/packed_weights.rs`, `glide/src/msi/gemm_q8/`.
  - **Format:** Convert the 28 encoder layers' linear FP16 weights from `.glidem` into symmetric per-output-channel `i8` + `f32` channel scales, **pre-packed on disk in `KC x NR` (`NR = 16`) micro-panels** with precomputed column sums $\sum_k W_{k,n}$ ( eliminating per-call panel-packing overhead and halving weight size `686 MB -> ~343 MB`). Keep token embeddings, LayerNorms, biases, and the `255`-way readout head in FP16/FP32!
  - **Activations & 4-Tier Runtime SIMD Dispatch:**
    - Quantize activation panels `A` dynamically per-row (`f32 -> u8` with zero-point `128`, or `u7` `[0..127]` for plain `AVX2`).
    - Dispatch at startup:
      1. `avx512_vnni` (`_mm512_dpbusd_epi32` — modern Xeon / Zen 4 / Zen 5),
      2. `avx_vnni` (`_mm256_dpbusd_epi32` — Intel 12th-15th Gen / Core Ultra consumer laptops),
      3. **Plain `avx2` for older / lower-end PCs** (`_mm256_maddubs_epi16` + `_mm256_madd_epi16` + `_mm256_add_epi32` — MUST scale activations to `u7 [0..127]` or split pairs so `u8 * i8 + u8 * i8` NEVER saturates `i16::MAX = 32767`!),
      4. `aarch64` `dotprod` (`vdotq_s32` — ARM CPUs).
  - **Payoff & Gate:** `~2.2x-3.5x` faster than FP16 AVX2 GEMM (targeting `100-170 ms` on 2-core CI VMs and `35-65 ms` on 6-8 core laptops); `12/12` regression verdicts match M4 reference with `max_abs_diff <= 0.015` and `dev_45_en` within `<= 1` page of FP16.

- [ ] **W3.2 Low-End 4-8 GB Laptop `W4A8` Group-32 Pack (`.glidem-q4`, `~180 MB`):**
  - **Why:** On `$250-$400` laptops (`4-8 GB` single-channel DDR4 at `~17 GB/s`) running Chrome, `686 MB` gets evicted from OS page cache (`200-500 ms` SSD faults) and has a `~40 ms` DRAM read floor. At `~180 MB`, `.glidem-q4` stays resident in RAM and drops the DDR4 read floor to `~10.5 ms`.
  - **Format & Kernel:** Pure-Rust `pack-q4` subcommand; group size `G = 32` (`f16` scale per 32 weights), 2 nibbles/byte pre-interleaved so plain `AVX2` unpacks 32 4-bit weights into `i8` in L1 registers using bitwise mask + `_mm256_shuffle_epi8` (`vpshufb` 16-byte LUT) right before `vpmaddubsw` / `vpdpbusd`.
  - **Gate:** Ship as selectable low-RAM pack (`LEKO_GLIDE_QUANT=q4` / low-RAM auto-select) ONLY if `12/12` regression verdicts match and `max_abs_diff <= 0.025`.

- [ ] **W3.3 `alkove` Speaker-Isolation x86 `AVX2 + FMA` Upgrade:**
  - **Where:** `alkove` dependency (`crates/engine/src/simd.rs:236-237`), which currently uses compile-time 4-lane SSE with FMA off on `x86_64`.
  - **What:** Add runtime `is_x86_feature_detected!("avx2")` + `"fma"` 8-lane `f32x8` SIMD kernels (`~2x-3x` faster voice isolation on Windows/Linux laptops), verified for `< 1e-6` audio sample parity and identical quiet-gate verdicts.

- [ ] **W3.4 Post-Compiler Rust-to-Assembly Superoptimization (`core::arch::asm!` + ABI/Equivalence Harness):**
  - **Target:** Isolated ~80-120 line inner `K`-loops of our plain-`AVX2` `W8A8` (`vpmaddubsw`), plain-`AVX2` `W4A8` (`vpshufb` + `vpmaddubsw`, where 16 `YMM` registers face extreme spill pressure), and `AVX2` FP16 `6x16` microkernels.
  - **5-Step Superoptimization Protocol:**
    1. **Inspect & Diagnose:** Emit x86_64 assembly (`--emit=asm`) and run `llvm-mca` (where available on runner/toolchain) for `haswell` / `znver3`. Count stack spills (`[rsp+...]`) and Port 0/1/5 bottlenecks, and compute achieved % of single-core Roofline peak. Apply the **80% Stopping Rule**: only write `core::arch::asm!` where spills/stalls exist and intrinsics sit `< 80%` of Roofline peak.
    2. **Isolate:** Place surgical `core::arch::asm!` in `microkernel_asm.rs` (`<= 150` lines), keeping `core::arch` intrinsics intact via `LEKO_GLIDE_ASM=0`.
    3. **Enforce Windows `xmm6..xmm15` ABI Safety:** Declare every touched `ymm`/`xmm` and scratch GPR in `rustc` `asm!` `out(...)` operands so `rustc` emits Windows x86-64 save/restore prologues automatically. Add an explicit **ABI Register-Poisoning Canary Test** that seeds callee-saved GPRs and `xmm6..xmm15` with distinct bit patterns before calling the kernel and asserts bit-exact preservation on both Linux and Windows CI!
    4. **Equivalence & Speed Gate:** Run `10,000+` randomized shape/tail/unaligned/canary tests against `plain_microkernel.rs` (bit-exact on INT32 accumulators before scale, `< 1e-5` after scale). Keep `asm!` ONLY if it passes 100% equivalence AND beats the Tier-2 intrinsic kernel by `>= 5%` median latency on CI (otherwise auto-revert to intrinsics and record the Roofline proof).
    5. **Harvest Into Skill:** Collect the verified assembly-inspection + Windows/Linux ABI canary + locked-oracle loop into `~/.claude/skills/rust-ai-optimization/` (`collect` -> `merge`).

---

### WAVE 4 — Optional Horizon-3 Extreme Silicon Backends (`extreme-silicon-wave4`)

- [ ] **W4.1 `Vulkan` Compute Backend (Low-End Laptop Integrated GPUs):** Offload `GLiDE-0.4B` onto idle Intel UHD / Iris Xe / AMD Radeon Vega iGPUs on budget Windows/Linux laptops (`~20-60 ms`, `0%` CPU load so browser stays snappy).
- [ ] **W4.2 `CUDA` (`sm_75+`) Backend:** FP16/INT8 Tensor Cores + CUDA Graphs via thin C ABI FFI (`~2-6 ms` on NVIDIA GPUs).
- [ ] **W4.3 Mac M4 Sub-20 ms Silicon Paths:** Chunked-`K` `simdgroup_half8x8` FP16 accumulation (flushing to `float8x8` every 4-8 tiles) + `W8A16`/`W4A16` (`~12-18 ms`), or static-bucket `[128, 256, 512]` Apple Neural Engine (`38 TOPS`, `~8-15 ms`).
- [ ] **W4.4 Layer-14 Early-Exit Head (`< 1 MB`) + Speculative Early-DOM Prefetch:** Offline-trained linear readout at Layer 14 exiting early ONLY when $p < 0.02$ or $p > 0.98$ (`2x` FLOP cut on obvious pages across every CPU/GPU with `0` accuracy drop on borderline pages) + extension prefetch at `DOMContentLoaded`.
