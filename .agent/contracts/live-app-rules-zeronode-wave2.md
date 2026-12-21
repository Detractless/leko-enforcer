# Contract: live-app-rules-zeronode-wave2

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
The daemon makes page facts in Rust with byte-identical output to today's node extractor and never starts node, python or llama. It scores every active free-text website rule from the live rules.json in one batched pass, picking up edits without a restart. A bounded content-aware cache and in-flight dedupe skip repeat work without changing any verdict the model would give.

## Domains
Domains: web, data

## Acceptance criteria
- AC-001: For every case in the saved golden set, the Rust page-facts extractor returns the exact bytes today's node extractor printed (JSON line with title, status, method, item_count, facts).
  - evidence: daemon/tests/wave2/page_facts.rs "rust_page_facts_match_node_goldens_byte_for_byte"
  - breaker: any drift in tag stripping, the JS whitespace set, entity decode order, the 20000 UTF-16 unit cut, lone-surrogate escaping, item_count or JSON escaping.
- AC-002: The golden file records the sha256 of src/page-regions/extract-single-page.mjs and holds at least 30 cases covering every edge case below; the test fails if the script changes or a case is missing.
  - evidence: daemon/tests/wave2/page_facts.rs "page_facts_goldens_match_the_extractor_hash_and_cover_edge_cases"
  - breaker: goldens go stale after someone edits the node script, or edge cases are dropped from the set.
- AC-003: The text the daemon sends to glide for a page with html is identical to the text the node path sent (same title and domain prefix, same 1800 char cap, same short-page fallback).
  - evidence: daemon/tests/wave2/page_facts.rs "daemon_sends_glide_the_same_input_as_the_node_path"
  - breaker: the port is byte-exact in isolation but the daemon feeds glide the facts field, a trimmed variant or a different cap.
- AC-004: Evaluating pages with html starts no node, python or llama process, and daemon/src has no node spawn, WAE_EXTRACT_MJS or extract-single-page reference.
  - evidence: daemon/tests/wave2/page_facts.rs "evaluate_with_html_starts_no_node_python_or_llama_process"
  - breaker: the node path is kept as a quiet fallback, so a fake node on PATH still gets run.
- AC-005: Rust extraction of a 150000 character page has a median under 2 ms in a release build.
  - evidence: daemon/tests/wave2/page_facts.rs "page_facts_extract_150k_page_under_2ms"
  - breaker: a scan that goes back over the text per tag (quadratic) or copies the page per pass.
- AC-006: An edit to the live rules.json (mtime or size change) is used on the very next evaluate, with no daemon restart.
  - evidence: daemon/tests/wave2/live_rules.rs "rules_file_edit_is_picked_up_on_next_request_without_restart"
  - breaker: rules are read once at startup, or only mtime is checked so a same-second edit is missed.
- AC-007: Only active file rules count (enabled, schedule active now, no pass active, using core's existing evaluators); they run after the caller's custom_rules, blank text is skipped and exact duplicate text is scored once.
  - evidence: daemon/tests/wave2/live_rules.rs "only_active_file_rules_merge_after_caller_rules"
  - breaker: a disabled, out-of-schedule or passed rule still blocks pages.
- AC-008: With R active rules and a website verdict of ALLOW, the daemon makes exactly one glide batch call for all R rules; after a website BLOCK it makes none; the first rule in order at or over its threshold blocks with policy_triggered custom_rule:RULE_TEXT.
  - evidence: daemon/tests/wave2/live_rules.rs "r_custom_rules_cost_one_batch_call_and_none_after_block"
  - breaker: one call per rule remains, rules are scored after a BLOCK, or a later rule wins over an earlier blocking one.
- AC-009: Batched custom-rule scores match one-at-a-time scores within 1e-4 with equal verdicts on CPU and Metal for the 12 regression pages and a 3 rule mix; a rule with no descriptions builds today's prompt byte for byte.
  - evidence: glide/tests/website_speed/custom_rules.rs "batched_custom_rules_match_sequential_scores_on_cpu_and_metal"
  - breaker: batch padding or row order mixes up rules, or the default prompt text drifts.
- AC-010: Optional yes_description and no_description on a rule replace only that rule's option text; the instruction line and the other rules' prompts stay unchanged.
  - evidence: glide/tests/website_speed/custom_rules.rs "custom_rule_descriptions_replace_only_the_option_text"
  - breaker: a description leaks into the instruction or into another rule's options.
- AC-011: A missing rules.json gives zero file rules with no error; an empty, corrupt or half-written file keeps the last good rules and logs one plain line; an old file with only existing rule kinds loads unchanged; the daemon never writes the file.
  - evidence: daemon/tests/wave2/live_rules.rs "missing_corrupt_and_old_rules_files_are_safe_and_never_written"
  - breaker: a corrupt file silently drops every rule, crashes the daemon, or gets overwritten.
- AC-012: The new CustomWebsiteRule target (text, optional yes_description, optional no_description) round-trips through core's store save and load, and the app enforcer ignores it.
  - evidence: daemon/tests/wave2/live_rules.rs "custom_website_rule_target_round_trips_through_the_core_store"
  - breaker: saving the store drops the new rule, or the enforcer treats it as an app or site block.
- AC-013: A cache lookup on a full cache (512 domains by 8 slots) has a median under 0.05 ms in a release build.
  - evidence: daemon/tests/wave2/verdict_cache.rs "full_cache_lookup_median_under_50_microseconds"
  - breaker: lookups scan every domain or rebuild token sets for stored pages.
- AC-014: A cache hit needs the same domain and the same rules_hash; an exact_hash match hits, and a near match hits only when title Jaccard is at least 0.75 and body Jaccard is at least 0.78 after number and timestamp tokens are removed.
  - evidence: daemon/tests/wave2/verdict_cache.rs "cache_hits_need_same_rules_hash_and_both_jaccard_bars"
  - breaker: a rules edit serves an old verdict, or a page that matches on title alone gets a hit.
- AC-015: The cache never holds more than 512 domains by 8 slots, evicts least recently used, expires entries after 1 h, never stores PENDING, is skipped by force_evaluate, and a full cache uses at most 8 MB.
  - evidence: daemon/tests/wave2/verdict_cache.rs "cache_is_bounded_lru_with_ttl_and_skips_pending_and_forced"
  - breaker: unbounded growth pushes the idle daemon past 20 MB, or a PENDING result is served from cache.
- AC-016: In-flight dedupe uses the key (domain, exact_hash, rules_hash): two identical concurrent requests make one glide call and get the same verdict, two different pages at one URL make two calls, and if the first request fails or panics the waiters are released at once and the key is removed.
  - evidence: daemon/tests/wave2/verdict_cache.rs "in_flight_dedupe_uses_domain_content_and_rules_key_and_never_leaks"
  - breaker: a URL-only key merges different pages, or a leaked entry makes later requests wait 30 s.
- AC-017: The browser extension, regions.mjs and enforcers stay unchanged from main, and daemon files stay under 350 lines with at most 8 files per folder.
  - evidence: daemon/tests/guardrails.rs "daemon_protected_paths_and_structure_limits_hold"
  - breaker: the wave edits background.js or a content script, or a daemon file or folder goes over its limit.

## Checklist coverage
- WEB-1 -> criterion:AC-016
- WEB-2 -> criterion:AC-007
- WEB-3 -> criterion:AC-016
- DATA-1 -> out-of-scope: the daemon only reads rules.json; writers already save through core's atomic save (write then rename), checked by AC-011 never-written.
- DATA-2 -> criterion:AC-011
- DATA-3 -> criterion:AC-011

## Edge cases
- Upper-case or mixed-case SCRIPT and STYLE tags, an unclosed script tag, and an svg block with nested tags -> AC-001
- Chained entities such as an escaped ampersand followed by lt, which today decode twice in a fixed order -> AC-001
- An emoji that straddles the 20000 UTF-16 unit cut, leaving a lone surrogate that JSON.stringify escapes -> AC-001
- NBSP, U+FEFF and U+2028 (JS whitespace) next to U+0085 (not JS whitespace), and control characters inside the title -> AC-001
- Empty html, or a page with no title tag (title falls back to the URL) -> AC-003
- rules.json replaced mid-read, cut off half-way, or holding invalid JSON -> AC-011
- The same rule text in the caller list and the file, or a rule that is only spaces -> AC-007
- Two tabs at one URL with different content (signed in and signed out) -> AC-016
- The first request's glide worker crashes while others wait on the same key -> AC-016
- An edit that keeps the same size and the same mtime -> out-of-scope: APFS stores mtime in nanoseconds, so a real edit changes it.
- More than 64 active rules in one batch -> out-of-scope: allowed and scored, but not tuned to stay inside the 300 ms custom-rule budget.

## Out of scope
- Any change to src/blocker-extension, including facts extraction in a content script; the Rust path is fast enough and the folder is a protected path.
- Removing the JSON wrapper that today's node output puts into the model input; that changes model input and needs its own contract with an accuracy A/B.
- The tesseract OCR child process; it stays as it is and is not node, python or llama.
- A voice or pill flow to create custom website rules; this wave only reads them.
- The suspected websites vs sites field mismatch in policy.rs build_v2_policy (unverified) and a per-request timeout for the glide worker.
- W1.5 Engine Lab and later Wave 2 items.

## Decisions
- Port the node script to Rust inside the daemon, no content-script extraction | keeps the protected extension untouched and needs no new crate | REVERSIBLE
- Parity target is today's exact node stdout, JSON wrapper included | spec Section 3 rule 4: never alter model inputs to chase speed | REVERSIBLE
- Goldens come from one scratch Node run of extract-single-page.mjs into daemon/tests/data/page_facts_golden.json with the script sha256; the script stays as the reference and is never spawned | gives a fixed baseline with no node at runtime | REVERSIBLE
- Hand-written scanner with the JS whitespace set copied exactly, no regex crate | the script's closing-tag backreference and UTF-16 slicing have no direct Rust regex form | REVERSIBLE
- Store free-text rules as a new Target variant CustomWebsiteRule with optional yes and no descriptions | reuses enabled, schedule, pass and seal that rules already have | REVERSIBLE
- Daemon finds rules.json with LEKO_RULES_PATH, else the same lookup as the CLI rules_path moved into core | one resolver for CLI, voice and daemon | REVERSIBLE
- Stat the file on each evaluate and reparse when mtime or size changes; keep the last good rules on error | a stat costs microseconds and needs no watcher thread | REVERSIBLE
- New glide CLI mode custom_rules scores all rules in one score_batch; caller rules use the caller threshold, file rules use 0.70 | one forward pass instead of R | REVERSIBLE
- Replace the domain-only cache with the content-aware cache, token sets stored as sorted u32 hashes | today any page on a domain reuses one verdict for 1 h; the new key is stricter and fits in 8 MB | REVERSIBLE
- Timing criteria run in a release build | debug builds run about 10 times slower | REVERSIBLE
