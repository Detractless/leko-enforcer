# Contract: reply-feedback

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
After a thumbs up or thumbs down, the card's own message box turns into a note box for that reply, so the user can type or dictate why, press Return to save the note next to the rating, or press Esc to skip it. No pop-up and no second pill.

## Domains
Domains: ui, data

## Acceptance criteria
- AC-001: A thumb click that sets a rating (up or down) puts the box into note mode for that reply: the hint reads "What was good?" after a thumbs up and "What went wrong?" after a thumbs down, and the box takes focus; a click that clears the rating does not.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "a thumb that sets a rating asks for a note"
  - breaker: a clearing click opens note mode, the hint is the same for up and down, or note mode opens for the wrong reply.
- AC-002: Return in note mode with text appends one line to `reply_ratings.jsonl`: the same fields as that reply's rating line (`v`, `rated_at_ms`, `rating`, `reply_id`, `query`, `reply`, `earlier`) plus `note`, with a newer `rated_at_ms`; nothing is sent to leko-voice and the box empties.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "return saves the note as one full line and sends nothing"
  - breaker: the note is sent to leko-voice as a question, the line misses the reply id or rating, or earlier lines are rewritten.
- AC-003: Esc, or Return with an empty or blank box, leaves note mode, saves no note line and keeps the rating.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "esc or an empty return skips the note"
  - breaker: skipping writes an empty note line, clears the rating, or leaves the box stuck in note mode.
- AC-004: Text already typed in the box before the thumb click is set aside, and comes back in the box after the note is saved or skipped.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "a draft typed before the thumb comes back"
  - breaker: the draft is lost, is saved as the note, or is sent as a message.
- AC-005: When note mode ends without Return or Esc (a new question starts, another reply's thumb is clicked, the card closes), a non-blank note is saved for the reply it was written for, then note mode ends.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "a note left half way is saved for its own reply"
  - breaker: the half-written note is lost, saved under the other reply's id, or sent as the next message.
- AC-006: The card mic fills the note box like any typed text, and the hint shows "Listening…" while it is dictating.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "the hint names the note and listening wins"
  - breaker: dictated words go out as a new question, or the hint hides that the mic is on.
- AC-007: While a note is being written, its reply's thumb row shows a faint "Adding a note · Esc to skip" next to the thumbs; after a note is saved it shows "Note saved"; the row's height does not change and the text never covers a thumb's click area.
  - evidence: ui/src/native/thread/reply_thumbs/thumb_row.rs "the thumb row tags a note in progress and a saved note"
  - breaker: the tag overlaps a thumb, a click on the tag rates the reply, the row grows, or the tag shows on the wrong reply.
- AC-008: A failed note save (folder missing, file not writable, disk full) logs one line, ends note mode and does not freeze the card; the file is only ever appended to.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "a failed note save logs one line and ends note mode"
  - breaker: a write error panics, keeps the box stuck in note mode, or truncates the file.
- AC-009: The layout rules hold: no touched code file over 350 lines, `ui/src/native/thread/reply_thumbs/` and `ui/src/native/footer/` at most 8 code files each, no new crate in `Cargo.lock`, and no change to leko-voice or the daemon.
  - evidence: ui/src/native/thread/reply_thumbs/reply_notes.rs "the note work keeps the layout rules"
  - breaker: `app.rs`, `mode.rs` or `layout.rs` grows past 350 lines, or a ninth code file lands in either folder.

## Checklist coverage
- UI-1 -> criterion:AC-008
- UI-2 -> criterion:AC-003
- UI-3 -> criterion:AC-007
- DATA-1 -> criterion:AC-008
- DATA-2 -> criterion:AC-008
- DATA-3 -> criterion:AC-002

## Edge cases
- Return pressed on an empty or spaces-only note -> AC-003
- A message draft is already in the box when the thumb is clicked -> AC-004
- The user clicks the same thumb again while writing, clearing the rating -> AC-005
- A new question starts by the hotkey while a note is half written -> AC-005
- A note several lines long, typed with Shift+Return -> AC-002
- The Leko folder is missing or the disk is full when the note saves -> AC-008
- Dictation is still running when Return is pressed -> AC-006
- The rated reply is later dropped by the 12-turn cap -> out-of-scope: the saved line already holds its id and full text; nothing on screen needs it.

## Out of scope
- Editing or deleting a saved note; a new note for the same reply is a new line, and the newest line wins.
- A screen for browsing notes; review is done by asking Claude to read the file.
- Sending notes to leko-voice or using them to change future answers.
- A pop-up window or a second pill.
- A "Skip" chip button; Esc and an empty Return skip.

## Decisions
- D1 where you type: the card's existing message box switches into note mode | no new window, and dictation already fills it | REVERSIBLE
- D2 which thumbs ask: both thumbs ask for a note; clearing a rating does not | praise notes are as useful as complaints, and a skip costs one key | REVERSIBLE
- D3 storage: one more line in `reply_ratings.jsonl`, same shape as the rating line plus `note`; `v` stays 1 because the field is only added | one file per reply id, and every line still reads on its own | REVERSIBLE
- D4 skip: Esc or an empty Return; no Skip chip | the composer has no spare chip slot without a layout change | REVERSIBLE
- D5 leaving half way: a non-blank note is saved for its own reply when note mode ends any other way | typed words are never thrown away or sent as a question | REVERSIBLE
- D6 draft in the box: set aside on the thumb click and put back after save or skip | a half-written message is never lost or mixed into the note | REVERSIBLE
- D7 cue: hint text in the box, plus a faint tag in the thumb row ("Adding a note · Esc to skip", then "Note saved") | the hint vanishes once you type, so the tag keeps the mode visible | REVERSIBLE
- D8 files: new `ui/src/native/thread/reply_thumbs/reply_notes.rs` (note state, rules, line building and save); small edits to `reply_ratings.rs`, `thumb_row.rs`, `thread/mod.rs`, `controller/thread_actions.rs`, `footer/footer_window.rs`, and one line in `app.rs` (net zero) | keeps `app.rs` (329) and `mode.rs` (320) under 350 and `reply_thumbs/` at 3 code files | REVERSIBLE
- D9 tests: headless unit tests only, file writes in a temp folder; on-screen `.mjs` suites not run; the look is checked by eye in the live app | standing rules | REVERSIBLE
- D10 branch and release: `feat/reply-feedback` from `main`; the live app is rebuilt and restarted only after tests pass and the user approves the merge | same flow as earlier card rounds | REVERSIBLE
