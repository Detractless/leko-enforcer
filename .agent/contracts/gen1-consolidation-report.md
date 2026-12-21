# gen1-consolidation: queue report

Date: 2026-12-10. Status: `[queue ready-to-merge]`. All 3 contracts closed on live passing runs, 35 of 35 criteria with evidence. Branch `feat/gen1-consolidation`; `main`, the live binaries and the live FP16 `.glidem` are untouched.

## Results

| # | Contract | Criteria | Checkpoint | Live run |
| --- | --- | --- | --- | --- |
| 1 | harvest-glide-q8 | 12 of 12 | `0772b1b` | `cargo test --release --locked --jobs 2 -p leko-glide` with `LEKO_GLIDE_Q8_GATES_DIR=target/glide-lab-model`, about 10 min |
| 2 | harvest-kroko-and-alkove | 13 of 13 | `140953e` | `-p leko-voice` plus `--ignored gain_first_gate`, with `LEKO_KROKO_MODEL_DIR=~/Projects/msi-kroko-stt/models`, about 1.5 min |
| 3 | multi-turn-voice-router | 10 of 10 | `30292d7` | `-p leko-voice`, about 1 min |

After all 3, the glide guardrails and `harvest_q8` tests were run again: 14 of 14 pass. Live FP16 SHA-256 still starts `ba5d0dc332bba5ac` (unchanged). Free SSD at the end: 9,468 MB.

## Contract 1: harvest-glide-q8 (12)

- AC-001 lab commit `21f2ff3` merged without conflicts; every leko-glide test passes.
- AC-002 two-file q8 matches FP16 on all 12 verdicts (max prob diff 0.015 or less).
- AC-003 `pack-q8 --self-contained` writes a v3 file that answers on Metal and CPU with no FP16 file present.
- AC-004 self-contained and two-file q8 are bit for bit equal on each backend.
- AC-005 `pack-q8` usage errors exit 2 on stderr; packing is deterministic.
- AC-006 loader order v3, then v2 + FP16, then FP16; bad q8 files are named and never overwritten.
- AC-007 a failed pack leaves no partial or temp file.
- AC-008 the Facts Blob reaches the q8 model whole (0 characters trimmed).
- AC-009 no model file tracked; `.gitignore` covers the 5 model endings; no tracked file over 2 MiB.
- AC-010 `pack-q8` refuses the live model folder; live FP16 SHA unchanged.
- AC-011 FP16 parity passes (`--limit 0.001`).
- AC-012 layout rules hold for changed glide files.

Measured: v3 file 489,996,288 bytes; deleting the FP16 file later saves 686,387,200 bytes compared with v2 plus FP16.

## Contract 2: harvest-kroko-and-alkove (13)

- AC-001 `msi-kroko-stt` pinned at `218e57a`; `sherpa_ffi.rs`, `oneshot.rs` and the CI sherpa install removed.
- AC-002 the 3 corpus clips match the recorded sherpa transcripts byte for byte.
- AC-003 the persistent worker reaps its children after cancel and kill.
- AC-004 15 s decode timeout; cancel returns within 1 s.
- AC-005 a missing or broken `.krokom` gives one plain error naming `LEKO_KROKO_MODEL_DIR`; nothing is written.
- AC-006 speech unloads after 15 s; isolation keeps 300 s under `LEKO_ISOLATION_IDLE_UNLOAD_SECONDS`.
- AC-007 an idle unload never stops a running decode.
- AC-008 alkove from `Detractless/alkove` `9eeb44b` with `fma`.
- AC-009 quiet-turn gate 12 of 12 (`--ignored`).
- AC-010 isolation verdicts match `python_reference.json` (also after reload); every sample within 6e-5 of the old rev (measured worst about 1e-6).
- AC-011 the turn watchdog still returns the pill to idle.
- AC-012 Bluetooth output tests and protected paths hold.
- AC-013 layout rules hold; no model file tracked.

## Contract 3: multi-turn-voice-router (10)

- AC-001 a follow-up fills the pending draft's site and length.
- AC-002 a correction replaces the length and keeps the site.
- AC-003 "Add Reddit too" adds a second site to the same draft.
- AC-004 spoken lengths are read; unknown lengths are asked again.
- AC-005 history clears on thread end, stop and cancel, and survives a hush.
- AC-006 history keeps the last 12 turns.
- AC-007 the existing context test passes untouched.
- AC-008 loosening a sealed block goes through `core::allow_edit` and is refused; tightening is allowed.
- AC-009 empty history gives today's router prompt byte for byte.
- AC-010 Facts Blob and blocker extension untouched; layout and dash rules hold.

Owner notes followed: `youtube.com/shorts` stays a section target, and the applied rule ID is kept in the thread state.

## Changes to existing tests (none loosen a limit)

- `glide/tests/guardrails.rs`: the old MSI guard now ends at `a07856f`, where decision 1a lifted it. To keep 8 files per folder, the 2 lab data files moved to `glide/tests/data/q8/` and `parity_math.rs` moved to `glide/tests/parity_math/main.rs`. The closed contract `native-leko-glide-rust` still names the old `parity_math.rs` path.
- `voice_rs/tests/guardrails.rs`: allows the one new lock package `msi-kroko-stt`; drops the `glide/src/msi` entry (decision 1a).
- `voice_rs/tests/isolation_worker/parity.rs`: the exact SHA checks are replaced by verdict plus 6e-5 tolerance (as AC-010 asks). Old-rev output is stored as 24-bit fixed point (`.s24`, error at most 6e-8) so every file stays under 2 MiB.
- `isolation_worker/stream_fixtures.rs`: batch samples now come from a fresh run instead of the old SHA; a stream must still equal its batch exactly.
- `stt_persistent_worker.rs`: the sherpa debug-print test is removed; the oneshot comparison now compares with `msi_kroko_stt` run directly.
- `maeve_replies.rs`: the Parakeet retry assertion is gone; the mock router now reads only the latest user message.

## Behavior changes to know about

- A digital-silence clip now gives empty text (Kroko alone said "Mm.").
- No second-opinion Parakeet transcript on doubtful turns; it only existed through sherpa (decision 2c).
- `.github/workflows/dictation-benchmark.yml` is now a manual build and model-free test job; the Python sherpa benchmark is gone, and `docs/dictation-benchmark-handoff.md` still describes it. Not run on GitHub.
- The live Leko model folder has no `.krokom` yet; tests used the read-only `~/Projects/msi-kroko-stt/models` copy. The live swap needs the `.krokom` in `~/Library/Application Support/Leko/models`.

## Not verified

- The real GLiDE model with history in the prompt (contract 3 tests use a scripted router), and the queued-delay seal path.
- Nothing ran on the real pill (no on-screen tests).
- `glide/tests/data/policy_pack_report.json` is rewritten by a test with score shifts under 1e-5; it was reset each time, not committed.

## Left for the owner after the queue

1. Merge `feat/gen1-consolidation` into `main` and swap the live binaries (new inode swap).
2. Put `kroko-asr-xl-en.krokom` in the live model folder.
3. Delete the old FP16 `.glidem` and move the self-contained q8 file in (saves 686 MB).
