# Contract: teacher-spec-lock-and-playbook

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Maeve's everyday replies stop sounding canned and stop being wrong: 12 chosen replies rotate through 4 to 5 phrasings, the audited wording bugs are fixed, and "what can Leko do" is pinned in one versioned file (`spec_version = "2026.12.1"`) with a hash per part. On top of that lock sits a local, offline playbook that answers known questions with checked templates and live values, with no network at all.

## Domains
Domains: data
Verify-Timeout: 3600

## Acceptance criteria
- AC-001: A text key in `maeve.toml` may be one quoted line or a list of 2 to 5 quoted lines, and the 12 variety keys (`general.greeting`, `general.presence`, `general.ack`, `general.unsupported`, `boundary.online`, `boundary.device`, `boundary.notifications`, `general.gibberish`, `general.cancel`, `urge.calm`, `general.coaching`, `focus.covered`) each ship 4 or 5 lines; every one-line key reads exactly as before.
  - evidence: voice_rs/tests/reply_variety/main.rs "a key can be one line or a list and the twelve variety keys have four or five lines"
  - breaker: the loader still rejects a list as "this must be text between quotes", so the whole built-in file fails to load.
- AC-002: On live turns the same key never gives the same line twice in a row, and over as many turns as it has lines every line is used once.
  - evidence: voice_rs/tests/reply_variety/main.rs "a key never repeats a line back to back and uses every line"
  - breaker: the line is picked at random, so "I'm here. What do you need?" comes out twice in a row.
- AC-003: Tests stay predictable: with no setup a key starts at its first line and steps in order, a fixed-order helper returns any chosen line, and only the live program starts each key at a per-launch offset.
  - evidence: voice_rs/tests/reply_variety/main.rs "the first line comes first in tests and the helper returns a chosen line"
  - breaker: rotation is seeded from the clock everywhere, so every existing test that pins a greeting fails one run in four.
- AC-004: Every line of a list uses exactly the same `{placeholder}` set as its siblings, has no em-dash or en-dash, passes the banned-word and length checks that single lines pass, and no list holds the same line twice.
  - evidence: voice_rs/tests/reply_variety/variant_lines.rs "every line of a list has the same placeholders no dash and no banned word"
  - breaker: the third phrasing of a reply drops `{name}`, so one turn in four speaks a sentence with a hole in it.
- AC-005: Only the 12 variety keys may be lists: a list on any other key (every ladder question, delete and seal confirmations, seal blocks, term definitions, file and clock errors) fails the spec test in the built-in file, and in the user's live file it is ignored with one logged problem while the built-in line is kept.
  - evidence: voice_rs/tests/reply_variety/variant_lines.rs "only the twelve variety keys may be lists"
  - breaker: a list is added to the delete confirmation, so the user hears a different question each time they are asked to confirm a delete.
- AC-006: The user's existing live dialogue file still loads: a one-line override of a variety key replaces the whole list (that key then has one line), a list override with a wrong placeholder is ignored and the built-in list is kept, and a broken live file keeps the last good words.
  - evidence: voice_rs/tests/dialogue_spec/live_file.rs "a live file from before lists still loads and a bad list is ignored"
  - breaker: the merge expects a list for variety keys, so the user's own one-line greeting is thrown away after the update.
- AC-007: Greetings and "are you there" checks are answered as such: "Hello, is anyone there?", "Hey, are you there?", "good morning Maeve" and "anyone there" get `general.greeting` or `general.presence`, the phrase lists live in a data file, and "hello block YouTube" still goes to the router.
  - evidence: voice_rs/tests/reply_wording/main.rs "hello is anyone there gets a presence reply and a command after hello still routes"
  - breaker: only the exact word "hello" matches, so "Hello, is anyone there?" is answered with "I can't do that yet."
- AC-008: `general.unsupported` never says "I can't do that yet": none of its lines has the word "yet", each says Maeve is not built for that and names what she does do; after the router says a request is unsupported, a web search or a pasted URL gets `boundary.online`, a phone or iPad request gets `boundary.device`, a notifications-only request gets `boundary.notifications`, and everything else gets `general.unsupported`.
  - evidence: voice_rs/tests/reply_wording/main.rs "unsupported requests get an honest reply and online device and notification ones get their own"
  - breaker: the boundary check runs before the router, so "block notifications from Slack while I work" is refused instead of being handled as a rule.
- AC-009: "By voice ... the Leko app" wording stays only in `errors.by_voice_limits`, and "Leko app" is written with a capital L in all 5 lines that name it; no spoken text says "leko app".
  - evidence: voice_rs/tests/reply_wording/main.rs "leko app is capitalized and voice limits wording stays in one key"
  - breaker: a boundary reply borrows "use the Leko app" for something the app cannot do either.
- AC-010: "rule" is a term: `docs/vocab/leko-terms.json` has 24 terms, "what is a rule" gets its spoken definition, and the pill does not underline the word "rule" in replies (the entry carries `"underline": false`, and terms without that field still underline).
  - evidence: voice_rs/tests/term_help/main.rs "rule is a term with a spoken definition"
  - breaker: "rule" is added as a form of "target", so asking what a rule is explains targets.
- AC-011: The pill reads the 24-term file, underlines the 23 older terms as before and skips terms marked `"underline": false`.
  - evidence: ui/src/native/term_hints/term_spans.rs "a term marked no underline is not underlined and older terms still are"
  - breaker: the new field makes the pill's parser reject the file, so no term is underlined at all.
- AC-012: "What terms can you explain" opens a real question with 6 options (Rule, Target, Schedule, Penalty, Pass, Seal); picking one or saying it gives that term's definition, and the question's line stays one exact sentence.
  - evidence: voice_rs/tests/term_help/main.rs "the terms question has six options and each gives its definition"
  - breaker: the menu stays plain text, so the footer shows nothing to pick and "seal" said next is routed as a new command.
- AC-013: Counts read right: "1 minute", "1 second", "1 recorded pass", "2 minutes", in the unlock step, time left, pass count and the browser guard warning.
  - evidence: voice_rs/tests/reply_wording/main.rs "one minute one second and one recorded pass are singular"
  - breaker: the plural form is fixed in one helper only, so the countdown step still says "1 minutes".
- AC-014: Focus time is spoken in minutes: 1500 seconds is "25 minutes", 90 seconds is "1 minute 30 seconds", 45 seconds is "45 seconds"; no reply says "focus seconds".
  - evidence: voice_rs/tests/reply_wording/main.rs "focus time is spoken in minutes"
  - breaker: the reply still says "it needs 1500 focus seconds and 300 are done".
- AC-015: A refused pass is said in plain words: no pass on the rule, the pass cap reached, and any other reason each have their own line, and the raw core error text goes to the log, never to speech.
  - evidence: voice_rs/tests/reply_wording/main.rs "a refused pass is said in plain words"
  - breaker: the reply reads "No pass for YouTube: invalid input: the pass cap was reached."
- AC-016: A time on the next calendar day is spoken with "tomorrow" ("tomorrow at 12:15 AM"), a later day with its weekday, and a time later today is unchanged.
  - evidence: voice_rs/tests/reply_wording/main.rs "a time after midnight says tomorrow"
  - breaker: at 11:50 PM "until 12:15 AM" sounds like it already passed.
- AC-017: A rule made by voice is named after its site ("YouTube", not "Block YouTube"); the rules list says it once ("YouTube rule, on") instead of "YouTube blocks YouTube"; rules already named "Block YouTube" are not renamed and both "turn off YouTube" and "turn off Block YouTube" still find them.
  - evidence: voice_rs/tests/reply_wording/main.rs "a voice made rule is named after its site and old names still match"
  - breaker: the matcher now looks for the new name only, so a user cannot turn off the rule they made last week.
- AC-018: Jargon is gone: the theme replies are "Switched to light mode." and "Switched to dark mode.", the corner reply is "Moved to the {corner}.", no `pill.*` reply says "pill" or "anchor", and `edit.rule_gone` says "rule", not "block".
  - evidence: voice_rs/tests/reply_wording/main.rs "theme and corner replies have no pill or anchor jargon"
  - breaker: "Moved the pill anchor to top right." is still spoken.
- AC-019: The 8 replies that already say nothing happened lose the tail ", so nothing changed" (`custom.already_exists`, `custom.unknown_rule`, `custom.many_match`, `packs.unknown`, `packs.not_saved`, `edit.rule_gone`, `errors.no_rule_matches`, `errors.gone`); the failure replies that need it (`seal.seal_failed`, `errors.unsaved`, `errors.clock`) keep it.
  - evidence: voice_rs/tests/reply_wording/main.rs "replies that already say no change drop the nothing changed tail"
  - breaker: the tail is removed everywhere, so a failed save no longer tells the user their rules are unchanged.
- AC-020: Every sentence not on this contract's change list is byte for byte what it was: the approved-edits test passes with exactly the planned changes recorded in `old_sentences.tsv`.
  - evidence: voice_rs/tests/dialogue_spec/main.rs "the default words match today's replies except the approved edits"
  - breaker: a cleanup pass rewords a seal block line that nobody approved.
- AC-021: Core has one capability list built from exhaustive matches with no catch-all arm: 7 targets, 4 schedules, 2 usage limits, 10 seals, 2 passes, 1 penalty, 4 change directions, 3 edit decisions. Adding a variant fails the build or the test until the list and its hash are updated.
  - evidence: core/tests/capability_lock.rs "the capability list names every variant and has no catch all arm"
  - breaker: a new seal is added behind a `_ =>` arm, so the Teacher prompt and the playbook never learn it exists.
- AC-022: The edit gate is pinned as a table of 80 rows (4 directions by 10 seals by met or not met): tightening is always allowed and every other row gives today's answer.
  - evidence: core/tests/capability_lock.rs "the edit gate table has eighty rows and matches allow edit"
  - breaker: a refactor lets a weaken edit through one unmet seal and nothing notices.
- AC-023: `docs/spec/teacher_policy.toml` carries `spec_version = "2026.12.1"` and 10 hashes (targets, schedules, usage, seals, passes, penalty, edit_gate, terms, ladder, dialogue); tests in core and voice recompute them and, on a mismatch, fail naming the part and printing the new hash.
  - evidence: voice_rs/tests/capability_lock/main.rs "the policy file hashes match the code the terms the ladder and the dialogue"
  - breaker: a term is added to `leko-terms.json` and the version stays "2026.12.1", so old playbook entries keep answering from an out of date spec.
- AC-024: The dialogue hash covers structure only (keys, placeholder sets, question ids, option ids, modes and next links): rewording a line or adding a phrasing leaves it unchanged, and adding a key, changing a placeholder or moving a link changes it.
  - evidence: voice_rs/tests/capability_lock/main.rs "rewording a line keeps the dialogue hash and a new placeholder changes it"
  - breaker: the hash covers the sentences, so fixing a typo marks every playbook entry stale.
- AC-025: The pass and usage saves cannot be reached around the gate: a test lists every caller of the pass state and usage state save functions and of the 5 gated change sites, and fails when a new caller appears that is not on the checked list.
  - evidence: core/tests/capability_lock.rs "pass and usage saves have only the checked callers"
  - breaker: a new voice action calls the usage reset directly and wipes a sealed rule's used time.
- AC-026: The playbook is `learned_playbook.toml` in the support folder: it is saved by temp file and rename; a missing file means the built-in seed only; an empty or broken file is reported once with its path, left byte for byte as it is, and the seed alone is used.
  - evidence: voice_rs/tests/playbook/main.rs "a broken playbook is reported left untouched and the seed still answers"
  - breaker: a parse error is treated as an empty playbook and the next save writes over every learned entry.
- AC-027: A playbook file written in an older shape (no `v`, or entries without the newer fields) still loads; entries it cannot understand are skipped one by one and kept in the file on the next save.
  - evidence: voice_rs/tests/playbook/main.rs "an older playbook loads and unknown entries are kept"
  - breaker: one entry with an unknown field makes the whole file fail to parse.
- AC-028: A playbook hit is exact: the utterance, lowercased with end punctuation and extra spaces removed, must equal one of an entry's up to 8 patterns; "what time is it" answers "It's 3:42 PM." from the seed and "what time is it in Tokyo" does not match.
  - evidence: voice_rs/tests/playbook/main.rs "what time is it is answered from the seed and a near miss is not"
  - breaker: matching is by prefix, so a question about Tokyo gets the local time as its answer.
- AC-029: The playbook runs after the canned replies, the screen words, the browser guard and the pending-answer step and before the router; while a question is waiting, only an entry whose `prev_node` names that question can match; a hit calls the router 0 times.
  - evidence: voice_rs/tests/playbook/main.rs "a hit skips the router and a waiting question is not hijacked"
  - breaker: "yes" is learned as a pattern and now answers every confirmation question with a canned line.
- AC-030: Templates may hold only the 5 live values (`{local_time}`, `{local_day}`, `{active_rules_summary}`, `{rule_time_left}`, `{app_local_status}`), filled on the turn from the same code Maeve already uses; an entry whose value cannot be filled right now is skipped and the turn goes on to the router.
  - evidence: voice_rs/tests/playbook/main.rs "live values are filled on the turn and an unfillable entry is skipped"
  - breaker: the time is stored in the template when it was learned, so Maeve reports yesterday's time.
- AC-031: An entry has `templates` with 1 to 4 lines that rotate like the variety keys; each line is checked on load, a failing line is dropped alone, and an entry with no passing line is never served.
  - evidence: voice_rs/tests/playbook/main.rs "a bad template line is dropped and the others still rotate"
  - breaker: one bad line removes the whole entry, or a bad line is served because only the first was checked.
- AC-032: A route entry only hands the router's own output shape (label, sub-label, a canonical sentence) to the same dispatch a spoken request uses: a learned "turn off YouTube" on a sealed rule gets the same refusal as saying it, and no playbook code calls a save.
  - evidence: voice_rs/tests/playbook/main.rs "a learned route on a sealed rule is still refused"
  - breaker: the playbook applies the change itself and a sealed rule is turned off by a remembered phrase.
- AC-033: Only `live` entries are served; `pending`, `stale` and `rejected` never are; each entry stores the `spec_version` and the hashes of the parts it touches, and on load only entries whose stored hashes differ from the policy file become `stale`.
  - evidence: voice_rs/tests/playbook/main.rs "only live entries are served and a changed part makes only its entries stale"
  - breaker: a version bump marks all entries stale, or none, so the playbook is either wiped or wrong.
- AC-034: `teacher_reply_check` accepts a line only when it is at most 2 sentences with no URL, no markdown, no unknown `{value}`, no claim that Maeve changed, set, blocked or turned on something, and no description of an outside app or site; numbers, times and names are allowed only when they come from the user's utterance, Leko's own spec words, or the filled live values. "I don't see Notion on this Mac." passes and "Notion is a note-taking app." fails.
  - evidence: voice_rs/tests/teacher_reply_check/main.rs "a reply may name what the user said or what leko sees and never describe an outside app"
  - breaker: the check only looks for URLs, so a line that explains what an app does is stored and spoken as if Maeve knew it.
- AC-035: Every reply turn writes one decision-log row with `v`, `ts_ms`, `turn_id`, `spec_version` and `playbook_id` (empty when the playbook was not used), including the canned greeting and thanks replies that wrote no row before; rows written before this change still read.
  - evidence: voice_rs/tests/playbook/main.rs "every reply writes a log row with a turn id and old rows still read"
  - breaker: a greeting writes no row, so a thumbs-down on it can never be joined to what was said.
- AC-036: The playbook costs nothing when idle: the file is re-read only when its change time or size differs, a turn with no change does 0 playbook file reads, and all new files (playbook, policy copy, logs) resolve under one support folder that tests point at a temp folder.
  - evidence: voice_rs/tests/playbook/main.rs "an unchanged playbook is not re-read and tests write only to their temp folder"
  - breaker: the playbook is parsed on every turn, or a test run writes a playbook into the real Leko folder.
- AC-037: After the change every code file is at most 349 lines and every folder holds at most 8 code files (`tools/contract-runtime/check_structure.py` passes), `Cargo.lock` is unchanged, `voice_rs/src/main.rs` gains no logic, and nothing in `src/blocker-extension/`, `glide/src/msi/` or the GLiDE model files changes.
  - evidence: voice_rs/tests/capability_lock/main.rs "the spec lock keeps layout caps the lock file and protected files unchanged"
  - breaker: list support is added as a ninth file in `dialog/spec/`, or `replies.rs` grows past the cap with the playbook hook.

## Checklist coverage
- DATA-1 -> criterion:AC-026
- DATA-2 -> criterion:AC-026
- DATA-3 -> criterion:AC-027

## Derived checklist
Not used: the Domains line names `data`.

## Edge cases
- A list with one line, or with 6 lines -> AC-001
- A user's live file that overrides a variety key with a single line -> AC-006
- "Hello" followed by a real command in one breath -> AC-007
- "block notifications from Slack" (a rule, not a boundary) -> AC-008
- A rule named "Block YouTube" from before the update -> AC-017
- A pass refused for a reason core adds later -> AC-015
- A deadline exactly at midnight -> AC-016
- A playbook entry that names a question that no longer exists -> AC-033
- Two playbook entries with the same pattern -> AC-028
- The playbook file deleted while the worker runs -> AC-036
- A template that would speak a rule name the user has since deleted -> AC-030
- Rotation state after the worker restarts -> out-of-scope: rotation lives in memory only, so the first reply after a restart may repeat the last one before it.
- Variety for ladder questions and confirmations -> out-of-scope: these stay one exact line on purpose.

## Out of scope
- Any network call, key or Teacher model (contract 3). This contract works fully offline.
- Learning new playbook entries on its own; this contract ships the store, the matcher, the checker and a built-in seed.
- Moving the hardcoded browser and Pomodoro English in core into `maeve.toml`, beyond the plural fix.
- Renaming rules the user already has.
- Fuzzy or meaning-based playbook matching.
- Rewording any reply that is not on the decision page's change list.

## Decisions
- Rotation is round robin per key, held in memory, first line first by default; the live program starts at a per-launch offset | never back to back, every line gets used, and existing tests stay stable with no edits | REVERSIBLE
- The variety keys are a pinned list of 12 in the spec test, not "any key that happens to be a list" | high-stakes lines must stay one exact sentence, and a typo must not create variety by accident | REVERSIBLE
- List support goes in a new subfolder of `dialog/spec/` | that folder already holds 8 code files | REVERSIBLE
- Boundary replies are picked by a small phrase list at the router's "unsupported" answer only, from a data file | an honest specific reply with 0 ms cost, and no chance of catching a real rule request | REVERSIBLE
- "rule" is not underlined in the pill | the word is in nearly every reply; underlining it everywhere is noise | REVERSIBLE
- Voice-made rules are named after the site and old "Block X" names are left alone | the user asked for "YouTube"; renaming saved rules would touch user data | REVERSIBLE
- The capability code lives in `core/src/capability/` and the policy file is compiled in from `docs/spec/teacher_policy.toml` | one source for core tests, voice tests and (later) the Teacher prompt; `core/src/models` and `core/src/services` are full | REVERSIBLE
- The dialogue hash covers structure, not sentences | wording edits and the user's live file must not make learned entries stale | REVERSIBLE
- Playbook entries store per-part hashes next to `spec_version` | a change to seals should stale only entries that touch seals | REVERSIBLE
- Playbook matching is exact after normalizing, up to 8 patterns per entry | a wrong offline answer is worse than a miss; misses go to the router as today | REVERSIBLE
- The seed playbook is compiled in and holds "what time is it" and "what day is it" | proves the path end to end with no network and gives two useful answers on day one | REVERSIBLE
- The reply checker lives in `voice_rs/src/frontier/` and ships in this contract | playbook templates need it before any Teacher exists | REVERSIBLE
- The checker uses a closed word list: Leko's spec words, the user's own words, the filled live values, plus `extra_words` in the policy file | this is what makes "never describe an outside app" testable | REVERSIBLE
- Live-value wording (how a rules summary or time left is phrased) comes from `maeve.toml`, not from templates | one voice for the same fact everywhere | REVERSIBLE
- The policy file lists exactly the 5 live values that have a filler; `next_rule_change` and `pass_left_today` wait | a listed value with no filler would make entries that can never be served | REVERSIBLE
- Tests build with `CARGO_TARGET_DIR=target/ladder` and temp support folders, never `--release` into the normal target folder | `~/bin/*` link into `target/release`, and GLiDE tests write into the real Leko folder without `LEKO_GLIDE_MSI_DIR` | REVERSIBLE
