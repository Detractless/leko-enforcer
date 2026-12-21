# reply-feedback — decision page and plan

Contract: `.agent/contracts/reply-feedback.md` (9 criteria, draft, not open).

## Choices for you (one recommended answer each)

1. **Where you type the note** — Recommended: the card's own message box switches into note mode. No pop-up, no second pill, and the card mic already fills that box.
2. **Which thumbs ask for a note** — Recommended: both up and down. Notes on what went right help as much as complaints; skipping costs one Esc.
3. **Where notes are saved** — Recommended: the same `reply_ratings.jsonl`, as one more line with the full rating line plus a `note` field. One file holds everything about a reply; the newest line per `reply_id` is the current state.
4. **How to skip** — Recommended: Esc, or Return on an empty box. No Skip button, because the composer has no free chip slot without a layout change.
5. **A note left half way** (new question, other thumb, card closed) — Recommended: save it for its own reply. Typed words are never lost or sent as a question.
6. **A message draft already in the box** — Recommended: set it aside and put it back after the note is saved or skipped.
7. **How you can tell you are in note mode** — Recommended: the hint in the box ("What was good?" / "What went wrong?") plus a faint tag next to the thumbs: "Adding a note · Esc to skip", then "Note saved".

## Plan

Files:
- New `ui/src/native/thread/reply_thumbs/reply_notes.rs` (~200 lines): note state (which reply, which rating, the set-aside draft, the base rating line), the rules for start / save / skip / leave, the note line, the save, and the unit tests.
- `reply_ratings.rs` (226): `Rated` gains a `noted` flag for the "Note saved" tag.
- `thumb_row.rs` (274): draws the tag beside the thumbs.
- `thread/mod.rs` (59): holds the open note.
- `controller/thread_actions.rs` (118): a new question or closing the card ends note mode (saving a half note).
- `footer/footer_window.rs` (171): note hint, Return saves instead of sending, Esc skips, draft set aside and put back.
- `app.rs` (329): the thumb line calls one new method; net zero lines.

Steps:
1. Branch `feat/reply-feedback` from `main`; add the plan entry with a `Criterion:` line for the new file.
2. Write `reply_notes.rs` with its pure rules and tests first.
3. Wire the box, the thumb row and the controller.
4. Run `cargo test -p leko-pill --offline` once in the review folder, then `/contract done` with `-- --nocapture`.
5. You check the look in the live app after you approve the merge.

Tests: 8 headless tests in `reply_notes.rs`, 1 in `thumb_row.rs`; file writes only in a temp folder.

Risks:
- The tag must fit beside the thumbs on a narrow card; it is cut with "…" before it can reach the next reply.
- Return and Esc are routed through `footer_code`; a mistake there could send a note as a question. AC-002 guards this.
- `app.rs` sits at 329 lines; it gets only a one-line swap.
