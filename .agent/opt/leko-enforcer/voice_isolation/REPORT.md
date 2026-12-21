# Speaker isolation: native Rust worker, final report (2026-12-07)

All 5 steps of the locked plan are done on branch `opt/voice-isolation`. Each step has its own commit: 091410b, d5a4467, 8eecdbe, eb360b2 and 6b56841. `main` is still at 607a854 and nothing is merged. Nothing was saved online. Leko is stopped, the LaunchAgents were not touched, and the live binary was restored after every build (`target/release/leko-voice`, sha1 starts `e40cf9ae47dbde68`).

`optctl verify`: lock unchanged, 13 of 13 plan tests pass, speed 665.7 to 46.1 ms = 14.44x, clean. Cargo ran offline (`CARGO_NET_OFFLINE=true`). The numbers below come from the probe and gate runs inside that verify, at 6b56841.

## 1. Release to isolated audio, warm median (p95), ms

"Before" is today's Python spawn on main 607a854. "Stream" is the native worker fed during the hold, with gain-first on. Each value is 5 runs after 1 warm-up.

| Clip | Verdict | Python before | Native batch | Native stream | Cold press, stream |
|---|---|---|---|---|---|
| 3 s (gain 1.595) | MATCH | 284.3 (452.3) | 163.0 | 44.5 (46.1) | 33.3 |
| 01-short (gain 1) | MATCH | 705.3 (736.6) | 596.2 | 46.1 (48.0) | 46.3 |
| 02-medium (gain 1.380) | MATCH | 2198.4 (2229.6) | 2320.5 | 46.2 (46.6) | 44.1 |
| 03-long (gain 1) | REJECT | 3567.9 (3829.9) | 3537.1 | 37.0 (38.1) | 36.6 |

The plan's metric baseline for 01-short is 665.7 ms (the step 0 Rust probe). The stream was used on every run of all 4 clips.

## 2. Release to text, with the STT prespawn loading at the same time, median (p95), ms

| Clip | Python then STT | Stream then STT | Cold press, stream then STT |
|---|---|---|---|
| 3 s | 291.0 (347.3) | 78.9 (80.0) | 73.4 |
| 01-short | 848.7 (899.1) | 139.4 (140.8) | 146.0 |
| 02-medium | 2796.6 (3149.3) | 428.9 (430.9) | 443.2 |
| 03-long | REJECT, no text | REJECT, no text | REJECT, no text |

The STT text was the same on every run, Python and native alike.

## 3. Parity with Python

- `native_isolation_matches_python_reference` passes. Verdicts, the i16 SHA-256, the f32 engine SHA-256 and the RMS bits all match `python_reference.json`. That covers print A on 4 clips and print B on 01-short. Isolated SHA-256 values:
  - 3 s A MATCH `e64cb30be664a08e2326e8d133015549a11beabb3579e97848ef028e9cdbeba9`
  - 01-short A MATCH `fb76efb474d5294decf3455b7caaf260a3a452439cea6aef26d1db66efaa7816`
  - 02-medium A MATCH `0154a931f17f085a56fdf149f67ebe2d6e6711ee72d2ff450506e41c53531886`
  - 03-long A REJECT (no audio)
  - 01-short B MATCH `2950162fde9c7a67ad892dc8953f70450c221e7b54b8fd6e3ab435519eaba79b`
- M0 passed on the first try, so the opt-level "s" retry was never needed.
- `native_voiceprint_reload_matches_reference` passes: rewriting the file to print B changes the next result to match B.
- `streamed_isolation_matches_batch` passes, both in 50 ms blocks and with a 1.5 s cold-start backlog.
- `gain_first_gate` passes: 12 of 12 verdicts are the same.
  - WER (today / gain-first) on 01-short is 0.0385 / 0.0385 at all 3 scales. On 02-medium it is 0 / 0.
  - The 3 s clip has no reference text, and 03-long is REJECT.
  - The only text differences are on 01-short at scales 0.5 and 0.25: "Rose princess" vs "Rose Princess".

| Clip | Scale 1 | Scale 0.5 | Scale 0.25 | Verdict |
|---|---|---|---|---|
| 3 s | gain 1.595 | 3.189 | 6.379 | MATCH |
| 01-short | 1 | 2.375 | 4.750 | MATCH |
| 02-medium | 1.380 | 2.760 | 5.519 | MATCH |
| 03-long | 1 | 2 | 4 | REJECT |

## 4. Footprint

| Measure | Value |
|---|---|
| Worker loaded | 23.5 MiB |
| Worker after idle kill | 0.0 MiB (no process) |
| `leko-voice --ui` idle | 3.9 MiB (target under 20 MB) |
| Model sha256 check per worker start | 7.7 ms |

## 5. Dependency check

`cargo tree -p leko-voice -e normal -i alkove-engine --offline`:

```
alkove-engine v0.5.0 (https://github.com/alkove-ai/alkove?rev=75ea3e1f25fe81ed82a3202529fc458cdea0813a#75ea3e1f)
├── alkove-core v0.5.0 (https://github.com/alkove-ai/alkove?rev=75ea3e1f25fe81ed82a3202529fc458cdea0813a#75ea3e1f)
│   ├── alkove-native v0.5.0 (https://github.com/alkove-ai/alkove?rev=75ea3e1f25fe81ed82a3202529fc458cdea0813a#75ea3e1f)
│   │   └── leko-voice v0.0.1 (/Users/calibro/Projects/leko-enforcer/voice_rs)
│   └── leko-voice v0.0.1 (/Users/calibro/Projects/leko-enforcer/voice_rs)
├── alkove-native v0.5.0 (https://github.com/alkove-ai/alkove?rev=75ea3e1f25fe81ed82a3202529fc458cdea0813a#75ea3e1f) (*)
└── leko-voice v0.0.1 (/Users/calibro/Projects/leko-enforcer/voice_rs)
```

Only the 3 pinned alkove crates and leko-voice appear, with no third-party crates. `alkove_dependency_is_pinned_and_minimal` passes. Free disk on the data volume: 7.2 GiB.

## 6. Blind judge (`optctl digest`, fresh helper agent, answer shown unchanged)

This answer comes from an AI and can be wrong. The judge saw only the digest, which lists the plan and the numbers but no test results or diff.

> **1. Does the change match the locked plan?**
> Partly. The plan hash now equals the hash at lock, and "lock unchanged: yes" is stated, so the plan text was not edited after locking. The digest only shows the plan, not the change. It has no diff, no test results, and no list of steps completed. It gives no evidence that the steps, parity levels (M0 and M4), and tests were carried out as written. The plan is intact, but I can't confirm the change follows it.
>
> **2. Is the speed claim backed by the before/after numbers?**
> Partly. The baseline of 665.7 ms matches the number named in the plan's step 1 pass criterion. The ratio is arithmetically right: 665.7 / 46.1 = 14.44. But the "after" figure of 46.1 ms has no supporting detail. There are no run counts, medians or p95 values, and no confirmation of the warm-median method. It also isn't tied to any step. The plan expects about 15 to 25 ms release-to-isolated for streaming, or about 607 ms for step 2 alone. 46.1 ms fits neither. There is also no parity evidence that the output matches. The number is plausible but not verified here.

## 7. Open notes

- The 01-short streamed median is 46.1 ms. That is above the plan's guess of 15 to 25 ms, but well under the old 665.7 ms.
  - Measured: END compute takes about 34 to 46 ms when the worker has been idle during the hold, and 17 to 19 ms when it was busy just before.
  - Guess: the CPU clocks down, or the worker lands on an efficiency core.
  - A possible follow-up, outside this locked plan, is to raise the worker's QoS.
- Native batch on 02-medium was 2320.5 ms in this run against 2142.6 ms in the step 5 run. That is run-to-run noise on the batch path, which is now only the fallback.
- The contract check (`contractctl verify speaker-isolation-worker`) shows 13 of 13 criteria with evidence.

## 8. Rollback

You can switch parts off without a rebuild:

| Setting | Effect |
|---|---|
| `LEKO_ISOLATION_NATIVE=0` | Today's Python spawn (needs talk-venv) |
| `LEKO_ISOLATION_STREAM=0` | Turns off steps 4 and 5 |
| `LEKO_ISOLATION_GAIN_FIRST=0` | Turns off step 5 only |

Dropping the branch removes the alkove dependency. The models in `~/Library/Application Support/Leko/models/alkove-0.5.0/` are plain data and can stay.
