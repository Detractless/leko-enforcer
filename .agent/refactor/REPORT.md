# Refactor scan report

- project: /Users/calibro/Projects/leko-enforcer
- scope: whole project
- date: 2026-11-18
- read: 342 code files, 32267 lines, in 0.2 s
- left out (generated, vendored or too big to read): .agent/ (1 folder), .claude/ (1 folder), .git/ (1 folder), target/ (1 folder), __pycache__/ (10 folders)
- excluded: none (no .agent/refactor/exclusions.json)
- findings: 21

## Counts

| kind | found | sure | likely | check | left |
|---|---|---|---|---|---|
| Circular imports | 0 | 0 | 0 | 0 | 0 |
| Duplicate | 3 | 1 | 1 | 1 | 0 |
| Long function | 7 | 5 | 0 | 2 | 0 |
| Too big | 1 | 1 | 0 | 0 | 0 |
| Unused | 10 | 0 | 8 | 2 | 0 |
| Broken references | 0 | 0 | 0 | 0 | 0 |
| Commented-out code | 0 | 0 | 0 | 0 | 0 |
| Comment habits | 0 | 0 | 0 | 0 | 0 |
| Colors and sizes outside the tokens | 0 | 0 | 0 | 0 | 0 |
| Inline style and script in HTML | 0 | 0 | 0 | 0 | 0 |
| Stylesheet and component layout | 0 | 0 | 0 | 0 | 0 |
| Markup in JS strings | 0 | 0 | 0 | 0 | 0 |

## Top 10 to read first

- DUP-002 | voice/assistant.py:306 | sure | 9 identical lines also at voice/assistant.py:326; move them into one shared function in a well-named file | key: dup|voice/assistant.py|a3256e4e
- FUN-005 | voice/intent_validation.py:253 | sure | tool_to_cli_args is 68 lines, over 50; split it into named steps | key: fn|voice/intent_validation.py|tool_to_cli_args
- FUN-003 | voice/assistant.py:187 | sure | speak is 62 lines, over 50; split it into named steps | key: fn|voice/assistant.py|speak
- FUN-006 | voice/request_state/flow.py:122 | sure | advance_request is 57 lines, over 50; split it into named steps | key: fn|voice/request_state/flow.py|advance_request
- FUN-004 | voice/audio_io/capture_gate.py:292 | sure | _control is 52 lines, over 50; split it into named steps | key: fn|voice/audio_io/capture_gate.py|_control
- FUN-007 | voice/session/runtime.py:128 | sure | on_handsfree_speech is 51 lines, over 50; split it into named steps | key: fn|voice/session/runtime.py|on_handsfree_speech
- BIG-001 | voice/ | sure | 9 code files directly in voice/ (max 8); group related files into feature subfolders | key: folder|voice
- DUP-003 | voice/llm_request.py:48 | likely | 6 identical lines also at voice/llm_request.py:73; move them into one shared function in a well-named file | key: dup|voice/llm_request.py|4c1dda88
- UNU-010 | voice/session/session_log.py:1 | likely | nothing imports or names this file and it is not an entry point; delete it after checking | key: file|voice/session/session_log.py
- UNU-002 | voice/audio_io/rnnoise_vad.py:1 | likely | nothing imports or names this file and it is not an entry point; delete it after checking | key: file|voice/audio_io/rnnoise_vad.py

## Not checked

- .rs (257 files): long functions, unused code and circular imports not checked
- .css (2 files): long functions, unused code and circular imports not checked
- .html (1 file): long functions, unused code and circular imports not checked
- a name used through a string, a plugin or generated code can look unused; a copy that was rewritten is invisible

## Excluded

- .agent/refactor/exclusions.json does not exist, so every scanned file is in the findings below.

## External tools

- not found on PATH, so not used: eslint, ruff, vulture, madge, jscpd, knip, depcruise

## Findings

### Duplicate (3)

- DUP-001 | cli/tests/settings_store.rs:58 | check | 9 identical lines also at cli/tests/settings_store.rs:90; move them into one shared function in a well-named file | key: dup|cli/tests/settings_store.rs|e54f019f
- DUP-002 | voice/assistant.py:306 | sure | 9 identical lines also at voice/assistant.py:326; move them into one shared function in a well-named file | key: dup|voice/assistant.py|a3256e4e
- DUP-003 | voice/llm_request.py:48 | likely | 6 identical lines also at voice/llm_request.py:73; move them into one shared function in a well-named file | key: dup|voice/llm_request.py|4c1dda88

### Long function (7)

- FUN-001 | tests/bench_llm.py:62 | check | evaluate is 79 lines, over 50; split it into named steps | key: fn|tests/bench_llm.py|evaluate
- FUN-002 | tests/test_runtime_busy.py:24 | check | run_runtime is 51 lines, over 50; split it into named steps | key: fn|tests/test_runtime_busy.py|run_runtime
- FUN-003 | voice/assistant.py:187 | sure | speak is 62 lines, over 50; split it into named steps | key: fn|voice/assistant.py|speak
- FUN-004 | voice/audio_io/capture_gate.py:292 | sure | _control is 52 lines, over 50; split it into named steps | key: fn|voice/audio_io/capture_gate.py|_control
- FUN-005 | voice/intent_validation.py:253 | sure | tool_to_cli_args is 68 lines, over 50; split it into named steps | key: fn|voice/intent_validation.py|tool_to_cli_args
- FUN-006 | voice/request_state/flow.py:122 | sure | advance_request is 57 lines, over 50; split it into named steps | key: fn|voice/request_state/flow.py|advance_request
- FUN-007 | voice/session/runtime.py:128 | sure | on_handsfree_speech is 51 lines, over 50; split it into named steps | key: fn|voice/session/runtime.py|on_handsfree_speech

### Too big (1)

- BIG-001 | voice/ | sure | 9 code files directly in voice/ (max 8); group related files into feature subfolders | key: folder|voice

### Unused (10)

- UNU-001 | voice/audio_io/diagnose_echo.py:1 | check | nothing imports or names this file and it is not an entry point (it looks like a script someone runs by hand); delete it after checking | key: file|voice/audio_io/diagnose_echo.py
- UNU-002 | voice/audio_io/rnnoise_vad.py:1 | likely | nothing imports or names this file and it is not an entry point; delete it after checking | key: file|voice/audio_io/rnnoise_vad.py
- UNU-003 | voice/audio_io/ten_vad.py:1 | likely | nothing imports or names this file and it is not an entry point; delete it after checking | key: file|voice/audio_io/ten_vad.py
- UNU-004 | voice/audio_io/webrtc_vad.py:1 | likely | nothing imports or names this file and it is not an entry point; delete it after checking | key: file|voice/audio_io/webrtc_vad.py
- UNU-005 | voice/llm_router.py:18 | likely | "tool_to_cli_args" is imported from ".intent_validation" but never used in this file; delete the import | key: import|voice/llm_router.py|tool_to_cli_args
- UNU-006 | voice/llm_router.py:22 | likely | "tool_to_cli_args" is imported from "intent_validation" but never used in this file; delete the import | key: import|voice/llm_router.py|tool_to_cli_args#2
- UNU-007 | voice/llm_router.py:220 | likely | "_read_completion" is never used anywhere in the project; delete it | key: symbol|voice/llm_router.py|_read_completion
- UNU-008 | voice/review_pronunciation.py:1 | check | nothing imports or names this file and it is not an entry point (it looks like a script someone runs by hand); delete it after checking | key: file|voice/review_pronunciation.py
- UNU-009 | voice/session/query_flow.py:5 | likely | "Any" is imported from "typing" but never used in this file; delete the import | key: import|voice/session/query_flow.py|Any
- UNU-010 | voice/session/session_log.py:1 | likely | nothing imports or names this file and it is not an entry point; delete it after checking | key: file|voice/session/session_log.py
