# Contract: true-ladder-pill-and-voice

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Every question Maeve asks while building a rule walks the true concept ladder one rung at a time (Target, then Apps, Websites or Whole Device, then the kind, then the value; Schedule, then Time-Based or Usage-Based, then the kind, then the value), with Title Case names from one ladder file that core, voice, the pill and the user docs all agree on. Direct commands such as "Block YouTube for an hour" still apply in one turn.

## Domains
Domains: ui, data
Verify-Timeout: 2400

## Acceptance criteria
- AC-001: `docs/vocab/leko-ladder.json` lists every rung once with `id`, `layer`, `parent`, `display_name`, `rust` (the core type or variant, or null) and spoken `aliases`; ids are unique, every parent exists, `layer` equals the parent's layer plus 1, and the root is "Technology Management Rule" at layer 0.
  - evidence: voice_rs/tests/ladder_guard/main.rs "every ladder rung is unique and sits one layer under its parent"
  - breaker: Pomodoro Schedule is listed at layer 2 next to Time-Based, or a rung names a parent that does not exist.
- AC-002: Every variant of `Target`, `DeviceAction`, `TimeBasedSchedule`, `UsageLimit`, `Penalty`, `Pass`, `PassRequirement`, `PassLength`, `PassCap` and `Seal` has a `display_name()` in leko-core that returns its Title Case ladder name (for example "Specific Websites", "One-Time Schedule", "Force Close Penalty", "Lock Screen"), and `PolicyPack` gains a Title Case `display_name` ("Gaming", "Social Media") while `.spoken` stays unchanged.
  - evidence: core/tests/native_vocabulary.rs "every ladder type has a title case display name"
  - breaker: `display_name()` is built from the Debug name, so the pill shows "OneTimeSchedule", or the pack list changes `.spoken` and breaks "turn on the gaming pack".
- AC-003: Every rung in the ladder file that names a core variant has the same text as that variant's `display_name()`, and every core variant from AC-002 has exactly one rung.
  - evidence: voice_rs/tests/ladder_guard/main.rs "ladder names match core display names for every variant"
  - breaker: core says "Allow Only Apps" while the ladder file says "Allow-Only Apps", so voice and pill show two spellings.
- AC-004: Every `maeve.toml` node that has options, except the shared Yes and No set, is listed in the ladder file's `questions` map with its parent rung; every option in it is either a rung whose `parent` and `layer` match all its siblings and whose label contains that rung's display name, or (only under a layer 3 parent) a `source`, `type` or `upload` value option.
  - evidence: voice_rs/tests/ladder_guard/main.rs "every option list holds true siblings with ladder labels"
  - breaker: a "Policy pack" button sits next to "Websites", or a new node is added to maeve.toml without a ladder entry and nobody notices.
- AC-005: No option label in `maeve.toml` is an old flat label ("Website", "App", "Policy pack", "Custom rule", "Pomodoro", "Until turned off"), and no saved rule name template starts with "Block".
  - evidence: voice_rs/tests/ladder_guard/main.rs "no old flat label is left in the dialogue file"
  - breaker: "Until turned off" survives in `ask_schedule` beside "Always On Schedule".
- AC-006: `docs/vocab/USER_VOCABULARY.md` names every rung at layers 1 to 3 by its display name next to its Rust name, and every Rust name it lists has a rung.
  - evidence: voice_rs/tests/ladder_guard/main.rs "user vocabulary and the ladder name the same rungs"
  - breaker: the ladder gains "Whole Device" but the user doc still only says `WholeDevice`.
- AC-007: "What target should I use?" offers exactly Apps | Websites | Whole Device; Apps leads to Specific Apps | Allow-Only Apps; Websites leads to Specific Websites | Topic-Detected Websites | Allow-Only Websites | Custom Website Rule; each pick, clicked or spoken, opens the next rung's question.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "the target question walks the ladder one rung at a time"
  - breaker: picking Websites jumps straight to the site list and Topic-Detected Websites can never be reached by clicking.
- AC-008: The spoken aliases still land on the right rung: "whole computer", "entire computer", "my Mac" and "computer" pick Whole Device; "custom rule" picks Custom Website Rule; "policy pack" and "pack" pick Topic-Detected Websites; "turn on the gaming pack" still turns on `pack-games`; "what is a policy pack" explains Topic-Detected Websites.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "the old spoken words still reach the right rung"
  - breaker: saying "my Mac" at the target question is heard as an app name and Maeve asks which app.
- AC-009: Every option of every guided node can also be answered by voice, and a footer pick gives the same reply as saying the label.
  - evidence: voice_rs/tests/pill_footer_bridge/main.rs "every footer option can also be answered by voice"
  - breaker: "Topic-Detected Websites" and "Allow-Only Websites" share the word "Websites", so saying either picks the wrong one.
- AC-010: Topic-Detected Websites lists the 11 block packs by Title Case display name plus one "Type topic" option (12 at most, inside the footer limit); allow packs are not in that list, still turn on by voice, and their reply says they are on, never "Blocked".
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "topic values are title case block packs and allow packs never say blocked"
  - breaker: the list holds 18 options, the pill drops the footer, and turning on the work pack replies "Blocked work".
- AC-011: The schedule question offers Time-Based | Usage-Based; Time-Based offers One-Time Schedule | Always On Schedule | Routine Schedule | Pomodoro Schedule; One-Time Schedule offers 30 minutes | 1 hour | 2 hours | Type length; a time rule saves `usage_based: None` and is never asked about a usage limit.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "time based rules never ask about usage"
  - breaker: every guided rule stops at a "Usage limit: None?" question before it applies.
- AC-012: A spoken answer can skip rungs: at any target or schedule question, a sentence that names a site, app or length ("YouTube", "for an hour", "until I turn it off") fills that slot and moves to the first missing question; "Block YouTube for an hour" with no open question applies in one turn with no question.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "a direct command or a deeper spoken answer skips the rungs it already fills"
  - breaker: after the restructure "Block YouTube for an hour" asks "Time-Based or Usage-Based?".
- AC-013: Whole Device asks Lock Screen | Log Off | Restart | Shut Down, then goes straight to the Time-Based question, and saves a `WholeDevice` rule with `penalty: None` that passes `validate()`.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "a whole device rule saves with no penalty"
  - breaker: the builder copies the app path and saves Force Close Penalty, so `validate()` rejects the rule and nothing is saved.
- AC-014: Allow-Only Apps and Allow-Only Websites reuse the app and site pickers, save `AllowOnlyApps { allowed_apps }` or `AllowOnlyWebsites { allowed_sites, allowed_topics: [] }` with Force Close Penalty, and the reply says only those are allowed, never "Blocked".
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "allow only rules save the allowed list and never say blocked"
  - breaker: picking Slack under Allow-Only Apps saves a Specific Apps rule that blocks Slack.
- AC-015: Routine Schedule offers Weekdays 9 AM to 5 PM | Every Day 9 AM to 5 PM | Type days and hours; a preset saves the matching `days` and one `windows` entry (540 to 1020) in core's day numbering; typed text that cannot be read asks again and saves nothing.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "a routine preset saves the right days and window"
  - breaker: Weekdays is saved as days 0 to 4, which core reads as Sunday to Thursday.
- AC-016: Usage-Based offers Time Limit | Session Limit; Time Limit offers 30 minutes a day | 1 hour a day | Type minutes; Session Limit offers 3 a day | 5 a day | Type sessions; each saves Always On Schedule with `TimeLimit { minutes, period: daily }` or `SessionLimit { max_sessions, period: daily }`; zero or a non-number asks again.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "usage limits save minutes or sessions per day"
  - breaker: typing "0" saves a zero-minute limit that blocks the app the moment it opens.
- AC-017: After a rule applies, Maeve offers Add Seal | Add Pass; Add Seal keeps today's 10 minute Countdown Seal; Add Pass asks Countdown Pass | Typing Pass | Physical Pass | Mental Pass and saves `EarnPass` with a 15 minute Timed Pass and 3 Limited Passes per window; on a sealed rule Add Pass goes through the seal check like any other loosening.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "add pass saves an earn pass and a sealed rule refuses it"
  - breaker: Add Pass writes a pass straight onto a sealed rule and so bypasses the seal.
- AC-018: A new rule's default name is its natural target name with no "Block" and no kind label: the app's name ("Discord"), the site's brand name when voice's known-site list has it ("YouTube") or else the domain as written ("example.org"), the pack's display name ("Gaming"), the device action ("Lock Screen"), joined with "and" for more than one; apps and websites rules always get Force Close Penalty with no question.
  - evidence: voice_rs/tests/ladder_guard/guided_flows.rs "a new rule is named after its target with no block word"
  - breaker: the rule list shows "Block the Discord app" or "youtube.com Specific Websites".
- AC-019: `docs/vocab/leko-terms.json` holds one short definition for each of 23 ladder terms (the 5 pillars Target, Schedule, Penalty, Pass and Seal; Whole Device, Time-Based, Usage-Based; the 12 target and schedule kinds; Force Close Penalty, Earn Pass, Countdown Seal); each id is a ladder rung id, spoken stays at most 160 characters and tooltip at most 110, and each `doc_anchor` is found in USER_VOCABULARY.md.
  - evidence: voice_rs/tests/term_help/replies_and_layout.rs "one term file holds a short definition for every ladder term"
  - breaker: Penalty has no term, so "what is a penalty" gets the "I don't know that word" reply.
- AC-020: Asking about each term explains it with a real example, the term list Maeve reads out is built from the term file instead of 5 hand-kept copies, and "what is a policy pack" or "what is a custom rule" explains the new rung.
  - evidence: voice_rs/tests/term_help/main.rs "each ladder term is explained and a real example is added"
  - breaker: `TERM_LIST` in terms.rs still says "policy pack, custom rule and Pomodoro" after the term file changed.
- AC-021: The pill underlines every term form as a whole word, case-blind, in Maeve's replies, and never underlines plain "apps" or "websites"; the term count comes from the file, not a fixed 7.
  - evidence: ui/src/native/term_hints/term_spans.rs "terms and plurals are found as whole words only"
  - breaker: every "websites" in a reply is underlined because a bare plural became a term form.
- AC-022: On a release pill, a reply that names ladder terms shows underlines and tooltips for them, and the target question footer shows the real ladder labels Apps, Websites and Whole Device read from `maeve.toml` (counter "1/3"), with a long label such as "Topic-Detected Websites" ending in an ellipsis instead of pushing the counter off.
  - evidence: tests/ui/native/pill-native-footer.test.mjs "the target question shows the real ladder labels"
  - breaker: the footer test still uses its own made-up "A website" list, so a broken maeve.toml label never fails it.
- AC-023: Hovering an underlined ladder term in a reply shows its tooltip text from the term file, including the new Penalty and Custom Website Rule terms.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "every ladder term in a reply gets its own tooltip"
  - breaker: the test still checks the old `custom_rule` id, so the renamed term passes without ever being drawn.
- AC-024: A live `maeve-dialogue.toml` made by an older build still loads: nodes whose option ids changed fall back to the new default words with one log line each, and the user's edits to unchanged nodes are kept; a broken file keeps the last good words.
  - evidence: voice_rs/tests/ladder_guard/main.rs "an older live dialogue file keeps its edits and takes the new ladder questions"
  - breaker: the old `ask_target_kind` with ids website, app, pack and custom is merged into the new node and the pill shows "Policy pack" again.
- AC-025: New voice code lives in `voice_rs/src/dialog/spec/dialogue_flow/` (or one subfolder of it), with at most 349 lines per file and 8 code files per folder; `voice_rs/src/main.rs` stays at 348 lines and `card_flow.rs` does not grow; the ui guard's allowed folders gain `ui/src/native/term_hints/`; `Cargo.lock` gains no package; and nothing in `src/blocker-extension/`, `src/page-regions/regions.mjs`, `enforcers/` or the GLiDE model files changes.
  - evidence: voice_rs/tests/guardrails.rs "code layout and protected paths hold"
  - breaker: the new builders are wedged into `turn_steps.rs`, which is at 307 lines, and push it past 349.

## Checklist coverage
- UI-1 -> criterion:AC-024
- UI-2 -> criterion:AC-009
- UI-3 -> criterion:AC-022
- DATA-1 -> out-of-scope: rules are saved through the existing leko-core store, whose atomic save this contract does not touch
- DATA-2 -> criterion:AC-024
- DATA-3 -> criterion:AC-024

## Edge cases
- The user says "a website" at the target question (old wording, no exact rung name) -> AC-008
- The user says "YouTube" while the Apps or Websites question is open -> AC-012
- The user types "0" or "lots" as a Time Limit -> AC-016
- The user types "weekends from noon" for a routine, which cannot be read -> AC-015
- The user clicks Add Pass after already sealing the rule -> AC-017
- An old live dialogue file still has the `pick_pack` node -> AC-024
- No apps are found on the Mac, so the app list is empty -> AC-009
- The user turns on the work pack (an allow pack) by voice -> AC-010
- The user asks "what is a pack" -> AC-008
- A Whole Device rule plus a usage limit -> out-of-scope: Whole Device goes straight to Time-Based; usage limits for the whole device need enforcer work first (decision 1f)
- A reply mentions "apps" in plain speech -> AC-021

## Out of scope
- Renaming internal code, files, CLI commands or wire keys (Contract 2).
- Guided setup for seal kinds other than the 10 minute Countdown Seal, pass kinds that need settings (Engagement Pass, Custom Verifier Pass), Rest-Of-Day Pass and Unlimited Passes.
- Changing the GLiDE router, its labels or its prompts.
- Any change to how rules are enforced.

## Decisions
- One file `docs/vocab/leko-ladder.json` holds the rungs and a `questions` map from node id to parent rung; `leko-terms.json` stays the term file that voice and pill already read | keeps the pill's term code unchanged and gives the guard one place to check | REVERSIBLE
- Layer always equals depth (parent plus 1), so Penalty, Pass and Seal kinds are layer 2 and their values layer 3 | one simple rule the guard can check; the audit's numbering skipped a layer under those three pillars | REVERSIBLE
- A rung option's label must contain its display name ("Add Seal" holds "Seal") | lets action buttons keep a verb without a second label list | REVERSIBLE
- The clash question becomes Apps | Websites | Apps and Websites, with "Apps and Websites" a ladder rung marked as a pair | keeps the approved "both makes two rules" and still passes the sibling check | REVERSIBLE
- Topic-Detected Websites shows the 11 block packs; the 6 allow packs stay voice and CLI only | 17 packs plus a type option is over the 12-option footer limit, and allow packs exempt rather than block | REVERSIBLE
- Whole Device skips Usage-Based and goes straight to Time-Based | core has no proof that usage limits work for device actions | REVERSIBLE
- Device actions display as Lock Screen, Log Off, Restart, Shut Down | "Lock" alone is a banned legacy word and is ambiguous with Seal | REVERSIBLE
- Seal and pass verifiers display as "Custom Verifier Seal" and "Custom Verifier Pass" | both Rust variants are named `CustomVerifier`; display names must be unique | REVERSIBLE
- Add Pass defaults: 4 requirement choices, 15 minute Timed Pass, 3 Limited Passes per window, Countdown Pass waits 300 seconds | the smallest useful pass with no extra questions | REVERSIBLE
- Rule names use a brand spelling from voice's existing known-site list ("YouTube"), with the domain as written for any site not on it | matches the approved D4 example without a second name table; an unknown domain is never misspelled | REVERSIBLE
- List replies say "Topics on: gaming and social media." and "Custom Website Rules on: ..." | drops "Policy packs on" while staying short to hear | REVERSIBLE
- New builders and draft fields go in `dialog/spec/dialogue_flow/` and `dialog/block_draft.rs`; the BlockDraft rename waits for Contract 2 | `dialog/actions/` and `dialog/spec/` are at 8 files; renaming twice wastes a cycle | REVERSIBLE
- The on-screen run builds the pill with `CARGO_TARGET_DIR=target/ladder` and points `LEKO_PILL_BIN` at `target/ladder/release/leko-pill`, once, at this contract's close, only the footer and term-hints files | `target/release/leko-pill` is the live `~/bin/leko-pill`, so the normal build path would replace the running pill | REVERSIBLE
