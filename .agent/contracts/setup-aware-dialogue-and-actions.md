# Contract: setup-aware-dialogue-and-actions

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Maeve answers and acts from the user's real setup: she reads the rules, seals, schedules, passes, running unlocks and installed apps in under a millisecond, pulls the target and the length out of what was said, applies a complete tightening command at once and repeats exactly what she did, and keeps a short typed memory of the turn so "yes", "no", "seal that", "make it 3 hours", "add Reddit too" and "undo that" work. Sealing and deleting always ask first and name what is at stake.

## Domains
Domains: data
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: A `LiveSetupSnapshot` built from a config folder holds, for every rule in `rules.json`: id, name, on or off, target kind with its sites, sections, apps, packs or custom text, schedule kind with its end time, seal kind and whether it is sealed right now, any active pass with its end time, and any running countdown unlock with the time left. It also holds the installed apps found as `.app` folders in the given Applications folders (name and bundle id) and which of them are running.
  - evidence: voice_rs/tests/setup_dialogue/snapshot.rs "the snapshot holds rules seals schedules passes unlocks and apps"
  - breaker: The snapshot reads only `rules.json` and misses `rules.proof-state.json` or `rules.pass-state.json`, so Maeve says a rule is sealed after its unlock finished, or blocked while a pass is active.
- AC-002: A turn gets its snapshot in under 1 ms: the median of 200 calls on a fixture with 50 rules and 300 installed apps, in a release build, including the check for a changed file. The Applications folders and the running-apps set are refreshed when the voice process starts and when a thread opens (or through an injected provider), never inside a turn and never by starting a process such as `ps` on a snapshot read, and a changed `rules.json` is picked up by the next turn.
  - evidence: voice_rs/tests/setup_dialogue/snapshot.rs "a turn gets the snapshot in under one millisecond and sees a changed rules file"
  - breaker: Every turn rescans `/Applications` and parses every app's `Info.plist`, adding tens of milliseconds, or the cache never notices a rule the user just changed in the app.
- AC-003: "Turn off YouTube." has three results. With no YouTube rule on, Maeve says exactly "You have no YouTube rule on. Did you want to block YouTube?" and a following "yes" starts a YouTube block. With an unsealed YouTube rule on, the rule is turned off and the reply names the rule. With a sealed rule, nothing changes and the reply names the seal kind and the exact step to unlock it (for a countdown seal the wait and the words to start it, for a restart seal the restart, for an active schedule seal the time it ends).
  - evidence: voice_rs/tests/setup_dialogue/turn_off.rs "turn off youtube answers from the real setup in all three cases"
  - breaker: Maeve answers "No rule matches" with no offer, turns off a sealed rule, or says only "that rule is sealed" with no way forward.
- AC-004: "Is YouTube blocked?" answers from the snapshot and tells these apart: all of `youtube.com` is blocked; only a section such as `youtube.com/shorts` is blocked (the reply names the section); a rule exists but is off; a rule exists but its schedule is not active now; a pass is active (the reply gives the minutes left); nothing covers YouTube.
  - evidence: voice_rs/tests/setup_dialogue/turn_off.rs "is youtube blocked tells a full block from a section block"
  - breaker: `voice_rs/src/seal_gate/rule_match.rs:37-47` matches only a whole site, so a Shorts-only rule is reported as "not blocked" or as "YouTube is blocked".
- AC-005: "What rules do I have?" names up to three rules that are on, each with its target and whether it is sealed, then the count of the rest; with no rules it says so and offers to make one.
  - evidence: voice_rs/tests/setup_dialogue/turn_off.rs "the rule list reply names real rules and their seals"
  - breaker: The `list_rules` route still falls through to the generic "Everything looks clear right now." line.
- AC-006: A spoken website or section becomes the right target: a known site name or a spoken domain gives its domain; "YouTube Shorts" gives `youtube.com/shorts`, "the Explore page on X" gives `x.com/explore`, "the gaming subreddit" or "r slash gaming" gives `reddit.com/r/gaming`; several sites in one sentence are all kept, in spoken order.
  - evidence: voice_rs/tests/setup_dialogue/slots.rs "spoken sites and sections become the right targets"
  - breaker: `build_draft` (`voice_rs/src/turn_context.rs:80-112`) keeps ignoring the sentence, so the target is always missing and Maeve asks "What target should I use?" every time.
- AC-007: A spoken policy pack name turns that pack rule on: each of the 17 names in `POLICY_PACKS` ("social media", "gaming", "food delivery" and the rest) maps to its `pack-ID` rule. A sentence in the custom rule shape ("block anything about celebrity gossip") goes to the existing custom rule flow with its text kept whole.
  - evidence: voice_rs/tests/setup_dialogue/slots.rs "pack names and custom rule text are recognised"
  - breaker: "Block social media" is turned into a website rule for a site called "social media", or a custom rule loses half of its text.
- AC-008: A spoken name of an installed app makes a `Target::SpecificApps` rule holding that app's bundle id, the form the enforcement loop matches. When the name is both an installed app and a known website (Discord), Maeve asks "The Discord app, the discord.com website, or both?" and acts on the answer; "both" makes one app rule and one website rule. When the app is not installed, the website is used with no question. An unknown name is never guessed: Maeve asks which app or site was meant.
  - evidence: voice_rs/tests/setup_dialogue/apps.rs "installed apps become app rules and a name clash is asked about"
  - breaker: Voice can only make `SpecificWebsites` rules (`voice_rs/src/seal_gate/mod.rs:138`), so "Block Steam" makes a rule for a website that does not exist, or Discord is blocked in the browser while the app stays open.
- AC-009: A spoken length becomes a `OneTimeSchedule` that starts now and ends that long from now, on an injected clock: "for an hour", "for 90 minutes", "for two and a half hours", "until 5 pm". A length that cannot be understood is asked about once and never defaulted. A block with no length at all gets one question, "For how long, or until you turn it off?", and "until I turn it off" gives an always-on rule.
  - evidence: voice_rs/tests/setup_dialogue/slots.rs "spoken lengths become one time schedules"
  - breaker: `voice_rs/src/seal_gate/mod.rs:139` keeps writing `Schedule::default()`, so "for an hour" makes a block that never ends.
- AC-010: A tightening command that has both its target and its length is applied in that same turn with no question, and the reply repeats the exact target and length, for example "Blocked YouTube for 1 hour, until 3:42 PM." The saved rule's id is kept as the frame's `last_rule_id`.
  - evidence: voice_rs/tests/setup_dialogue/frame.rs "a complete tightening command applies at once and echoes its specifics"
  - breaker: `should_verify` still treats every fresh change as vague and asks "What target should I use?", or the reply says only "Done." and the user cannot tell what was blocked.
- AC-011: The turn memory is one typed `DialogueFrame` with `pending_question`, `draft` and `last_rule_id`. Every reply from Maeve restarts a 50 second timer through `note_reply`; when it runs out the pending question and the draft are dropped, and a late "yes" confirms nothing and gets "That offer timed out. Tell me again what you want." The frame is cleared on thread end, stop and cancel.
  - evidence: voice_rs/tests/setup_dialogue/frame.rs "the frame expires fifty seconds after the last reply"
  - breaker: `note_reply` and `expire_if_needed` stay uncalled, so a "yes" said ten minutes later applies an old change.
- AC-012: Every pending question has a real Yes and No: "yes" does exactly the thing that was asked, "no" drops it and says nothing was changed. A sentence that is neither an answer nor a change to the draft is treated as a new request, the pending question is dropped first, and the pending action is never run with the new sentence as its input.
  - evidence: voice_rs/tests/setup_dialogue/frame.rs "yes and no answer the pending question and a new request never runs the old action"
  - breaker: `voice_rs/src/replies.rs:238` skips the check when a pending action exists and runs the next sentence as the command, whatever it was.
- AC-013: No rule is ever created for `distracting.example` or for any target that was not said: a create command with no target gets "What target should I block?" and nothing is saved.
  - evidence: voice_rs/tests/setup_dialogue/frame.rs "a create with no target asks and saves nothing"
  - breaker: The fallback site at `voice_rs/src/seal_gate/mod.rs:128,151` still turns an unclear sentence into a saved rule for a made-up site.
- AC-014: "Seal that" asks first and names the stakes, for a timed block: "Seal the YouTube block until 3:42 PM? You won't be able to turn it off or delete it before then." Only "yes" seals it, with an active schedule seal. For an always-on rule Maeve offers a 10 minute countdown seal by name and seals only on "yes". With nothing to seal she says so.
  - evidence: voice_rs/tests/setup_dialogue/follow_ups.rs "seal that asks first and names what is at stake"
  - breaker: A stray "seal that" locks a rule at once with no question, or the question does not say for how long.
- AC-015: Deleting a rule asks first and names the rule and what it blocks ("Delete the YouTube rule? YouTube will be open again right away."); only "yes" deletes it. A sealed rule is not deleted and the reply gives the unlock step.
  - evidence: voice_rs/tests/setup_dialogue/follow_ups.rs "delete asks first and a sealed rule is kept"
  - breaker: A misheard sentence deletes a rule with no question, or the seal check is skipped on the voice path.
- AC-016: "Make it 3 hours" and "add Reddit too" change the rule in `last_rule_id` (or the open draft): a longer time or one more site is tightening and applies at once with an echo of the new specifics; a shorter time or a removed site goes through `allow_edit`, so on a sealed rule it is refused with the unlock step and on an unsealed rule it applies.
  - evidence: voice_rs/tests/setup_dialogue/follow_ups.rs "make it three hours and add reddit too change the last rule through the seal check"
  - breaker: A follow-up makes a second rule instead of changing the first, or shortening a sealed block slips past the seal.
- AC-017: "Undo that" puts back the state from before the last change made in this thread: a rule just created is removed, a rule just edited or deleted gets its saved earlier form back. When the undo would loosen a rule that is sealed now it is refused with the unlock step. With nothing to undo in this thread Maeve says so. Undo works once per change and only inside the thread that made it.
  - evidence: voice_rs/tests/setup_dialogue/follow_ups.rs "undo that restores the earlier state and respects seals"
  - breaker: Undo becomes a back door around a seal, or it restores a stale copy and wipes a change the user made in the app in between.
- AC-018: Every change is saved through the store's atomic save (temporary file, sync, rename): when the save fails halfway the old `rules.json` is whole and Maeve says nothing was saved. A missing `rules.json` is treated as no rules; an empty or corrupt one makes Maeve say she cannot read the rules, and it is not overwritten. A `rules.json` in the form saved by `main` at `30292d7` loads with every rule.
  - evidence: voice_rs/tests/setup_dialogue/store_safety.rs "saves are atomic and a broken rules file is reported and left alone"
  - breaker: A corrupt file is read as "no rules" and the next voice command overwrites the user's whole rule set with one new rule.
- AC-019: Every test in this contract uses a temporary config folder through `LEKO_PILL_CONFIG_DIR` and temporary Applications folders, and the reply paths take their folder from the turn context: no test and no reply path under test reads `~/Library/Application Support/Leko/`.
  - evidence: voice_rs/tests/setup_dialogue/store_safety.rs "no test reads the real config folder"
  - breaker: `browser_guard_voice` reads the real folder through `default_pill_config_dir` (`status_reply.rs:56`), so a test result depends on, or leaks, the user's real rules.
- AC-020: Every reply this contract adds has no em or en dash and at most two sentences. Every code file added or changed has at most 349 lines, a snake_case name for new Rust files and at most 8 code files in its folder; `voice_rs/src/` still holds exactly 8 entries; `daemon/src/page_facts.rs` and `src/blocker-extension/` have no change on the branch.
  - evidence: voice_rs/tests/setup_dialogue/store_safety.rs "replies are short and dash free and the layout rules hold"
  - breaker: The new logic is piled into `replies.rs` (339 lines) or `turn_context.rs`, or a ninth file lands in `voice_rs/src/`.

## Checklist coverage
- DATA-1 -> criterion:AC-018
- DATA-2 -> criterion:AC-018
- DATA-3 -> criterion:AC-018

## Edge cases
- `rules.json` is missing, empty or corrupt when a turn starts -> AC-018
- The save fails halfway (disk full) while applying a block -> AC-018
- "Yes" arrives 51 seconds after Maeve's question -> AC-011
- A new request arrives while a question is pending -> AC-012
- "Block it" with no target and nothing in the frame -> AC-013
- "Turn off YouTube" when two rules cover YouTube (a full block and a Shorts block) -> AC-003
- An installed app shares its name with a website (Discord) -> AC-008
- "Undo that" after the rule was sealed, or after it was changed in the app -> AC-017
- "Make it 30 minutes" on a sealed 2 hour block -> AC-016
- A length that cannot be understood ("for a while") -> AC-009
- An app installed outside `/Applications` and `~/Applications` -> out-of-scope: only those two folders are scanned in this contract
- Routine schedules, Pomodoro changes, pass requests and partner or typing seals by voice -> out-of-scope: this contract covers one-time lengths, always-on rules and the two seals named in AC-014; the other paths keep working as they do today

## Out of scope
- Router and prompt changes: they belong to `glide-layer-bench-and-routing`, and this contract uses the routes and the Stage 0 result that contract returns.
- Term definitions, capability and focus help replies, and any pill drawing: they belong to `term-help-and-pill-tooltips`.
- New rule kinds, new seal kinds, or any change to how the enforcer and the daemon enforce rules.
- Reading or printing the user's real `rules.json`; any change to `daemon/src/page_facts.rs`, `src/blocker-extension/`, live binaries or `main`.
- Any model speed gate. The 1 ms limit in AC-002 is on plain file and memory code, not on a model.

## Decisions
- The snapshot is cached in memory and refreshed when a watched file's change time moves; apps are scanned at start and at thread open | this is the only way to stay under 1 ms without reading stale rules | REVERSIBLE
- Installed apps are read from `.app` folder names and their bundle ids in `/Applications` and `~/Applications` only | those are the two folders asked for, and bundle ids are what the enforcer matches | REVERSIBLE
- A block with no length gets one question instead of a silent always-on rule | an endless block made by accident is the worst surprise a quick voice command can cause | REVERSIBLE
- A name that is both an app and a website is always asked about, and "both" makes two rules | one rule can hold only one target kind | REVERSIBLE
- "Seal that" uses an active schedule seal for a timed block and offers a 10 minute countdown seal for an always-on rule | these are the simplest seals that need no extra setup by voice | REVERSIBLE
- Tightening never asks; sealing and deleting always ask, naming the stakes | tightening is always allowed by the edit gate and easy to undo, while a seal or a delete is not | REVERSIBLE
- "Undo that" restores the saved earlier form, goes through the seal check, and works only inside the same thread | undo must not become a way around a seal or reach back across conversations | REVERSIBLE
- New code goes into subfolders of `voice_rs/src/dialog/` (setup, slots, frame) and tests into `voice_rs/tests/setup_dialogue/` | `voice_rs/src/` and `voice_rs/tests/` are both at 8 files and `replies.rs` has 10 lines of room | REVERSIBLE
- The old `pending_action` and `active_draft` fields are replaced by the frame, not kept next to it | two memories of the same turn is how the unconfirmed-action hole appeared | REVERSIBLE
- Older tests in `voice_rs/tests/multi_turn/` and `voice_rs/tests/maeve_replies.rs` that assert the old flow (tightening asks for a Yes, or "What target should I use?") are rewritten to the instant-tightening and frame behavior, and every rewritten test is named in the report | the user approved this before the queue opened, as with 2i | REVERSIBLE
