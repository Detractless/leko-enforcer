# Decisions: dialogue-and-flush-footer

Queue state: **draft**. Nothing is opened, no branch exists, and no file under `src/`, `voice_rs/`, `ui/`, `core/`, `cli/` or `daemon/` was changed.
To start: edit anything below, then type `/contract queue open dialogue-and-flush-footer`.

Contracts, in order:
1. [editable-maeve-dialogue-spec.md](editable-maeve-dialogue-spec.md): 19 criteria. One editable words file, plus the "Yes" bug fix.
2. [tab-candidates-and-site-list-import.md](tab-candidates-and-site-list-import.md): 13 criteria. Active tab, Most-used tab, and list parsing.
3. [native-pill-flush-footer.md](native-pill-flush-footer.md): 19 criteria. The 31 px footer bar and the pill animation fix.

---

## Step 0: leftover files (nothing discarded)

Last commit: `3a834f6 Term help in voice replies and dotted term tooltips in the pill` on `main`.

| What | Files | Kind |
|---|---|---|
| Changed, not saved | `.agent/features.json` (+238), `.agent/plans/ACTIVE.md` (+2124), `.claude/locks.json` (+423) | Agent bookkeeping, only additions |
| New, not saved | 59 older files in `.agent/contracts/` (for example `bluetooth-reply-audio*`, `custom-rules-and-mono-pill*`), plus `.agent/opt/` | Earlier contracts and decision pages |
| New from this draft | `dialogue-and-flush-footer.queue.json`, 3 contract `.md` files, 3 `.state.json` files, this page | This queue |

No code file is changed. All of this is real planning history, so it was left alone. **Settled:** these stay untouched and unsaved. None of them, including `.claude/locks.json`, goes onto `main` or the feature branch, so the branch holds only code and tests.

---

## Step 1: probe findings

### 1. File format (only crates already in `Cargo.lock`)
- `toml` and `serde` are already in the lock file, through the workspace. `serde_json` is too.
- No YAML or RON crate is present. Adding one would break the "no new package" guardrail.
- **Pick: TOML.** It allows comments, it is easy to hand-edit, and it has `[[array]]` blocks for options.

### 2. Hardcoded replies and dialogue state in `voice_rs/src/`
- There are about 200 spoken sentences across about 25 files, and no central text module. The full list is in the preview below.
- `PendingQuestion` (`dialog/actions/mod.rs:27-40`) has 7 kinds: `OfferBlock`, `OfferStart`, `Clash`, `Seal`, `Delete`, `FocusBlock`, `TurnOnFor`.
- `DialogueFrame` (`:58-66`) holds the pending question, a `BlockDraft`, the last rule, undo state and a 50 s expiry (`:75`).
- Transitions live in `turn_steps.rs`: `before_route` (`:108-144`), `answer_yes` (`:64-84`), `answer_clash` (`:91-105`) and `change` (`:238-269`).
- Two smells:
  - `turn_steps.rs:169` branches on the reply text (`starts_with("The seal blocks")`).
  - A second "You have N active rules" sentence lives in `turn_context.rs:178-190`.
- **The bug, traced.** "Do I have any rules?" goes to `setup_answers::inspect` (`:89`), then `rule_list`. That sets `OfferStart` (`:75`) and says "You have no rules yet. Want me to make one?" Then "Yes" goes to `answer_yes`. For `OfferStart` it says `ASK_START`: "Sure. Which site should I block, and for how long?" (`turn_steps.rs:70-73`, `block_draft.rs:12`). Leko's `Target` kinds (`core/src/models/target.rs:14-33`) are never asked about.
- About 40 test files check reply text. Contract 1 keeps their meaning, and updates the text through the old-to-new key table.

### 3. Active tab and Most-used tab without touching the extension
- The daemon already appends every page check to `<runtime_dir>/evaluations.jsonl` (`daemon/src/evaluate.rs:134-169`). The fields are `url`, `domain`, `verdict` and a few flags. There are **no timestamps**.
- The cli already reads the last row of that file (`cli/src/services/os_executor.rs:128-168`).
- The front app comes from `leko_platform_macos::frontmost()` (`platform/macos/src/applications.rs:151-263`). It uses NSWorkspace, and falls back to `lsappinfo`.
- voice has no HTTP client, and the repo has no AppleScript or Accessibility code.
- **Pick:**
  - Active tab = the last log row, only while a known browser is in front.
  - Most-used tab = the busiest other domain in the last 200 rows.
  - Read-only, the last 64 KB of the file only, with zero extension or daemon changes.
- **Known risk:** the last row can come from a background tab (for example a page that auto-refreshed). The user can pick another option. The real fix (an AppleScript tab read) would trigger a macOS permission prompt, so it is a follow-up.

### 4. `ui/src/native/` (the pill)

**Room in the folders**

| Folder | Files | Notes |
|---|---|---|
| `ui/src/native/` | 8 (**full**) | `card_flow.rs` 349 (**0 lines free**), `app.rs` 343, `controller.rs` 345 |
| `ui/src/native/thread/` | 8 (**full**) | |
| `ui/src/native/controller/` | 1 | `thread_actions.rs` 119 |
| `voice_rs/src/` | 8 (**full**) | `main.rs` 348 |
| `voice_rs/src/dialog/actions/` | 8 (**full**) | |

New code therefore goes in new folders: `ui/src/native/footer/`, `voice_rs/src/dialog/spec/` and `voice_rs/src/dialog/candidates/`.

**Messages between the two programs**
- Voice to pill: JSON lines on the pill's stdin (`voice_rs/src/main.rs:46-58`, built in `ui_bridge.rs`). The pill handles them in `controller.rs:229`.
  - Plan: `reply_card` gains `footer: {node, options:[{id,label,mode}]}`.
- Pill to voice: `{"action":...}` lines on stdout (`native/mod.rs:41,48`).
  - Voice reads them at `main.rs:81-90`, but **forwards only the action word**.
  - Plan: forward the raw line. Move that reader into `voice_rs/src/conversation/`, so `main.rs` does not grow.

**Key focus**
- `LekoNativePillPanel` (`panel.rs:26-38`) is a non-activating panel at level 25. Its `canBecomeKeyWindow` reads a `KEY_FOCUS` flag.
- `panel.focus()` (`:125-129`) activates the whole app. The footer must not call it.
- Plan:
  - Set the flag and call `makeKeyWindow` only while the type box is open.
  - Clear the flag the moment type mode ends.
  - Never activate the app.
- This keeps term-help AC-012 true: the front app stays in front and click-through is unchanged.

**The pill keeps animating after speech: root cause**
- `controller.rs:71` returns "speaking" while `hold_spoken && active && speech_done && resting`. So the 30 fps wave keeps running until the card closes.
- `hold_spoken` is cleared only on dismiss, silence or restore (`card_flow.rs:235,274,291`).
- Fix: `visual_state` returns the real state once speech is done. `hold_spoken` stays, because `dismiss` (`:233`) still uses it for the fade.

---

## Recommended choices (one answer each; edit before opening)

### Queue
| # | Choice | Recommended | Why |
|---|---|---|---|
| Q1 | Where the work happens | New branch `feat/dialogue-and-flush-footer` from `main`, made right when you open the queue | Keeps `main` clean until all 3 pass |
| Q2 | Words file format | TOML | Already in `Cargo.lock`, has comments, easy to edit |
| Q3 | File locations | Default compiled in from `voice_rs/dialogue/maeve.toml`; live copy in `~/Library/Application Support/Leko/maeve-dialogue.toml`; `LEKO_DIALOGUE_FILE` for tests | You edit the live copy; a broken edit can never silence Maeve |
| Q4 | "Under 1 ms" hot reload | The unchanged check (file time) is at most 1 ms (median of 1000); a real re-parse is at most 10 ms | Parsing ~250 sentences cannot reliably finish in 1 ms; checking can |
| Q5 | Build profile for tests | Debug for Contracts 1 and 2; one release pill build in Contract 3 | Disk is at 6.9 GB free (floor 5 GB); a second, release build tree would add a lot more (size not measured) |
| Q6 | Arrow keys | Left and Right cycle only while the pill already has key focus; chevrons and the scroll wheel always work | A non-activating panel cannot hear keys while another app is in front |
| Q7 | Upload picker focus | The system file picker takes focus while open; focus returns to your previous app when it closes | macOS requires it; the pill itself never activates |
| Q8 | On-screen pill suite | Once, in Contract 3's closing run (about 5 to 6 min, hands off) | Fast headless tests cover the logic before that |
| Q9 | Maeve's words | The preview below becomes the default file as written, after your edits | You approve the exact words before lock |

### Contract 1: editable-maeve-dialogue-spec
| # | Choice | Recommended | Why |
|---|---|---|---|
| 1a | Which strings move | All ~200 spoken sentences | A partial move leaves two places to edit |
| 1b | Router keyword lists | Stay in Rust | They are matching rules, not words Maeve says |
| 1c | Schedule for all 4 kinds | Website, App, Policy pack and Custom rule all go through `ask_schedule` | One flow; **risk:** packs and custom rules with a schedule is new apply work |
| 1d | `turn_steps.rs:169` text check | Replace with a typed result code | Editing a sentence must never change behavior |
| 1e | Live file | Loaded as written, never overwritten | Your edits survive updates |
| 1f | Missing or broken part | Default for each missing key; last good words for a broken file | One typo never silences a whole section |
| 1g | Two "You have N active rules" sentences | One shared wording (`rules.count`) | Same question, same answer |
| 1h | `pick_app` options | Top 5 apps, running first, plus Type app name… | Fits the 3+ chevron footer |
| 1i | Seal countdown length | **Settled: 10 minutes (600 s) on both paths**, one sentence "Sealed {name} with a 10 minute countdown seal." (Contract 1 AC-019) | A spoken "seal" reaches `confirm_steps` first (`turn_steps.rs:251`, 600 s); the 300 s in `gated_change.rs:18` is only the fallback |
| 1j | Old questions | Retire `ASK_START`, `ASK_SITE`, `ASK_LENGTH`, `ASK_HOW_LONG`, `ASK_TARGET`; keep `ASK_LENGTH_AGAIN`, `ASK_ANYTHING` | Replaced by `ask_target_kind`, `pick_*`, `ask_schedule` |

### Contract 2: tab-candidates-and-site-list-import
| # | Choice | Recommended | Why |
|---|---|---|---|
| 2a | Tab source | Read `evaluations.jsonl` directly | The cli already does; no HTTP client, no daemon change |
| 2b | Front app check | `leko_platform_macos::frontmost()` as a macOS-only path dependency | Already proven; adds no package |
| 2c | "Most used" window | Last 200 rows | The log has no timestamps |
| 2d | Limits | 256 KB per file, 200 sites, 20 topics | Keeps rules sane and reads instant |
| 2e | Upload bubble | Short list: "youtube.com, reddit.com and 3 more" | Clean user turn, no "uploaded" label |
| 2f | Topic list | One custom rule per topic | Matches spoken custom rules today |

### Contract 3: native-pill-flush-footer
| # | Choice | Recommended | Why |
|---|---|---|---|
| 3a | Where footer code lives | `ui/src/native/footer/` (7 files) + `controller/footer_actions.rs`; `card_flow.rs` untouched; folder added to guardrail list (`voice_rs/tests/guardrails.rs:146`) | Top folder is full and `card_flow.rs` has 0 lines free |
| 3b | Animation fix | In `visual_state`, moved to `controller/speech_rest.rs` with its own test | Root cause; keeps the dismiss fade |
| 3c | Pill to voice messages | `footer_pick`, `footer_text`, `footer_file`; voice forwards the raw line | Today the option id would be lost |
| 3d | Upload in tests | `LEKO_PILL_DEBUG` + `LEKO_PILL_TEST_OPEN_PATH` skips the real picker | Tests cannot click inside a system dialog |
| 3e | Scrolling | Mouse wheel: one option per notch; trackpad: one option per 24 points | Stops one swipe from flying through the list |
| 3f | Long labels | End in "…"; counter always shown | The counter tells you there is more |

---

## Test commands (fast, targeted, no model-speed gates)

All runs start with `export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS=2`.

**Contract 1**
```
cargo test --locked --jobs 2 -p leko-voice --test dialogue_spec --test guardrails --test maeve_replies --test turn_context_and_pass_k --test ui_bridge_and_idle --test setup_dialogue --test multi_turn --test term_help --test website_rules_voice --test pomodoro_restart_voice --test conversation -- --nocapture
```

**Contract 2**
```
cargo test --locked --jobs 2 -p leko-voice --test site_candidates --test dialogue_spec --test guardrails -- --nocapture
```

**Contract 3** (the only on-screen run in the queue)
```
cargo test --locked --jobs 2 -p leko-pill --lib -- --nocapture && cargo test --locked --jobs 2 -p leko-voice --test pill_footer_bridge --test dialogue_spec --test guardrails -- --nocapture && node --test tests/ui/test-pill-mono-palette.mjs && cargo build --release --locked --jobs 2 -p leko-pill && LEKO_PILL_BIN="$PWD/target/release/leko-pill" node tests/ui/run-ui-tests.mjs
```

Live binaries run from `~/bin/`, so test builds in `target/` never touch the running Leko.

---

## Risks
1. **Disk:** 6.9 GB free against a 5 GB floor. The queue pauses itself below the floor, and debug builds keep the cost down.
2. **New apply work:** a schedule on a policy pack or a custom rule has no apply path today. Contract 1 adds it, and it is the biggest unknown.
3. **Active tab accuracy:** the last checked page may be a background tab. It is offered, never auto-applied.
4. **Arrow keys:** they only work while the pill has key focus (Q6).
5. **Test churn:** about 40 test files compare reply text, and Contract 1 updates them through the key table. Their meaning must not change.

---

## Maeve's words: complete preview (edit here before lock)

How to edit:
- Change any text inside quotes.
- Keep `{placeholders}` exactly as written.
- Keep each reply to 2 sentences at most, with no long dashes.
- Option `label` is what the footer shows. `hears` lists other ways to say it.
- `mode` is `select` (pick it), `type` (opens a text box) or `upload` (opens a file picker).

All recommended choices above are approved. FLAG 1 is settled at 10 minutes; FLAG 2 to FLAG 5 at the top of the file are notes you can change by editing the words. The old-to-new key table (248 rows, used by Contract 1 AC-016) is in [dialogue-and-flush-footer-key-map.md](dialogue-and-flush-footer-key-map.md).

```toml
# =====================================================================
# Maeve dialogue preview: every sentence the voice assistant speaks.
# Target file after the refactor: voice_rs/dialogue/maeve.toml
#
# HOW TO EDIT
#  - Change only the text between the quotes. Keep every {placeholder}
#    exactly as written. Delete or reorder them only if the sentence still
#    makes sense, but never rename them.
#  - Keep each reply to 2 sentences at most. Short is easier to hear.
#  - Do not use em dashes or en dashes. Use a comma or a period.
#  - Use straight quotes. A reply that needs a double quote inside must
#    write it as \" (avoid it if you can).
#  - "# was: file:line" shows where the old text lived in voice_rs/src/.
#    Paths are relative to voice_rs/src/ unless they start with core/.
#
# PLACEHOLDERS
#  {sites} {site} {app} {apps} {target} {targets} {rule} {name} {pack}
#  {packs} {topic} {file} {count} {skipped} {word} {browser} {browsers}
#  {time} {span} {seal} {step} {verb} {outcome} {items} {more} {left}
#  {unit} {when} {state} {corner} {summary} {first} {second} {reason}
#  {error} {other} {domain} {cycle} {cycles} {work} {break_minutes}
#  {seconds} {required} {done} {removed} {restored} {sections} {names}
#  {hours} {n}
#  {minutes} is a spoken length such as "2 hours" or "90 minutes".
#  {n} is a plain number. {name} is a rule or pack phrase; when it starts
#  a sentence the first letter is capitalised for you. {Target} is
#  {target} with a capital first letter.
#  {calm}, {capability_actions} are filled in from the key of that name
#  in [urge] and [general], so you edit those words in one place only.
#
# QUESTION NODES  ([node.NAME] ... below the sections)
#  say        what Maeve says when she arrives at the node.
#  option     [[node.NAME.option]] is one tappable or sayable answer:
#    id       stable id for the code. Do not rename.
#    label    the button text shown in the pill (and read by the user).
#    mode     select = pick it; type = the user types or says a value;
#             upload = the user drops a .txt or .csv file.
#    next     the node to go to. Two special values: apply (make the
#             block now) and end (nothing more to ask).
#    hears    optional list of spoken synonyms that count as picking it.
#    source   optional. The option list is generated live, for example
#             apps or packs or active_tab. Do not rename.
#    value    wiring for the code (minutes and so on). Do not edit.
#  option_set = "yes_no" reuses [option_sets.yes_no]; yes_next and
#  no_next say where Yes and No go.
#
# CODE COUPLING TO KNOW ABOUT BEFORE EDITING
#  - rules.seal_blocks must still start with "The seal blocks": the code
#    in dialog/actions/turn_steps.rs:169 tests that prefix to add the
#    unlock step. The refactor should replace that test with a flag.
#  - general.capability repeats the sentence from general.capability_actions
#    through a placeholder, so they cannot drift apart.
# =====================================================================


# ---------------------------------------------------------------------
# DECISIONS (all settled by the user before lock)
#   FLAG 2 approved: unified status.list_header and status.list_none_plain.
#   FLAG 3 approved: keep errors.ask_anything as it is.
#   FLAG 4 approved: core/ strings stay in leko-core, out of scope here;
#     only voice_rs/src/ text moves into maeve.toml.
#   FLAG 5 approved: silent routing node node.ask_seal.
# ---------------------------------------------------------------------
# FLAG 1 (SETTLED): one seal length, 10 minutes.
#   A spoken "seal" reaches confirm_steps.rs first (turn_steps.rs:251), which
#   sets 600 seconds. The fallback path (seal_gate/gated_change.rs) set 300
#   seconds and said "5-minute countdown". Both now use 600 seconds and the
#   one key seal.sealed_countdown (Contract 1 AC-019).
# FLAG 2: "You have N active rules" was said two ways.
#   turn_context.rs:189 said "You have 3 active rules: A, B, C."
#   setup_answers.rs:84 says "You have 3 rules on. A blocks X, sealed; ..."
#   CHOSEN: the setup_answers wording, now status.list_header. The
#   turn_context fallback uses it too, with the rule names as {items}.
#   Its empty case now says status.list_none_plain, which matches the
#   offer_rule_none_on node ("You have no rules on right now.").
# FLAG 3: general.ask_anything (ASK_ANYTHING) is defined but no code
#   calls it today. Kept as you asked. Delete it if you do not want it.
# FLAG 4: [pomodoro] and [browser] entries marked "core/" live in the
#   leko-core crate, outside voice_rs/src. They are shown so you can edit
#   them, but moving them needs a change in core, not just voice_rs.
# FLAG 5: node ask_seal below is a routing node with no speech of its own.
#   It picks confirm_seal_until or confirm_seal_countdown by whether the
#   rule has an end time. Confirm that is what you want.

# ---------------------------------------------------------------------
# Retired (replaced by the nodes above)
# ---------------------------------------------------------------------
# ASK_START   "Sure. Which site should I block, and for how long?"
#             was: dialog/block_draft.rs:12 -> now node ask_target_kind
# ASK_SITE    "Which site should I block?"
#             was: dialog/block_draft.rs:13 -> now node pick_site
# ASK_LENGTH  "How long should I block it? Say two hours or 90 minutes."
#             was: dialog/block_draft.rs:14 -> now node ask_schedule
# ASK_HOW_LONG "For how long, or until you turn it off?"
#             was: dialog/block_draft.rs:16 -> now node ask_schedule
# ASK_TARGET  "What target should I block?"
#             was: dialog/actions/mod.rs:23 -> now node ask_target_kind
# Kept: ASK_LENGTH_AGAIN and ASK_ANYTHING (see [errors]).
# Replaced wording: "I don't know {name}. Which app or site did you mean?"
#             was: dialog/actions/turn_steps.rs:223 -> now errors.unknown_app
#
# Not moved (spoken from the shared term file docs/vocab/leko-terms.json,
# which the pill tooltips also read): the seven spoken definitions of
# target, schedule, seal, pass, policy pack, custom rule and Pomodoro.
# Not moved (spoken names that come from leko-core POLICY_PACKS): the
# spoken name of each policy pack.


# =====================================================================
[general]
# =====================================================================
# was: replies.rs:18 REPLY_GREETING
greeting = "I'm here. What do you need?"
# was: replies.rs:19 REPLY_ACK
ack = "Anytime. Let me know if you need anything else."
# was: replies.rs:20 REPLY_UNSUPPORTED
unsupported = "I can't do that yet. I can help with blocking rules, schedules, timers, and passes."
# was: replies.rs:22 REPLY_GIBBERISH
gibberish = "I didn't quite catch that. Try again whenever you're ready."
# was: replies.rs:23 REPLY_CANCEL (also said when a question or draft is cancelled)
cancel = "Got it. No changes made."
# was: replies.rs:220 (fallback after a change turn did nothing)
done = "Done."
# was: replies.rs:223 (fallback after an inspect turn found nothing)
all_clear = "Everything looks clear right now."
# was: dialog/actions/mod.rs:22 TIMED_OUT
timed_out = "That offer timed out. Tell me again what you want."
# was: replies.rs:25 CAPABILITY_ACTIONS
capability_actions = "I can block a site, an app or a policy pack for a set time, seal a block, and check or list your rules."
# was: replies.rs:27 REPLY_CAPABILITY
capability = "{capability_actions} Try saying block YouTube for an hour."
# was: dialog/term_help/capability.rs:27
capability_with_site = "{capability_actions} Your {rule} rule is on, so try asking me if {site} is blocked."
# was: dialog/term_help/capability.rs:30
capability_with_rule = "{capability_actions} For example, ask me to list your rules, such as {rule}."
# was: replies.rs:28-29 REPLY_COACHING
coaching = "Take a breath. Your current rules are still holding, and we can adjust them when you're ready."
# The word that joins the last item in "A, B and C".
# was: dialog/actions/mod.rs:100, dialog/block_sites.rs:80, dialog/spoken_length.rs:119, custom_rules/list_reply.rs:45
and_word = "and"


# =====================================================================
[pill]
# Spoken after a pill setting is changed by voice.
# =====================================================================
# was: turn_context.rs:121
theme_light = "Switched the pill to light theme."
# was: turn_context.rs:124
theme_dark = "Switched the pill to dark theme."
# was: turn_context.rs:128 (on branch)
quiet_timer_on = "Quiet timer is now on."
# was: turn_context.rs:128 (off branch)
quiet_timer_off = "Quiet timer is now off."
# {corner} is top-left, top-right, top-center, bottom-left, bottom-right or bottom-center.
# was: turn_context.rs:136
anchor_moved = "Moved the pill anchor to {corner}."


# =====================================================================
[rules]
# Making, changing and removing rules.
# =====================================================================
# was: dialog/actions/apply_block.rs:20 NOT_MADE
not_made = "I couldn't make that block, so nothing was saved."
# was: seal_gate/mod.rs:153
created_site = "Created a rule blocking {site}."
# was: dialog/actions/confirm_steps.rs:20 NOTHING_TO_DELETE
nothing_to_delete = "There's no rule to delete right now."
# was: dialog/actions/confirm_steps.rs:81 (the question itself is node confirm_delete)
delete_opened = "{Target} will be open again right away."
# was: seal_gate/gated_change.rs:69, custom_rules/pack_change.rs:67, 169
removed = "Removed {name}."
# was: seal_gate/gated_change.rs:29, custom_rules/pack_change.rs:70, 141
is_already_off = "{name} is already off."
# was: seal_gate/gated_change.rs:30, custom_rules/pack_change.rs:69, 140, dialog/term_help/focus_offer.rs:87
is_already_on = "{name} is already on."
# was: seal_gate/gated_change.rs:75, custom_rules/pack_change.rs:66, 146, 175 (off)
is_now_off = "{name} is now off."
# was: seal_gate/gated_change.rs:76, custom_rules/pack_change.rs:65, 146 (on)
is_now_on = "{name} is now on."
# Code checks that this starts with "The seal blocks" (turn_steps.rs:169).
# was: seal_gate/gated_change.rs:88, dialog/applied_edit.rs:118, custom_rules/pack_change.rs:72, 154, 165
seal_blocks = "The seal blocks {verb} {name}."
# was: seal_gate/gated_change.rs:86
delete_blocked = "No matching unsealed rule was deleted: the seal blocks deleting {name}."
# was: seal_gate/gated_change.rs:63, dialog/applied_edit.rs:124, custom_rules/pack_change.rs:68, 163
queued = "Queued {verb} {name}. It waits for the seal's delay."
# Rule names are also stored and spoken. "Block {sites}" is the saved name of a site rule.
# was: dialog/actions/apply_block.rs:82, seal_gate/mod.rs:138
name_sites = "Block {sites}"
# was: dialog/actions/apply_block.rs:91
name_apps = "Block the {apps} app"
# How a target is said inside a sentence.
# was: dialog/actions/mod.rs:114, dialog/actions/apply_block.rs:49
phrase_app = "the {app} app"
# was: dialog/actions/mod.rs:120
phrase_custom = "anything about {topic}"
# was: dialog/block_sites.rs:69
phrase_subreddit = "the {name} subreddit"

[rules.verbs]
# The action word used inside seal_blocks and queued.
# was: seal_gate/gated_change.rs:35, custom_rules/pack_change.rs:36, 149
turning_off = "turning off"
# was: seal_gate/gated_change.rs:40, custom_rules/pack_change.rs:35
turning_on = "turning on"
# was: seal_gate/gated_change.rs:44
sealing = "sealing"
# was: seal_gate/gated_change.rs:46
deleting = "deleting"
# was: custom_rules/pack_change.rs:37, 148
removing = "removing"
# was: dialog/applied_edit.rs:70
shortening = "shortening"
# was: dialog/applied_edit.rs:71
removing_sites_from = "removing sites from"
# was: dialog/applied_edit.rs:76
changing = "changing"

[rules.duration]
# How a length is said. {n} is a plain number.
# was: dialog/spoken_length.rs:114
hour = "{n} hour"
# was: dialog/spoken_length.rs:114
hours = "{n} hours"
# was: dialog/spoken_length.rs:115
minute = "{n} minute"
# was: dialog/spoken_length.rs:115
minutes = "{n} minutes"
# was: dialog/spoken_length.rs:119
hours_and_minutes = "{hours} and {minutes}"

[rules.span]
# {minutes} is the length, {time} is a clock time such as 3:42 PM.
# was: dialog/slots/length_slot.rs:78
for_until = "for {minutes}, until {time}"
# was: dialog/slots/length_slot.rs:80
until = "until {time}"
# was: dialog/slots/length_slot.rs:81
always = "until you turn it off"

[rules.site_names]
# How a stored site is said aloud. Left side is the stored site.
# was: dialog/block_sites.rs:6
"x.com/explore" = "the Explore page on X"
# was: dialog/block_sites.rs:7
"youtube.com/shorts" = "YouTube Shorts"
# was: dialog/block_sites.rs:8
"instagram.com/reels" = "Instagram Reels"
# was: dialog/block_sites.rs:9
"news.ycombinator.com" = "Hacker News"
# was: dialog/block_sites.rs:10
"youtube.com" = "YouTube"
# was: dialog/block_sites.rs:11
"reddit.com" = "Reddit"
# was: dialog/block_sites.rs:12
"x.com" = "X"
# was: dialog/block_sites.rs:13
"instagram.com" = "Instagram"
# was: dialog/block_sites.rs:14
"tiktok.com" = "TikTok"
# was: dialog/block_sites.rs:15
"facebook.com" = "Facebook"
# was: dialog/block_sites.rs:16
"netflix.com" = "Netflix"
# was: dialog/block_sites.rs:17
"twitch.tv" = "Twitch"
# was: dialog/block_sites.rs:18
"discord.com" = "Discord"


# =====================================================================
[status]
# Answers to "is YouTube blocked" and "what rules do I have".
# =====================================================================
# CHOSEN wording for the rule list (see FLAG 2). {count} is "1 rule" or "3 rules".
# was: dialog/actions/setup_answers.rs:84, turn_context.rs:189
list_header = "You have {count} on. {items}."
# was: turn_context.rs:187 "You have no active rules right now." (unified)
list_none_plain = "You have no rules on right now."
# was: dialog/actions/setup_answers.rs:78
count_one = "1 rule"
# was: dialog/actions/setup_answers.rs:78
count_many = "{n} rules"
# was: dialog/actions/setup_answers.rs:80
list_item = "{name} blocks {target}, {state}"
# was: dialog/actions/setup_answers.rs:61
state_sealed = "sealed"
# was: dialog/actions/setup_answers.rs:63
state_unsealed = "not sealed"
# was: dialog/actions/setup_answers.rs:82
list_more = "plus {more} more"
# was: dialog/actions/setup_answers.rs:41
pass_open = "{site} is open for {left} more {unit} on a pass from {rule}."
# was: dialog/actions/setup_answers.rs:40
unit_minute = "minute"
# was: dialog/actions/setup_answers.rs:40
unit_minutes = "minutes"
# was: dialog/actions/setup_answers.rs:44
blocked_all = "All of {site} is blocked by {rule}."
# was: dialog/actions/setup_answers.rs:48
blocked_section = "Only {sections} is blocked, by {rule}. The rest of {site} is open."
# was: dialog/actions/setup_answers.rs:51
schedule_inactive = "{rule} covers {site}, but its schedule is not active right now."
# was: dialog/actions/setup_answers.rs:54
rule_off = "{rule} covers {site}, but it is off."
# was: dialog/actions/setup_answers.rs:56
nothing_blocks = "Nothing blocks {site} right now."


# =====================================================================
[seal]
# Sealing a rule and talking about seals. See FLAG 1.
# =====================================================================
# was: dialog/actions/confirm_steps.rs:19 NOTHING_TO_SEAL
nothing_to_seal = "There's no rule to seal right now."
# was: dialog/actions/confirm_steps.rs:51, 95, seal_gate/gated_change.rs:32
already_sealed = "{name} is already sealed, so I left its seal as it is."
# was: dialog/actions/confirm_steps.rs:99
sealed_until = "Sealed {name} until {time}."
# was: dialog/actions/confirm_steps.rs:100
sealed_until_end = "Sealed {name} until its schedule ends."
# was: dialog/actions/confirm_steps.rs:102 and seal_gate/gated_change.rs:77 (FLAG 1, now one 10 minute seal)
sealed_countdown = "Sealed {name} with a 10 minute countdown seal."
# was: dialog/actions/confirm_steps.rs:107
seal_failed = "I couldn't seal that rule, so nothing changed."
# {outcome} is one of the two outcome phrases below. {seal} is a seal kind with its article.
# was: dialog/actions/turn_off.rs:31
sealed_reply = "{name} has {seal}, so {outcome}. {step}"
# was: dialog/actions/confirm_steps.rs:77, 129
outcome_kept = "I kept it"
# was: dialog/actions/turn_off.rs:57
outcome_stays_on = "it stays on"

[seal.kinds]
# Said after "a" or "an" ("a countdown seal", "an active schedule seal").
# was: dialog/setup/rule_view.rs:42
no_seal = "no seal"
# was: dialog/setup/rule_view.rs:43
countdown = "countdown seal"
# was: dialog/setup/rule_view.rs:44
queued_delay = "delay seal"
# was: dialog/setup/rule_view.rs:45
typing = "typing seal"
# was: dialog/setup/rule_view.rs:46
task = "task seal"
# was: dialog/setup/rule_view.rs:47
edit_window = "edit window seal"
# was: dialog/setup/rule_view.rs:48
active_schedule = "active schedule seal"
# was: dialog/setup/rule_view.rs:49
partner_password = "partner password seal"
# was: dialog/setup/rule_view.rs:50
restart = "restart seal"
# was: dialog/setup/rule_view.rs:51
verifier = "verifier seal"


# =====================================================================
[undo]
# "Undo that".
# =====================================================================
# was: dialog/actions/undo_step.rs:17 NOTHING
nothing = "There's nothing to undo in this thread."
# was: dialog/actions/undo_step.rs:18 CHANGED_SINCE
changed_since = "That rule changed since, so I left it as it is."
# was: dialog/actions/undo_step.rs:71
refused = "{name} has {seal}, so I can't undo that yet. {step}"
# was: dialog/actions/undo_step.rs:126
done_removed = "Undone. I removed {names}."
# was: dialog/actions/undo_step.rs:127
done_restored = "Undone. {names} is back as it was."
# was: dialog/actions/undo_step.rs:128
done_both = "Undone. I removed {removed} and put back {restored}."


# =====================================================================
[edit]
# Follow-ups on a block that was just made ("add Reddit", "make it longer").
# =====================================================================
# was: dialog/applied_edit.rs:105
block_gone = "That block is gone, so nothing changed."
# was: dialog/applied_edit.rs:109
only_timed = "I can only change timed site blocks, so I left {name} as it is."
# was: dialog/applied_edit.rs:112
nothing_changed = "Nothing changed. {summary} stays as it is."
# {sites} for {minutes}, said inside nothing_changed and done_blocking.
# was: dialog/applied_edit.rs:83
summary = "{sites} for {minutes}"
# was: dialog/applied_edit.rs:138
done_blocking = "Done. Blocking {summary}."
# was: dialog/applied_edit.rs:140
done_off = "Done. {name} is now off."


# =====================================================================
[pass]
# Earning and recording a pass.
# =====================================================================
# was: turn_context.rs:184
count = "You have {count} recorded passes."
# was: seal_gate/pass_grant.rs:18
no_pass = "{name} has no pass, so none was recorded."
# was: seal_gate/pass_grant.rs:24
usage_unreadable = "I couldn't read your usage file, so no pass was recorded."
# was: seal_gate/pass_grant.rs:28
needs_focus = "No pass for {name} yet: it needs {required} focus seconds and {done} are done."
# was: seal_gate/pass_grant.rs:32
not_yet = "No pass for {name} yet: {reason}"
# was: seal_gate/pass_grant.rs:37
file_unreadable = "I couldn't read your pass file, so I left it unchanged."
# was: seal_gate/pass_grant.rs:41
refused = "No pass for {name}: {error}."
# was: seal_gate/pass_grant.rs:44
save_failed = "I couldn't save your pass file, so no pass was recorded."
# was: seal_gate/pass_grant.rs:52
recorded = "Recorded a pass for {name}."
# was: seal_gate/pass_grant.rs:63
reason_countdown = "its {seconds} second countdown has to run in the leko app."
# was: seal_gate/pass_grant.rs:68
reason_other = "its requirement has to be done in the leko app."


# =====================================================================
[unlock]
# "Start unlock for X", and the one sentence that tells how to unlock.
# =====================================================================
# was: seal_gate/unlock_start.rs:49
needs_challenge = "{name} has a seal that needs a typed check, a password or a verifier, so unlock it in the leko app. Nothing changed."
# was: seal_gate/unlock_start.rs:51
no_countdown_changed = "{name} has no countdown seal, so there is nothing to start. Nothing changed."
# was: seal_gate/unlock_start.rs:61
no_countdown = "{name} has no countdown seal, so there is nothing to start."
# was: seal_gate/unlock_start.rs:58, 81
proof_unreadable = "I couldn't read your proof file, so no unlock was started."
# was: seal_gate/unlock_start.rs:63
clock_behind = "The Mac clock is behind the last time Leko checked it, so no unlock was started."
# was: seal_gate/unlock_start.rs:65
started = "Unlock started for {name}. It opens in {n} minutes."
# was: seal_gate/unlock_start.rs:67
already_started = "Unlock already started for {name}. It opens in {n} minutes."
# was: seal_gate/unlock_start.rs:69, 82
ready = "Unlock for {name} is ready now."
# was: seal_gate/unlock_start.rs:83
restart_started = "Unlock started for {name}. Restart your Mac to finish it."
# was: seal_gate/unlock_start.rs:84
restart_already = "Unlock already started for {name}. Restart your Mac to finish it."
# The step sentences. {n} is minutes, {rule} is the rule name.
# was: dialog/setup/rule_view.rs:156
step_running = "Its unlock opens in {n} minutes."
# was: dialog/setup/rule_view.rs:160
step_countdown = "Say start unlock for {rule}, then wait {n} minutes."
# was: dialog/setup/rule_view.rs:162
step_restart = "Say start unlock for {rule}, then restart your Mac."
# was: dialog/setup/rule_view.rs:164
step_schedule_time = "It opens at {time}."
# was: dialog/setup/rule_view.rs:165
step_schedule_end = "It opens when its schedule ends."
# was: dialog/setup/rule_view.rs:168
step_delay = "Changes to it wait {n} minutes before they apply."
# was: dialog/setup/rule_view.rs:170, dialog/actions/undo_step.rs:69
step_fallback = "Unlock it in the leko app."


# =====================================================================
[pomodoro]
# "Start pomodoro for X".
# =====================================================================
# was: seal_gate/pomodoro_start.rs:27, core/src/domain/schedule_eval.rs:228
not_pomodoro = "{name} doesn't have a Pomodoro schedule. Nothing changed."
# {phase} is one of the phase phrases below.
# was: seal_gate/pomodoro_start.rs:29-30
already_running = "A Pomodoro session is already running for {name}: {phase}. Nothing changed."
# core text, outside voice_rs. {work} like "25 minutes", {cycles} like "4 cycles".
# was: core/src/domain/schedule_eval.rs:231
started = "Pomodoro started for {name}: {work} of work, then a {break_minutes} minute break, {cycles}."
# was: core/src/domain/schedule_eval.rs:215
phase_not_started = "not started"
# was: core/src/domain/schedule_eval.rs:216
phase_finished = "finished"
# was: core/src/domain/schedule_eval.rs:217
phase_work = "work, {left} left, cycle {cycle} of {cycles}"
# was: core/src/domain/schedule_eval.rs:220
phase_break = "break, {left} left, cycle {cycle} of {cycles}"


# =====================================================================
[custom]
# Custom website rules ("block sites about knitting").
# =====================================================================
# was: custom_rules/rule_create.rs:11 ASK_TOPIC
ask_topic = "What topic should I block? Nothing was saved."
# was: custom_rules/rule_create.rs:54
already_exists = "A rule for {topic} already exists, so nothing changed."
# was: custom_rules/rule_create.rs:70
not_made = "I couldn't make that rule, so nothing was saved."
# was: custom_rules/rule_create.rs:73
saved = "Saved a rule blocking sites about {topic}."
# was: custom_rules/pack_change.rs:20 UNKNOWN_RULE
unknown_rule = "I couldn't find that custom rule, so nothing changed."
# was: custom_rules/pack_change.rs:125
many_match = "{count} custom rules match, so nothing changed. Which one: {first} or {second}?"
# How a custom rule is said in a sentence.
# was: custom_rules/pack_change.rs:138
phrase_rule = "the {topic} rule"
# was: custom_rules/list_reply.rs:57
list_none = "Nothing is on. You have no custom rules turned on."
# was: custom_rules/list_reply.rs:59
list_on = "Custom rules on: {rules}."
# After five names the rest are counted.
# was: custom_rules/list_reply.rs:40
list_and_more = "{names} and {more} more"


# =====================================================================
[packs]
# Policy packs ("turn off the social media pack").
# =====================================================================
# was: custom_rules/pack_change.rs:19 UNKNOWN_PACK
unknown = "I don't know a pack by that name, so nothing changed."
# was: custom_rules/mod.rs:47
many = "I heard {packs}. Please name one pack at a time."
# was: custom_rules/pack_change.rs:47
allow_only = "{name} only lets sites through. Say turn it on or off."
# was: custom_rules/pack_change.rs:71
not_saved = "{name} isn't saved, so nothing changed."
# was: custom_rules/pack_change.rs:73
seal_on_other = "The seal on {other} blocks {verb} {name}."
# How a pack is said in a sentence.
# was: custom_rules/pack_change.rs:25
phrase_pack = "the {pack} pack"
# was: custom_rules/list_reply.rs:66
list_none = "Nothing is on. No policy packs are turned on."
# was: custom_rules/list_reply.rs:68
list_on = "Policy packs on: {packs}."


# =====================================================================
[terms]
# "What does seal mean?" Definitions come from docs/vocab/leko-terms.json.
# =====================================================================
# was: replies.rs:30-31 REPLY_TERM
menu = "I can explain target, schedule, seal, pass, policy pack, custom rule and Pomodoro. Which one?"
# was: dialog/term_help/terms.rs:12 TERM_LIST
term_list = "target, schedule, seal, pass, policy pack, custom rule and Pomodoro"
# was: dialog/term_help/explain.rs:71
unknown_word = "{Word} is not a Leko word. I can explain {term_list}."
# was: dialog/term_help/explain.rs:102
example_target = "Your {rule} rule's target is {target}."
# was: dialog/term_help/explain.rs:112
example_schedule = "Your {rule} rule's schedule {when}."
# was: dialog/term_help/explain.rs:107
when_ends = "ends at {time}"
# was: dialog/term_help/explain.rs:108
when_routine = "is a weekly routine"
# was: dialog/term_help/explain.rs:109
when_pomodoro = "is a Pomodoro"
# was: dialog/term_help/explain.rs:110
when_always = "is always on"
# was: dialog/term_help/explain.rs:116
example_seal = "Your {rule} rule has {seal}."
# was: dialog/term_help/explain.rs:121
example_pass_active = "Your {rule} rule is on a pass until {time}."
# was: dialog/term_help/explain.rs:124
example_pass_earn = "Your {rule} rule lets you earn a pass."
# was: dialog/term_help/explain.rs:129
example_pack = "Your {pack} policy pack is {state}."
# was: dialog/term_help/explain.rs:128
state_on = "on"
# was: dialog/term_help/explain.rs:128
state_off = "off"
# was: dialog/term_help/explain.rs:133
example_custom = "Your {rule} custom rule blocks anything about {topic}."
# was: dialog/term_help/explain.rs:137
example_pomodoro = "Your {rule} rule runs on a Pomodoro schedule."


# =====================================================================
[focus]
# "Help me focus". The questions themselves are nodes focus_turn_on and focus_block.
# =====================================================================
# was: dialog/term_help/focus_offer.rs:28 COVERED
covered = "Your rules already block the usual distractions. Pick one small task and give it 25 minutes."
# was: dialog/term_help/focus_offer.rs:99
turned_on = "{name} is on for 1 hour, until {time}."


# =====================================================================
[urge]
# A craving for a site ("I really want to watch YouTube").
# =====================================================================
# was: dialog/term_help/urge_reply.rs:20 CALM
calm = "That pull is real, and it fades if you ride it out."
# was: dialog/term_help/urge_reply.rs:33
wait_ten = "{calm} Give it ten minutes before you decide."
# was: dialog/term_help/urge_reply.rs:45
still_blocked_until = "{calm} {site} stays blocked by {rule} for {left} more minutes, until {time}."
# was: dialog/term_help/urge_reply.rs:47
still_blocked = "{calm} {site} stays blocked by {rule}."


# =====================================================================
[errors]
# Things that went wrong, and prompts when Maeve could not read something.
# =====================================================================
# was: seal_gate/mod.rs:22 UNREADABLE
unreadable = "I couldn't read your rules file, so I left it unchanged."
# was: seal_gate/mod.rs:23 UNSAVED
unsaved = "I couldn't save your rules file, so nothing changed."
# was: seal_gate/mod.rs:48
clock = "I couldn't read the clock, so nothing changed."
# was: seal_gate/mod.rs:92, 119, seal_gate/pomodoro_start.rs:19
which_rule = "Which rule? Say its site or its name. Nothing changed."
# was: seal_gate/mod.rs:91
no_rule_matches = "No rule matches {site}, so nothing changed."
# was: seal_gate/mod.rs:83
by_voice_limits = "By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the leko app."
# was: dialog/actions/confirm_steps.rs:21 GONE
gone = "That rule is gone, so nothing changed."
# was: dialog/block_draft.rs:15 ASK_LENGTH_AGAIN
ask_length_again = "I couldn't read that length. Say two hours or 90 minutes."
# was: dialog/block_draft.rs:17 ASK_ANYTHING (not called by any code today, FLAG 3)
ask_anything = "I didn't catch a site or a length. Try YouTube for two hours."
# NEW. Replaces the older "Which app or site did you mean?" (turn_steps.rs:223).
# was: dialog/actions/turn_steps.rs:223 (reworded)
unknown_app = "I don't know {name}. Which app did you mean?"
# NEW site list replies (no old code yet).
# was: new
list_added_skipped = "Added {count} sites from {file}. I skipped {skipped} lines I couldn't read."
# was: new
list_added = "Added {count} sites from {file}."
# was: new
list_empty = "I couldn't find any sites in {file}."
# was: new
list_too_big = "{file} is too big. Please use a list under 256 KB."
# was: new
list_truncated = "I kept the first 200 sites from {file}."
# was: new
list_unreadable = "I couldn't read {file}."
# was: new
list_wrong_type = "I can only read .txt or .csv lists."


# =====================================================================
[browser]
# Browser protection. Entries marked core/ live in the leko-core crate (FLAG 4).
# =====================================================================
# was: browser_guard_voice/status_reply.rs:20 REPAIR_FAILED
repair_failed = "I could not fix browser protection. Please try again."
# {browser} is a browser name, or the fallback below.
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:39
warning = "{browser} is not protected by Leko. It will close in {seconds} seconds unless the Leko extension is on."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:43
closed = "{browser} was closed because the Leko extension was not on."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:11
browser_fallback = "a browser"
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:59
cannot_check = "I cannot check browser protection right now. The Leko enforcer is not running."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:62
none_running = "No browsers are running right now."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:72 (one browser)
protected_one = "{browsers} is protected."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:72 (many)
protected_many = "{browsers} are protected."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:75 (one)
unprotected_one = "{browsers} is not protected."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:75 (many)
unprotected_many = "{browsers} are not protected."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:78 (one)
starting_one = "{browsers} is starting up."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:78 (many)
starting_many = "{browsers} are starting up."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:86
repair_none = "No supported browsers are installed, so there was nothing to fix."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:87
repair_already = "Browser protection was already set up for {browsers}."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:88
repair_fixed = "Fixed browser protection for {browsers}."
# was: core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs:90-91
repair_fixed_and_already = "Fixed browser protection for {written}. It was already set up for {unchanged}."


# =====================================================================
# OPTION SETS
# =====================================================================
[option_sets.yes_no]
# Spoken answers to any yes or no question.
# was: dialog/block_step.rs:6 YES
[[option_sets.yes_no.option]]
id = "yes"
label = "Yes"
mode = "select"
hears = ["yes", "yes please", "yep", "yeah", "confirm", "go ahead", "do it", "sounds good", "yes confirm"]

# was: dialog/block_step.rs:7 NO
[[option_sets.yes_no.option]]
id = "no"
label = "No"
mode = "select"
hears = ["no", "nope", "no thanks", "cancel", "cancel that", "never mind", "forget it", "scratch that"]


# =====================================================================
# QUESTION NODES: existing questions (wording kept as it is today)
# =====================================================================

# was: dialog/actions/setup_answers.rs:15 NO_RULES
[node.offer_first_rule]
say = "You have no rules yet. Want me to make one?"
option_set = "yes_no"
yes_next = "ask_target_kind"
no_next = "end"

# was: dialog/actions/setup_answers.rs:16 NONE_ON
[node.offer_rule_none_on]
say = "You have no rules on right now. Want me to make one?"
option_set = "yes_no"
yes_next = "ask_target_kind"
no_next = "end"

# was: dialog/block_draft.rs:133
[node.confirm_block]
say = "Block {sites} for {minutes}? Say yes to confirm."
option_set = "yes_no"
yes_next = "rule_applied"
no_next = "end"

# was: dialog/actions/turn_off.rs:89
[node.offer_block]
say = "You have no {sites} rule on. Did you want to block {sites}?"
option_set = "yes_no"
yes_next = "ask_schedule"
no_next = "end"

# was: dialog/actions/turn_steps.rs:87
[node.clash]
say = "The {app} app, the {site} website, or both?"
# After the answer the block is made at once if a length is known, else ask_schedule.

[[node.clash.option]]
id = "app"
label = "App"
mode = "select"
next = "ask_schedule"
hears = ["app"]

[[node.clash.option]]
id = "website"
label = "Website"
mode = "select"
next = "ask_schedule"
hears = ["website", "site"]

[[node.clash.option]]
id = "both"
label = "Both"
mode = "select"
next = "ask_schedule"
hears = ["both"]

# was: dialog/actions/confirm_steps.rs:57
[node.confirm_seal_until]
say = "Seal the {target} block until {time}? You won't be able to turn it off or delete it before then."
option_set = "yes_no"
yes_next = "end"
no_next = "end"

# was: dialog/actions/confirm_steps.rs:61 (FLAG 1 settled: 10 minutes on every path)
[node.confirm_seal_countdown]
say = "Seal the {target} block with a 10 minute countdown seal? Turning it off would then take a 10 minute wait."
option_set = "yes_no"
yes_next = "end"
no_next = "end"

# was: dialog/actions/confirm_steps.rs:81
[node.confirm_delete]
say = "Delete the {target} rule? {Target} will be open again right away."
option_set = "yes_no"
yes_next = "end"
no_next = "end"

# was: dialog/term_help/focus_offer.rs:43
[node.focus_turn_on]
say = "{name} is off. Want me to turn it on for an hour so you can focus?"
option_set = "yes_no"
yes_next = "end"
no_next = "end"

# was: replies.rs:32 REPLY_FOCUS_HELP (the default {sites} = YouTube and Reddit), dialog/term_help/focus_offer.rs:59
[node.focus_block]
say = "Want me to block {sites} for an hour so you can focus?"
option_set = "yes_no"
yes_next = "end"
no_next = "end"

# was: dialog/term_help/focus_offer.rs:67
[node.urge_offer_site]
say = "Nothing blocks {site} right now. Want me to block it for an hour?"
option_set = "yes_no"
yes_next = "end"
no_next = "end"


# =====================================================================
# QUESTION NODES: new guided flow
# =====================================================================

# was: new (replaces ASK_START and ASK_TARGET)
[node.ask_target_kind]
say = "What target should I use?"

[[node.ask_target_kind.option]]
id = "website"
label = "Website"
mode = "select"
next = "pick_site"
hears = ["website", "site", "web page"]

[[node.ask_target_kind.option]]
id = "app"
label = "App"
mode = "select"
next = "pick_app"
hears = ["app", "an app", "application"]

[[node.ask_target_kind.option]]
id = "pack"
label = "Policy pack"
mode = "select"
next = "pick_pack"
hears = ["pack"]

[[node.ask_target_kind.option]]
id = "custom"
label = "Custom rule"
mode = "select"
next = "speak_custom"
hears = ["custom", "topic"]

# was: new (replaces ASK_SITE)
[node.pick_site]
say = "Which website should I block?"

[[node.pick_site.option]]
id = "active_tab"
label = "Active tab: {domain}"
mode = "select"
source = "active_tab"
next = "ask_schedule"
hears = ["active tab", "the active tab", "current tab", "this tab"]

[[node.pick_site.option]]
id = "most_used_tab"
label = "Most-used tab: {domain}"
mode = "select"
source = "most_used_tab"
next = "ask_schedule"
hears = ["most used tab", "most-used tab", "the most used tab", "busiest tab"]

[[node.pick_site.option]]
id = "type_sites"
label = "Type websites…"
mode = "type"
next = "ask_schedule"

[[node.pick_site.option]]
id = "upload_sites"
label = "Upload site list…"
mode = "upload"
next = "ask_schedule"

# was: new
[node.pick_app]
say = "Which app should I block?"
# Options are generated: the top 5 apps, running apps first.

[[node.pick_app.option]]
id = "app"
label = "{app}"
mode = "select"
source = "apps"
next = "ask_schedule"

[[node.pick_app.option]]
id = "type_app"
label = "Type app name…"
mode = "type"
next = "ask_schedule"

# was: new
[node.pick_pack]
say = "Which policy pack should I use?"

[[node.pick_pack.option]]
id = "pack"
label = "{pack}"
mode = "select"
source = "packs"
next = "ask_schedule"

[[node.pick_pack.option]]
id = "type_pack"
label = "Type pack name…"
mode = "type"
next = "ask_schedule"

# was: new. next = ask_schedule (approved decision 1c; custom rules get a schedule).
[node.speak_custom]
say = "What topic should the custom rule block?"

[[node.speak_custom.option]]
id = "type_custom"
label = "Type custom rule…"
mode = "type"
next = "ask_schedule"

[[node.speak_custom.option]]
id = "upload_topics"
label = "Upload topic list…"
mode = "upload"
next = "ask_schedule"

# was: new (replaces ASK_LENGTH and ASK_HOW_LONG)
[node.ask_schedule]
say = "What schedule should I use for {target}?"

[[node.ask_schedule.option]]
id = "one_hour"
label = "1 hour"
mode = "select"
value = "minutes:60"
next = "apply"
hears = ["one hour", "an hour", "60 minutes", "sixty minutes"]

[[node.ask_schedule.option]]
id = "two_hours"
label = "2 hours"
mode = "select"
value = "minutes:120"
next = "apply"
hears = ["two hours", "120 minutes"]

[[node.ask_schedule.option]]
id = "thirty_minutes"
label = "30 minutes"
mode = "select"
value = "minutes:30"
next = "apply"
hears = ["thirty minutes", "half an hour"]

[[node.ask_schedule.option]]
id = "pomodoro"
label = "Pomodoro"
mode = "select"
value = "pomodoro"
next = "apply"
hears = ["pomodoro"]

[[node.ask_schedule.option]]
id = "until_off"
label = "Until turned off"
mode = "select"
value = "always_on"
next = "apply"
hears = ["until i turn it off", "until you turn it off", "until i say so", "until further notice", "always on", "no end"]

[[node.ask_schedule.option]]
id = "type_duration"
label = "Type duration…"
mode = "type"
next = "apply"

# was: new (replaces the plain "Blocked {targets} {span}." from dialog/actions/apply_block.rs:107)
[node.rule_applied]
say = "Blocked {targets} {span}."

[[node.rule_applied.option]]
id = "add_seal"
label = "Add seal"
mode = "select"
next = "ask_seal"
hears = ["seal it", "add seal", "seal that"]

# Routing node, no speech (FLAG 5). Goes to confirm_seal_until when the rule has an end
# time, else to confirm_seal_countdown.
[node.ask_seal]
kind = "route"
to_until = "confirm_seal_until"
to_countdown = "confirm_seal_countdown"
```
