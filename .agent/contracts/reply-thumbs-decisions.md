# Reply thumbs: decisions to sign off

Contract: [reply-thumbs.md](reply-thumbs.md) (8 criteria, draft, not opened).
Each line has one recommended answer. Approve all, or name the ones to change.

## What the probe found
- Replies carry no id today, and leko-voice keeps only the last 12 turns, cut to 160 characters, for 50 s. The card itself holds the full text.
- `voice_rs/src/main.rs` is at 349 of 350 lines, so saving from the voice side would force a split.
- `ui/src/native/thread/` has 6 code files; the new code goes in its own subfolder `thread/reply_thumbs/` (3 files), so `thread/` stays at 6.

## Decisions (recommended answer first)
- **D1. Where it saves:** the robot window writes `~/Library/Application Support/Leko/reply_ratings.jsonl` on this Mac. Nothing is uploaded.
- **D2. What each click saves:** the rating (up, down or cleared), the full reply, the question it answered, and the earlier questions and replies on the card, oldest first. The newest line for a reply is its current rating.
- **D3. Clearing:** clicking a filled thumb again clears it and saves a "cleared" line, so the history stays complete.
- **D4. Look:** two small outline thumbs at the left under each finished reply, faint until hovered, filled when chosen. None while a reply is still being written.
- **D5. "Earlier messages":** everything on the card since it opened (up to 12 turns). A closed and reopened card starts fresh.
- **D6. Reviewing:** you ask Claude ("show my thumbs-down replies") and it reads the file. No browse screen for now.

## Risks
- The file holds your full messages as plain text on this Mac.
- The look is checked by eye in the live app; the on-screen test suites are not run.
