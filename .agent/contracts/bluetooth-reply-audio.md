# Contract: bluetooth-reply-audio

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Over Bluetooth earbuds, Maeve's reply is heard from its first word, and the reply card stays in step with the sound.
A normal press gets no added delay, and nothing keeps the earbuds awake while Leko rests.

## Domains
Domains: none

## Acceptance criteria
- AC-001: When the default mic and the default speaker are the same Bluetooth headset, Leko records from the built-in mic. In every other setup it records from the system default mic, as today.
  - evidence: voice_rs/tests/bluetooth_output/mic_choice.rs "the built in mic is used only when one bluetooth headset is both mic and speaker"
  - breaker: The headset mic is opened when the headset is also the speaker (call mode), or the built-in mic is forced on a wired or built-in setup.
- AC-002: When no built-in mic exists (lid closed) or the device list cannot be read, recording still works from the system default mic.
  - evidence: voice_rs/tests/bluetooth_output/mic_choice.rs "with no built in mic or an unreadable device list the default mic is kept"
  - breaker: A press records nothing or returns an error because the mic rule found no mic.
- AC-003: The wake tone starts at the press when the speaker is Bluetooth (classic or LE). On a wired, built-in or other speaker no tone stream is opened at all.
  - evidence: voice_rs/tests/bluetooth_output/wake_tone.rs "the wake tone starts at the press only on a bluetooth speaker"
  - breaker: A tone stream is opened on the laptop speakers, or the tone never starts on Bluetooth.
- AC-004: The wake tone is a 180 Hz sine with a peak of 0.00025 and a 10 ms fade in. It is never pure silence and never louder than that peak.
  - evidence: voice_rs/tests/bluetooth_output/wake_tone.rs "the wake tone is a faint 180 hz sine that fades in"
  - breaker: The tone is all zeros (earbuds fall asleep), starts with a click, or is loud enough to hear.
- AC-005: The tone stays on through thinking and speaking and stops 5 s after the reply ends. A new press inside those 5 s keeps it on. Once it stops, no stream, no timer and no thread of this feature is left running.
  - evidence: voice_rs/tests/bluetooth_output/wake_tone.rs "the wake tone stops five seconds after the reply and leaves nothing running"
  - breaker: The tone stops in the middle of a reply, or the stream or its thread stays alive after the 5 s and drains the earbuds.
- AC-006: The tone can never outlive a turn. A stop or cancel releases it within 5 s. With no new press and no reply it is off within 30 s of the last press or release.
  - evidence: voice_rs/tests/bluetooth_output/wake_tone.rs "a turn with no reply still releases the wake tone"
  - breaker: A press that leads to no spoken reply (stop, empty speech, dictation, a failed turn) leaves the tone on for good.
- AC-007: A reply that starts while the earbuds have been awake for less than 0.65 s waits only the missing time, never more than 0.65 s. A reply after a normal press waits 0 ms.
  - evidence: voice_rs/tests/bluetooth_output/reply_wait.rs "a cold reply waits only the missing warm up and a warm reply waits nothing"
  - breaker: Every reply gets a fixed delay, or an unprompted reply starts on a cold link and loses its first words.
- AC-008: The reply card and the speaking state are sent after that wait and right before the sound starts, so the words and the sound begin together.
  - evidence: voice_rs/tests/bluetooth_output/reply_wait.rs "the reply card and the sound start together after the wait"
  - breaker: The card is sent before the wait, so its words run ahead of the sound.
- AC-009: A stop during the wait ends the wait at once. No card is sent and no sound is played for that reply.
  - evidence: voice_rs/tests/bluetooth_output/reply_wait.rs "a stop during the wait sends no card and plays no sound"
  - breaker: A stopped reply still shows its card or speaks after the wait finishes.
- AC-010: `LEKO_BT_MIC=0` turns off only the mic rule. `LEKO_BT_WARM=0` turns off only the tone and the wait. With both set, recording and playback behave exactly as before this contract.
  - evidence: voice_rs/tests/bluetooth_output/main.rs "each off switch turns off only its own part"
  - breaker: A switch does nothing, or turning one part off also turns the other part off.
- AC-011: When the Bluetooth check fails or the tone stream cannot open, the reply plays as it does today with no wait and no error shown. The real check on this Mac answers without opening any stream.
  - evidence: voice_rs/tests/bluetooth_output/main.rs "a failed check or a failed tone stream never blocks or delays a reply"
  - breaker: A device error stalls the reply, adds a pointless wait, crashes the voice service, or the real CoreAudio call crashes.
- AC-012: Earbuds connected, removed or switched between turns are noticed at the next press and the next reply. The check runs once per press and once per reply start and never while Leko rests.
  - evidence: voice_rs/tests/bluetooth_output/main.rs "the speaker is checked once per press and reply and never while resting"
  - breaker: The check result is cached from startup, or a listener or polling loop is added that runs at idle.
- AC-013: `glide/src/msi/` and `src/blocker-extension/` are unchanged. Every new or touched code file is under 350 lines. No folder holds more than 8 files. `Cargo.lock` gains no new package. No added line has an em or en dash.
  - evidence: voice_rs/tests/guardrails.rs "bluetooth_output_keeps_protected_paths_and_layout_rules"
  - breaker: A protected file changes, `audio.rs` or `main.rs` grows past the cap, a ninth file lands in `voice_rs/src`, or a new download is needed.

## Checklist coverage
Not used: Domains is none; the derived checklist below stands in for it.

## Derived checklist
- D-1: The headset never drops into call mode in the common setup -> criterion:AC-001
- D-2: The mic rule can never leave a press without a mic -> criterion:AC-002
- D-3: Nothing extra is played on speakers that are not Bluetooth -> criterion:AC-003
- D-4: The tone cannot be heard, yet it is not silence -> criterion:AC-004
- D-5: Nothing drains the earbuds while Leko rests -> criterion:AC-005
- D-6: A turn that ends badly cannot leave the tone on -> criterion:AC-006
- D-7: A normal press gets no added delay -> criterion:AC-007
- D-8: Words on the card and sound in the ear start together -> criterion:AC-008
- D-9: Stop always wins, also during the wait -> criterion:AC-009
- D-10: Any failure falls back to today's behaviour -> criterion:AC-011

## Edge cases
- The lid is closed, so there is no built-in mic -> AC-002
- The headset is the mic but the laptop speakers are the output -> AC-001
- A Bluetooth speaker with no mic of its own, with the built-in mic as default -> AC-003
- A Bluetooth LE headset (transport `blea`, not `blue`) -> AC-003
- The earbuds are taken out between the press and the reply -> AC-012
- The tone stream fails to open halfway because the device went away -> AC-011
- Stop is pressed while an unprompted reply is waiting for the earbuds -> AC-009
- A press with empty speech, or a dictation that leads to no spoken reply -> AC-006
- A hold longer than 30 s, so the tone has lapsed by the time the reply is ready -> AC-007
- A second press 2 s after a reply ends -> AC-005
- Empty or failed speech synthesis -> out-of-scope: unchanged from today. The wait is reached only after reply audio exists.
- A custom speech command set through `LEKO_TTS_WORKER_BIN` -> out-of-scope: that path does not go through the built-in player. The press-time tone still runs, the wait does not.

## Out of scope
- Replacing `afplay` with one shared output stream.
- Any change to the pill, the reply card timing or the message format. The pill is not rebuilt.
- Timing the real headset. The delay numbers are estimates, and the real proof is the user's listen test after the build.
- Any AI model speed gate. This contract has none.
- Bringing the idle CPU of `leko-voice` to a flat 0.0%. It stays at today's 0.0 to 0.5%. The feature adds no idle work.
- Changing the Mac's sound settings. Leko only picks which mic it opens.
- `~/Projects/msi-kroko-stt`, the Speed Lab folders, `glide/src/msi/`, `src/blocker-extension/`, and the files and criteria of the open `kroko-background-dictation` contract.
- The leftover Python test `tests/python/voice/stream_recovery/test_stream_recovery.py`, which imports deleted code.
- F6b (`gardener-blocked-scene`), which stays on hold.

## Decisions
- Option B from `bluetooth-reply-audio-decisions.md`: built-in mic, press-time tone, synced wait | approved by the user on 2026-12-09; no added delay on a normal press and the card stays in step | REVERSIBLE
- Built-in mic only when one Bluetooth headset is both default mic and default speaker | that is the one setup that forces call mode; every other setup keeps the user's own mic choice | REVERSIBLE
- Tone of 180 Hz at a peak of 0.00025, not pure silence | the values of the old fix (`fcc905b`); many earbuds treat silence as nothing playing | REVERSIBLE
- Stay warm for 5 s after a reply, not the old 20 s | enough for a quick follow-up, kinder to the battery | REVERSIBLE
- Safety cap of 30 s after the last press or release | a turn with no reply must not hold the earbuds awake; a late reply is still covered by the wait | REVERSIBLE
- Warm-up target of 0.65 s | the value of the old fix (`ff74bc0`); not timed on this headset | REVERSIBLE
- Wait before the card and the sound instead of padding the audio | the pill and its word timing need no change | REVERSIBLE
- The tone runs on its own short-lived thread that exits at release | nothing of this feature exists while Leko rests | REVERSIBLE
- Read CoreAudio through hand-declared framework functions, as the pill does for CoreGraphics | no new package and no change to `Cargo.lock`, so offline builds keep working | REVERSIBLE
- New code in `voice_rs/src/bluetooth_output/` (`mod.rs`, `device_lookup.rs`, `mic_choice.rs`, `wake_tone.rs`, `warm_window.rs`), wired into `audio.rs` and `main.rs` with small edits | `voice_rs/src` is at its 8-file limit and `audio.rs` has about 60 lines of room | REVERSIBLE
- One mic rule for every recording, including dictation, because there is one recorder (`voice_rs/src/audio.rs`) | two rules would mean two code paths for one mic; the dictation session is told before the change lands | REVERSIBLE
- Off switches `LEKO_BT_MIC=0` and `LEKO_BT_WARM=0` | the listen test can tell which part fixed the cutoff | REVERSIBLE
- Build on branch `fix/bluetooth-reply-audio`; `main` and the live `leko-voice` change only when the user says so | same safe path as the pill fixes: back up, atomic swap, listen, then merge | REVERSIBLE
