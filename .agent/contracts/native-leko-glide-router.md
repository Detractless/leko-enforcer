# Contract: native-leko-glide-router

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Wire the verified Pass K zero-shot routing pipeline into Leko's voice path using unmodified stock `fastino/GLiDE-0.4B`, behind a plug-in `DecisionEngine` interface, with the deterministic router kept as a GPU-free fallback. Add in-RAM multi-turn context, a guided draft builder, selective verification with rotating styles, and a local JSONL decision log, without any fine-tuning or LoRA.

## Domains
Domains: data, web

## Acceptance criteria
- AC-001: With `LEKO_DECISION_ENGINE=deterministic`, voice routing produces the same replies and tool calls as main with zero model load, zero GPU allocation, and zero network calls.
  - evidence: tests/python/glide_router/test_engine.py "test_deterministic_engine_matches_main_without_model_load"
  - breaker: the default or headless path imports GLiDE or contacts Hugging Face, breaking CI and offline use.
- AC-002: `GlideDecisionEngine` loads stock `fastino/GLiDE-0.4B` from `LEKO_GLIDE_MODEL_DIR` or the local cache, uses no LoRA or tuned weights, and reports the resolved path in the decision log.
  - evidence: tests/python/glide_router/test_engine.py "test_stock_model_loaded_from_configured_dir_without_lora"
  - breaker: a tuned checkpoint is loaded, or a missing model silently triggers a network download.
- AC-003: A mock `DecisionEngine` can be injected at the routing entry point so a whole voice turn runs with zero GPU and zero network calls.
  - evidence: tests/python/glide_router/test_engine.py "test_mock_engine_runs_full_turn_without_gpu_or_network"
  - breaker: the router builds its own engine, forcing every automated test to need MPS.
- AC-004: A pivot cue with at least two non-filler words before it routes on the stripped payload only, and a standalone cancel exits immediately with no action.
  - evidence: tests/python/glide_router/test_pivot_and_scope.py "test_pivot_strip_and_standalone_cancel_exit"
  - breaker: pivot words leak into classification and flip the decision, or a cancel still acts.
- AC-005: A weak-moment pullback routes to `pivot_abort_immediate_exit` with zero action, zero verification, and zero temptation prompt, clears `pending_action` for that request so no stale confirmation lingers, and preserves `active_draft`; an explicit `cancel_draft` in `gate0_draft` still clears `active_draft`.
  - evidence: tests/python/glide_router/test_pivot_and_scope.py "test_weak_moment_pullback_aborts_and_clear_pending_action"
  - breaker: an aborted turn leaves a stale confirmation, executes a tool call, or wrongly discards the active draft.
- AC-006: The scope gate exits early only when `out_of_scope_or_gibberish` wins above probability 0.50; in-scope turns always continue to Tier 1.
  - evidence: tests/python/glide_router/test_pivot_and_scope.py "test_asymmetric_scope_gate_only_exits_on_confident_out_of_scope"
  - breaker: a vague in-scope request is ejected before Tier 1 ever runs.
- AC-007: The post split routes `unsupported_feature_request` to a calm can not do that yet reply with no retry, `emotional_venting_or_hyperbole` to `conversation_or_help` with no retry, and `gibberish_or_aborted` to exactly one second-pass STT retry on the in-RAM audio buffer before the "I didn't quite catch that" reply; tests inject a mock callback, while production defaults to `maybe_retry_with_parakeet` from PR #73 and falls back to the existing full-recording retry when Parakeet weights are missing.
  - evidence: tests/python/glide_router/test_post_split.py "test_three_way_split_retries_gibberish_once"
  - breaker: venting triggers a retry, gibberish loops the retry, sound-check phrases act, or missing Parakeet weights cause a hard failure.
- AC-008: The capability guard probes Tier 2C first and loops back to Tier 2A only when Tier 2C answers `none_of_these`, keeping `conversation_or_help` for a confident general capability question.
  - evidence: tests/python/glide_router/test_tier_guards.py "test_capability_guard_tier2c_first_then_tier2a"
  - breaker: a polite capability question becomes a change, or a pass request is pushed into conversation.
- AC-009: Tier 2 loops back when the top-two margin is under 0.20 or the first choice is `none_of_these`; dual `none_of_these` ejects the turn except when the scope gate is at least 0.90 and Tier 1 chose `conversation_or_help` at least 0.85.
  - evidence: tests/python/glide_router/test_tier_guards.py "test_loopback_margins_and_dual_none_preserves_conversation"
  - breaker: a confident acknowledgment is ejected, or a narrow-margin action runs without a second probe.
- AC-010: On a `change_state` turn with scope margin under 0.20, Tier 1 margin under 0.45, or Tier 2A margin under 0.15, the literal-command guard sends hyperbole and bargaining to `conversation_or_help`; confident commands add zero classifier calls.
  - evidence: tests/python/glide_router/test_tier_guards.py "test_borderline_guard_zero_cost_on_confident_commands"
  - breaker: an angry lock-myself-out utterance changes a rule, or a clear command pays an extra call.
- AC-011: `gate0_draft` uses the Confirm Guard, `gate0_recent` uses the Target-Action Guard, `stage_seal_choice` is used during seal prompts, and `stage_seal_method` uses Pre-Check plus Polarity Guard; `last_entities` is injected only when the downstream intent needs a target not already extracted from the current utterance.
  - evidence: tests/python/glide_router/test_multiturn.py "test_last_entities_injected_only_when_target_missing"
  - breaker: a stale target overwrites a fresh one, or a self-contained request inherits the previous target.
- AC-012: `TurnContext` holds `last_assistant_reply`, `last_entities`, `active_draft`, `pending_action`, and `last_verification_style` in RAM for 45 to 60 seconds after Maeve finishes speaking, then expires without writing to disk.
  - evidence: tests/python/glide_router/test_multiturn.py "test_turn_context_ttl_and_no_disk_write"
  - breaker: context leaks into a later session or a transcript is persisted outside the existing logs.
- AC-013: `DraftBuilder` pre-fills from `spoken_to_written.normalize_written_text` and the existing request-state extractor, asks only for missing required fields, asks for Sealed versus Unsealed when the Seal choice is omitted, and answers a canonical glossary question mid-draft without losing draft state.
  - evidence: tests/python/glide_router/test_multiturn.py "test_glossary_question_preserves_active_draft"
  - breaker: a mid-draft glossary answer resets the draft or re-asks a field already supplied.
- AC-014: Read-only lookups, glossary definitions, easy-to-undo UI settings, and complete unsealed commands execute immediately with no verification prompt.
  - evidence: tests/python/glide_router/test_verification_and_log.py "test_immediate_execution_for_low_risk_actions"
  - breaker: a lookup or an easy-to-undo setting triggers a confirmation question.
- AC-015: Verification runs only for low margin, vague or inferred requests, question-phrased `change_state`, and one-shot high-impact actions; it rotates Styles A, B, and C without repeating the last style and never runs after a weak-moment abort.
  - evidence: tests/python/glide_router/test_verification_and_log.py "test_verification_rotation_and_no_verify_after_abort"
  - breaker: the same style repeats, a safe action is blocked, or an aborted turn asks for confirmation.
- AC-016: Each live routing decision is appended as one JSON line to `decision_log.jsonl` in the app-support dir, with a test-overridable path, and records inputs, engine, probabilities, latency, and outcome; a crash mid-write leaves the previous file intact.
  - evidence: tests/python/glide_router/test_verification_and_log.py "test_jsonl_atomic_append_and_configurable_path"
  - breaker: a truncated line corrupts the log, or a test writes into the production app-support dir.
- AC-017: Protected paths stay byte-identical to main, `voice/session/runtime.py` stays at or below 349 lines, no new or touched file exceeds 349 lines, no touched directory has more than 8 immediate source entries, no new file contains an em dash, `shadow_mode` stays false, and `nsfw` stays non-overridable.
  - evidence: tests/python/glide_router/test_guardrails_and_parity.py "test_protected_paths_limits_and_policy_flags"
  - breaker: a daemon or normalization file changes, runtime.py grows, a directory exceeds its cap, or a policy flag is loosened.
- AC-018: A frozen replay test reproduces the Pass K results on the unchanged fixtures, namely 36 of 36 Tier 1, 178 of 180 overall eval, zero of 20 Tier 1 false positives, one of 72 total false positives, zero of 64 dangerous stress actions, 12 of 12 reversals, and 4 of 4 immediate weak-moment aborts, with a configured mock engine.
  - evidence: tests/python/glide_router/test_guardrails_and_parity.py "test_pass_k_frozen_predictions_reproduced"
  - breaker: a ported threshold or prompt drifts and a previously passing gate regresses.

## Checklist coverage
- DATA-1: decision log writes are one atomic append per line -> criterion:AC-016
- DATA-2: missing, empty, or corrupt decision logs are reported and never overwritten -> criterion:AC-016
- DATA-3: older decision log lines remain loadable -> out-of-scope: no earlier decision log format exists and unknown fields are ignored on read
- WEB-1: model resolution has a timeout and a plain spoken fallback when offline -> criterion:AC-002
- WEB-2: transcript and entity inputs are validated before use or logging -> criterion:AC-011
- WEB-3: a repeated confirmation or refresh cannot execute the action twice -> criterion:AC-015

## Edge cases
- Empty payload after pivot stripping -> criterion:AC-004
- Configured model directory is missing or holds corrupt weights -> criterion:AC-002
- STT retry callback fails or returns a second garbled transcript -> criterion:AC-007
- Microphone test phrase "hello test one two" -> criterion:AC-007
- Canonical glossary question asked in the middle of a draft -> criterion:AC-013
- Two spoken confirmations arrive for the same draft -> criterion:AC-015
- No MPS device is available -> out-of-scope: the CPU path runs the deterministic fallback and the latency profile is MPS only

## Out of scope
- No fine-tuning, LoRA, distillation, or weight change to GLiDE.
- No new screens, buttons, or desktop UI work.
- No new user-facing CLI command; configuration is by environment variable only.
- No change to protected paths, LaunchAgents, the live enforcer project, or port 8765.
- No rewrite of the existing deterministic router; it stays as the fallback.
- No storage of raw audio on disk.

## Decisions
- Base the feature branch on origin/main so PR #73 is present | the checkout was one commit behind at bf90847 | REVERSIBLE
- Keep the deterministic router as the default and select GLiDE only with an env var | headless tests and CI must stay GPU and network free | REVERSIBLE
- Load the stock model from LEKO_GLIDE_MODEL_DIR with local cache fallback and no downloads in tests | offline and missing models use the deterministic fallback | REVERSIBLE
- Port Pass K prompts and thresholds verbatim with no brand names | the verified gates depend on exact wording and numbers | REVERSIBLE
- Reuse spoken_to_written and request_state extraction instead of a new parser | both already exist and are covered by tests | REVERSIBLE
- Inject the STT retry callback and default production to PR #73 maybe_retry_with_parakeet | unit tests need no GPU or network and missing weights must degrade gracefully | REVERSIBLE
- Log utterance, engine, probabilities, latency, and outcome in a private app-support JSONL with no raw audio | real edge cases need review and transcripts stay in existing private logs | REVERSIBLE
- Run unittest discovery with the talk-venv python plus tools/contract-runtime/check_structure.py | system Python lacks project deps and the structure check enforces the size caps | REVERSIBLE
- Put new code in one new subfolder per touched area | check_structure.py counts files only and caps each directory at 8 | REVERSIBLE
