# Step 5 plan entries, parked with branch opt/voice-stt (commit 6286fc1)

Removed from .agent/plans/ACTIVE.md on main because these files exist only on the branch. Put them back if step 5 is merged later.

### voice_rs/src/dictation/quiet_split.rs
**Purpose:** Find a quiet point near the 10 second part target so long recordings split between words.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -rn -e quiet_split -e min_pause voice_rs/src` finds no audio splitting code.
**Failure paths:** No quiet pause or too little audio returns no split, so the recording stays in one part and every sample is kept.
**Criterion:** AC-002: Segmentation searches for a quiet point near the configurable 10-second evaluation target and accounts for every sample, including short tails.
**Split justification:** Choosing the split point is pure signal math with its own tests, apart from the thread that decodes parts.

### voice_rs/src/dictation/background_dictation.rs
**Purpose:** Decode finished parts of a long recording on the persistent worker while the user is still talking.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -rn -e BackgroundDictation -e feed_floats voice_rs/src` finds no background decoding; the turn decodes only after release.
**Failure paths:** A part error or sample count mismatch decodes the whole recording once; cancel or a new turn drops stale parts before they reach the router.
**Criterion:** AC-001: A long recording begins Kroko decoding before release without blocking the audio callback.
**Split justification:** The part queue, join and fallback logic run on their own thread and are separate from choosing split points.
