# Refactor scan report

- project: leko-enforcer
- scope: whole project
- date: 2026-12-28
- read: 984 code files, 129869 lines, in 1.0 s
- left out (generated, vendored or too big to read): .agent/ (1 folder), .claude/ (1 folder), target/ (2 folders)
- excluded by .agent/refactor/exclusions.json: 13 entries, 77 files, 0 findings
- findings: 79

## Counts

| kind | found | sure | likely | check | left |
|---|---|---|---|---|---|
| Circular imports | 0 | 0 | 0 | 0 | 0 |
| Duplicate | 58 | 4 | 8 | 46 | 0 |
| Long function | 18 | 3 | 0 | 15 | 0 |
| Too big | 0 | 0 | 0 | 0 | 0 |
| Unused | 1 | 1 | 0 | 0 | 0 |
| Broken references | 0 | 0 | 0 | 0 | 0 |
| Commented-out code | 0 | 0 | 0 | 0 | 0 |
| Comment habits | 0 | 0 | 0 | 0 | 0 |
| Colors and sizes outside the tokens | 0 | 0 | 0 | 0 | 0 |
| Inline style and script in HTML | 2 | 2 | 0 | 0 | 0 |
| Stylesheet and component layout | 0 | 0 | 0 | 0 | 0 |
| Markup in JS strings | 0 | 0 | 0 | 0 | 0 |

## Top 10 to read first

- DUP-028 | ui/src/native/inline_rules/rule_targets/mod.rs:42 | sure | 10 identical lines also at voice_rs/src/dialog/candidates/site_list.rs:38; move them into one shared function in a well-named file | key: dup|ui/src/native/inline_rules/rule_targets/mod.rs|2483f1d7
- DUP-031 | voice_rs/src/conversation/footer/stale_pick.rs:42 | sure | 8 identical lines also at voice_rs/src/conversation/footer/turn.rs:72; move them into one shared function in a well-named file | key: dup|voice_rs/src/conversation/footer/stale_pick.rs|1a3f7f06
- DUP-033 | voice_rs/src/replies.rs:49 | sure | 8 identical lines also at voice_rs/src/replies.rs:77; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|160c677f
- DUP-035 | voice_rs/src/replies.rs:95 | sure | 8 identical lines also at voice_rs/src/replies.rs:128; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|c13e9ead
- FUN-018 | tools/glide-export/pack_weights.py:78 | sure | pack_weights is 101 lines, over 50; split it into named steps | key: fn|tools/glide-export/pack_weights.py|pack_weights
- FUN-016 | tools/glide-export/compare_variants.py:94 | sure | score_onnx_variant is 73 lines, over 50; split it into named steps | key: fn|tools/glide-export/compare_variants.py|score_onnx_variant
- FUN-017 | tools/glide-export/export_glide.py:259 | sure | run_export is 54 lines, over 50; split it into named steps | key: fn|tools/glide-export/export_glide.py|run_export
- UNU-001 | tests/ui/native/input/pill-native-input.test.mjs:4 | sure | "readFileSync" is imported from "node:fs" but never used in this file; delete the import | key: import|tests/ui/native/input/pill-native-input.test.mjs|readFileSync
- INL-001 | docs/mockups/countdown-circle.html | sure | 1 inline <script> block(s) with a body; JS in an HTML file cannot be checked or reused. Move it to a module file and load it with <script type="module" src="..."></script>. | key: webInlineScript|docs/mockups/countdown-circle.html
- INL-002 | docs/mockups/countdown-circle.html | sure | 1 inline <style> block(s) with CSS rules or @import; CSS in an HTML file splits the styling across two places. Move the rules to a stylesheet and load it with <link rel="stylesheet" href="...">. | key: webInlineStyle|docs/mockups/countdown-circle.html

## Not checked

- .rs (905 files): long functions, unused code and circular imports not checked
- .html (2 files): long functions, unused code and circular imports not checked
- .sh (2 files): long functions, unused code and circular imports not checked
- .css (1 file): long functions, unused code and circular imports not checked
- a name used through a string, a plugin or generated code can look unused; a copy that was rewritten is invisible

## Excluded

- src/blocker-extension (every rule) - protected path in CLAUDE.md: the browser extension is never edited; 17 files left out
- src/page-regions/regions.mjs (every rule) - protected path in CLAUDE.md: the page regions file is never edited; 1 file left out
- glide/src/msi (every rule) - protected path in CLAUDE.md: the MSI kernels are never edited; 49 files left out
- glide/src/msi/tests/q8_gates/self_contained.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- glide/src/prompt.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- glide/src/types.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- glide/src/tokenizer.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- glide/src/model_store.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- glide/src/pass_k/prompts.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- glide/src/pass_k/stages.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- glide/src/bin/glide_cpu_bench/manifest.rs (every rule) - protected GLiDE model file in CLAUDE.md; 1 file left out
- ui/Cargo.toml (every rule) - protected path in CLAUDE.md: the pill's package file is never edited; 1 file left out
- daemon/src/page_facts.rs (every rule) - protected path in CLAUDE.md: the page facts file is never edited; 1 file left out

## External tools

- not found on PATH, so not used: eslint, ruff, vulture, madge, jscpd, knip, depcruise

## Findings

### Duplicate (58)

- DUP-001 | cli/src/daily_driver/launch_agents.rs:100 | likely | 6 identical lines also at cli/src/daily_driver/launch_agents.rs:131; move them into one shared function in a well-named file | key: dup|cli/src/daily_driver/launch_agents.rs|0c092d6a
- DUP-002 | cli/src/services/addon.rs:146 | check | 11 identical lines also at core/tests/native_verifier.rs:87; move them into one shared function in a well-named file | key: dup|cli/src/services/addon.rs|a835bd05
- DUP-003 | cli/tests/arguments.rs:104 | check | 6 identical lines also at cli/tests/status_evaluate.rs:70; move them into one shared function in a well-named file | key: dup|cli/tests/arguments.rs|a162ed13
- DUP-004 | cli/tests/guardrails.rs:81 | check | 6 identical lines also at core/tests/native_shape.rs:77; move them into one shared function in a well-named file | key: dup|cli/tests/guardrails.rs|9e84edd7
- DUP-005 | cli/tests/guardrails.rs:86 | check | 6 identical lines also at voice_rs/tests/quick_add_tab/main.rs:242; move them into one shared function in a well-named file | key: dup|cli/tests/guardrails.rs|de8f29f3
- DUP-006 | cli/tests/rule_edit.rs:19 | check | 8 identical lines also at cli/tests/store_atomic.rs:14; move them into one shared function in a well-named file | key: dup|cli/tests/rule_edit.rs|0db10aa2
- DUP-007 | cli/tests/store_atomic.rs:19 | check | 6 identical lines also at daemon/tests/wave2/live_rules.rs:29; move them into one shared function in a well-named file | key: dup|cli/tests/store_atomic.rs|75e38ca2
- DUP-008 | core/src/domain/enforcement_bridge/mod.rs:33 | likely | 6 identical lines also at core/src/domain/enforcement_bridge/mod.rs:69; move them into one shared function in a well-named file | key: dup|core/src/domain/enforcement_bridge/mod.rs|dfbdf33f
- DUP-009 | core/tests/limit_sharing.rs:20 | check | 8 identical lines also at daemon/tests/limit_sharing.rs:24; move them into one shared function in a well-named file | key: dup|core/tests/limit_sharing.rs|0c2fbec8
- DUP-010 | core/tests/limit_sharing.rs:22 | check | 6 identical lines also at daemon/tests/time_left.rs:24; move them into one shared function in a well-named file | key: dup|core/tests/limit_sharing.rs|be4f549b
- DUP-011 | core/tests/native_seals.rs:13 | check | 11 identical lines also at core/tests/native_store.rs:10 and 2 more places; move them into one shared function in a well-named file | key: dup|core/tests/native_seals.rs|1bae3111
- DUP-012 | core/tests/native_store.rs:15 | check | 6 identical lines also at core/tests/v1_rules_migration.rs:14; move them into one shared function in a well-named file | key: dup|core/tests/native_store.rs|2377b904
- DUP-013 | core/tests/policy_pack_catalog.rs:9 | check | 9 identical lines also at daemon/tests/policy_and_speech.rs:65; move them into one shared function in a well-named file | key: dup|core/tests/policy_pack_catalog.rs|c0526b95
- DUP-014 | daemon/tests/guardrails.rs:5 | check | 28 identical lines also at voice_rs/tests/guardrails.rs:5; move them into one shared function in a well-named file | key: dup|daemon/tests/guardrails.rs|7b2883a8
- DUP-015 | daemon/tests/guardrails.rs:16 | check | 11 identical lines also at glide/tests/guardrails.rs:11; move them into one shared function in a well-named file | key: dup|daemon/tests/guardrails.rs|d64c5cb2
- DUP-016 | daemon/tests/guardrails.rs:53 | check | 16 identical lines also at voice_rs/tests/guardrails.rs:49; move them into one shared function in a well-named file | key: dup|daemon/tests/guardrails.rs|7c0d827b
- DUP-017 | daemon/tests/worker_lifecycle.rs:215 | check | 8 identical lines also at voice_rs/tests/worker_prespawn.rs:113; move them into one shared function in a well-named file | key: dup|daemon/tests/worker_lifecycle.rs|10791c15
- DUP-018 | glide/src/bin/glide_cpu_bench/bench.rs:19 | check | 10 identical lines also at glide/tests/benchmark_smoke.rs:28 and 1 more place; move them into one shared function in a well-named file | key: dup|glide/src/bin/glide_cpu_bench/bench.rs|5e51edd4
- DUP-019 | glide/src/bin/glide_cpu_bench/bench.rs:34 | check | 8 identical lines also at glide/tests/benchmark_smoke.rs:39; move them into one shared function in a well-named file | key: dup|glide/src/bin/glide_cpu_bench/bench.rs|55b71b09
- DUP-020 | glide/src/bin/glide_cpu_bench/bench.rs:35 | check | 7 identical lines also at glide/tests/metal_parity.rs:39; move them into one shared function in a well-named file | key: dup|glide/src/bin/glide_cpu_bench/bench.rs|7e8a81ec
- DUP-021 | glide/tests/guardrails.rs:42 | check | 6 identical lines also at voice_rs/tests/guardrails.rs:47; move them into one shared function in a well-named file | key: dup|glide/tests/guardrails.rs|20b17e74
- DUP-022 | platform/macos/src/applications.rs:152 | likely | 6 identical lines also at platform/macos/src/applications.rs:175; move them into one shared function in a well-named file | key: dup|platform/macos/src/applications.rs|85c5e3c8
- DUP-023 | tests/ui/native/cards/pill-native-add-form.test.mjs:14 | check | 7 identical lines also at tests/ui/native/model_pages/pill-native-browse-search.test.mjs:11; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-add-form.test.mjs|130e5720
- DUP-024 | tests/ui/native/cards/pill-native-add-form.test.mjs:32 | check | 7 identical lines also at tests/ui/native/cards/pill-native-browse-scroll.test.mjs:31 and 1 more place; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-add-form.test.mjs|6bc07811
- DUP-025 | tests/ui/native/cards/pill-native-browse-scroll.test.mjs:21 | check | 14 identical lines also at tests/ui/native/model_pages/pill-native-browse-search.test.mjs:20; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-browse-scroll.test.mjs|9cda7a72
- DUP-026 | tests/ui/native/cards/pill-native-footer.test.mjs:45 | check | 9 identical lines also at tests/ui/native/pill-probe.mjs:164; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-footer.test.mjs|b175e07c
- DUP-027 | tools/glide-export/compare_variants.py:26 | likely | 6 identical lines also at tools/glide-export/compare_variants.py:36; move them into one shared function in a well-named file | key: dup|tools/glide-export/compare_variants.py|8930bf51
- DUP-028 | ui/src/native/inline_rules/rule_targets/mod.rs:42 | sure | 10 identical lines also at voice_rs/src/dialog/candidates/site_list.rs:38; move them into one shared function in a well-named file | key: dup|ui/src/native/inline_rules/rule_targets/mod.rs|2483f1d7
- DUP-029 | ui/src/native/inline_rules/rule_targets/mod.rs:60 | likely | 6 identical lines also at voice_rs/src/dialog/candidates/site_list.rs:57; move them into one shared function in a well-named file | key: dup|ui/src/native/inline_rules/rule_targets/mod.rs|04fd4cfe
- DUP-030 | ui/src/native/rest_pill/pill_draw.rs:138 | likely | 6 identical lines also at ui/src/native/rest_pill/pill_press_tests.rs:24; move them into one shared function in a well-named file | key: dup|ui/src/native/rest_pill/pill_draw.rs|17d460b0
- DUP-031 | voice_rs/src/conversation/footer/stale_pick.rs:42 | sure | 8 identical lines also at voice_rs/src/conversation/footer/turn.rs:72; move them into one shared function in a well-named file | key: dup|voice_rs/src/conversation/footer/stale_pick.rs|1a3f7f06
- DUP-032 | voice_rs/src/replies.rs:30 | likely | 6 identical lines also at voice_rs/src/replies.rs:48 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|36ada659
- DUP-033 | voice_rs/src/replies.rs:49 | sure | 8 identical lines also at voice_rs/src/replies.rs:77; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|160c677f
- DUP-034 | voice_rs/src/replies.rs:81 | likely | 6 identical lines also at voice_rs/src/replies.rs:98; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|7302a8dc
- DUP-035 | voice_rs/src/replies.rs:95 | sure | 8 identical lines also at voice_rs/src/replies.rs:128; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|c13e9ead
- DUP-036 | voice_rs/tests/added_models/main.rs:7 | check | 9 identical lines also at voice_rs/tests/form_questions/main.rs:6 and 3 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/added_models/main.rs|3967b848
- DUP-037 | voice_rs/tests/dialogue_spec/scripted_thread.rs:52 | check | 40 identical lines also at voice_rs/tests/rule_cards/main.rs:52 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|723fb641
- DUP-038 | voice_rs/tests/dialogue_spec/scripted_thread.rs:65 | check | 21 identical lines also at voice_rs/tests/rule_cards/main.rs:65; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|565a8180
- DUP-039 | voice_rs/tests/dialogue_spec/scripted_thread.rs:71 | check | 23 identical lines also at voice_rs/tests/multi_turn/scripted_router.rs:31 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|ad5ea18f
- DUP-040 | voice_rs/tests/dialogue_spec/scripted_thread.rs:98 | check | 7 identical lines also at voice_rs/tests/rule_cards/main.rs:98 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|625a5956
- DUP-041 | voice_rs/tests/dialogue_spec/scripted_thread.rs:128 | check | 20 identical lines also at voice_rs/tests/rule_cards/main.rs:110 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|834b98ee
- DUP-042 | voice_rs/tests/dialogue_spec/scripted_thread.rs:134 | check | 8 identical lines also at voice_rs/tests/term_help/main.rs:92; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|5769eb48
- DUP-043 | voice_rs/tests/dialogue_spec/scripted_thread.rs:178 | check | 6 identical lines also at voice_rs/tests/usage_answers/fixtures.rs:89; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|c01fc8c6
- DUP-044 | voice_rs/tests/flywheel/main.rs:5 | check | 6 identical lines also at voice_rs/tests/local_model_pick/main.rs:7 and 3 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/flywheel/main.rs|4735a478
- DUP-045 | voice_rs/tests/live_teacher/timeout_tests.rs:55 | check | 6 identical lines also at voice_rs/tests/model_choice/model_turn_tests.rs:209; move them into one shared function in a well-named file | key: dup|voice_rs/tests/live_teacher/timeout_tests.rs|8b434c11
- DUP-046 | voice_rs/tests/local_model_pick/lab.rs:25 | check | 8 identical lines also at voice_rs/tests/model_fetch_run/stand_in.rs:115; move them into one shared function in a well-named file | key: dup|voice_rs/tests/local_model_pick/lab.rs|f23d0bd8
- DUP-047 | voice_rs/tests/local_model_pick/lab.rs:26 | check | 10 identical lines also at voice_rs/tests/model_list/main.rs:27; move them into one shared function in a well-named file | key: dup|voice_rs/tests/local_model_pick/lab.rs|a8400b1f
- DUP-048 | voice_rs/tests/multi_turn/scripted_router.rs:60 | check | 7 identical lines also at voice_rs/tests/rule_cards/main.rs:100 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/multi_turn/scripted_router.rs|0b292708
- DUP-049 | voice_rs/tests/rule_cards/main.rs:41 | check | 15 identical lines also at voice_rs/tests/usage_answers/fixtures.rs:28 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|d729dc32
- DUP-050 | voice_rs/tests/rule_cards/main.rs:62 | check | 6 identical lines also at voice_rs/tests/term_help/main.rs:59; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|064ecba4
- DUP-051 | voice_rs/tests/rule_cards/main.rs:88 | check | 63 identical lines also at voice_rs/tests/v1_guided_editing/main.rs:84; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|3a08ce7b
- DUP-052 | voice_rs/tests/rule_cards/main.rs:103 | check | 53 identical lines also at voice_rs/tests/setup_dialogue/main.rs:117 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|f18e5921
- DUP-053 | voice_rs/tests/rule_cards/main.rs:128 | check | 35 identical lines also at voice_rs/tests/v1_guided_editing/main.rs:125; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|fc8be572
- DUP-054 | voice_rs/tests/rule_cards/main.rs:137 | check | 13 identical lines also at voice_rs/tests/setup_dialogue/main.rs:163; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|705d6227
- DUP-055 | voice_rs/tests/rule_cards/main.rs:214 | check | 25 identical lines also at voice_rs/tests/setup_dialogue/main.rs:202 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|b5330890
- DUP-056 | voice_rs/tests/setup_dialogue/main.rs:45 | check | 7 identical lines also at voice_rs/tests/term_help/main.rs:37; move them into one shared function in a well-named file | key: dup|voice_rs/tests/setup_dialogue/main.rs|69c3199a
- DUP-057 | voice_rs/tests/setup_dialogue/main.rs:267 | check | 8 identical lines also at voice_rs/tests/term_help/main.rs:198; move them into one shared function in a well-named file | key: dup|voice_rs/tests/setup_dialogue/main.rs|39dbf3d1
- DUP-058 | voice_rs/tests/turn_cancellation/main.rs:65 | check | 10 identical lines also at voice_rs/tests/turn_cancellation/main.rs:89; move them into one shared function in a well-named file | key: dup|voice_rs/tests/turn_cancellation/main.rs|e21f498d

### Long function (18)

- FUN-001 | tests/python/cli/test_addon_runner.py:19 | check | test_guardrails_and_addon_cli_end_to_end_hold is 53 lines, over 50; split it into named steps | key: fn|tests/python/cli/test_addon_runner.py|test_guardrails_and_addon_cli_end_to_end_hold
- FUN-002 | tests/ui/native/cards/pill-native-card.test.mjs:9 | check | (arrow function) is 63 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-card.test.mjs|(arrow function)
- FUN-003 | tests/ui/native/cards/pill-native-corner-menu.test.mjs:55 | check | (arrow function) is 63 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-corner-menu.test.mjs|(arrow function)
- FUN-004 | tests/ui/native/cards/pill-native-corner-menu.test.mjs:56 | check | (arrow function) is 57 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-corner-menu.test.mjs|(arrow function)#2
- FUN-005 | tests/ui/native/cards/pill-native-footer.test.mjs:108 | check | (arrow function) is 65 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-footer.test.mjs|(arrow function)
- FUN-006 | tests/ui/native/cards/pill-native-footer.test.mjs:112 | check | (arrow function) is 60 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-footer.test.mjs|(arrow function)#2
- FUN-007 | tests/ui/native/cards/pill-native-term-hints.test.mjs:43 | check | (arrow function) is 58 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-term-hints.test.mjs|(arrow function)
- FUN-008 | tests/ui/native/cards/pill-native-term-hints.test.mjs:44 | check | (arrow function) is 56 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-term-hints.test.mjs|(arrow function)#2
- FUN-009 | tests/ui/native/flow/pill-native-bridge.test.mjs:10 | check | (arrow function) is 62 lines, over 50; split it into named steps | key: fn|tests/ui/native/flow/pill-native-bridge.test.mjs|(arrow function)
- FUN-010 | tests/ui/native/input/pill-native-anchor.test.mjs:73 | check | (arrow function) is 56 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-anchor.test.mjs|(arrow function)
- FUN-011 | tests/ui/native/input/pill-native-anchor.test.mjs:74 | check | (arrow function) is 54 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-anchor.test.mjs|(arrow function)#2
- FUN-012 | tests/ui/native/input/pill-native-hold-rule.test.mjs:110 | check | (arrow function) is 77 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-hold-rule.test.mjs|(arrow function)
- FUN-013 | tests/ui/native/input/pill-native-hold-rule.test.mjs:188 | check | (arrow function) is 77 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-hold-rule.test.mjs|(arrow function)#2
- FUN-014 | tests/ui/native/rule-cards.test.mjs:25 | check | (arrow function) is 66 lines, over 50; split it into named steps | key: fn|tests/ui/native/rule-cards.test.mjs|(arrow function)
- FUN-015 | tests/ui/native/rule-cards.test.mjs:26 | check | (arrow function) is 64 lines, over 50; split it into named steps | key: fn|tests/ui/native/rule-cards.test.mjs|(arrow function)#2
- FUN-016 | tools/glide-export/compare_variants.py:94 | sure | score_onnx_variant is 73 lines, over 50; split it into named steps | key: fn|tools/glide-export/compare_variants.py|score_onnx_variant
- FUN-017 | tools/glide-export/export_glide.py:259 | sure | run_export is 54 lines, over 50; split it into named steps | key: fn|tools/glide-export/export_glide.py|run_export
- FUN-018 | tools/glide-export/pack_weights.py:78 | sure | pack_weights is 101 lines, over 50; split it into named steps | key: fn|tools/glide-export/pack_weights.py|pack_weights

### Unused (1)

- UNU-001 | tests/ui/native/input/pill-native-input.test.mjs:4 | sure | "readFileSync" is imported from "node:fs" but never used in this file; delete the import | key: import|tests/ui/native/input/pill-native-input.test.mjs|readFileSync

### Inline style and script in HTML (2)

- INL-001 | docs/mockups/countdown-circle.html | sure | 1 inline <script> block(s) with a body; JS in an HTML file cannot be checked or reused. Move it to a module file and load it with <script type="module" src="..."></script>. | key: webInlineScript|docs/mockups/countdown-circle.html
- INL-002 | docs/mockups/countdown-circle.html | sure | 1 inline <style> block(s) with CSS rules or @import; CSS in an HTML file splits the styling across two places. Move the rules to a stylesheet and load it with <link rel="stylesheet" href="...">. | key: webInlineStyle|docs/mockups/countdown-circle.html
