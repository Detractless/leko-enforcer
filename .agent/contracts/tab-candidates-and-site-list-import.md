# Contract: tab-candidates-and-site-list-import

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
When Maeve asks "Which website should I block?", the first options are the site in the user's front browser tab ("Active tab: youtube.com") and their busiest other recent site ("Most-used tab: reddit.com"), when Leko can tell. Both come from history the daemon already keeps, so no extension or daemon file changes. Typed and uploaded lists of sites or topics are cleaned the same careful way, fill the target, and move straight on to the schedule question.

## Domains
Domains: data
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: When the front app is a known browser and the daemon's evaluation log ends with a normal web page, `pick_site` lists "Active tab: {domain}" first, using that last row's domain. The front app is read through `leko_platform_macos::frontmost()`.
  - evidence: voice_rs/tests/site_candidates/main.rs "the active tab is the last checked page when a browser is in front"
  - breaker: The last row is used even when a text editor is in front, so Maeve offers to block a page the user left an hour ago.
- AC-002: "Most-used tab: {domain}" is the domain with the most rows in the last 200 log rows. It excludes the active domain, domains an enabled rule already blocks, and non-web rows (`chrome://`, `about:`, `file:`, `localhost`, `127.0.0.1`, extension pages). A tie goes to the more recent domain. It is listed second.
  - evidence: voice_rs/tests/site_candidates/main.rs "the most used tab is the busiest other site and ties go to the newest"
  - breaker: The most-used option repeats the active tab, or offers a site that is already blocked.
- AC-003: With no log file, an empty or unreadable log, corrupt lines, or no browser in front, the tab options are left out. Type websites… and Upload site list… are still offered, and no error is spoken.
  - evidence: voice_rs/tests/site_candidates/main.rs "missing or broken history just leaves the tab options out"
  - breaker: A missing `evaluations.jsonl` makes the whole `pick_site` question fail, or Maeve says "I couldn't read your history".
- AC-004: Candidates come from the same log path the cli reads (`$WAE_RUNTIME_DIR/evaluations.jsonl`, else the daemon's default). The file is only read, never written, and at most its last 64 KB. They are computed once when `pick_site` opens, in under 50 ms on a 64 KB fixture, and no HTTP client is added.
  - evidence: voice_rs/tests/site_candidates/main.rs "reading candidates touches only the log tail and is fast"
  - breaker: The whole multi-megabyte log is read on every turn, or a new HTTP crate is pulled in to call `/api/history`.
- AC-005: Picking "Active tab: youtube.com", by click or by saying "the active tab" or "YouTube", fills the target. The next reply is "What schedule should I use for youtube.com?" with the schedule options.
  - evidence: voice_rs/tests/site_candidates/flows.rs "picking a tab candidate moves on to the schedule"
  - breaker: The label text "Active tab: youtube.com" is used as the site name, so the rule blocks a site that does not exist.
- AC-006: One site list parser serves typed and uploaded lists. It splits on newlines, commas and semicolons; drops whole-line and trailing `#` comments, blank lines, CRLF line ends and a UTF-8 byte order mark; strips the scheme, `www.` and a trailing slash; lowercases the host; removes duplicates; and keeps section targets such as `youtube.com/shorts` and `reddit.com/r/videos` with their path.
  - evidence: voice_rs/tests/site_candidates/site_list.rs "a site list is split cleaned and deduplicated with sections kept"
  - breaker: `youtube.com/shorts` is cut to `youtube.com` and blocks all of YouTube, or `# my list` becomes a site.
- AC-007: Entries that are not a valid domain or domain path are skipped and counted. The reply says how many sites were added and how many lines were skipped, in the file's words ("Added 5 sites from list.txt. I skipped 2 lines I couldn't read."). A list with no valid site gets "I couldn't find any sites in list.txt." and stays on `pick_site`.
  - evidence: voice_rs/tests/site_candidates/site_list.rs "bad lines are skipped and counted and an empty list stays on the question"
  - breaker: One bad line makes the whole file fail, or a file of junk silently makes an empty rule.
- AC-008: Only `.txt` and `.csv` files are read. A file over 256 KB is refused, and a list longer than 200 sites keeps the first 200 and says so. A missing, unreadable or non-UTF-8 file gets one plain reply, and the draft does not change.
  - evidence: voice_rs/tests/site_candidates/site_list.rs "a wrong large or unreadable file is refused plainly and nothing changes"
  - breaker: A 50 MB file or a picture renamed `.txt` is read whole, or a read error crashes the turn.
- AC-009: An uploaded site list fills the target and moves on to "What schedule should I use for youtube.com, reddit.com and 3 more?". The user's bubble shows that same short list with no "uploaded" or "clicked" word.
  - evidence: voice_rs/tests/site_candidates/flows.rs "an uploaded list fills the target and moves to the schedule"
  - breaker: The upload saves a rule at once with no schedule, or the bubble shows the full file path.
- AC-010: Text typed into Type websites… ("youtube.com, reddit.com/r/videos") goes through the same parser and reaches the same state as the same list uploaded.
  - evidence: voice_rs/tests/site_candidates/flows.rs "typed websites use the same cleaning as an uploaded list"
  - breaker: Typed text is sent to the site-name matcher as one name, so "youtube.com, reddit.com" becomes one odd site.
- AC-011: Upload topic list… and Type custom rule… read one topic per line or comma, drop `#` comments and duplicates, and keep at most 20 topics of 2 to 60 characters each. Each topic becomes one custom rule draft, and the flow moves on to the schedule question.
  - evidence: voice_rs/tests/site_candidates/site_list.rs "a topic list fills the custom rule topics"
  - breaker: A topic list is read as sites and every line is rejected as a bad domain.
- AC-012: Typed answers resolve the same way as spoken ones. Type app name… looks the name up in the installed and running app catalog, and an unknown name gets "I don't know {name}. Which app did you mean?" and stays on `pick_app`. Type pack name… uses the existing pack lookup. Type duration… uses the existing spoken length parser, and an unclear length gets the existing "I couldn't read that length" reply.
  - evidence: voice_rs/tests/site_candidates/flows.rs "typed app pack and duration answers resolve like spoken ones"
  - breaker: A typed app name skips the catalog and saves a rule for an app that is not installed.
- AC-013: No file in `daemon/`, `src/blocker-extension/` or `enforcers/` changes, `Cargo.lock` gains no package, new code lives in `voice_rs/src/dialog/candidates/` with at most 349 lines per file and 8 code files per folder, and every new sentence lives in the dialogue file so the Contract 1 guardrail still passes.
  - evidence: voice_rs/tests/site_candidates/main.rs "the layout rules hold and no daemon or extension file changes"
  - breaker: A timestamp field is added to the daemon's `EvaluationRecord`, or an "Added {n} sites" string is hardcoded in Rust.

## Checklist coverage
- DATA-1 -> out-of-scope: this contract only reads files (the log and the user's list); it writes no data file
- DATA-2 -> criterion:AC-003
- DATA-3 -> criterion:AC-008

## Edge cases
- The log's last row is a cached verdict for a background tab (accepted risk: the log has no tab focus data; the user can pick another option) -> AC-001
- Every recent row is the active domain (no most-used option) -> AC-002
- A list file with Windows line ends and a byte order mark -> AC-006
- A line holding `https://www.YouTube.com/Shorts/` -> AC-006
- A `.csv` with a header row such as `domain` (skipped and counted as unreadable) -> AC-007
- The file is deleted between the pick and the read -> AC-008
- A browser that is not in the known list is in front (no active tab option) -> AC-003
- Reading the real front tab URL through AppleScript -> out-of-scope: it would trigger a macOS Automation permission prompt; it is a follow-up behind a 300 ms timeout

## Out of scope
- Any daemon change, including a timestamp on `EvaluationRecord` for "last 30 minutes" windows (follow-up).
- The NSOpenPanel and the inline text box (Contract 3); this contract receives a file path or a typed string.
- Per-domain screen time, and any extension change.

## Decisions
- Read the daemon's `evaluations.jsonl` directly | the cli already does this (`cli/src/services/os_executor.rs:166`), voice has no HTTP client, and the no-new-package guardrail forbids adding one | REVERSIBLE
- Front browser check through `leko_platform_macos::frontmost()` as a macOS-only path dependency | it already uses NSWorkspace with an `lsappinfo` fallback, and a workspace member adds no package to `Cargo.lock` | REVERSIBLE
- "Most used" means the last 200 rows, not the last N minutes | the log has no timestamps | REVERSIBLE
- Limits: 256 KB per file, 200 sites, 20 topics | keeps one upload from making a huge rule and keeps reads instant | REVERSIBLE
- One custom rule per topic | matches how a spoken custom rule is saved today (`custom_rules/rule_create.rs`) | REVERSIBLE
- The upload bubble shows the short list ("youtube.com, reddit.com and 3 more") | a clean user turn with no "uploaded" label, as the footer spec asks | REVERSIBLE
