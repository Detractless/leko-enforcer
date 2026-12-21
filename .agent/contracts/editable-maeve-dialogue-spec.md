# Contract: editable-maeve-dialogue-spec

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Everything Maeve says, and every open question with its clickable options, lives in one human-editable TOML file that the user can change and save while Leko runs. The new words are used on her next turn, and a compiled-in default covers any missing or broken part. The first flow built on it fixes the live bug: "Do I have any rules?" then "Yes" now asks "What target should I use?" (Website, App, Policy pack, Custom rule) instead of jumping to a website question.

## Domains
Domains: data
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: One tracked file, `voice_rs/dialogue/maeve.toml`, holds every sentence `leko-voice` speaks and every open question node with its options (`id`, `label`, `mode`, `hears`, `next` or `action`). It is compiled into `leko-voice` with `include_str!`, and its words match the preview on `dialogue-and-flush-footer-decisions.md` as approved.
  - evidence: voice_rs/tests/dialogue_spec/main.rs "the default file holds every reply and every open question"
  - breaker: Questions move to the file, but confirmations, seal lines and error lines stay as `const` strings in the action modules, so editing the file changes only half of what Maeve says.
- AC-002: A guardrail test scans every `.rs` file under `voice_rs/src/` and fails on any string literal that reads as a spoken sentence: it starts with a capital letter, holds a space, and ends in `.`, `?` or `!`, or it is a `format!` template of that shape. Lines inside `#[cfg(test)]`, log and panic macros are skipped. Router summaries and stored rule names are the only allowed exceptions, each listed in the test with its reason. After this contract the scan finds zero spoken sentences.
  - evidence: voice_rs/tests/dialogue_spec/guardrail.rs "no spoken reply is hardcoded in voice_rs src"
  - breaker: A later change adds `format!("Blocked {} for now.", x)` in an action module, and no test notices.
- AC-003: No behavior depends on reply wording. The `starts_with("The seal blocks")` check (`voice_rs/src/dialog/actions/turn_steps.rs:169`) and any other branch on reply text become typed result codes, so rewording any sentence in the file changes what Maeve says and nothing she does.
  - evidence: voice_rs/tests/dialogue_spec/main.rs "editing a reply sentence never changes what Maeve does"
  - breaker: The user rewords "The seal blocks ..." in the file, and the sealed change is no longer treated as blocked, so a follow-up runs as if the change went through.
- AC-004: On start, when `~/Library/Application Support/Leko/maeve-dialogue.toml` is missing, `leko-voice` writes a copy of the default there. It writes a temp file and renames it, so a crash never leaves half a file. An existing file is never overwritten, even when it differs from the default. `LEKO_DIALOGUE_FILE` points tests at a scratch path.
  - evidence: voice_rs/tests/dialogue_spec/live_file.rs "a missing live file is created once and an existing one is never overwritten"
  - breaker: Every start rewrites the live file from the default, so the user's edits vanish after a restart.
- AC-005: The user saves an edit to the live file, and the next turn uses the new words with no restart. The per-turn check for a changed file is a single file-time read. On an unchanged file it takes 1 ms or less (median of 1,000 checks). A changed file is parsed again within 10 ms. Both numbers are printed.
  - evidence: voice_rs/tests/dialogue_spec/live_file.rs "an edit is used on the next turn and the unchanged check stays under 1 ms"
  - breaker: The file is parsed again on every turn, or only read at start, so an edit needs a restart.
- AC-006: A broken live file never breaks Maeve. A syntax error, a half-saved file, an unknown key, an unknown `{placeholder}`, a missing `{placeholder}` or a `next`/`action` naming something that does not exist each keep the last good words for that part (or the default when there were none). One log line names the file, the line and the problem. No raw `{placeholder}` is ever spoken.
  - evidence: voice_rs/tests/dialogue_spec/live_file.rs "a broken or half saved file keeps the last good words"
  - breaker: One typo in the file makes every reply fall back to "I didn't quite catch that", or Maeve reads "{site}" aloud.
- AC-007: A live file written by an older build, without keys added later, still loads. Each missing key or node uses the compiled default, and the user's edited keys stay as they are.
  - evidence: voice_rs/tests/dialogue_spec/live_file.rs "a live file from an older build still loads and gains new keys from the default"
  - breaker: A new node such as `ask_schedule` is missing from the user's old file, so that question is skipped or empty.
- AC-008: With no rules, "Do I have any rules?" gets "You have no rules yet. Want me to make one?" with the options Yes and No. "Yes" gets "What target should I use?" with the options Website, App, Policy pack and Custom rule. No reply asks for a site before the target kind is known. The same applies with rules that are all off, and to a bare "block something" with no target named.
  - evidence: voice_rs/tests/dialogue_spec/flows.rs "yes to a first rule asks for the target kind not a site"
  - breaker: `OfferStart` still answers "Yes" with "Sure. Which site should I block, and for how long?" (`turn_steps.rs:70-73`, `block_draft.rs:12`).
- AC-009: At "What target should I use?", saying "a website", "an app", "a policy pack" or "a custom rule" (or any word in that option's `hears` list) picks that option. Anything else re-asks once with the same options. "No" or "never mind" cancels with "Got it. No changes made."
  - evidence: voice_rs/tests/dialogue_spec/flows.rs "spoken target kinds pick the right next question"
  - breaker: "An app" is read as a site name, and Maeve tries to block a website called "app".
- AC-010: Each target kind gets its own question and options from the file. `pick_site` asks "Which website should I block?" with Type websites… and Upload site list… (Contract 2 adds the tab options in front). `pick_app` asks "Which app should I block?" with up to five apps (running first, then installed) and Type app name…. `pick_pack` asks "Which policy pack should I use?" with the known packs and Type pack name…. `speak_custom` asks "What topic should the custom rule block?" with Type custom rule… and Upload topic list…. Saying a name answers the question just as a click would.
  - evidence: voice_rs/tests/dialogue_spec/flows.rs "each target kind asks its own question with its own options"
  - breaker: Every kind gets the website question, or the app list is empty because the catalog is not read.
- AC-011: After a target is known, `ask_schedule` asks "What schedule should I use for {target}?" with 1 hour, 2 hours, 30 minutes, Pomodoro, Until turned off and Type duration…. A spoken length ("90 minutes", "until 5 PM", "until I turn it off") still works. The choice is applied for all four target kinds and gives the `rule_applied` reply.
  - evidence: voice_rs/tests/dialogue_spec/flows.rs "the schedule question applies the rule for every target kind"
  - breaker: Only website drafts reach `apply_block`, so picking a schedule for an app, a pack or a custom rule saves nothing.
- AC-012: The `rule_applied` reply ("Blocked {targets} {span}.") carries one option, Add seal, which leads to today's seal question. While it shows, "Make it 3 hours", "Add Reddit too" and "Undo that" still work by voice exactly as today.
  - evidence: voice_rs/tests/dialogue_spec/flows.rs "after a rule is made add seal is offered and voice follow ups still work"
  - breaker: The open Add seal option swallows the next sentence, so "Make it 3 hours" is read as a no to the seal.
- AC-013: A picked option or typed text enters through one text-turn function that shares every step of a spoken turn after speech-to-text. It goes into history as a plain user turn whose text is the option's label or the typed text, with no "said" or "clicked" word. It gives the same reply as saying that label.
  - evidence: voice_rs/tests/dialogue_spec/text_turns.rs "a picked option gives the same reply as saying it"
  - breaker: Clicks go down a separate shortcut that skips the dialogue frame, so a click and the same spoken word end in different states.
- AC-014: A pick or typed text sent for a node that is no longer the open question is ignored: no reply, no history entry, no change. This covers the user speaking first, the 50 second timeout, and a closed thread.
  - evidence: voice_rs/tests/dialogue_spec/text_turns.rs "a pick for a question that is no longer open changes nothing"
  - breaker: A late click on "1 hour" applies a schedule to a draft the user already cancelled by voice.
- AC-015: Every `reply_card` event from `leko-voice` carries `footer: {node, options: [{id, label, mode}]}` for the open question. Muted replies carry it too. A reply with no open question carries an empty list, and older pill builds that ignore the field still work.
  - evidence: voice_rs/tests/dialogue_spec/text_turns.rs "every reply card carries the open question's options"
  - breaker: Options are sent only with the speaking event, so a muted reply shows no footer, or a terminal reply keeps the last question's buttons.
- AC-016: Behavior is unchanged except for the new flow. Every leko-voice test target in the verify command passes against the default file. A table in the test maps each sentence spoken before this contract to its new key. The only wording differences are the ones approved on the decision page.
  - evidence: voice_rs/tests/dialogue_spec/main.rs "the default words match today's replies except the approved edits"
  - breaker: Moving the strings quietly changes a sentence that other tests or the user rely on, such as the urge reply now offering to turn the rule off.
- AC-017: Every reply in the tracked default has at most two sentences and no em or en dash. Every `{placeholder}` it uses is one the code fills for that key. The seven Leko words are used only in their defined meaning.
  - evidence: voice_rs/tests/dialogue_spec/main.rs "default replies are short dash free and every slot is known"
  - breaker: The default file ships a three-sentence reply, or a key uses `{minutes}` where the code only fills `{span}`, so a placeholder is read out.
- AC-018: Every code file added or changed has at most 349 lines and a snake_case name, no folder holds more than 8 code files, `voice_rs/src/` still holds exactly 8, new code lives in `voice_rs/src/dialog/spec/`, `voice_rs/src/main.rs` does not grow, `Cargo.lock` gains no package (`toml` 0.8.2 is already locked through `leko-core`), and `src/blocker-extension/`, `enforcers/` and `daemon/src/page_facts.rs` have no change on the branch.
  - evidence: voice_rs/tests/dialogue_spec/main.rs "the layout rules hold and protected paths are untouched"
  - breaker: The loader is squeezed into `replies.rs` or `main.rs`, or a YAML crate is pulled in.
- AC-019: Every countdown seal added by voice waits 600 seconds (10 minutes): `gated_change.rs` uses the same 600 s as `confirm_steps.rs`, both paths say the one key `seal.sealed_countdown` ("Sealed {name} with a 10 minute countdown seal."), and no 5 minute seal sentence or 300 s voice seal remains.
  - evidence: voice_rs/tests/dialogue_spec/flows.rs "both voice seal paths use one ten minute countdown"
  - breaker: "Seal YouTube" through the fallback path still saves a 300 s seal and says "5-minute countdown", while the asked path saves 600 s.

## Checklist coverage
- DATA-1 -> criterion:AC-004
- DATA-2 -> criterion:AC-006
- DATA-3 -> criterion:AC-007

## Edge cases
- The live file is deleted while Leko runs (keep the last good words; it is written again on the next start, AC-004) -> AC-006
- The user's editor saves in two steps (empty file, then full file) -> AC-006
- The user's file uses an em dash or a three-sentence reply (loaded as written; only the tracked default is checked by AC-017) -> AC-006
- A node's `next` points at itself, which would loop -> AC-006
- "Yes" arrives after the 50 second timeout -> AC-014
- The user says "both" at the app or website clash question -> AC-016
- A rule already holds a 300 s voice seal saved before this change (left as it is; voice never replaces an existing seal) -> AC-019
- Two leko-voice processes read the same live file -> out-of-scope: only one leko-voice runs per user, and reads never write
- Words built in `leko-core` (browser guard status line, Pomodoro phase text) -> out-of-scope: they are not in `voice_rs/src`; a follow-up can move them

## Out of scope
- The pill footer itself, the reverse pill-to-voice channel and the animation fix (Contract 3, `native-pill-flush-footer`).
- Active and most-used tab options, site list and topic list parsing, typed-text parsing (Contract 2, `tab-candidates-and-site-list-import`).
- Router keyword lists (yes and no words, `DELEGATE`, `OFF`, `RULE_WORDS`, known site table) stay in Rust; only each option's `hears` aliases move to the file.
- Router summaries sent to the model (`PendingQuestion::summary`, `dialog/mod.rs:63-77`) and stored rule names ("Block {sites}") stay in Rust: they are not spoken.
- Any GLiDE router or prompt change, any model speed gate, live binaries, and `main`.

## Decisions
- TOML for the dialogue file | `toml` 0.8.2 is already in `Cargo.lock` through `leko-core`, builds `--offline`, has `#` comments and is easy to read; YAML and KDL crates are not locked and would trip the no-new-package guardrail | REVERSIBLE
- Tracked default at `voice_rs/dialogue/maeve.toml`, live copy at `~/Library/Application Support/Leko/maeve-dialogue.toml` | the default is reviewed with the code; the live copy is the one the user edits | REVERSIBLE
- The 1 ms goal applies to the per-turn change check, with a 10 ms limit on a full re-parse | a file-time read costs microseconds, while parsing about 20 KB of TOML can take a few hundred microseconds and should not be a fragile gate | REVERSIBLE
- Each missing or broken key falls back alone | one typo must not wipe out every edit the user made | REVERSIBLE
- Shared option sets (`yes_no`) are named once and reused by many nodes | keeps the file short and the Yes and No labels identical everywhere | REVERSIBLE
- All four target kinds go through `ask_schedule` | one flow for every kind matches "block a site, an app or a policy pack for a set time" | REVERSIBLE
- `OfferBlock` "yes" and a bare length request now use `ask_schedule` instead of "For how long, or until you turn it off?" | one schedule question with the same options everywhere | REVERSIBLE
- One voice countdown seal of 600 s (10 minutes) | a spoken "seal" or "lock" reaches `confirm_steps` first (`turn_steps.rs:251`, `COUNTDOWN_SECONDS = 600`); the 300 s `gated_change` path is only the fallback, so 10 minutes is what users get today (approved by the user) | REVERSIBLE
- Router keyword lists stay in Rust in this queue | moving matching rules is a separate risk to routing accuracy | REVERSIBLE
- C1 and C2 test in the debug profile (opt-level 2), not `--release` | 6.9 GB is free and the release LTO build doubles target size; no gate here depends on speed of compiled code beyond the 1 ms file check | REVERSIBLE
