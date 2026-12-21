# Wave 2B locked spec: seals and passes (saved 2026-12-14, contracts not drafted yet)

These are the user's final Wave 2B decisions. They replace the earlier D7–D10 guesses in `wave2-probe-and-decisions.md`. Wave 2B starts after Wave 2A merges.

## Locked decisions (from the user)
1. **No hard-coded 10-minute default.** Every seal and pass with a length or duration lets the user pick a preset or a custom length above a minimum floor.
2. **Unlocking a seal turns the seal off and leaves the rule on.**
   - Rule On/Off and Seal On/Off are separate switches.
   - Finishing a challenge turns the seal off. The rule stays on, and the seal's saved settings stay attached so it can be turned back on with 1 click.
   - There is no auto-relock timer: no 5-minute relock.
3. **Safety fix to D7 (`core::allow_edit`).**
   - Adding or turning on a seal tightens the rule, so it is always allowed.
   - Adding a pass (`NoPass -> EarnPass`) or loosening a pass while a seal is on weakens the rule, so `core::allow_edit` MUST keep blocking it.
4. **Keep both Countdown and Delay, for seals and for passes.**
   - **Countdown:** the user waits out a live `mm:ss` timer first. Then the seal turns off (the rule stays on). For a pass, the user then clicks `Start Pass`.
   - **Delay:** the user queues one action (or a pass) now and walks away. It applies by itself after the delay, while the Delay Seal stays on. It can be cancelled while pending.
5. **Typing has 3 modes (seal and pass), with paste blocked.**
   - `Custom Text`: the user's motto, at least 24 characters.
   - `Random Words`: space-separated words; the user picks the word count.
   - `Random Gibberish`: the user picks the character count.
6. **Password Seal and Password Pass in the pill.**
   - Rename `PartnerPassword` to `Password`.
   - The card shows a masked `••••••` field. The password is typed only: never spoken, logged or sent to the Teacher.
   - It is stored as a salted hash, with a 5-try / 15-minute lockout.
7. **One combined Schedule Seal with 2 modes.**
   - It merges `ActiveSchedule` and `EditWindow`.
   - The modes are `While Rule Is Active` and `Custom Edit Window / Hours`.
   - Existing `rules.json` files must still load.
8. **NEW: Watch / Listen (seal and pass).**
   - It plays a chosen local video (`.mp4`/`.mov`/`.mkv`) or audio file (`.mp3`/`.m4a`/`.wav`) for a chosen length.
   - Attention checks in Wave 2B: `2 Random Keys (Back & Forth)` and `Random Key every Ns` (default 8 s). A missed key pauses playback, and scrubbing is not allowed.
   - Wave 3 adds an optional `Webcam Facing Screen` check that shares the camera pipeline.
9. **NEW: Read Aloud (seal and pass).**
   - It uses the on-device Kroko speech-to-text and V11 speaker check to verify the user reading text aloud, word by word.
   - The text can be pasted, or come from a `.txt`/`.md`/`.pdf` file.
   - The reading position is kept across sessions for books and PDFs.
10. **Cuts, CLI-only and stubs.**
    - Remove the Task Seal.
    - Custom Verifier (seal and pass) stays CLI-only and is hidden in the pill.
    - Mental (seal and pass) and Physical (seal and pass; Mac webcam `BlazePose` in Wave 3) show as greyed-out `Coming soon` stubs in the pill pickers, and fail closed in `core`.
    - Rewrite every "in the Leko app" key to open the matching in-card UI. The keys are `pass.reason_countdown`, `pass.reason_other`, `unlock.needs_challenge`, `unlock.step_fallback`, `errors.by_voice_limits` and `undo.refused`.

## Probe facts the 2B drafts must handle (not decisions)
- **Today's seal behaviour.** An unlock is a time window plus a relock check (`core/src/domain/seal_eval/`). Item 2 changes it to a stored on/off with no relock, which touches the 80-row gate table (`core/src/store/spec_lock/gate_table.rs`) and the spec-lock hashes.
- **Old rules must still load.**
  - `PartnerPasswordSeal`, `ActiveScheduleSeal`, `EditWindowSeal` and `TaskSeal` need serde aliases or a migration.
  - A saved rule that has a `TaskSeal` must stay sealed (fail closed), never open up silently.
- **Delay.** `QueuedDelaySeal` already exists and the enforce loop applies it (`cli/src/services/enforcement_loop.rs:143`). Voice can only queue onto one today. Item 4 adds creating it and the pass version.
- **Typing.** It is built on `core/src/domain/seal_eval/typing_challenge.rs`: a 600 s lifetime, a speed floor of 15 characters per second, single use. The 3 modes extend it.
- **Missing card pieces.** The Wave 1.5 shell has none of these yet:
  - a progress bar or timer piece;
  - a masked input;
  - a text-entry hit;
  - a paste guard (`ui/src/native/footer/type_field.rs`);
  - a clock icon.
- **Possible spec-hash refresh.** Changing `maeve.toml` or the locked capability files will need the `docs/spec/teacher_policy.toml` hashes refreshed.
- **Suggested split** (to confirm when 2B is drafted): `seal-switch-and-edit-gate` (items 2, 3, 7, 10), `countdown-delay-typing-password-cards` (items 1, 4, 5, 6) and `watch-listen-and-read-aloud` (items 8, 9).
