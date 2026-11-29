# Dictation benchmark handoff

## Where this started

Thread `b4bcde...` ended with an unfinished, manually triggered GitHub Actions workflow. The next step was a cross-platform benchmark comparing the original full-turn dictation path with the proposed background/segmented path on Linux and Windows.

## What is on `main` now

| Item | Detail |
| --- | --- |
| PR #59 | Merged as `77d4063`: benchmark workflow, six CC BY 4.0 corpus fixtures, background dictation feature, contract and research docs |
| PR #60 | Merged as `5aa2a5c`: duration/pause guards, beam-2 defaults, workflow and doc updates |
| Repository secret | `HF_TOKEN`, set from the existing token; temp copy deleted |
| Workflow | `.github/workflows/dictation-benchmark.yml`, manual dispatch on Ubuntu and Windows |
| Runner docs | `voice/stt/dictation/cpu-benchmark.md` |

## What the benchmark shows

- Background mode decodes the first ~10 s while recording continues, so release only waits on the tail. That overlap, not a faster model, is the 4-6x latency gain on long fixtures.
- Guarded CI run with beam 4 (`46238703273`): Ubuntu median 1.961 s to 0.319 s, Windows 2.450 s to 0.603 s, WER 0.003 to 0.010, one fallback each.
- Final run from `main` with beam 2 (`46243585562`): same WER and fallback pattern; absolute timings move with runner load.
- Held-out set: 12 LibriSpeech utterances, 6 speakers unused by the fixtures, 104.8 s. Before guards, background was slower on 10 of 12 short cases and WER rose to 0.014. After guards, all 12 fell back and WER matched full mode.
- Thread/beam sweep on that set: WER identical (0.0034) across all 12 configs; 4 threads / beam 2 was fastest (median 0.0919 s vs 0.1020 s at 4/4). That is why beam 2 became the default.

## Decisions and why

- **Guards (`min_s=15`, `min_pause_s=0.25`)**: short and no-pause recordings fall back to full-turn, removing the latency and accuracy regression. Background only helps long recordings with a real pause.
- **Beam 2 default**: held-out WER unchanged, local and CI release delay lower. Runner variance means part of the CI gap may be noise, but WER was stable.
- **Shared decoder stream**: impossible. sherpa-onnx `decode_stream()` finalizes the stream; feeding more audio raises `RuntimeError`.
- **Overlap prefix**: rejected. Token timestamps are subword-only, trimming misaligned, and one observed WER error is in the first segment, before any boundary.
- **Looped transformers**: not applicable. Loops add inference compute and need training to be useful; Kroko has no training code or loop structure here. It would not fix the stream-boundary WER cost.
- **AC-012 rollout gate stays closed.** Segmented mode remains opt-in via `LEKO_BACKGROUND_DICTATION=1`, so normal behavior is unchanged.

## Open items

1. The token is due to be revoked in a day or two. After that, the workflow fails at model download until `HF_TOKEN` is replaced in repository secrets.
2. All test audio is read speech. A natural-dictation held-out set is needed before considering default enablement.
3. Long fixtures still show a one-word WER cost (0.010 vs 0.003). The gate should stay closed until a quality bar is met.
4. GitHub annotates Node 20 actions as deprecated; non-blocking.

## How to re-run

`gh workflow run dictation-benchmark.yml --ref main`, or use the Actions tab and select the workflow. Optional inputs: `threads`, `beam`, `repeat`. Each run uploads `full.json`, `background.json`, and `comparison.md` per runner.

## CI runs

- `46236099717`: first cross-platform run, beam 4
- `46238703273`: guarded run, beam 4
- `46241876367`: guarded run with beam 2 on the feature branch
- `46243585562`: final verification from `main`
