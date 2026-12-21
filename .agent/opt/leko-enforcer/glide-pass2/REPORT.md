# glide-pass2 report (branch opt/glide-pass2, not merged)

Measured 2026-12-06 on branch `opt/glide-pass2` at dc63376 (release build), compared with the main backup `prod-glide-eval-cli-b785809` (sha256 7976a359...). The raw numbers are in `opt-results.json`, `kernel-sweep.json`, `gpu-stages-after.json` and `gpu-stages-main-rerun.json`.

`optctl verify`: clean. The lock is unchanged, all 11 plan tests pass, and the speed went from 90.74 to 45.05 ms (2.01x).

## 1. Winning kernel

- **Winner: `gemm_nt_f32_f16_simd`, 64 x 32 tile, activations staged as half, grid walks row tiles first.** One variant is used for every size. A separate small-batch variant was not needed, because the 64 x 32 tile was fastest at every m.
- **Half activations passed AC-002**, so the f32 fallback was not used. All logits were finite, top-1 was the same on every prompt, and the worst probability max-abs was 0.000438 (the limit is 0.01).
- The f32 version would cost 2.2% (m 113), 3.5% (m 264) and 4.2% (m 2112) more GEMM time.
- Summed GPU ms over the 5 model shapes (half activations, row-first order):

| tile | m 113 | m 264 | m 2112 |
|---|---|---|---|
| 64x32 | 1.446 | 3.155 | 20.100 |
| 32x32 | 1.616 | 3.295 | 23.669 |
| 32x64 | 2.315 | 4.794 | 33.174 |
| 64x64 | 4.027 | 9.752 | 56.911 |

At m 264, column-first order was 0.2% faster than row-first (3.148 ms). That is inside run-to-run noise.

### TFLOPS per shape (m x n x k)

"Before" is the old kernel, from one plan-bench run. "Warm" is the sweep run, where the GPU stays busy. "Plan bench" is the median of 4 runs of `LEKO_GLIDE_GEMM_BENCH=1`.

| shape | before | after, warm | after, plan bench | 4 plan-bench runs |
|---|---|---|---|---|
| 113x3072x1024 | 0.70 | 2.04 | 0.49 | 0.49, 1.33, 2.07, 0.49 |
| 264x3072x1024 | 0.77 | 2.11 | 1.36 | 1.36, 1.36, 1.36, 2.14 |
| 2112x3072x1024 | 1.06 | 2.66 | 2.65 | |
| 113x1024x1024 | 0.88 | 1.72 | 1.76 | |
| 264x1024x1024 | 1.18 | 2.04 | 2.04 | |
| 2112x1024x1024 | 1.06 | 2.65 | 2.63 | |
| 113x5248x1024 | 1.03 | 2.19 | 1.52 | |
| 264x5248x1024 | 1.18 | 2.14 | 2.13 | |
| 2112x5248x1024 | 1.08 | 2.62 | 2.60 | |
| 113x1024x2624 | 0.79 | 1.77 | 1.81 | |
| 264x1024x2624 | 1.10 | 2.07 | 2.07 | |
| 2112x1024x2624 | 0.84 | 2.62 | 2.64 | |
| 113x255x1024 | 0.63 | 0.97 | 0.98 | |
| 264x255x1024 | 0.80 | 1.66 | 1.72 | |
| 2112x255x1024 | 0.98 | 2.46 | 2.46 | |

The first shapes in each plan-bench run swing between 0.49 and 2.07 TFLOPS for the same kernel. My guess is that the GPU clock is still ramping up while the CPU reference runs (not measured). The whole-model GEMM rate taken from the GPU stage timings is steadier: 1.95 TFLOPS (short), 2.00 (long) and 2.27 (batch-8).

## 2. Whole-request speed

### ab-metal.mjs (8 interleaved rounds, median ms)

| case | main (old) | branch (new) | speedup | plan baseline |
|---|---|---|---|---|
| short (1 x 113) | 89.98 | 45.05 | 2.00x | 90.74 |
| long (1 x 264) | 179.90 | 108.85 | 1.65x | 182.45 |
| batch-8 (4 short + 4 long) | 1524.62 | 546.40 | 2.79x | 1588.86 |

### gpu-stages.mjs (median GPU ms: main rerun -> branch; share of the branch total)

| stage | short | long | batch-8 |
|---|---|---|---|
| wi_gemm | 33.44 -> 15.76 (34%) | 68.24 -> 38.79 (35%) | 566.44 -> 198.36 (35%) |
| qkv_gemm | 20.66 -> 9.79 (21%) | 40.79 -> 23.00 (21%) | 333.14 -> 116.33 (21%) |
| mlp_wo_gemm | 23.10 -> 9.94 (22%) | 37.39 -> 20.23 (18%) | 376.18 -> 101.67 (18%) |
| attention | 4.56 -> 4.82 (10%) | 16.07 -> 17.15 (15%) | 81.41 -> 87.46 (15%) |
| wo_gemm | 9.07 -> 4.15 (9%) | 15.03 -> 8.29 (7%) | 117.59 -> 40.58 (7%) |
| geglu + norms + rope + readout | 1.68 -> 1.46 | 3.35 -> 3.58 | 34.89 -> 22.24 |
| total | 92.60 -> 45.97 | 180.91 -> 111.13 | 1511.80 -> 566.48 |

Batch-8 now runs as 2 length groups (4 x 114 and 4 x 264 tokens) instead of 8 x 264. Attention GPU time went up by 5 to 7% in every case, even though its kernel did not change. I did not measure why.

## 3. Cold start (process start to first short answer, median of 5)

| build | median | runs |
|---|---|---|
| main, unkeyed archive | 175.6 ms | 200.2, 182.2, 171.0, 173.6, 175.6 |
| branch, new shader-keyed archive | **126.4 ms** | 139.7, 126.4, 122.4, 126.7, 126.2 |
| branch, no archive (rebuilt each run) | 180.9 ms | 178.1, 167.8, 180.9, 193.1, 246.2 |

The archive file is `glide-0.4b-fp16.0c9bf7c84226e067.metallib_archive` (148,940 bytes). It was added next to the model. No model file was changed.

## 4. Accuracy checks

- **M1** (`gemm_kernel_matches_f64_reference_on_model_and_edge_shapes`, 22 shapes): worst relative max-abs 2.473e-6 against a limit of 1e-5. Against the f32-input reference the error is 7.656e-5 to 2.187e-4. That is printed, not gated, and comes from rounding activations to half.
- **M3, Metal vs CPU** (`metal_parity`): worst logit max-abs 0.001470 and worst probability max-abs 0.000438 (limit 0.01). Top-1 was the same on all 7 prompts and on batch 3, and every logit was finite.
- **M3, length groups vs one at a time** (`length_bucketed_batch_matches_one_by_one`): worst logit max-abs 0.002352 and worst probability max-abs 0.000796. Top-1 was the same on all 8 items and the order was kept. 8 equal prompts ran as 1 group.
- **Main vs branch, through the CLI** (probability max-abs): short 0.000596, long 0.000374, batch-8 0.000374. Labels were the same. The results are not bit-identical, which is expected from the half-rounded activations.
- `benchmark_smoke`, Metal: short 44.84 ms (the limit is 60), long 108.52 ms, batch-8 546.2 ms vs 621.6 ms one at a time.
- `benchmark_smoke`, CPU: short 154.27 ms, long 323.17 ms, batch-8 1680.1 ms vs 2229.5 ms one at a time.

## 5. Blind judge (`optctl digest` given to a fresh AI agent with only its two questions)

This is an AI's answer and it can be wrong. Shown unchanged:

> 1. **Yes.** The plan hash at lock matches the current hash, and the digest says the lock is unchanged. The digest lists the steps with their parity levels (M1, M3) and the tests, and none of it is marked as changed from the lock.
>
> 2. **Yes.** The numbers show a baseline of 90.74 ms and an after of 45.05 ms, on the stated metric (warm Metal request latency, median ms, lower is better). 90.74 / 45.05 is about 2.01, so the 2.01x claim matches. The digest gives no run-count or noise detail, but nothing in it contradicts the claim.

## 6. Where the work differs from the plan or the contract text

- The plan says the layout was "checked against" the ggml-metal `kernel_mul_mm` source. It was not checked, because downloads were not allowed. The layout follows the ggml and MLX patterns from memory.
- The contract decision says glide has no sha2 crate. That is wrong: `glide/Cargo.toml` already has `sha2 = "0.10"`. FNV-1a was kept as the locked plan says.
- A test gap was found and fixed. The Metal tests used to treat any session error as "no GPU" and pass. They now skip only when there is no Metal device, so a shader compile error fails the test.

## 7. Disk and binaries

- Free space: 6.8 GiB on /System/Volumes/Data (97% used), above the 5 GB minimum.
- `target/release/glide-eval-cli` (used by `~/bin/glide-eval-cli` and the LaunchAgents) is the main build again (sha256 7976a35978fc). The LaunchAgents were not touched.
- The contract `glide-metal-gemm` is still open. Closing it (`/contract done glide-metal-gemm`) is up to you.
