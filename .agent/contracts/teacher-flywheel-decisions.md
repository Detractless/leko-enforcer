# Teacher flywheel queue: one decision page

Queue `teacher-flywheel` is a draft. Nothing is built: 0 source edits, 0 builds. Typing
`/contract queue open teacher-flywheel` approves everything on this page and locks contract 1.

| # | Contract | Criteria | What it delivers |
|---|---|---|---|
| 1 | [full-app-discovery](full-app-discovery.md) | 18 | All 83 apps, close-spelling match, full app list in the footer |
| 2 | [teacher-spec-lock-and-playbook](teacher-spec-lock-and-playbook.md) | 37 | Reply variety, wording fixes, spec lock `2026.12.1`, offline playbook |
| 3 | [live-teacher-and-flywheel](live-teacher-and-flywheel.md) | 29 | Teacher through a logged-in local CLI (no API key), thumbs-down demotion, grader, flywheel rows |

**Change on 2026-12-13 (queue paused):** contract 3 was rewritten before it locked. The Teacher no longer uses an API key, the Keychain or `curl`; it runs a logged-in model CLI the same way T3 Code does. Rows D2 to D5 and N13 below are updated, and section 3b lists the CLI recipes tested on this Mac.

All three drafts pass the contract tool's completeness check.

## 1. Locked as you approved (D1 to D9)

| # | Locked answer |
|---|---|
| D1 | Three contracts in the order above. |
| D2 | (amended) A logged-in local CLI run by `voice_rs/src/teacher/cli_call.rs`, prompt and words on stdin, in an empty temp folder with tools, files, hooks, MCP and saved sessions off; no API key, no Keychain, no `curl`. The CLI path is found once per worker session (user and Homebrew folders, so it works inside `com.leko.pill`) and again only when `teacher.toml` changes. Hand-written edit distance, `Cargo.lock` unchanged. |
| D3 | (amended) No CLI, flag or model name in Rust. `cli_backend` (`claude`, `codex`, `gemini` or `custom`), each backend's command, flags and output shape, `live_model`, `grader_model` live in `docs/spec/teacher_policy.toml`, with an optional override in `~/Library/Application Support/Leko/teacher.toml`. |
| D4 | (amended) 8.0 s for a live turn (`live_timeout_ms = 8000`, raised from 5.0 s after the realistic timing in 3c), 30 s for the grader; on timeout the child and its helpers are killed, the local fallback is spoken and a row goes to `teacher_queue.jsonl`. |
| D5 | Sent: utterance, waiting question id, active rule summaries with time left, local time and weekday, running apps, catalog apps the utterance mentions. Never: browsing history or the full app list. (amended) On whenever the configured CLI is found, unless `enabled = false`. |
| D6 | Checked `answer`, `abstain` and `route` at 0.85 or more go live at once; lower routes start `pending`. Every route runs the Rust handler and the fail-closed gate. A thumbs-down on a playbook reply sets it to `rejected` right away and queues a regrade. |
| D7 | Every app in the app question: running first, A to Z, then `Type app name…`. |
| D8 | One `turn_id` joins `decision_log.jsonl` and `reply_ratings.jsonl`. |
| D9 | Dedupe by bundle id, folder named for same-name apps; a test pins every caller of the pass and usage saves. |

## 2. Corrections to the earlier probe page

- The 12-option footer cap is real: `ui/src/native/footer/payload.rs:7` (`MAX_OPTIONS = 12`). Contract 1 lifts it to 512. The earlier page said "not found".
- The earlier page's D3, D5 and D6 rows are replaced by the table above.
- `edit.rule_gone` says "That block is gone": "block" used as a noun. Contract 2 fixes it to "That rule is gone."
- `target/ladder` no longer exists, so the first test build is a fresh one (see N16).

## 3. Small choices left, one recommended answer each

| # | Choice | Recommended answer | Why |
|---|---|---|---|
| N1 | System apps named with everyday words (Home, Clock, News, Notes, Maps, Music, Mail...) | In a free sentence they need the word "app" ("block the Notes app"). Inside the app question or the type box the bare name works. | Otherwise "block YouTube at home" would also target the Home app. |
| N2 | Where close-spelling matching runs | Only on the answer to the app question, a typed name, or a name next to "app". Free sentences keep today's exact rule plus aliases. | Keeps today's routing of normal sentences unchanged. |
| N3 | Getting around an 84-item list | Add a letter jump: typing "z" jumps to the first app starting with Z. Arrow keys still step one by one. | 80 arrow presses to reach Zoom is not usable. Small pill change, tested headless. |
| N4 | New pill option cap | 512 (was 12); the 80-character label cap stays, long names are shortened. | Room for any real Mac; layout stays safe. |
| N5 | On-screen pill suites | Not run in this queue; all three contracts are proven by headless tests. | Faster, and needs no hands off the keyboard. |
| N6 | Variety keys | Exactly the 12 in section 4, 4 to 5 lines each; every other key stays one line. | Matches your list; high-stakes lines stay exact. |
| N7 | `general.ack` answers both "thank you" and "got it" | Use lines that fit both (no "You're welcome"). | One key, two triggers. |
| N8 | Underline "rule" in the pill | No. It becomes a term you can ask about, without an underline. | The word is in nearly every reply. |
| N9 | What the `dialogue` hash covers | Structure only (keys, placeholders, questions, options, links), not sentences. | Rewording must not make learned entries stale. |
| N10 | Playbook matching | Exact after normalizing, up to 8 patterns per entry; seed has "what time is it" and "what day is it". | A wrong offline answer is worse than a miss. |
| N11 | Reply checker | Closed word list: Leko's spec words, your own words, filled live values, plus `extra_words` in the policy file. | Makes "never describe an outside app" testable. |
| N12 | ", so nothing changed" tails | Trim 8 (section 5); keep it on `seal.seal_failed`, `errors.unsaved`, `errors.clock`. | On real failures the tail is the useful part. |
| N13 | (amended) Default backend, models and caps (all editable data) | `cli_backend = "claude"`, `live_model = "claude-sonnet-5-5"` with `live_effort = "medium"`, `grader_model = "claude-opus-5-5"` with `grader_effort = "high"`, optional `live_extra_args` / `grader_extra_args`, `live_timeout_ms = 8000`, `grade_timeout_ms = 30000`, `daily_live_cap = 200`, `daily_grade_cap = 50`, pause 10 min after 3 failures. | Realistic 700-word prompt: Sonnet medium 1.1 to 4.8 s, Opus high 1.7 to 8.6 s (see 3c). 8 s leaves about 3 s of room over the slowest live turn. Caps protect your plan limits. |
| N14 | Router margin as a Teacher trigger | Leave out. Triggers are label based. | It needs an edit to the protected `glide/src/pass_k/stages.rs`. |
| N15 | Thumbs-down taken back | The entry stays `rejected`; only the grader can restore it. Grader runs by itself between turns, capped per day. | Stopping is instant; restoring is checked. |
| N16 | Disk | First build into `target/ladder` is fresh: about 3 to 5 GB (a guess). Free now: 9,916 MB; floor 5,000 MB. | If free space drops under the floor the queue pauses and tells you. |

Setup for contract 3: none. The Teacher turns on when the configured CLI is found and logged in (`claude` is, today). To turn it off, put `enabled = false` in `teacher.toml`.

## 3b. CLI recipes tested on this Mac (2026-12-13)

Each was run once from an empty temp folder with "Reply with exactly: OK" on stdin. All answered "OK" and left no files behind.

| Backend | Found at | Login | Time | Recipe (prompt on stdin) | Notes |
|---|---|---|---|---|---|
| `claude` 2.1.332 | `~/.local/bin/claude` | claude.ai login | 0.9 s one word; 1.1 to 4.8 s realistic at medium | `claude -p --output-format json --model {model} --effort {effort} --tools "" --strict-mcp-config --setting-sources "" --settings '{"disableAllHooks":true}' --no-session-persistence --disable-slash-commands --system-prompt {fixed}`; answer in `.result` | Default. `{effort}` is `live_effort` or `grader_effort`. Never `--bare` (it drops the claude.ai login). |
| `codex` 0.167.0 | `~/.local/bin/codex` | ChatGPT login | 4.6 s | `codex exec --ephemeral --ignore-user-config --ignore-rules --skip-git-repo-check -s read-only -c approval_policy=never -c model_reasoning_effort=low -C {tmp} --color never -o {tmp}/last.txt -`; answer in `last.txt` | Works, but too slow for live turns; fine as a grader. Its shell tool stays, limited to read-only. |
| `gemini` (Antigravity `agy` 1.5.18) | `~/.local/bin/agy` | Google login | 3.0 s | `agy --sandbox --disable-slash-commands --effort low --settings '{"permissions":{"deny":["*"]}}' --input-format stream-json --output-format stream-json -p=` with stdin `{"event":"user","message":{"content":...}}`; answer in the `result` event's `response` | Tools can be denied but not removed, and it keeps a conversation record. Usable, not the default. |

## 3c. Realistic Teacher timing (2026-12-12)

One run each with the claude recipe above: a 696-word Leko spec plus JSON output rules plus live context (about 2,670 input tokens) on stdin. Wall seconds, thinking tokens in brackets.

| Sentence | Sonnet medium (live) | Sonnet low | Opus high (grader) |
|---|---|---|---|
| "ugh just let me watch youtube for like ten minutes im begging you" | 4.0 s [385] route `add_pass` 0.80 | 4.9 s [456] answer, says it is sealed | 4.0 s [254] route `add_pass` 0.85 |
| "how long until youtube comes back" | 3.2 s [306] answer 0.88 | 3.2 s [249] answer 0.88 | 4.7 s [327] answer 0.85 |
| "turn off the social one for the night" | 4.8 s [446] answer, offers hours or delete, 0.70 | 4.7 s [400] answer, "can't pause for one night", 0.80 | 8.6 s [705] answer, asks for an end time, 0.70 |
| "what is slack" | 1.1 s [0] abstain | 1.1 s [0] abstain | 1.7 s [52] abstain |

All 12 replies were valid JSON, used only allowed live values, and none claimed a change was made. Low was no faster than medium. Medium's slowest turn (4.8 s) sat 0.2 s under the old 5 s cut-off, so the live cut-off was raised to 8 s.

Found but not used: `opencode` (0 logins), `copilot` (prompt must be an argument), Cursor's agent inside T3. No DeepSeek CLI is installed; a DeepSeek model can be added later as a `custom` backend.

## 4. Wording preview: the 12 variety keys

Line 1 of each existing key is today's sentence, so tests that pin it keep passing. The one exception is `general.unsupported`: today's "I can't do that yet. I can help with blocking rules, schedules, timers, and passes." is replaced on purpose.

**`general.greeting`**
1. I'm here. What do you need?
2. Hi. What can I do for you?
3. Hey. What do you need?
4. Hello. How can I help with your rules?

**`general.presence`** (new: "Hello, is anyone there?")
1. Yes, I'm here.
2. I'm here and listening.
3. Still here. Go ahead.
4. Yes, I can hear you.

**`general.ack`**
1. Anytime. Let me know if you need anything else.
2. Sure thing.
3. All good. I'm here if you need more.
4. Okay. Just say the word if you need me.

**`general.unsupported`**
1. I'm not built for that. I can help with blocking rules, schedules, timers and passes.
2. That's outside what I'm designed for. I handle blocking rules, schedules, timers and passes.
3. I'm not designed to do that. Ask me about your rules, schedules, timers or passes.
4. That isn't something I do. I work on blocking rules, schedules, timers and passes.
5. I'm only built for Leko's rules: blocking, schedules, timers and passes.

**`boundary.online`** (new)
1. I work offline, so I can't search the web or open links. I can block sites or set a schedule.
2. I don't go online, so I can't look that up. I can help with your rules.
3. Looking things up online isn't something I'm built for. I manage your blocking rules on this Mac.
4. I stay offline, so no web searches or links. Ask me about a rule or a schedule.

**`boundary.device`** (new)
1. I only work on this Mac, not on phones or tablets.
2. I'm built for this Mac only. I can't reach a phone or an iPad.
3. Phones and tablets are outside what I do. I manage rules on this Mac.
4. I can't change anything on another device. I can set rules for this Mac.

**`boundary.notifications`** (new)
1. I'm not built to manage notifications. I can block the app or site that sends them.
2. Notifications are outside what I do. I can block the app itself.
3. I can't silence notifications on their own. Blocking the app or site is what I do.
4. I don't control notifications. I can block the app that sends them, on a schedule if you like.

**`general.gibberish`**
1. I didn't quite catch that. Try again whenever you're ready.
2. Sorry, I missed that. Say it again?
3. I couldn't make that out. One more time?
4. That didn't come through clearly. Try once more.

**`general.cancel`**
1. Got it. No changes made.
2. Okay, cancelled. Nothing changed.
3. No problem. I left everything as it was.
4. Cancelled. Your rules are the same.

**`urge.calm`**
1. That pull is real, and it fades if you ride it out.
2. Urges pass. Give it a few minutes and it gets quieter.
3. That craving is strong right now, and it will ease.
4. It's hard right now. The pull drops if you wait it out.

**`general.coaching`**
1. Take a breath. Your current rules are still holding, and we can adjust them when you're ready.
2. Slow down for a second. Your rules are still on, and we can change them when you're ready.
3. One breath. Your rules are holding, and nothing has to be decided right now.
4. You're okay. Your rules are still in place, and we can look at them together when you're ready.

**`focus.covered`**
1. Your rules already block the usual distractions. Pick one small task and give it 25 minutes.
2. The usual distractions are already blocked. Choose one small thing and give it 25 minutes.
3. Your rules have the distractions covered. Start with one small task for 25 minutes.
4. Distractions are already blocked by your rules. Pick one task and stay with it for 25 minutes.

## 5. Wording preview: single-line changes

| Key | Today | After |
|---|---|---|
| `pill.theme_light` | Switched the pill to light theme. | Switched to light mode. |
| `pill.theme_dark` | Switched the pill to dark theme. | Switched to dark mode. |
| `pill.anchor_moved` | Moved the pill anchor to {corner}. | Moved to the {corner}. |
| `terms.menu` (now a question with 6 options) | I can explain target, schedule, penalty, pass and seal. Which one? | I can explain rule, target, schedule, penalty, pass and seal. Which one? |
| `pass.needs_focus` | No pass for {name} yet: it needs {required} focus seconds and {done} are done. | No pass for {name} yet. It needs {required} of focus, and you have {done} so far. |
| `pass.refused` (no pass on the rule) | No pass for {name}: {error}. | {name} has no pass. |
| `pass.refused` (cap reached) | No pass for {name}: {error}. | {name} has used all its passes for now. |
| `pass.refused` (anything else) | No pass for {name}: {error}. | I couldn't give a pass for {name}. |
| `pass.count` with 1 | You have 1 recorded passes. | You have 1 recorded pass. |
| `status.list_item` when the name is the target | YouTube blocks YouTube, on | YouTube rule, on |
| `custom.already_exists` | A rule for {topic} already exists, so nothing changed. | A rule for {topic} already exists. |
| `custom.unknown_rule` | I couldn't find that custom rule, so nothing changed. | I couldn't find that custom rule. |
| `custom.many_match` | {count} custom rules match, so nothing changed. Which one: {first} or {second}? | {count} custom rules match. Which one: {first} or {second}? |
| `packs.unknown` | I don't know a pack by that name, so nothing changed. | I don't know a pack by that name. |
| `packs.not_saved` | {name} isn't saved, so nothing changed. | {name} isn't saved. |
| `edit.rule_gone` | That block is gone, so nothing changed. | That rule is gone. |
| `errors.no_rule_matches` | No rule matches {site}, so nothing changed. | No rule matches {site}. |
| `errors.gone` | That rule is gone, so nothing changed. | That rule is gone. |
| 5 lines with "leko app" | ...in the leko app. | ...in the Leko app. |

New lines:
- Term "rule" (spoken): A rule tells Leko what to block and when. It has a target and a schedule, and can have a penalty, a pass and a seal.
- App question, no match: I can't find an app called {name} on this Mac. Pick one from the list.
- App question, two close matches: Which app did you mean?
- App question, no apps found: I couldn't find any apps on this Mac. Type the app's name instead.
- Times: "tomorrow at 12:15 AM" for the next day, "Monday at 9:00 AM" beyond that; "1 minute", "1 second".
- Voice-made rule names: "YouTube" (was "Block YouTube"); rules you already have keep their names.

## 6. Main risks

- Contract 2 is large (37 criteria). It is one contract because the variety, the wording and the hash lock all change `maeve.toml`, and the hashes must be taken after the wording settles.
- Contract 3 sends your words to the model behind the configured CLI whenever that CLI is found. Set `enabled = false` in `teacher.toml` to stop it.
- Teacher calls count against your Claude plan's limits; the daily caps (200 live, 50 graded) bound that.
- `voice_rs/src/main.rs` has 1 spare line and several folders are at the 8-file cap, so new code goes in new subfolders.
