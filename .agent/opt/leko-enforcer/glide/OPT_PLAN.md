# Optimization plan: leko-enforcer / glide

- Project: leko-enforcer (scope: glide)
- Standard version: 1.6.0
- Layers in scope: L1 (speed-probe, idle RAM, CPU encoder path), L2 (MSI Metal)
- Review: `~/.claude/skills/rust-ai-optimization/reviews/leko-enforcer-2026-12-06.md` (glide rows)

## Baseline

Measured with the speed-probe on 2026-12-06 before any change. Nothing was rebuilt: the probe drives the existing release binary `target/release/glide-eval-cli` (built 2026-12-05 00:14, after the last glide commit `c85f10d`). Production (daemon and voice_rs) runs `glide-eval-cli --ep metal --no-sha` on Apple Silicon (`daemon/src/workers.rs:92,246`, `voice_rs/src/main.rs:95-101`, `voice_rs/src/workers.rs:228`). The probe's `--ep coreml` runs that same Metal path, because of MSM-05.

- metric: warm request latency on the Metal path, short prompt, wall clock per request, ms (median)
- baseline: 90.41 ms
- probe command: `node latency-probe.mjs OUTDIR` (scratch probe; it sends JSON lines to `glide-eval-cli --ep cpu` and `--ep coreml`, and runs `sample PID 6 1` during a warm soak)
- machine: Apple M4 (Mac16,13), 16 GB RAM, macOS 15.6.1. LaunchAgents com.leko.daemon/enforcer/voice/pill stayed running and untouched.
- runs: cold = 1 discarded start, then 5 measured starts per mode. Warm = 3 discarded requests, then 50 short and 30 long requests (1 more discarded on the first long shape). Batch = 1 discarded, then 5 reps.

| Path | Measure | Median | p95 |
|---|---|---|---|
| Metal | warm, short prompt (6-word state) | 90.41 ms | 92.16 ms |
| Metal | warm, long prompt (about 190-word state) | 183.40 ms | 202.80 ms |
| Metal | cold start to first answer, `--no-sha` (production) | 175.22 ms | 181.29 ms |
| Metal | cold start to first answer, SHA-256 check on | 1614.84 ms | 1633.60 ms |
| Metal | first request after 2 s idle (load + forward) | 251.47 ms | 604.82 ms |
| Metal | batch of 8 mixed prompts / same 8 one by one | 1601.30 / 1100.72 ms | 1610.55 / 1108.20 ms |
| CPU | warm, short prompt | 304.33 ms | 424.60 ms |
| CPU | warm, long prompt | 906.46 ms | 1141.82 ms |
| CPU | cold start to first answer, `--no-sha` | 360.31 ms | 398.06 ms |
| CPU | first request after 2 s idle (load + forward) | 461.45 ms | 749.62 ms |
| CPU | batch of 8 mixed prompts / same 8 one by one | 2294.28 / 4446.58 ms | 2475.10 / 4683.07 ms |

Memory (`ps` RSS and `footprint`, median of 5): idle, before load, RSS 4.3 MB and footprint 3.9 MB on both paths. Active on Metal: RSS 45.9 MB, footprint 59 MB. Active on CPU: RSS 732 MB (clean, file-backed weight pages) and footprint 20 MB, rising to RSS 867.5 MB and footprint 37 MB after the warm runs.

Not measured: exact token counts (the CLI does not report them), per-kernel GPU time (all kernels share one command buffer), and the cold-start split between shader compile and mmap.

## Bottleneck ranking

Each share is of that path's warm request wall time: main-thread samples from `sample` at 1 ms over 6 s (Metal 5254 samples, 46 requests; CPU 4827 samples, 14 requests, short and long prompts alternated).

| Rank | Stage | Share of time (%) | Evidence |
|---|---|---|---|
| 1 | Metal: GPU compute, the whole single command buffer (per-kernel split not measured) | 99.6 | main thread in `waitUntilCompleted`, `glide/src/msi/metal/forward.rs:261` |
| 2 | CPU: `attention_bidirectional` runs on 1 thread at batch 1 (parallel over batch only) | 59.7 | `glide/src/msi/layers.rs:158` `par_chunks_exact_mut(seq_len * hidden)` |
| 3 | CPU: `cblas_sgemm` | 23.6 | `glide/src/msi/layers.rs:71` |
| 4 | CPU: FP16 to f32 weight expansion on every GEMM call (ENC-02), including scratch resize | 8.3 | `glide/src/msi/layers.rs:60-66`; called at `glide/src/msi/engine.rs:112,119,128,131,148` |
| 5 | CPU: `geglu_exact_into` | 4.5 | `glide/src/msi/layers.rs:243` |
| 6 | CPU: `layer_norm_no_bias_inplace` | 1.6 | `glide/src/msi/layers.rs:31` |
| 7 | CPU: `rope_qkv_inplace` | 1.4 | `glide/src/msi/layers.rs:106` |
| 8 | Metal: per-call buffer allocation on the CPU side, 8 scratch + 3 upload buffers (MSM-02) | 0.2 | `glide/src/msi/metal/forward.rs:99-111` |
| 9 | Metal: tokenize | 0.2 | `glide/src/tokenizer.rs:85` |
| 10 | Both: `--ep coreml` silently runs Metal (MSM-05), a correctness item with no speed share | 0.0 | `glide/src/types.rs:34,46,53-54`; CLI help `glide/src/bin/glide_eval_cli.rs:68` |

Rank 1 gets no speed step in this plan: step 2 measures the per-kernel split first, and a follow-up plan targets the largest kernel. Guess, not measured: 90 ms for a 0.4B encoder is about 10 times the M4 bandwidth floor, so the GEMM kernel `gemm_nt_f32_f16` (`shaders.metal:118`) likely re-reads weights once per 32-row tile.

## Steps

Each step is its own commit on branch `opt/glide-align`. Steps 1 and 2 are guards and go first, so every later step is measured and parity-checked. Steps 3 to 6 follow the measured share.

| # | Change | Parity | Targets rank | Checklist IDs |
|---|---|---|---|---|
| 1 | New test `glide/tests/metal_parity.rs`: Metal vs CPU full-forward on the `tools/glide-export/parity_reference.json` prompts and the probe prompts, batch 1 and batch 3 left-padded. Pass: same top-1 on every prompt, probability max-abs 0.01 or less (the `parity_math` tolerance), and the logit max-abs printed. Skips when the model or GPU is missing. | M3 | 1, 8, 10 | MSM-04 |
| 2 | Bring `glide/tests/benchmark_smoke.rs` to the speed-probe standard: discard warm-up, cold apart from warm, median and p95, short vs long prompt, batch vs one-by-one. Add an opt-in env flag `LEKO_GLIDE_GPU_STAGES=1` in `metal/forward.rs` that commits per stage and sums `GPUEndTime - GPUStartTime` per stage. Flag off leaves the code path unchanged. | M3 | 1 | IDLE-05, MSM-02 |
| 3 | CPU attention: parallelize over (batch, head) pairs instead of batch only (`layers.rs:158`). Each head keeps its loop order, so output must be bit-exact. M1 test: new vs old on seeded random qkv, seq 8/64/256, window and global, batch 1 and 3 with left padding, max-abs 0. | M1 | 2 | none (found by the probe) |
| 4 | CPU GEMM (ENC-02): stop expanding the whole weight matrix per call. Convert FP16 to f32 one N-tile at a time into a reused scratch of about 1 MB with `half` `convert_to_f32_slice` (NEON), and call `cblas_sgemm` per tile. No f32 weight copy is kept, so idle and active RAM do not grow. M1 test: tiled vs old `gemm_nt_f16` on seeded inputs at the model shapes (Wqkv, Wo, Wi, MlpWo, readout), relative max-abs 1e-5 or less. | M1 | 4, 3 | ENC-02 |
| 5 | Metal scratch reuse (MSM-02): `MetalRunner` keeps the 8 scratch and 3 upload buffers in a `Mutex`, grows them only when `total_tokens` or `batch` grows, and writes ids, mask and pos into the shared upload buffers. Buffers are freed when the session unloads. M3 test: logits bit-identical to a fresh runner (max-abs 0) for short, long, short in a row, so no stale data. | M3 | 8, 1 | MSM-02 |
| 6 | Honest backend flag (MSM-05): `coreml` stays accepted for old configs but prints one stderr line saying it runs MsiMetal. CLI help lists `cpu or metal`. `benchmark_smoke.rs` runs and labels `MsiMetal`. M3 test: `--ep coreml` and `--ep metal` logits identical. | M3 | 10 | MSM-05 |

Expected effects (guesses until measured): step 3 cuts CPU warm latency the most, likely a 3x to 5x faster attention. Step 4 saves at most its 8.3% share. Step 5 saves at most 0.2% on the CPU side plus any GPU first-touch cost that step 2 shows. Step 6 changes no speed.

## Tests

Run from `~/Projects/leko-enforcer`. Use `--release` to reuse the existing `target/release` build (disk is low). Each must pass after every step; the model-dependent tests skip without the model.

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

After the last step, re-run the probe and record every baseline row in `opt-results.json` in this folder.

## Rollback

Baseline is `main` at commit `3ab5752` (glide last changed in `c85f10d`). All work goes on branch `opt/glide-align`, one commit per step. To undo one step, run `git revert` on its commit. To undo everything, run `git checkout main` (main is never changed until the user approves a merge). The model files in `~/Library/Application Support/Leko/models/glide-0.4b-msi` are never written (M0: the manifest SHA-256 values stay the same). The running LaunchAgents use the installed `~/bin` binaries, so they are not affected until a deliberate reinstall.
