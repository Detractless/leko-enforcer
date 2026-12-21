# Contract: live-teacher-and-flywheel

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
When Maeve's local router gives up on a sentence, and only when the configured model CLI (for example `claude`) is installed on this Mac, Leko asks it through that CLI's own login, with no API key, and gives it 8 seconds to answer inside Leko's locked spec; what it says is checked locally, remembered in the playbook, and a thumbs-down takes it out of service at once. With no CLI found nothing changes and nothing leaves the Mac.

## Domains
Domains: data
Verify-Timeout: 3600

## Acceptance criteria
- AC-001: With the configured CLI not found, a turn starts 0 Teacher processes; the CLI is looked up once per worker session, off the turn, and looked up again only when `teacher.toml` changes.
  - evidence: voice_rs/tests/live_teacher/main.rs "no cli means no process on any turn and one lookup per session"
  - breaker: the CLI is searched for on every unsupported turn, so every user without one pays a folder walk per reply.
- AC-002: The Teacher is on by itself whenever the configured CLI binary is found, and `enabled = false` in `teacher.toml` turns it off; there is no other switch.
  - evidence: voice_rs/tests/live_teacher/main.rs "a found cli turns the teacher on and enabled false turns it off"
  - breaker: a second hidden flag defaults to off, so a user with `claude` installed never gets a Teacher reply.
- AC-003: The CLI binary is found with the GUI agent's short PATH: an absolute `command` in `teacher.toml` wins, then the policy's `search_dirs` in order (`~/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`, `~/.bun/bin`), then PATH; a name that resolves to a missing file, a folder or a non-executable file counts as not found.
  - evidence: voice_rs/tests/live_teacher/main.rs "the cli is found in the user folders with the launch agent path"
  - breaker: only PATH is searched, so inside `com.leko.pill` (PATH `/usr/bin:/bin`) the Teacher is never found.
- AC-004: `cli_backend` (`claude`, `codex`, `gemini` or `custom`), each backend's `command`, argument list and output shape, `live_model`, `grader_model`, `live_effort` and `grader_effort` come from `docs/spec/teacher_policy.toml`, each can be overridden in `teacher.toml`, and no `.rs` file holds a CLI name, a model name or a flag; an unknown backend turns the Teacher off with one log line.
  - evidence: voice_rs/tests/live_teacher/main.rs "backend command flags and models come from the policy file and no rust file names one"
  - breaker: `claude -p` is typed into `cli_call.rs`, so switching to another CLI needs a rebuild.
- AC-005: The prompt and the user's words reach the CLI only on stdin: the argument list holds only the fixed flags from the policy plus the model name, never the utterance, the rules or the prompt, and no flag in it switches the CLI to API-key login (`--bare` is refused when the policy is loaded).
  - evidence: voice_rs/tests/live_teacher/main.rs "the words go on stdin and the argument list holds only policy flags"
  - breaker: the utterance is passed as `-p "..."`, so any process on the Mac can read what the user said with `ps`.
- AC-006: Each built-in backend's policy entry carries the flags that turn off tools, file access, hooks, MCP servers and saved sessions (for `claude`: `--tools ""`, `--strict-mcp-config`, `--setting-sources ""`, `--settings` with `disableAllHooks`, `--no-session-persistence`, `--disable-slash-commands`); the child starts in a new empty temp folder that is removed afterwards, and its environment is a short allow list (home, user, language, temp folder and the search PATH) with no Leko or Claude Code session variables.
  - evidence: voice_rs/tests/live_teacher/main.rs "each backend runs tool free in an empty folder with a short environment"
  - breaker: the child inherits the voice worker's folder and environment, so the CLI loads the repo's hooks and can read or edit Leko's files.
- AC-007: A missing `teacher.toml` means policy defaults; an empty or broken one is reported once with its path, left byte for byte as it is, and the Teacher stays off until it is fixed; a file with only some keys, or keys from an older version, still loads.
  - evidence: voice_rs/tests/live_teacher/main.rs "a broken teacher file turns the teacher off and is left untouched"
  - breaker: a typo in `teacher.toml` is "repaired" by writing defaults over the user's file.
- AC-008: A live turn gives the CLI `live_timeout_ms` from the policy file (default 8000): with the test's `teacher.toml` setting `live_timeout_ms = 300` and a fake CLI that takes 20 seconds, the user hears the local fallback within 300 ms plus the normal reply time, the child and every process it started are gone, and one row is added to `teacher_queue.jsonl`; the shipped policy file holds 8000.
  - evidence: voice_rs/tests/live_teacher/main.rs "a slow cli is cut off at the live timeout with its children and the turn is queued"
  - breaker: the timeout stops waiting but leaves the CLI and its helper processes running, so slow calls pile up.
- AC-009: Speaking over Maeve or cancelling during a Teacher call kills the child process group at once and nothing from it is spoken or saved.
  - evidence: voice_rs/tests/live_teacher/main.rs "a cancelled turn kills the teacher call and saves nothing"
  - breaker: the answer to a cancelled question is spoken two seconds into the user's next sentence.
- AC-010: The Teacher is only asked when the router says unsupported and no boundary reply fits, or says it could not understand and the turn is not a cancel or a weak-moment reply; never for a turn the local path handled, never while a delete, seal or other confirmation is waiting, and never for an empty utterance.
  - evidence: voice_rs/tests/live_teacher/main.rs "the teacher is asked only after the local path gives up"
  - breaker: a "yes" to "Delete YouTube?" is sent to the cloud and answered with chat instead of deleting.
- AC-011: The request holds only: the utterance, the waiting question's id, a summary of active rules with time left, the local time and weekday, the names of running apps, and the catalog apps the utterance mentions. It never holds the full installed list, browsing history, file paths, the user's name or home folder, or anything from other files.
  - evidence: voice_rs/tests/live_teacher/main.rs "the payload has only the allowed fields and never the full app list"
  - breaker: the whole catalog of 83 apps is attached "for context" on every call.
- AC-012: The prompt is built the same way every time from the core capability list, the ladder, the terms, `maeve.toml` and the policy file: the same inputs give the same bytes, and its `prompt_hash` is written in the log row.
  - evidence: voice_rs/tests/live_teacher/main.rs "the same spec gives the same prompt bytes and the hash is logged"
  - breaker: the prompt walks a hash map, so its order changes from run to run and no two calls can be compared.
- AC-013: The model's text is taken out of the CLI's own output by the backend's output shape (a JSON field, a last-message file, or the result event of a JSON stream), and used only when it is exactly the agreed JSON (`kind` of `answer`, `route` or `abstain` with the listed fields and the right types); prose, a fenced block, an extra field, a wrong type, a non-zero exit or empty output means the local fallback is spoken and the turn is queued with the reason. Raw CLI text is never spoken.
  - evidence: voice_rs/tests/live_teacher/main.rs "anything but the agreed json is dropped and never spoken"
  - breaker: a reply that starts with "Sure! Here is the JSON" is read aloud to the user.
- AC-014: An `answer` is spoken only after `teacher_reply_check` passes it; a failing answer gives the local fallback and a queue row that says which rule it broke.
  - evidence: voice_rs/tests/live_teacher/main.rs "an answer that describes an outside app is refused and queued"
  - breaker: the check runs after speaking, so "Notion is a note-taking app" is said once before being rejected.
- AC-015: A `route` at 0.85 or more is run through the same dispatch as a spoken request, the words spoken are the Rust handler's own, and a sealed rule stays blocked; a `route` that names a label outside the router's own label set is dropped.
  - evidence: voice_rs/tests/live_teacher/main.rs "a confident route runs the real handler and a sealed rule stays blocked"
  - breaker: the Teacher's own sentence "Done, I turned YouTube off" is spoken while the gate refused the change.
- AC-016: A `route` under 0.85 is saved as `pending`, the user hears the local fallback, and that entry is not served until the grader promotes it.
  - evidence: voice_rs/tests/live_teacher/main.rs "an unsure route is saved pending and not acted on"
  - breaker: a 0.4 guess that "stop bugging me" means "delete my rules" is acted on.
- AC-017: A checked `answer`, an `abstain`, and a `route` at 0.85 or more that the handler accepted are written to the playbook as `live` with `spec_version` and the hashes of the parts they touch; the same sentence next time is answered from the playbook with 0 CLI calls.
  - evidence: voice_rs/tests/flywheel/main.rs "a good teacher reply goes live and the next time needs no cli call"
  - breaker: the entry is saved but with a pattern that never equals the normalized sentence, so the Teacher is called again every time.
- AC-018: A learned pattern is refused when it is under 2 words and under 8 letters, or equals a canned phrase or a phrase a ladder option already listens for, so a learned entry can never swallow "yes", "no", "cancel" or an option label.
  - evidence: voice_rs/tests/flywheel/main.rs "a pattern that would swallow yes or an option label is refused"
  - breaker: the Teacher proposes the pattern "ok" and from then on every "ok" gets the same canned answer.
- AC-019: The reply the pill shows carries the turn's `turn_id`, the rating row written on a thumb click holds it, and the decision-log row for that turn has the same id; rating rows from before this change still load in the pill.
  - evidence: ui/src/native/thread/reply_thumbs/reply_ratings.rs "a rating row carries the turn id and older rows still load"
  - breaker: the pill mints its own id, so a thumbs-down can never be matched to what Maeve said.
- AC-020: A thumbs-down on a reply the playbook served flips that entry to `rejected` before the next turn's playbook lookup: the same sentence on the very next turn is not answered from it, and a regrade row is queued. Taking the thumbs-down back does not bring the entry back; only the grader can.
  - evidence: voice_rs/tests/flywheel/main.rs "a thumbs down rejects the entry before the next turn"
  - breaker: ratings are read once at launch, so a bad learned answer keeps being spoken until the worker restarts.
- AC-021: A thumbs-down on any other reply (local or Teacher, not from the playbook) changes nothing live and adds one row to the queue for the grader, with the turn id and what was said.
  - evidence: voice_rs/tests/flywheel/main.rs "a thumbs down on a local reply is queued for the grader"
  - breaker: a thumbs-down on a core safety refusal makes Maeve stop giving that refusal.
- AC-022: The grader drains `teacher_queue.jsonl` in the background, never during a turn, one item at a time with `grader_model` and `grade_timeout_ms` (30000); it can promote a `pending` entry, replace a `rejected` one, or write a priority entry that wins over the router for that exact sentence; every result passes the same JSON, pattern and reply checks as a live reply, and a new turn kills a running grader call.
  - evidence: voice_rs/tests/flywheel/main.rs "the grader promotes replaces or overrides and runs only between turns"
  - breaker: grader output skips the reply check, so a rejected answer comes back reworded with the same fault.
- AC-023: Each graded item adds one row to `flywheel_router.jsonl` (sentence to label) or `flywheel_talking.jsonl` (sentence to reply), stamped with `spec_version`, the part hashes and the backend and model used, so the rows can later train the local models.
  - evidence: voice_rs/tests/flywheel/main.rs "each graded item adds one version stamped flywheel row"
  - breaker: rows carry no version, so data taught under an old spec is mixed into later training.
- AC-024: The queue and flywheel files are added to one whole line at a time; a torn last line (a crash mid-write) is reported once, skipped, and the rest of the file is used; these files are never cut short or rewritten, and the small counter file is saved by temp file and rename.
  - evidence: voice_rs/tests/flywheel/main.rs "a torn last line is skipped and the rest of the queue is kept"
  - breaker: one half-written row makes the grader fail on the whole queue forever.
- AC-025: Calls are capped: `daily_live_cap` and `daily_grade_cap` from the policy file (overridable in `teacher.toml`) stop calls for the rest of the local day, the count survives a restart, and at the cap Maeve answers locally and still queues the turn.
  - evidence: voice_rs/tests/live_teacher/main.rs "the daily cap stops calls and survives a restart"
  - breaker: the counter lives in memory, so every restart resets the cap and the grader uses up the user's plan.
- AC-026: After 3 failed calls in a row (timeout, non-zero exit, empty or unreadable output) the Teacher pauses for 10 minutes and turns answer locally with no wait; output that matches the backend's `logged_out` phrases turns the Teacher off until `teacher.toml` changes or the worker restarts, with one log line that holds no user words.
  - evidence: voice_rs/tests/live_teacher/main.rs "three failures pause the teacher and a logged out cli turns it off"
  - breaker: with the CLI logged out every unsupported sentence waits the full 8 seconds.
- AC-027: Teacher child processes are started in exactly one file, `voice_rs/src/teacher/cli_call.rs`; the fake-CLI path override used by tests exists only in debug builds; no `.rs` file under `voice_rs/src/teacher/` names `curl`, `security` or an API host; `voice_rs/Cargo.toml` has no HTTP library and `Cargo.lock` is unchanged.
  - evidence: voice_rs/tests/live_teacher/main.rs "the cli is started in one file the fake cli is debug only and no http crate was added"
  - breaker: the test override for the CLI path ships in the release build, so an environment variable can make Maeve run any program.
- AC-028: After the change every code file is at most 349 lines and every folder holds at most 8 code files (`tools/contract-runtime/check_structure.py` passes), `voice_rs/src/main.rs` gains no logic, and nothing in `src/blocker-extension/`, `glide/src/msi/`, `glide/src/pass_k/stages.rs` or the GLiDE model files changes.
  - evidence: voice_rs/tests/flywheel/main.rs "the teacher keeps layout caps and leaves protected files unchanged"
  - breaker: `thumb_row.rs` (346 lines) grows past the cap with the turn id, or the router's protected file is edited to expose its margin.
- AC-029: The live call and the grader call each get their own effort and extra flags: `live_effort` (default `medium`) and `grader_effort` (default `high`) fill the backend's `{effort}` slot, and `live_extra_args` and `grader_extra_args` (default empty) are added after the sandbox flags; all four come from `docs/spec/teacher_policy.toml` and can be overridden in `teacher.toml`; an effort the backend does not list turns the Teacher off with one log line, and extra args go through the same `--bare` refusal as the policy flags.
  - evidence: voice_rs/tests/live_teacher/main.rs "live and grader effort come from the policy file and default to medium and high"
  - breaker: one shared effort setting is used for both calls, so the background grader runs at the live turn's lower effort.

## Checklist coverage
- DATA-1 -> criterion:AC-024
- DATA-2 -> criterion:AC-007
- DATA-3 -> criterion:AC-019

## Derived checklist
Not used: the Domains line names `data`.

## Edge cases
- No network at all -> AC-026
- The CLI is uninstalled or logged out while the worker runs -> AC-026
- The CLI answers after 8.1 seconds -> AC-008
- The CLI prints a login or update banner before its JSON -> AC-013
- The Teacher returns valid JSON with a made-up label -> AC-015
- The Teacher returns an answer with a web link -> AC-014
- The user thumbs-down, then clears it -> AC-020
- Two thumbs-downs on the same reply -> AC-020
- A thumbs-down on a reply from before the update (no turn id) -> AC-019
- The Mac sleeps in the middle of a call -> AC-008
- The queue file grows large -> out-of-scope: rows are small and capped per day; trimming old rows is left for later.
- The same sentence asked again while its first call is still running -> AC-009
- A sentence that holds something private -> out-of-scope: the utterance itself is sent by design (D5); the user can set `enabled = false` or uninstall the CLI.

## Out of scope
- Using the router's confidence margin as a trigger: it would mean editing the protected `glide/src/pass_k/stages.rs`. Triggers are label based in this queue.
- Training or changing the local GLiDE models from the flywheel files; this contract only writes the rows.
- Streaming replies, tool calls, or more than one Teacher round per turn.
- API keys, the Keychain, `curl` or any direct HTTP call; the Teacher only runs a logged-in local CLI.
- Installing a CLI or logging it in for the user, and a settings screen for the backend or the model.
- Sending audio, screenshots, browsing history or the installed app list.
- An on-screen run of the pill suites; the thumb change is proven headless.

## Decisions
- Transport is a logged-in local CLI run as a child process with the prompt on stdin | no API key to store or leak, same login the user already uses in T3 Code, and 0 new libraries | REVERSIBLE
- The default backend is `claude` with `live_model = "claude-sonnet-5-5"` at `live_effort = "medium"` and `grader_model = "claude-opus-5-5"` at `grader_effort = "high"`; `codex` and `gemini` (the Antigravity `agy` CLI) are ready as policy entries | on a realistic 700-word Teacher prompt Sonnet at medium took 1.1 to 4.8 s (low was no faster: 1.1 to 4.9 s) and Opus at high took 1.7 to 8.6 s, well inside the 30 s grader budget; `codex` took about 4.6 s and `agy` about 3 s on a one-word test | REVERSIBLE
- Backends, flags, output shapes and models are data in `docs/spec/teacher_policy.toml`, with an optional user override in `teacher.toml` | CLIs and models change faster than the app; no rebuild to switch | REVERSIBLE
- The Teacher is on whenever the configured CLI is found | having a logged-in CLI is the consent step; `enabled = false` is the off switch (D5 as amended) | REVERSIBLE
- 8 seconds for a live turn and 30 seconds for the grader, then the local fallback and a queue row | Sonnet at medium took up to 4.8 s on a realistic Teacher prompt, so 5 s would cut off ordinary turns; the grader runs between turns | REVERSIBLE
- The CLI path is cached for the worker session and looked up again only when `teacher.toml` changes | users without a CLI pay 0 ms per turn | REVERSIBLE
- Routes at 0.85 or more act and go live; lower ones wait as `pending` for the grader | every route still runs the Rust handler and the fail-closed gate, so the risk is a wrong but permitted action (D6) | REVERSIBLE
- A thumbs-down rejects a playbook entry at once and clearing it does not restore the entry | stopping a bad answer must be instant; restoring should be checked, not clicked (D6) | REVERSIBLE
- Voice learns about ratings by reading new rows of the ratings file at the start of a turn, only when the file changed | there is no channel from the pill to voice for ratings today, and this adds no new one | REVERSIBLE
- The grader runs by itself between turns, capped per day | the user asked for a flywheel, not a chore; the cap protects the user's plan limits | REVERSIBLE
- The margin trigger is left out | `stages.rs` is on the hands-off list and guard tests may pin it | REVERSIBLE
- New code lives in `voice_rs/src/teacher/` and its subfolders | `voice_rs/src` holds 8 code files and `main.rs` has 1 line to spare | REVERSIBLE
- Tests use a fake CLI script through a debug-only override, a temp support folder, and `CARGO_TARGET_DIR=target/ladder` | no test ever runs a real CLI, touches the network, the real Leko folder or the live binaries | REVERSIBLE
- The builder copies each backend's flags from the recipes on the decision page, which were run on this Mac on 2026-12-13, and does not invent new ones | CLI flags change between versions and must not be written from memory | REVERSIBLE
