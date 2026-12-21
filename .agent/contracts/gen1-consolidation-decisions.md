# gen1-consolidation: one decision page

Date: 2026-12-10. Queue made with `queue new gen1-consolidation ... --min-free-mb 5000`, status draft. Not approved, no branch made, zero `src/` edits.

## Part A results

| Check | Result |
| --- | --- |
| `com.leko.enforcer` | restarted 13:34:14, pid 24531, running the 2026-12-09 20:20 build (no `src/` change since, so newest) |
| `com.leko.daemon` | running, pid 55622 |
| `com.leko.pill` | running, pid 48857 |
| Dirty tracked files | `.agent/features.json`, `.agent/plans/ACTIVE.md`, `.claude/locks.json`; no source or config file dirty; left as is |
| Untracked | `.agent/opt/` (404 KB of Speed Lab results) and the new queue files |
| Free SSD | 7,175 MB (over 6,500, so nothing pruned) |

## Queue-level choices

| # | Choice | Recommended |
| --- | --- | --- |
| Q1 | Branch | Make `feat/gen1-consolidation` from `main` right before `queue open` (main has no dirty source) |
| Q2 | Test command per contract | Targeted `cargo test --release --locked -p <crate>` lines with `Verify-Timeout:` 1800 / 1800 / 1200 s; never the UI suite (it cannot fit the run limit) |
| Q3 | Disk | Keep the 5,000 MB floor. Release builds and packing can eat about 2 GB, so prune stale `target/release/deps` test files only if a `queue next` refuses for disk, after asking you |
| Q4 | Live swap | Nothing in the queue touches live binaries, the live model folder or `main`; swap and merge are one step you approve after `[queue ready-to-merge]` |

## Contract 1: harvest-glide-q8 (12 criteria)

| # | Choice | Recommended |
| --- | --- | --- |
| 1a | The lab branch changes 36 files under `glide/src/msi/` | Lift the "do not touch glide/src/msi/" rule for this merge and the container code only; the q8 work cannot land otherwise |
| 1b | Where to pack | A lab folder `target/glide-lab-model/` with the live FP16 `.glidem` linked read only; `pack-q8` refuses the live folder |
| 1c | The ~680 MB saving (a guess until measured) | Comes only when you approve deleting the FP16 file after the swap; never inside the queue |
| 1d | Container layout | Version 3 of the existing q8 format, only with `--self-contained`; v2 files still load, FP16 fallback kept |
| 1e | `.gitignore` | Add `*.glidem`, `*.glidem-q8`, `*.krokom`, `*.onnx`, `*.alk` (none are covered today) |
| 1f | Int8 token embeddings (51 MB more) | No, not in this queue |

## Contract 2: harvest-kroko-and-alkove (13 criteria)

| # | Choice | Recommended |
| --- | --- | --- |
| 2a | Alkove fork URL | Present in the handoff: `https://github.com/Detractless/alkove` at `9eeb44b`, `fma` on; nothing to paste |
| 2b | Idle timeout is shared with the isolation worker | Split it: speech 15 s, isolation keeps 300 s under a new setting |
| 2c | Sherpa | Remove fully (FFI, oneshot CLI, CI install step), no fallback |
| 2d | No `.krokom` model exists yet | One read-only run of the packer in `~/Projects/msi-kroko-stt`, output into the Leko model folder; needs your OK because of the "don't touch" rule |
| 2e | Parity reference | The 3 tracked corpus clips must match today's sherpa text byte for byte (baseline copied into a tracked fixture first) |
| 2f | 12 of 12 gate | Run the ignored `gain_first_gate` with `--ignored` inside the verify command |
| 2g | Open `kroko-background-dictation` contract | Leave it alone |
| 2h | Speed or RAM gates | None (Speed Lab owns them) |

## Contract 3: multi-turn-voice-router (10 criteria)

| # | Choice | Recommended |
| --- | --- | --- |
| 3a | How history reaches the router | As GLiDE state through the existing `route_turn_with_state`; empty history keeps today's prompt byte for byte |
| 3b | History size | Last 12 turns, matching the pill |
| 3c | Clearing | `thread_end`, `stop`, `ptt_cancel` clear; `hush` keeps; no time expiry |
| 3d | Seals | Edits to a pending draft are free; once applied, loosening goes through `allow_edit` (refused while sealed), tightening allowed |
| 3e | Scope | Block sites and length only, with a new spoken length parser; custom rules and schedules later |
| 3f | Where code goes | New `voice_rs/src/dialog/` folder (`voice_rs/src/` already has 8 files) |

## To approve

Type: `/contract queue open gen1-consolidation` with your go-ahead words. The 3 drafts are in this folder: `harvest-glide-q8.md`, `harvest-kroko-and-alkove.md`, `multi-turn-voice-router.md`.
