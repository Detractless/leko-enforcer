# Vocabulary Migration Audit, Step 1

This audit is read only. No Rust, Python, CLI, test, config, or existing doc file was renamed or edited. The only new files are this report and [USER_VOCABULARY.md](USER_VOCABULARY.md). A brief pointer was added to `UNIFICATION_PLAN.md`. No `AGENTS.md` or `CLAUDE.md` exists at the repository root.

Scope: `/Users/calibro/Projects/leko-enforcer` on branch `main`. Method: source review of types, schema keys, payloads, CLI, voice routing, docs, comments, plus file and directory counts. Skipped `.git`, `target`, `node_modules`, `__pycache__`, and `.agent` caches.

## Summary

The five pillars exist only partially and under older names. No canonical `[Modifier + Noun]` spec existed before Step 1. Strongest matches are Always-On Schedule, Routine Schedule, No Pass, Timed Pass, Limited Passes, Unlimited Passes, No Seal, and the device actions Lock, Logoff, Shutdown. Clear gaps are Community-Linked Apps and Websites, Live Sync, Pomodoro Schedule, Engagement Pass, Restart Seal, a unified TARGET, a first-class PENALTY, a first-class PASS, and a `restart` device action.

The most important naming drift is that `Door` means PASS, `Lock` means SEAL, and rule kinds such as `always`, `everyOpen`, `outsideHours`, `minutes`, `opens`, and `session` mean SCHEDULE. The daemon verdict `PENDING` means a challenge page, not a PASS.

## 1. Rust and Python types

| Location | Current term | Pillar | Finding | Status tag |
|---|---|---|---|---|
| `core/src/models/specs.rs:58` | `Pass` | PASS | Compatible base type, but optional only at `:146` | `[PARTIAL]` |
| `core/src/models/specs.rs:68` | `Earn` | PASS | Earning rules, no engagement or typed pass | `[PARTIAL]` |
| `core/src/models/specs.rs:48` | `Door` | PASS | Wall, wait, sentence, key, practice, walking | `[PARTIAL]` |
| `core/src/models/specs.rs:26` | `Lock` | SEAL | `sealedUntil`, `sealedAt`, not a device lock | `[PARTIAL]` |
| `core/src/models/specs.rs:98` | `DeviceAction::{Lock,Logoff,Shutdown}` | TARGET | Three of four actions, no Restart | `[PARTIAL]` |
| `core/src/models/specs.rs:135` | `BlockSpec` | TARGET / PENALTY | Targets split across apps, sites, device | `[PARTIAL]` |
| `core/src/models/specs.rs:164` | `RoutineSpec` | SCHEDULE | Routine days and windows exist | `[IMPLEMENTED]` |
| `core/src/config/read_block.rs:22,154` | `always`, `everyOpen`, `outsideHours`, `minutes`, `opens`, `session` | SCHEDULE | Old schedule vocabulary | `[PARTIAL]` |
| `core/src/config/read_door.rs:36` | wall, wait, sentence, key, practice, walking | PASS | Partial pass mechanisms | `[PARTIAL]` |
| `core/src/config/read_key_lock.rs:77` | `sealedUntil`, `sealedAt` | SEAL | Seal timing exists | `[PARTIAL]` |
| `core/src/enforcement.rs:46` | `GuardAction::{None,Warn,Close}` | PENALTY | Browser enforcement action, not a unified penalty | `[PARTIAL]` |

Missing concepts in typed code: PENALTY as its own type, a first-class Rule with one TARGET, PASS as a first-class pillar, Restart, Pomodoro, community lists, Live Sync, engagement pass, partner password hash only in a config key.

## 2. JSON, config, and persisted schemas

| Location | Current key | Pillar | Finding |
|---|---|---|---|
| `core/src/io/zip_check.rs:19,73` | `general`, `blocks`, `practices`, `routines`, `decks`, `books` | Rule | Settings zip spelling |
| `core/src/config/read_block.rs:74` | `covers.apps`, `allAppsExcept`, `covers.sites` | TARGET | Specific, allow-only, websites |
| `core/src/config/read_block.rs:99` | `device` | TARGET | Whole Device action |
| `core/src/config/read_block.rs:151` | `rules[].kind,days,allowed,amount,per,scope,count,endsAt` | SCHEDULE | Time and usage rules |
| `core/src/config/read_door.rs:77` | `pass.length,minutes,scope,perDay,risingCost` | PASS / PENALTY | Timed pass plus rising cost |
| `core/src/config/read_door.rs:87` | `perDay:"unlimited"` | PASS | Unlimited Passes |
| `core/src/config/read_key_lock.rs:69` | `lock.level,partnerKeyHash` | SEAL | Partner password style |
| `core/src/config/read_door.rs:103` | `earn.minutesEach,maxPerDay` | PASS | Limited Passes |
| `src/daemon/policy_packs/config.json` | `mode`, `default_deny`, `shadow_mode`, `enabled_packs`, `hard_safety` | TARGET | Topic detection policy state |
| `src/daemon/policy_packs/*` | `effect`, `tree.gate`, `tree.intent`, `tree.boundary` | TARGET | Declarative topic packs |

No schema key named `penalty`, `pass`, `seal`, `pomodoro`, `community`, `live_sync`, or `restart` was found. Guess: `enabled_packs` lists `nsfw` and `streaming` with no matching pack files in `policy_packs`. Confirm before any cleanup.

## 3. API and IPC payloads

| Location | Payload | Finding |
|---|---|---|
| `src/daemon/server.py:71` | `/health`, `/api/status`, `/api/history`, `/api/evaluate` | Stable service endpoints |
| `src/daemon/server.py:100` | `url,html,title,text,dom_method,image_b64,force_evaluate,is_test,chunks,total_extracted` | Extension evaluation input |
| `src/blocker-extension/content.js:156` | `verdict:BLOCK`, `PENDING`, `policy_triggered`, `flagged_blocks` | `PENDING` means challenge, not PASS |
| `src/blocker-extension/background.js:127` | `EVALUATE_PAGE` | Extension message name |
| `enforcers/browser/native-messaging-hosts/com.leko.enforcer.json` | `com.leko.enforcer`, `allowed_origins` | Heartbeat host contract |
| `voice/core/ui_bridge.py:41` | `type=state,draft`, states `listening,thinking,speaking,confirmed,idle` | Minimal UI vocabulary |
| `voice/core/ui_bridge.py:112` | `action:window_closed` | UI action vocabulary |
| `core/src/enforcement.rs:46` | `GuardAction` | Warning and close actions |

No daemon payload carries Target, Schedule, Penalty, Pass, or Seal fields.

## 4. CLI commands and flags

Commands found in `cli/src/main.rs:19` and `cli/src/session/session_arguments.rs:96`: `session`, `voice`, `status`, `add-block`, `edit-schedule`, `edit-block`, `switch-off`, `settle`, `cancel`, `switch-on`, `settings`, `agent`, `enforce`.

Flags found in `cli/src/add_block/add_block_arguments.rs:124,157` and related modules: `--json`, `--id`, `--name`, `--app`, `--site`, `--device`, `--open-hours`, `--for`, `--days`, `--wait`, `--message`, `--always`, `--wall`, `--write`, `--zone`, `--rule`, `--add-app`, `--remove-app`, `--add-site`, `--remove-site`.

Drift: `--for` means ForMinutes, `--open-hours` means OpenHours, and voice `blocked_hours` is inverted to `--open-hours` in `voice/routing/intent_validation.py:64`. The CLI has no penalty, pass, seal, cap, typing, task, partner password, or restart verbs.

## 5. Voice router and verbalizer

| Location | Current term | Finding |
|---|---|---|
| `voice/routing/intent_router.py:14` | `tool_call,conversational,correction,status_check` | Router intents |
| `voice/routing/llm_router.py:32` | `add_block,start_session,switch_off,check_status` | Tool names |
| `voice/request_state/extraction.py:15` | `request_update` | Incremental request state |
| `voice/routing/llm_router.py:55` | `schedule_type:always,for_duration,open_hours,blocked_hours` | Old schedule values |
| `voice/routing/llm_router.py:78` | `device:lock,logoff,shutdown` | Missing restart |
| `voice/routing/llm_router.py:130` | `target_type:app,site,device` | Split target |
| `voice/session/runtime.py`, `voice/session/conversation.py` | `confirmation`, `pending` | Pass concept under old name |
| `voice/normalization/speech_text.py` | spoken number and time normalization | Needed for voice tags |

`UNIFICATION_PLAN.md:12,15` still names older CLI tools, so docs drift from current `main`.

## 6. Docs and comments

`MANDATORY_ENFORCEMENT_DESIGN.md:7,29,42` uses locked, unlock, and confirmation. `docs/voice-*.md` use lock, logoff, shutdown, open_hours, blocked_hours, target, confirmation, and pending. Comments in `core/src/models/specs.rs:31`, `core/src/config_time/due_time.rs:15`, and `cli/src/session/voice_phrase.rs:5` use seal in the SEAL sense. No existing doc defines the canonical [Modifier + Noun] Rule tree.

## 7. Size and directory violations, logged only

Files at or above 350 lines:

- `vectors/loosening-cases.json`: 11798
- `vectors/corpus.json`: 3550
- `Cargo.lock`: 3330
- `extension-vectors/leko-config-extended.schema.json`: 2434
- `vectors/enforcer-config-v2-schema.json`: 2247
- `extension-vectors/seal-cases.json`: 1730
- `extension-vectors/site-cases.json`: 1619
- `vectors/canonical-cases.json`: 1215
- `extension-vectors/session-cases.json`: 1188
- `LICENSE`: 674
- `src/page-regions/regions.mjs`: 350, protected Revision 8, must not be modified

Near limit, not violations: `voice/session/runtime.py`: 349, `voice/core/assistant.py`: 343, `voice/audio_io/capture_gate.py`: 343.

Directories above 8 immediate entries:

- `cli/tests`: 90
- `core/tests`: 42
- `docs`: 11 before this step, 12 after adding `docs/vocab/`

No existing code file or directory was refactored in Step 1. All new files in `docs/vocab/` are below 350 lines, and `docs/vocab/` holds 2 files.
