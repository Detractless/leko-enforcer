# Bluetooth reply audio: decision page

Date: 2026-12-09. Read-only investigation. No code, build, or service was changed.

Problem: over Bluetooth earbuds the first 2 to 4 words of Maeve's reply are not heard.

## 1. What happened to the old fix

It existed, it was Python, and it was deleted with the Python voice code. Nothing was carried into Rust.

| Commit | Date | What it added |
|---|---|---|
| `77d5b7c` (PR #34) | 2026-11-26 | Warm the output stream at startup |
| `cc66a9c` (PR #38) | 2026-11-27 | Do not record from the headset's 16 kHz call-mode mic when the same headset is the speaker; use the built-in mic |
| `17b807e` (PR #39) | 2026-11-27 | Follow the output device when it changes |
| `ff74bc0` (PR #41) | 2026-11-27 | Up to 0.65 s lead-in before the reply on Bluetooth |
| `fcc905b` (PR #42) | 2026-11-27 | Inaudible 180 Hz tone (about -72 dBFS) that wakes the earbuds from the moment you press, held for 20 s after the last use |
| `ee71e7a` | 2026-12-02 | **Deleted all of `voice/`** (same day as the Rust cutover `ac32b25`) |

Old files: `voice/core/bluetooth_keepalive.py` (193 lines), `voice/core/stream_recovery.py` (282 lines), called from `voice/session/runtime.py`.
How it found Bluetooth: one CoreAudio read of the default output's transport type (`'blue'` or `'blea'`).
Why it vanished: the delete commit does not mention Bluetooth. Guess: it was simply not ported.
Leftover: `tests/python/voice/stream_recovery/test_stream_recovery.py` still exists and imports the deleted code.

## 2. What the Rust code does today

| Step | Today | Where |
|---|---|---|
| Record | Opens the system default mic. No device check. | `voice_rs/src/audio.rs:26-36`, opened at `voice_rs/src/main.rs:208` |
| Mic closes | On release, before thinking starts. Closed while Maeve speaks. | `voice_rs/src/main.rs:235` |
| Play | A fresh `afplay` process per reply. No lead-in, no warm-up, no keep-alive, no Bluetooth check. | `voice_rs/src/audio.rs:253-290` |
| Card | `reply_card` and `speaking` are sent just before `afplay` starts. The pill starts revealing words when the message arrives. | `voice_rs/src/main.rs:118-149`, `ui/src/native/card_flow.rs:279-293` |

So the words on the card start on time and the sound starts late. The card is not waiting for the earbuds.

## 3. Measured on this Mac

- `LEVN LE-HS013 Superior` (Bluetooth) is the default **mic** (1 channel, 16000 Hz) and the default **speaker** (2 channels, 44100 Hz).
- `MacBook Air Microphone` (built-in, 48000 Hz) is available but not the default.
- `leko-voice` idle CPU: 0.0 to 0.5% (its main loop sleeps 5 ms per pass). This is today's number, before any fix.

What this means (guess until timed on the headset): two delays stack.
1. **Call-mode flip.** Each press opens the headset mic, which drops the headset into low-quality call mode. After release it must flip back to music mode. About 1 s or more.
2. **Cold link.** A headset that is playing nothing takes about 0.3 to 0.65 s to start.

2 to 4 lost words is about 1 to 1.5 s. That fits both delays together better than the cold link alone. So the mic choice is needed, not only the warm-up.

Not measured: the real delay on this headset, and whether the old fix was ever timed on real hardware (no logs found).

## 4. The two ways to fix it

| | A. Port the old fix as it was | B. Cleaner version (recommended) |
|---|---|---|
| Mic | Built-in mic when the headset is both mic and speaker | Same |
| Warm-up | Inaudible tone from the press, on Bluetooth only | Same |
| Cold reply | Glue up to 0.65 s of tone onto the front of the audio | Wait the missing time, then send the card and start the sound together |
| After the reply | Tone stays on 20 s, with its own timer thread | Tone stops 5 s after the reply ends, checked in the loop that already runs |
| Card and sound | Card runs ahead unless word timings are rebuilt | Stay in step. Nothing changes in the pill. |
| Added delay in a normal press | 0 | 0 (the earbuds are already awake by the time the reply is ready) |
| Earbud drain while resting | None after 20 s | None after 5 s. No stream, no timer, no listener when idle. |
| New downloads | None | None (`cpal` is already used; CoreAudio is already in `Cargo.lock`) |

Both keep `afplay` for the speech itself. Replacing it with one shared stream is a bigger change and is left out.

## 5. Decisions (one recommended answer each)

1. **Which fix?** B.
2. **Use the built-in mic when the headset is both mic and speaker?** Yes. If no built-in mic is found (lid closed), keep the headset mic. Cost: your voice is picked up by the laptop, not the earbud, so it is weaker when you are far from the laptop.
3. **How long to stay warm after a reply?** 5 s. Enough for a quick follow-up, short enough to protect the battery.
4. **Tone or pure silence?** The old inaudible tone (180 Hz, amplitude 0.00025). Guess: many earbuds treat pure silence as "nothing playing" and go back to sleep.
5. **How do we prove it?** Unit tests for the mic rule, the wait math, and "no stream on a wired or built-in speaker". Then your own listen test. Each part gets an off switch (`LEKO_BT_MIC=0`, `LEKO_BT_WARM=0`) so we can tell which part fixed it.
6. **Where does the code go?** A new folder `voice_rs/src/bluetooth_output/` (about 230 lines: detect, tone stream, mic rule), wired into `audio.rs` and `main.rs`. `voice_rs/src` is at its 8-file limit and `audio.rs` has only 60 lines of room, so it cannot be squeezed into existing files. New code files need their own small contract, `bluetooth-reply-audio`, which you open by typing `/contract new bluetooth-reply-audio`.
7. **Dictation overlap.** There is one recorder (`audio.rs:30`, used at `main.rs:208`) and dictation shares it, so the mic rule also applies to dictation. The open `kroko-background-dictation` contract belongs to another session. Recommended: one mic rule for everything, and that session is told before the change lands.

Answers 1 to 7 were approved by the user on 2026-12-09. Two more came up while drafting the contract:

8. **What if a press leads to no reply (stop, empty speech, dictation)?** A stop releases the tone in 5 s, and in every case it is off within 30 s of the last press or release. Without this cap the earbuds could be held awake for good.
9. **Where is it built and when does it go live?** On branch `fix/bluetooth-reply-audio`. `main` and the live `leko-voice` change only when you say so (back up, atomic swap, your listen test, then merge).

## 6. Risks

- The delay numbers in section 3 are guesses. If the mic rule alone fixes it, the warm-up is still cheap insurance for unprompted speech (block handoff, guard lines).
- The built-in mic hears the room more than an earbud mic does. Speech-to-text quality may shift a little.
- Idle CPU of `leko-voice` stays where it is today (0.0 to 0.5%). The fix adds no idle work, but it does not bring that number to a flat 0.0% either.

## 7. Untouched

`glide/src/msi/`, `src/blocker-extension/`, `~/Projects/msi-kroko-stt`, the Speed Lab folders, and all live binaries. F6b (`gardener-blocked-scene`) stays on hold.
