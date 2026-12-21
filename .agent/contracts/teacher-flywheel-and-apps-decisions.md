# Teacher flywheel + full app discovery — probe findings and decisions

- Date: 2026-12-12. Commit `4369dbe` on `main`, even with `origin/main`. Read-only probe: 0 `src/` edits, 0 builds, no contract opened.
- Companion file: [current-responses-review.md](current-responses-review.md), which audits every reply Leko gives today.
- `file:line` references were checked by the probe agents. Lines marked "(guess)" were not re-checked.

## 0. Where things stand

- `main` is at `4369dbe` ("Trim voice main.rs to its 348-line limit"). Only `.agent/*` and `.claude/locks.json` are dirty.
- The `reply-thumbs` contract is closed (`dc31e38`, `b8614a8`, `bc50e32`).
- **`reply_ratings.jsonl`** has 31 rows, 15 of them thumbs-down. Written at `ui/src/native/thread/reply_thumbs/reply_ratings.rs:63-100`.
  `{"v":1,"rated_at_ms":…,"rating":"up|down","reply_id":"…","query":"…","reply":"…","earlier":[{"query","reply"}],"note":"…"}`
- **`decision_log.jsonl`** has 431 rows. Written at `voice_rs/src/turn_context.rs:72-85`, called from `replies.rs:196-209`.
  `{"engine":"glide","utterance":"…","outcome":"…","path":"…","sub_label":"…","stage0":"…","weak_moment_abort":false}`
  - The row has **no `v`, no timestamp, no turn id and no reply id**.
  - Canned replies, UI words and `before_route` turns write no row.
  - A rating can only be joined to its decision row by matching the query text.
- `~/Library/Application Support/Leko/maeve-dialogue.toml` is byte-identical to `voice_rs/dialogue/maeve.toml`.

## 1. Findings — full Mac app discovery

| Today | Where |
|---|---|
| Scans `/Applications` and `~/Applications`: the top level, plus 1 plain subfolder level. It never looks inside `.app` bundles. | `voice_rs/src/dialog/setup/installed_apps.rs:46-93` |
| Gets each bundle id from `Info.plist` with a hand-written plist reader (XML and binary). | `installed_apps.rs:87`, `plist_read.rs` (110 lines) |
| Never scans `/System/Applications`, `/System/Applications/Utilities`, or anything deeper. | — |
| Running apps come from `ps -axo comm=`, refreshed per catalog load, not per turn. | `dialog/setup/running_apps.rs:17-28` |
| **The cap.** `const APP_CHOICES: usize = 5;` then `.take(APP_CHOICES)`, with running apps first. "Type app name…" is the sixth chip, from the toml. | `conversation/mod.rs:20,30`; `maeve.toml:991-995` |
| A test pins the 6 options. | `voice_rs/tests/dialogue_spec/flows.rs:121-123` |
| Matching is a whole-word, case-insensitive substring match only, and ignores names under 3 characters. There are no app aliases and no fuzzy matching. When several apps match, all are taken. | `dialog/slots/target_slot.rs:45-88` |
| No disk cache, no mtime key and no timing. The catalog is cached in memory and refreshed on a background thread at startup and on reset. | `installed_apps.rs:21-24`; `conversation/mod.rs:66-72,132` |
| The footer `‹ / ›` wraps with `rem_euclid`. The UI has no count cap that we found, and shows `label n/N` when there are 3 or more options. | `ui/src/native/footer/mode.rs:115-120`; `layout.rs:38` |

On this Mac: 22 top-level apps in `/Applications` and `~/Applications`, plus 61 in `/System/Applications` and its Utilities folder. That is 83 apps, which matches the count you gave.

**Footer cap claim.** The response audit says the footer allows at most 12 options and 80 characters per label (`footer.rs`). I could not find that limit in code. The only "12" I found is `ui/src/native/footer/layout.rs:213`, a height test. If the limit exists, the build has to lift it.

Crates in `Cargo.lock` that could help: `walkdir 2.5.1`, `strsim 0.11.1`, `unicode-normalization`, `objc2-app-kit` (ui crate only). Using `strsim` from `voice_rs` means adding one dependency edge for `leko-voice` in `Cargo.lock`; no new crate is downloaded. **My recommendation: write a small edit-distance function (about 30 lines) instead,** so `Cargo.lock` doesn't change at all.

## 2. Findings — routing order and where the Teacher goes in

One turn, in order (`voice_rs/src/replies.rs`):

1. `handle_text_turn` `:108`, then `turn_body` `:132`. Voice, typed and picked turns all share this path.
2. Canned greeting or ack, matched on the exact phrase: `:149-162`. No GLiDE call and no log row.
3. UI words: `:163-176`.
4. Browser-guard answer: `:178-181`.
5. `turn_steps::before_route` (`dialog/actions/turn_steps.rs:111`): yes/no answers and slot fills for an open question. Called at `:185-188`.
6. **GLiDE:** `ctx.dialog.route_in` `:191`, which calls `glide/src/pass_k/guards.rs:23`, then `stages.rs:254`.
7. Decision log `:196-209`, then dispatch `match` `:222-241`, then speech `:246`.

What GLiDE outputs:
- **Tier 1:** `change_state`, `inspect_state`, `conversation_or_help`.
- **Tier 2:** `create_rule`, `edit_rule`, `delete_rule`, `request_pass`, `change_ui_setting`, `check_countdowns`, `list_rules`, `check_blocked_status`, `check_passes`, `explain_term`, `ask_capability`, `practical_focus_help`, `coaching_or_venting`.
- **Out-of-scope split:** `unsupported_feature_request`, `emotional_venting_or_hyperbole`, `gibberish_or_aborted` (`glide/src/pass_k/prompts.rs:30-74`).
- **There is no `unclear` label.**
- The margin (top-1 minus top-2) is computed in `glide/src/scoring.rs:89-121`, but **it is not returned** in `TurnRouteOutcome` (`stages.rs:20-40`).
- Uncertainty only shows up in the path string: `tier1_top2_tier2_loopback`, or borderline scope (`stages.rs:208`).

**Recommended priority order, with no tug-of-war with GLiDE:**

| # | Layer | Why here |
|---|---|---|
| 1 | Canned, UI words, browser guard, `before_route` (unchanged) | An open question ("Which apps?", "Yes/No") must never be taken over by a learned pattern. |
| 2 | **`learned_playbook.toml`**, inserted at `replies.rs:188`→`:191` | Runs before GLiDE. It matches on the normalized utterance, or on `(prev_node, pattern)`, and only entries whose `spec_version` is current. |
| 3 | GLiDE (unchanged) | Runs only when no playbook entry matched. |
| 4 | **Teacher escalation**, after `:194` and before the log | Fires on `unsupported_feature_request`, on `gibberish_or_aborted` except cancel or weak-moment exits, and on loopback or borderline paths. For a true margin trigger, add `margin: f32` to `TurnRouteOutcome`; `stages.rs` has 319 lines, 31 to spare. |

**Safety rule: the playbook and the Teacher never write state themselves.** A playbook hit gives back one of two things:
- **(a)** an *answer template* that uses only the allowed live variables; or
- **(b)** a *route*: a `(label, sub_label, canonical_utterance)` triple that goes into the same dispatch `match` at `:222`.

So every rule change runs through the handlers that exist today, and weakening still passes `allow_edit` at the current gated call sites:
- `seal_gate/gated_change.rs:54`
- `dialog/applied_edit.rs:133`
- `undo_step.rs:100`
- `true_ladder/add_pass.rs:63`
- `custom_rules/pack_change.rs:162`

Some writes skip `allow_edit` by design, and the Teacher must not widen them:
- **New rules** (`apply_rule.rs:3`, "a new block only adds limits"): always a tighten, so this is fine.
- **Pill settings and mute** (`turn_context.rs:110-150`, `mute_setting.rs:70-80`): these are not rule changes.
- **Pass and usage state saves** (`core/src/services/pass_state.rs`, `usage_state.rs`): the probe did not trace their callers, so the build should confirm they are only reached after a pass has been granted.

## 3. Findings — Teacher transport (no `Cargo.lock` change)

- `reqwest` is used only as a `daemon` dev-dependency. `ureq` comes in only through `leko-glide` → `ort`. **`voice_rs` has no HTTP or TLS crate.**
- **A guard test forbids adding one:** `voice_rs/tests/site_candidates/main.rs:161-165` fails if `voice_rs/Cargo.toml` mentions reqwest, ureq, hyper, curl or similar.
- The repo has no secrets, API keys or keychain code. `/usr/bin/curl` and `/usr/bin/security` are on every Mac.
- A timeout runner already exists: `run_with_timeout` (`voice_rs/src/audio.rs:234`).

**Recommended transport:** run `/usr/bin/curl` as a child process from one file (`voice_rs/src/frontier/cloud_call.rs`).
- **API key:** read with `/usr/bin/security find-generic-password -s leko-teacher -w` at call time, so it lives in the Keychain. Don't use environment variables, because an app launched from the GUI doesn't get your shell's variables.
- **Key handling:** pass the key to curl on stdin (`curl -K -` with a `header = "x-api-key: …"` line). It never goes in argv, logs or `decision_log`.
- **Time limit:** 2.5 s for the live answer. If the key is missing, the Mac is offline or the call times out, give today's local fallback reply and append the turn to `teacher_queue.jsonl` for a later batch run.
- **New guard test:** the string `curl` appears only in `frontier/cloud_call.rs`. The `site_candidates` guard keeps passing untouched.

## 4. Findings — version lock and drift

The core enums (exhaustive `match` with no `_`):

| Enum | Where | Variants |
|---|---|---|
| `Target` | `core/src/models/target.rs:16` | 7 variants, plus `DeviceAction` |
| `TimeBasedSchedule` | `schedule.rs:20` | 4 variants |
| `UsageLimit` | `schedule.rs:89` | 2 variants |
| `Seal` | `seal.rs:24-55` | 10 variants |
| `Pass` | `pass.rs:32` | 2 variants, plus `PassRequirement`, `PassLength`, `PassCap` |
| `Penalty` | `penalty.rs:5` | 1 variant |
| `ChangeDirection` | `edit_gate.rs:8` | Tighten, Weaken, Pause, Delete |
| `EditDecision` | `edit_gate.rs:22` | Allowed, Blocked, Queued |

- Truth-table tests exist (`core/tests/native_seals.rs:32-199`), but there is **no exhaustive-match test and no hash** over `edit_gate`.
- The one golden hash test (`core/tests/native_shape.rs:59-95`) covers 26 legacy paths, not `domain` or `models`.
- `leko-terms.json` and `leko-ladder.json` are compiled in with `include_str!`:
  - `dialog/term_help/terms.rs:9`
  - `true_ladder/ladder.rs:12`
  - `ui/src/native/term_hints/term_spans.rs:8`
- `docs/spec/` does not exist.
- There is no `spec_version` anywhere.
- `sha2` is already a dependency of both `core` and `voice_rs`.

**Recommended lock:**
- **`core/src/capability/`**, a new folder:
  - `mod.rs`
  - `manifest.rs`: one exhaustive `match` per enum, which returns `(capability_tag, variant_name, one-line fact)`. A new variant then **fails to compile** until the manifest lists it.
  - `gate_table.rs`: runs `allow_edit` over every `ChangeDirection` × seal kind × satisfied/unsatisfied, giving a fixed table of `EditDecision` values.
- **`core/tests/capability_lock.rs`:**
  - hashes each capability tag separately: `targets`, `schedules`, `usage`, `seals`, `passes`, `penalty`, `edit_gate`, `terms`, `ladder`, `dialogue`;
  - compares each hash with `[capability_hashes]` in `docs/spec/teacher_policy.toml`, read with `include_str!`.
  - **Any mismatch fails `cargo test`**, and the error message names the tag and says to bump `spec_version`.
- **Stale marking:** each playbook entry lists the tags it `touches = ["seals", "passes"]`.
  - At load, entries whose tags have a changed hash are marked `stale` and skipped. All other entries stay live.
  - A headless test in `voice_rs` proves this with a fixture playbook.

## 5. Size and folder limits

| File / folder | Now | Note |
|---|---|---|
| `voice_rs/src/main.rs` | 348 | Only one line to spare. **Add no logic here**; at most one `mod` line, or none if the new module goes through `lib.rs`. |
| `voice_rs/src/replies.rs` | 337 | 13 lines to spare. The playbook and escalation hooks must be about 6 lines of calls in total, so move the logic into `frontier/`. |
| `voice_rs/src/` | 6 counted files + `main`/`lib` | New features go in **new subfolders** (`frontier/`, `app_catalog/`), not loose files. |
| `glide/src/pass_k/stages.rs` | 319 | +1 field for `margin` is fine. |
| `turn_steps.rs` 307, `ui/.../footer/layout.rs` 323, `thumb_row.rs` 346 | near the cap | Don't grow them. |
| `voice_rs/src/dialog/setup/` | 5 files | Keep `installed_apps.rs` as a thin re-export to `app_catalog/`. |

## 6. Recommended split: one queue, 3 contracts

I'm recommending 3 rather than 2 because only the last one touches the network. That way the first two each close on an offline `cargo test` run that passes.

1. **`full-app-discovery`** (local only)
   - `voice_rs/src/app_catalog/`:
     - `scan.rs`: depth-3 scan of `/Applications`; also `~/Applications`, `/System/Applications` and `/System/Applications/Utilities`.
     - `bundle_names.rs`: plist names plus aliases, using the lab's `NICKNAMES` table.
     - `running.rs`: `ps`.
     - `name_match.rs`: normalize, then exact or alias, then token or prefix, then edit distance ≥ 0.8. A tie within 0.05 goes to the `pick_app` chips.
     - `scan_cache.rs`: keyed by the mtime of each root and each bundle.
   - **Footer:** drop `.take(APP_CHOICES)`. Running apps first, then all the rest, then `Type app name…`.
   - **Evidence:**
     - temp-dir fixtures for depth, XML and binary plists, aliases and fuzzy matching;
     - an ordering test;
     - a cache test that times a warm lookup at under 1 ms;
     - update `flows.rs:121-123`.
2. **`teacher-spec-lock-and-playbook`** (local only)
   - `docs/spec/teacher_policy.toml` and `core/src/capability/` with its lock test.
   - In `voice_rs/src/frontier/`:
     - `playbook_store.rs`: TOML, with an atomic write like `mute_setting.rs`;
     - `playbook_match.rs`;
     - `live_vars.rs`: `{local_time}` from `rule_view.rs:145`, a new `{local_day}`, `{active_rules_summary}` from `setup_answers.rs:64`, `{rule_time_left}` from `setup_answers.rs:22`, `{app_local_status}` from `app_catalog`.
   - The hook before GLiDE in `replies.rs`.
   - `decision_log` gets `v`, `ts_ms`, `turn_id` and `spec_version`.
   - **Evidence:** a playbook hit answers with no GLiDE call; a stale entry is skipped; a route entry still goes through the gate (a sealed rule stays blocked).
3. **`live-teacher-and-flywheel`** (network, opt-in)
   - `frontier/escalation_gate.rs`, `cloud_call.rs` (curl and Keychain), and `teacher_reply_check.rs` (the local validator, see 7c).
   - The `margin` field.
   - An offline grader for thumbs-down rows that writes:
     - priority overrides;
     - `flywheel_router.jsonl` and `flywheel_talking.jsonl`.
   - **Evidence:** a fake curl on `PATH` returns a fixed JSON reply; offline falls back and adds the turn to the queue; the key never appears in argv, which a test checks with `ps`; the validator rejects a reply that explains an outside app.

## 7. Proposed `docs/spec/teacher_policy.toml`

```toml
spec_version = "2026.12.1"
[capability_hashes]   # filled by the lock test; one per tag
targets = "…"; schedules = "…"; usage = "…"; seals = "…"; passes = "…"
penalty = "…"; edit_gate = "…"; terms = "…"; ladder = "…"; dialogue = "…"

[live_vars]   # the ONLY values a Teacher reply may contain besides spec facts
allowed = ["local_time", "local_day", "active_rules_summary", "rule_time_left",
           "app_local_status", "next_rule_change", "pass_left_today"]

[knowledge_ceiling]
# Answer only from (a) Leko's spec below and (b) the local Mac snapshot in the prompt.
# Pretend you have never seen the internet.
sources = ["leko_spec", "local_snapshot"]
third_party = "Say only what Leko sees on this Mac (installed / running / blocked by which rule). Never say what an app or website is or does."
example = { user = "What is FluidVoice?", reply = "I see FluidVoice installed and running, and no rule blocks it. I don't know what individual apps do." }

[hard_refusals]   # one plain sentence, no pretending, offer the nearest Leko thing
online = ["web search", "find a URL", "weather", "news", "trivia", "facts about the world"]
device = ["iPhone or iPad", "notifications only", "other people's devices"]
writing = ["essays", "emails", "homework answers"]

[reply_rules]
sentences = "1-2, spoken-friendly, no markdown, no lists, no emoji"
time = "relative first: 'for the next 40 minutes', 'until 5:30 PM today'; say 'tomorrow' across midnight"
numbers = "correct plurals: 1 minute, 2 minutes"
agency = "never say I changed/set/turned on; for a change give the command: say \"turn on Study Time\""
seals = "never suggest a way around a seal; weakening a sealed rule means asking to unseal and meeting the seal"
unknown = "if neither source answers it, say you don't know and what Leko can do instead"

[teacher_output]   # JSON the Teacher must return; anything else is discarded
kind = ["answer", "route", "abstain"]
fields = ["template", "label", "sub_label", "canonical_utterance", "pattern", "touches", "confidence"]
```

**7a. Playbook entry (`learned_playbook.toml`):**
- `pattern`, plus an optional `prev_node`;
- `kind`: answer, route or abstain;
- the `template` or `route`;
- `touches`, `spec_version` and `source` (teacher, or rating:`<reply_id>`);
- `status`: live, pending or stale;
- `created_ms` and `hits`.

**7b. Flywheel rows** are tied to a version and to local context:
- **`flywheel_router.jsonl`:** `{v, spec_version, utterance, prev_node, snapshot_hash, label, sub_label, source}`.
- **`flywheel_talking.jsonl`:** `{v, spec_version, snapshot{…allowed vars only}, utterance, template, filled_reply, source}`.

**7c. The knowledge ceiling is checked mechanically, not just asked for in the prompt.** `teacher_reply_check.rs` rejects a Teacher reply when:
- it holds a URL, or any number or time not found in the snapshot;
- it names a product that isn't in the spec, the local app catalog or the active rules;
- it has more than 2 sentences, or any markdown;
- it uses a `{var}` that isn't in `allowed`;
- it makes a change claim, using the gate regex from the void benchmark.

A rejected reply falls back to the local reply and is queued for review.

## 8. Decisions for you (one recommended answer each)

| # | Decision | Recommended |
|---|---|---|
| D1 | How to split the work | One queue of 3 contracts, in the order of section 6. |
| D2 | Transport | `/usr/bin/curl` child process, API key in the Keychain through `/usr/bin/security`; no `Cargo.lock` change. |
| D3 | Teacher model | `claude-sonnet-5-5` for live turns, to stay within the 2.5 s limit. `claude-opus-5-5` for the offline thumbs-down grader. |
| D4 | Live wait budget | 2.5 s, then the local fallback reply, with the turn queued for a batch run. |
| D5 | What goes to the cloud | Opt-in setting, off by default. Send the utterance, `prev_node`, active rule names, and only the app names the utterance mentions plus the running apps. Never the full installed list, never site history. |
| D6 | When learned entries go live | `answer` and `abstain` entries go live right away, if the validator passes them. `route` entries that lead to an action start as `pending` and go live after a thumbs-up or your review. |
| D7 | App footer | Every installed app: running apps first, then A-Z, then `Type app name…`. |
| D8 | Joining logs | Add `turn_id` to the decision row and pass it to the card, so a `reply_id` maps to its decision row. This needs a small `ui` change. |
| D9 | Matching across the four app folders | 83 apps today, deduplicated by bundle id. If two apps share a name, say both with their folder ("TextEdit in Utilities"). |

## 9. Not verified

- The 12-option / 80-character footer cap (see section 1).
- Whether `cargo build --offline` resolves without changes. This matters only if you reject D2.
- The callers of the pass and usage state saves.
- The Pomodoro text line numbers in `schedule_eval.rs` (the audit marks them as approximate).
