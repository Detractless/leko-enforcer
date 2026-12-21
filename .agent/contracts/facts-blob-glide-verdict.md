# Contract: facts-blob-glide-verdict

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part must hold real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Live website checks send the extracted page facts straight to GLiDE as `[title | domain] facts`, with no LLM summarizer, no Python worker and no llama-server, so a page verdict is pure Rust plus Metal GLiDE. Custom rules use one general Yes/No wording built only from the user's free-text rule, with a default cut of 0.70.

## Domains
Domains: none

## Acceptance criteria
- AC-001: The daemon has no summarizer: `daemon/src/klm_worker.rs` is gone, and no file in `daemon/src` names llama-server, KLM, Python or a summarizer backend.
  - evidence: daemon/tests/guardrails.rs "daemon_source_has_no_summarizer_worker_or_llama_server_code"
  - breaker: a leftover summarizer call, worker module or `LEKO_SUMMARIZER_BACKEND` switch that can still start Python or llama-server during a page check.
- AC-002: For a normal page the text GLiDE receives is exactly `[{title} | {domain}] {facts}` cut to 1,800 characters in total, and a page with under 100 characters or under 10 words of facts sends `[{title} | {domain}] This webpage is {title}`.
  - evidence: daemon/tests/worker_lifecycle.rs "facts_blob_reaches_glide_with_prefix_cap_and_short_page_title_fallback"
  - breaker: the prefix is added twice or dropped, the cut splits a multi-byte character and panics, or a near-empty page is scored on noise instead of its title.
- AC-003: The custom-rule question and its Yes and No options are built only from the rule text with the approved general wording, the default cut is `DEFAULT_CUSTOM_RULE_THRESHOLD = 0.70` in `glide/src/website_verdict.rs`, and the daemon sends a threshold only when the caller gave one, so that constant is the single default.
  - evidence: glide/tests/headless_unit.rs "custom_rule_uses_general_wording_from_rule_text_and_default_cut_070"
  - breaker: a per-category option table or a hardcoded dev rule sneaks in, the rule text is missing from the Yes option, or the daemon keeps sending its own 0.30 and silently overrides the new default.
- AC-004: The built-in streaming and nsfw checks are unchanged: a BLOCK from the website trees still returns its category, runs before custom rules, and custom rules run only when the built-in result is ALLOW.
  - evidence: daemon/tests/worker_lifecycle.rs "real_website_verdict_block_propagates_with_nsfw_category"
  - breaker: the rewrite of `evaluate_page` drops the category, reorders the two checks, or lets a custom rule turn a built-in BLOCK into ALLOW.
- AC-005: On warm Metal with the real model, the built-in website check on the fixed facts-blob regression pages has a median of 520 ms or less and a p95 of 900 ms or less, and one custom rule has a median of 300 ms or less (the user raised these limits from 400 and 250 on 2026-12-07); the test asserts this when the model and a GPU are present.
  - evidence: glide/tests/benchmark_smoke.rs "facts_blob_website_and_custom_rule_latency_stays_under_bound"
  - breaker: longer facts-blob inputs make page checks much slower than measured (311 ms median, 641 ms p95, 153 ms per rule) and nobody notices.
- AC-006: An idle daemon stays under 20 MB, has no llama or KLM worker state, and warms no summarizer weight files at start-up (only the GLiDE warm file, when one is set).
  - evidence: daemon/tests/idle_footprint.rs "daemon_idle_footprint_drops_below_20mb_with_zero_worker_ram"
  - breaker: `warm_all` or a start-up hook still reads the KLM or LFM3 weight files into memory, or leftover worker fields keep a reaper thread alive.
- AC-007: With the real model, every page in the fixed regression set (12 dev facts blobs, 6 expected BLOCK and 6 expected ALLOW, none within 0.10 of the cut today) gets its expected custom-rule verdict under the general wording at the default cut, on both `--ep cpu` and `--ep metal`.
  - evidence: glide/tests/metal_parity.rs "facts_blob_custom_rule_regression_set_matches_on_cpu_and_metal"
  - breaker: a later wording or threshold edit, or a Metal change on long inputs, flips clear pages without any test failing.

## Checklist coverage
- none: Domains is none, see the derived checklist below -> out-of-scope: no ui, web, cli or data checklist applies; the request and reply formats of `/api/evaluate` and `glide-eval-cli` do not change

## Derived checklist
- D-1: No child process other than node extract, tesseract and glide-eval-cli can start during a page check -> criterion:AC-001
- D-2: The `[title | domain]` prefix appears exactly once in the GLiDE input -> criterion:AC-002
- D-3: The 1,800 cut counts characters, not bytes, and never panics on non-ASCII text -> criterion:AC-002
- D-4: A rule the tests have never seen (not one of the 4 dev rules) still produces well-formed options that contain the rule text -> criterion:AC-003
- D-5: A caller-supplied `custom_rule_threshold` still wins over the default -> criterion:AC-003
- D-6: Existing replies of `/api/evaluate` keep the same fields, so the browser extension needs no change -> criterion:AC-004
- D-7: The domain cache and the in-flight wait still behave as before, including being skipped when custom rules are present -> criterion:AC-004
- D-8: Speed is measured on the real model, not a mock, and the test skips cleanly without model or GPU -> criterion:AC-005
- D-9: Start-up reads no file under the KLM or LFM3 model folders -> criterion:AC-006
- D-10: CPU and Metal agree on every regression page -> criterion:AC-007

## Edge cases
- Empty html and empty text (no facts at all) -> AC-002
- Facts longer than 1,800 characters, with a multi-byte character at the cut point -> AC-002
- An empty or whitespace-only custom rule is skipped, not scored -> AC-003
- A rule containing quotes, braces or a newline is placed in the options without breaking the JSON line -> AC-003
- glide-eval-cli fails or exits half-way through a page check: the verdict falls back to ALLOW as today and the in-flight entry is released -> AC-004
- node extract is missing or fails: the request `text` is used as the facts -> AC-002
- A page has OCR text: it is appended to the facts before the cut -> AC-002
- No Metal device or no model on the machine -> out-of-scope: the real-model tests skip; the mock-based tests still run
- Old `LEKO_KLM_*`, `LEKO_LLAMA_BIN`, `LEKO_LFM3_MODEL` or `LEKO_SUMMARIZER_BACKEND` values set in the environment -> out-of-scope: they are ignored; LaunchAgent plists are not edited

## Out of scope
- Sending the user's free-text rules from the browser extension or `rules.json` into `/api/evaluate` (custom rules still do not run on live pages after this feature).
- Per-rule stored Yes and No descriptions, and any attempt to recover the streaming pages the general wording misses (41 of 45 on dev, 42 of 45 with the built-in check).
- Re-tuning the streaming and nsfw trees or their 0.50 cuts for facts-blob input.
- `evaluate_policy_pack` and the `evaluate_chunks` stub; both stay exactly as they are.
- Long-input parity against an ONNX reference, and any change to the Metal kernels.
- Editing LaunchAgent plists, deleting model files from disk, restarting live Leko, or saving work online.

## Decisions
- Delete the summarizer path fully, with no off-by-default flag | the user's choice; the dev matrix showed no accuracy gain from a summary, and saved history is the fallback | REVERSIBLE
- General wording g1: instructions `Does this webpage violate the custom rule: {rule} Apply the descriptive distinction in the options.`, Yes `Yes: the page itself is, offers, or promotes what this rule describes: {rule}`, No `No: the page is news, discussion, documentation, reference, or other content that does not itself do what this rule describes.` | best of 7 general templates on dev (41 of 45, 3 missed, 1 false at 0.70); picked after seeing those pages, so real accuracy may be lower | REVERSIBLE
- One default cut: the daemon omits `threshold` unless the caller supplied one, and glide applies `DEFAULT_CUSTOM_RULE_THRESHOLD` | the daemon crate does not depend on the glide crate, so a shared Rust constant would need a new dependency | REVERSIBLE
- The old assertion that a 0.35 score is a BLOCK becomes an ALLOW check, and a 0.80 score is the BLOCK check | this is the approved behavior change from 0.30 to 0.70, not a weakened test | REVERSIBLE
- Work on branch `feat/facts-blob-glide-verdict`; before every release build or test run, copy `target/release/leko-daemon` and `target/release/glide-eval-cli` aside and put them back afterward, until the user approves the merge | `~/bin/leko-daemon`, `~/bin/glide-eval-cli`, `~/bin/leko`, `~/bin/leko-pill` and `~/bin/leko-voice` all link into `target/release`, which every branch shares, so a branch alone does not protect the running binaries; a second target folder would cost about 3 GB with only 8 GB free | REVERSIBLE
- Put the real-model tests inside existing files (`benchmark_smoke.rs`, `metal_parity.rs`) and the 12 regression pages in a JSON data file under `glide/tests/data/` | `glide/tests` already holds 8 code files | REVERSIBLE
- Speed bars 520 ms median, 900 ms p95 and 300 ms per rule | the user raised the first bars (400 and 250) on 2026-12-07: the 12 regression pages are longer (about 950 characters) than the 45-page set behind 311, 641 and 153 ms, and 13 runs on a busy Mac gave medians of 356 to 459 ms and 179 to 246 ms | REVERSIBLE
