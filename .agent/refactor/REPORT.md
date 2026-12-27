# Refactor scan report

- project: /Users/calibro/.t3/scratch/2026-12-18-how-do-i-use-this-e691c99d/track-a-worktree
- scope: whole project
- date: 2026-12-27
- read: 1061 code files, 144975 lines, in 1.1 s
- left out (generated, vendored or too big to read): .agent/ (1 folder), .claude/ (1 folder), target/ (2 folders)
- excluded: none (no .agent/refactor/exclusions.json)
- findings: 195

## Counts

| kind | found | sure | likely | check | left |
|---|---|---|---|---|---|
| Circular imports | 0 | 0 | 0 | 0 | 0 |
| Duplicate | 125 | 13 | 18 | 94 | 0 |
| Long function | 29 | 9 | 0 | 20 | 0 |
| Too big | 0 | 0 | 0 | 0 | 0 |
| Unused | 6 | 1 | 5 | 0 | 0 |
| Broken references | 1 | 1 | 0 | 0 | 0 |
| Commented-out code | 0 | 0 | 0 | 0 | 0 |
| Comment habits | 30 | 0 | 30 | 0 | 0 |
| Colors and sizes outside the tokens | 2 | 1 | 1 | 0 | 0 |
| Inline style and script in HTML | 2 | 2 | 0 | 0 | 0 |
| Stylesheet and component layout | 0 | 0 | 0 | 0 | 0 |
| Markup in JS strings | 0 | 0 | 0 | 0 | 0 |

## Top 10 to read first

- DUP-032 | daemon/src/workers.rs:13 | sure | 24 identical lines also at voice_rs/src/ui_bridge.rs:14; move them into one shared function in a well-named file | key: dup|daemon/src/workers.rs|a644c307
- DUP-006 | cli/src/services/usage_clock/daemon_site.rs:24 | sure | 17 identical lines also at voice_rs/src/dialog/quick_add/active_site.rs:32; move them into one shared function in a well-named file | key: dup|cli/src/services/usage_clock/daemon_site.rs|2bb4460c
- DUP-050 | glide/src/msi/layers.rs:10 | sure | 15 identical lines also at glide/src/msi/q8_cpu/wi_gptq/solver.rs:14; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|1f2365c4
- DUP-072 | ui/src/native/thread/reply_thumbs/reply_notes.rs:296 | sure | 12 identical lines also at ui/src/native/thread/reply_thumbs/thumb_row.rs:333; move them into one shared function in a well-named file | key: dup|ui/src/native/thread/reply_thumbs/reply_notes.rs|b7dada57
- DUP-028 | daemon/src/model_ask/model_hub/look_word.rs:40 | sure | 11 identical lines also at daemon/src/model_ask/model_search/hub_fetch.rs:44; move them into one shared function in a well-named file | key: dup|daemon/src/model_ask/model_hub/look_word.rs|928b99a1
- DUP-033 | daemon/src/workers.rs:53 | sure | 11 identical lines also at voice_rs/src/workers.rs:16; move them into one shared function in a well-named file | key: dup|daemon/src/workers.rs|f13b7f6f
- DUP-065 | ui/src/native/inline_rules/rule_targets/mod.rs:42 | sure | 10 identical lines also at voice_rs/src/dialog/candidates/site_list.rs:38; move them into one shared function in a well-named file | key: dup|ui/src/native/inline_rules/rule_targets/mod.rs|2483f1d7
- DUP-005 | cli/src/services/output/output_human.rs:65 | sure | 9 identical lines also at core/src/models/seal.rs:63; move them into one shared function in a well-named file | key: dup|cli/src/services/output/output_human.rs|a915e926
- DUP-051 | glide/src/msi/layers.rs:31 | sure | 9 identical lines also at glide/src/msi/layers.rs:52; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|4476ac8f
- DUP-071 | ui/src/native/settings_pages/model_rows.rs:109 | sure | 8 identical lines also at ui/src/native/settings_pages/one_model/mod.rs:133; move them into one shared function in a well-named file | key: dup|ui/src/native/settings_pages/model_rows.rs|dab27f65

## Not checked

- .rs (956 files): long functions, unused code and circular imports not checked
- .html (3 files): long functions, unused code and circular imports not checked
- .css (2 files): long functions, unused code and circular imports not checked
- .sh (2 files): long functions, unused code and circular imports not checked
- a name used through a string, a plugin or generated code can look unused; a copy that was rewritten is invisible

## Excluded

- .agent/refactor/exclusions.json does not exist, so every scanned file is in the findings below.

## External tools

- not found on PATH, so not used: eslint, ruff, vulture, madge, jscpd, knip, depcruise

## Findings

### Duplicate (125)

- DUP-001 | cli/src/commands/check_status.rs:14 | likely | 7 identical lines also at cli/src/commands/show_rule.rs:7; move them into one shared function in a well-named file | key: dup|cli/src/commands/check_status.rs|92419ed3
- DUP-002 | cli/src/commands/check_status.rs:15 | likely | 6 identical lines also at cli/src/commands/proofs/request_pass.rs:30; move them into one shared function in a well-named file | key: dup|cli/src/commands/check_status.rs|4d5fc7ca
- DUP-003 | cli/src/daily_driver/launch_agents.rs:100 | likely | 6 identical lines also at cli/src/daily_driver/launch_agents.rs:131; move them into one shared function in a well-named file | key: dup|cli/src/daily_driver/launch_agents.rs|0c092d6a
- DUP-004 | cli/src/services/addon.rs:146 | check | 11 identical lines also at core/tests/native_verifier.rs:87; move them into one shared function in a well-named file | key: dup|cli/src/services/addon.rs|a835bd05
- DUP-005 | cli/src/services/output/output_human.rs:65 | sure | 9 identical lines also at core/src/models/seal.rs:63; move them into one shared function in a well-named file | key: dup|cli/src/services/output/output_human.rs|a915e926
- DUP-006 | cli/src/services/usage_clock/daemon_site.rs:24 | sure | 17 identical lines also at voice_rs/src/dialog/quick_add/active_site.rs:32; move them into one shared function in a well-named file | key: dup|cli/src/services/usage_clock/daemon_site.rs|2bb4460c
- DUP-007 | cli/tests/arguments.rs:10 | check | 7 identical lines also at cli/tests/output_modes.rs:4 and 4 more places; move them into one shared function in a well-named file | key: dup|cli/tests/arguments.rs|f2a13827
- DUP-008 | cli/tests/arguments.rs:109 | check | 6 identical lines also at cli/tests/status_evaluate.rs:75; move them into one shared function in a well-named file | key: dup|cli/tests/arguments.rs|a162ed13
- DUP-009 | cli/tests/guardrails.rs:81 | check | 6 identical lines also at core/tests/native_shape.rs:78; move them into one shared function in a well-named file | key: dup|cli/tests/guardrails.rs|9e84edd7
- DUP-010 | cli/tests/guardrails.rs:86 | check | 6 identical lines also at voice_rs/tests/quick_add_tab/main.rs:242; move them into one shared function in a well-named file | key: dup|cli/tests/guardrails.rs|de8f29f3
- DUP-011 | cli/tests/output_modes.rs:5 | check | 6 identical lines also at cli/tests/status_evaluate.rs:17; move them into one shared function in a well-named file | key: dup|cli/tests/output_modes.rs|f189d73a
- DUP-012 | cli/tests/output_modes.rs:153 | check | 7 identical lines also at cli/tests/output_modes.rs:166; move them into one shared function in a well-named file | key: dup|cli/tests/output_modes.rs|46737e4c
- DUP-013 | cli/tests/proof_flows/pass_request.rs:119 | check | 9 identical lines also at cli/tests/proof_flows/pass_request.rs:170; move them into one shared function in a well-named file | key: dup|cli/tests/proof_flows/pass_request.rs|97d03ac9
- DUP-014 | cli/tests/proof_flows/pass_request.rs:145 | check | 8 identical lines also at cli/tests/proof_flows/pass_request.rs:193; move them into one shared function in a well-named file | key: dup|cli/tests/proof_flows/pass_request.rs|4f22629e
- DUP-015 | cli/tests/rule_edit.rs:25 | check | 8 identical lines also at cli/tests/store_atomic.rs:20; move them into one shared function in a well-named file | key: dup|cli/tests/rule_edit.rs|0db10aa2
- DUP-016 | cli/tests/status_evaluate.rs:225 | check | 6 identical lines also at cli/tests/status_evaluate.rs:266; move them into one shared function in a well-named file | key: dup|cli/tests/status_evaluate.rs|85a74948
- DUP-017 | cli/tests/status_evaluate.rs:232 | check | 6 identical lines also at cli/tests/status_evaluate.rs:253; move them into one shared function in a well-named file | key: dup|cli/tests/status_evaluate.rs|418e507c
- DUP-018 | cli/tests/store_atomic.rs:25 | check | 6 identical lines also at daemon/tests/wave2/live_rules.rs:29; move them into one shared function in a well-named file | key: dup|cli/tests/store_atomic.rs|75e38ca2
- DUP-019 | cli/tests/website_rules/custom_rules_cli.rs:11 | check | 12 identical lines also at cli/tests/website_rules/policy_packs_cli.rs:10; move them into one shared function in a well-named file | key: dup|cli/tests/website_rules/custom_rules_cli.rs|c639a7b9
- DUP-020 | cli/tests/website_rules/custom_rules_cli.rs:22 | check | 6 identical lines also at cli/tests/website_rules/zero_rules_packs.rs:15; move them into one shared function in a well-named file | key: dup|cli/tests/website_rules/custom_rules_cli.rs|8491f032
- DUP-021 | core/src/domain/enforcement_bridge/mod.rs:33 | likely | 6 identical lines also at core/src/domain/enforcement_bridge/mod.rs:69; move them into one shared function in a well-named file | key: dup|core/src/domain/enforcement_bridge/mod.rs|dfbdf33f
- DUP-022 | core/src/domain/pass_eval.rs:17 | likely | 6 identical lines also at core/src/domain/usage_eval.rs:158; move them into one shared function in a well-named file | key: dup|core/src/domain/pass_eval.rs|9c53b988
- DUP-023 | core/tests/limit_sharing.rs:20 | check | 8 identical lines also at daemon/tests/limit_sharing.rs:24; move them into one shared function in a well-named file | key: dup|core/tests/limit_sharing.rs|0c2fbec8
- DUP-024 | core/tests/limit_sharing.rs:22 | check | 6 identical lines also at daemon/tests/time_left.rs:30; move them into one shared function in a well-named file | key: dup|core/tests/limit_sharing.rs|be4f549b
- DUP-025 | core/tests/native_seals.rs:13 | check | 11 identical lines also at core/tests/native_store.rs:10 and 2 more places; move them into one shared function in a well-named file | key: dup|core/tests/native_seals.rs|1bae3111
- DUP-026 | core/tests/native_store.rs:15 | check | 6 identical lines also at core/tests/v1_rules_migration.rs:14; move them into one shared function in a well-named file | key: dup|core/tests/native_store.rs|2377b904
- DUP-027 | core/tests/policy_pack_catalog.rs:9 | check | 9 identical lines also at daemon/tests/policy_and_speech.rs:61; move them into one shared function in a well-named file | key: dup|core/tests/policy_pack_catalog.rs|c0526b95
- DUP-028 | daemon/src/model_ask/model_hub/look_word.rs:40 | sure | 11 identical lines also at daemon/src/model_ask/model_search/hub_fetch.rs:44; move them into one shared function in a well-named file | key: dup|daemon/src/model_ask/model_hub/look_word.rs|928b99a1
- DUP-029 | daemon/src/policy.rs:95 | likely | 6 identical lines also at voice_rs/src/ui_bridge.rs:53; move them into one shared function in a well-named file | key: dup|daemon/src/policy.rs|729224e7
- DUP-030 | daemon/src/policy.rs:148 | likely | 6 identical lines also at daemon/src/policy.rs:169; move them into one shared function in a well-named file | key: dup|daemon/src/policy.rs|549e4254
- DUP-031 | daemon/src/workers.rs:11 | likely | 7 identical lines also at glide/src/model_store.rs:11; move them into one shared function in a well-named file | key: dup|daemon/src/workers.rs|825ef1c6
- DUP-032 | daemon/src/workers.rs:13 | sure | 24 identical lines also at voice_rs/src/ui_bridge.rs:14; move them into one shared function in a well-named file | key: dup|daemon/src/workers.rs|a644c307
- DUP-033 | daemon/src/workers.rs:53 | sure | 11 identical lines also at voice_rs/src/workers.rs:16; move them into one shared function in a well-named file | key: dup|daemon/src/workers.rs|f13b7f6f
- DUP-034 | daemon/tests/active_site/main.rs:21 | check | 6 identical lines also at daemon/tests/http_compat/main.rs:11; move them into one shared function in a well-named file | key: dup|daemon/tests/active_site/main.rs|f1f65ce4
- DUP-035 | daemon/tests/guardrails.rs:5 | check | 28 identical lines also at voice_rs/tests/guardrails.rs:5; move them into one shared function in a well-named file | key: dup|daemon/tests/guardrails.rs|7b2883a8
- DUP-036 | daemon/tests/guardrails.rs:16 | check | 11 identical lines also at glide/tests/guardrails.rs:11; move them into one shared function in a well-named file | key: dup|daemon/tests/guardrails.rs|d64c5cb2
- DUP-037 | daemon/tests/guardrails.rs:53 | check | 16 identical lines also at voice_rs/tests/guardrails.rs:49; move them into one shared function in a well-named file | key: dup|daemon/tests/guardrails.rs|7c0d827b
- DUP-038 | daemon/tests/policy_and_speech.rs:46 | check | 8 identical lines also at daemon/tests/policy_and_speech.rs:114; move them into one shared function in a well-named file | key: dup|daemon/tests/policy_and_speech.rs|a6fbea1b
- DUP-039 | daemon/tests/rule_vocabulary/main.rs:38 | check | 8 identical lines also at daemon/tests/time_left.rs:63; move them into one shared function in a well-named file | key: dup|daemon/tests/rule_vocabulary/main.rs|dcca76b2
- DUP-040 | daemon/tests/worker_lifecycle.rs:56 | check | 7 identical lines also at daemon/tests/worker_lifecycle.rs:114 and 1 more place; move them into one shared function in a well-named file | key: dup|daemon/tests/worker_lifecycle.rs|c3e36313
- DUP-041 | daemon/tests/worker_lifecycle.rs:111 | check | 9 identical lines also at daemon/tests/worker_lifecycle.rs:175; move them into one shared function in a well-named file | key: dup|daemon/tests/worker_lifecycle.rs|257bb048
- DUP-042 | daemon/tests/worker_lifecycle.rs:117 | check | 6 identical lines also at daemon/tests/worker_lifecycle.rs:181; move them into one shared function in a well-named file | key: dup|daemon/tests/worker_lifecycle.rs|4131bc1d
- DUP-043 | daemon/tests/worker_lifecycle.rs:195 | check | 10 identical lines also at daemon/tests/worker_lifecycle.rs:219; move them into one shared function in a well-named file | key: dup|daemon/tests/worker_lifecycle.rs|aef25235
- DUP-044 | daemon/tests/worker_lifecycle.rs:267 | check | 8 identical lines also at voice_rs/tests/worker_prespawn.rs:129; move them into one shared function in a well-named file | key: dup|daemon/tests/worker_lifecycle.rs|10791c15
- DUP-045 | glide/src/bin/glide_cpu_bench/bench.rs:19 | check | 10 identical lines also at glide/tests/benchmark_smoke.rs:28 and 1 more place; move them into one shared function in a well-named file | key: dup|glide/src/bin/glide_cpu_bench/bench.rs|5e51edd4
- DUP-046 | glide/src/bin/glide_cpu_bench/bench.rs:34 | check | 8 identical lines also at glide/tests/benchmark_smoke.rs:39; move them into one shared function in a well-named file | key: dup|glide/src/bin/glide_cpu_bench/bench.rs|55b71b09
- DUP-047 | glide/src/bin/glide_cpu_bench/bench.rs:35 | check | 7 identical lines also at glide/tests/metal_parity.rs:39; move them into one shared function in a well-named file | key: dup|glide/src/bin/glide_cpu_bench/bench.rs|7e8a81ec
- DUP-048 | glide/src/msi/engine.rs:163 | likely | 7 identical lines also at glide/src/msi/engine.rs:191; move them into one shared function in a well-named file | key: dup|glide/src/msi/engine.rs|d4f30b4d
- DUP-049 | glide/src/msi/layers.rs:7 | check | 18 identical lines also at glide/src/msi/tests/gemm_parity.rs:12; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|143f2e71
- DUP-050 | glide/src/msi/layers.rs:10 | sure | 15 identical lines also at glide/src/msi/q8_cpu/wi_gptq/solver.rs:14; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|1f2365c4
- DUP-051 | glide/src/msi/layers.rs:31 | sure | 9 identical lines also at glide/src/msi/layers.rs:52; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|4476ac8f
- DUP-052 | glide/src/msi/layers.rs:90 | check | 8 identical lines also at glide/src/msi/tests/gemm_parity.rs:35; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|758ec8b2
- DUP-053 | glide/src/msi/layers.rs:130 | check | 7 identical lines also at glide/src/msi/tests/gemm_parity.rs:51; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|c22f49b0
- DUP-054 | glide/src/msi/layers.rs:230 | check | 9 identical lines also at glide/src/msi/layers.rs:249 and 1 more place; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|686f4ebf
- DUP-055 | glide/src/msi/layers.rs:233 | check | 6 identical lines also at glide/src/msi/tests/attention_parity.rs:17; move them into one shared function in a well-named file | key: dup|glide/src/msi/layers.rs|88b99e6c
- DUP-056 | glide/src/msi/speed_ops/attn_scalar.rs:27 | check | 12 identical lines also at glide/src/msi/tests/attention_parity.rs:59; move them into one shared function in a well-named file | key: dup|glide/src/msi/speed_ops/attn_scalar.rs|da69e080
- DUP-057 | glide/tests/cli_runner.rs:121 | check | 7 identical lines also at glide/tests/cli_runner.rs:268; move them into one shared function in a well-named file | key: dup|glide/tests/cli_runner.rs|1ac90370
- DUP-058 | glide/tests/guardrails.rs:42 | check | 6 identical lines also at voice_rs/tests/guardrails.rs:47; move them into one shared function in a well-named file | key: dup|glide/tests/guardrails.rs|20b17e74
- DUP-059 | platform/macos/src/applications.rs:152 | likely | 6 identical lines also at platform/macos/src/applications.rs:175; move them into one shared function in a well-named file | key: dup|platform/macos/src/applications.rs|85c5e3c8
- DUP-060 | tests/ui/native/cards/pill-native-add-form.test.mjs:14 | check | 7 identical lines also at tests/ui/native/model_pages/pill-native-browse-search.test.mjs:11; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-add-form.test.mjs|130e5720
- DUP-061 | tests/ui/native/cards/pill-native-add-form.test.mjs:32 | check | 7 identical lines also at tests/ui/native/cards/pill-native-browse-scroll.test.mjs:31 and 1 more place; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-add-form.test.mjs|6bc07811
- DUP-062 | tests/ui/native/cards/pill-native-browse-scroll.test.mjs:21 | check | 14 identical lines also at tests/ui/native/model_pages/pill-native-browse-search.test.mjs:20; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-browse-scroll.test.mjs|9cda7a72
- DUP-063 | tests/ui/native/cards/pill-native-footer.test.mjs:45 | check | 9 identical lines also at tests/ui/native/pill-probe.mjs:163; move them into one shared function in a well-named file | key: dup|tests/ui/native/cards/pill-native-footer.test.mjs|b175e07c
- DUP-064 | tools/glide-export/compare_variants.py:26 | likely | 6 identical lines also at tools/glide-export/compare_variants.py:36; move them into one shared function in a well-named file | key: dup|tools/glide-export/compare_variants.py|8930bf51
- DUP-065 | ui/src/native/inline_rules/rule_targets/mod.rs:42 | sure | 10 identical lines also at voice_rs/src/dialog/candidates/site_list.rs:38; move them into one shared function in a well-named file | key: dup|ui/src/native/inline_rules/rule_targets/mod.rs|2483f1d7
- DUP-066 | ui/src/native/inline_rules/rule_targets/mod.rs:60 | likely | 6 identical lines also at voice_rs/src/dialog/candidates/site_list.rs:57; move them into one shared function in a well-named file | key: dup|ui/src/native/inline_rules/rule_targets/mod.rs|04fd4cfe
- DUP-067 | ui/src/native/rest_pill/pill_draw.rs:138 | likely | 6 identical lines also at ui/src/native/rest_pill/pill_press_tests.rs:24; move them into one shared function in a well-named file | key: dup|ui/src/native/rest_pill/pill_draw.rs|17d460b0
- DUP-068 | ui/src/native/settings_pages/add_model/add_pill.rs:102 | likely | 7 identical lines also at ui/src/native/settings_pages/add_model/hint_layers.rs:70; move them into one shared function in a well-named file | key: dup|ui/src/native/settings_pages/add_model/add_pill.rs|9fe1f1fb
- DUP-069 | ui/src/native/settings_pages/add_model/form/form_send.rs:261 | likely | 6 identical lines also at ui/src/native/settings_pages/add_model/form/form_send.rs:326; move them into one shared function in a well-named file | key: dup|ui/src/native/settings_pages/add_model/form/form_send.rs|f49990bd
- DUP-070 | ui/src/native/settings_pages/browse_models/browse_layers.rs:214 | likely | 6 identical lines also at ui/src/native/settings_pages/one_model/option_layers.rs:179; move them into one shared function in a well-named file | key: dup|ui/src/native/settings_pages/browse_models/browse_layers.rs|d31d2e47
- DUP-071 | ui/src/native/settings_pages/model_rows.rs:109 | sure | 8 identical lines also at ui/src/native/settings_pages/one_model/mod.rs:133; move them into one shared function in a well-named file | key: dup|ui/src/native/settings_pages/model_rows.rs|dab27f65
- DUP-072 | ui/src/native/thread/reply_thumbs/reply_notes.rs:296 | sure | 12 identical lines also at ui/src/native/thread/reply_thumbs/thumb_row.rs:333; move them into one shared function in a well-named file | key: dup|ui/src/native/thread/reply_thumbs/reply_notes.rs|b7dada57
- DUP-073 | voice_rs/src/conversation/footer/stale_pick.rs:42 | sure | 8 identical lines also at voice_rs/src/conversation/footer/turn.rs:72; move them into one shared function in a well-named file | key: dup|voice_rs/src/conversation/footer/stale_pick.rs|1a3f7f06
- DUP-074 | voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs:8 | check | 7 identical lines also at voice_rs/src/dialog/spoken_length.rs:22; move them into one shared function in a well-named file | key: dup|voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs|1cc31001
- DUP-075 | voice_rs/src/replies.rs:30 | likely | 6 identical lines also at voice_rs/src/replies.rs:48 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|36ada659
- DUP-076 | voice_rs/src/replies.rs:49 | sure | 8 identical lines also at voice_rs/src/replies.rs:77; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|160c677f
- DUP-077 | voice_rs/src/replies.rs:81 | likely | 6 identical lines also at voice_rs/src/replies.rs:98; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|7302a8dc
- DUP-078 | voice_rs/src/replies.rs:95 | sure | 8 identical lines also at voice_rs/src/replies.rs:128; move them into one shared function in a well-named file | key: dup|voice_rs/src/replies.rs|c13e9ead
- DUP-079 | voice_rs/tests/added_models/main.rs:7 | check | 9 identical lines also at voice_rs/tests/form_questions/main.rs:6 and 3 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/added_models/main.rs|3967b848
- DUP-080 | voice_rs/tests/conversation/main.rs:19 | check | 10 identical lines also at voice_rs/tests/dialogue_spec/text_turns.rs:18; move them into one shared function in a well-named file | key: dup|voice_rs/tests/conversation/main.rs|41ac21cb
- DUP-081 | voice_rs/tests/dialogue_spec/scripted_thread.rs:52 | check | 40 identical lines also at voice_rs/tests/rule_cards/main.rs:52 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|723fb641
- DUP-082 | voice_rs/tests/dialogue_spec/scripted_thread.rs:65 | check | 21 identical lines also at voice_rs/tests/rule_cards/main.rs:65; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|565a8180
- DUP-083 | voice_rs/tests/dialogue_spec/scripted_thread.rs:71 | check | 23 identical lines also at voice_rs/tests/multi_turn/scripted_router.rs:31 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|ad5ea18f
- DUP-084 | voice_rs/tests/dialogue_spec/scripted_thread.rs:82 | check | 16 identical lines also at voice_rs/tests/usage_answers/fixtures.rs:57; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|1970c1a9
- DUP-085 | voice_rs/tests/dialogue_spec/scripted_thread.rs:86 | check | 15 identical lines also at voice_rs/tests/harness_chat/lab.rs:20 and 4 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|30241568
- DUP-086 | voice_rs/tests/dialogue_spec/scripted_thread.rs:98 | check | 7 identical lines also at voice_rs/tests/model_choice/turn_rig.rs:28 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|625a5956
- DUP-087 | voice_rs/tests/dialogue_spec/scripted_thread.rs:99 | check | 6 identical lines also at voice_rs/tests/site_candidates/test_rig.rs:76; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|54bcda70
- DUP-088 | voice_rs/tests/dialogue_spec/scripted_thread.rs:128 | check | 20 identical lines also at voice_rs/tests/rule_cards/main.rs:110 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|834b98ee
- DUP-089 | voice_rs/tests/dialogue_spec/scripted_thread.rs:134 | check | 8 identical lines also at voice_rs/tests/term_help/main.rs:112; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|5769eb48
- DUP-090 | voice_rs/tests/dialogue_spec/scripted_thread.rs:178 | check | 6 identical lines also at voice_rs/tests/usage_answers/fixtures.rs:109; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/scripted_thread.rs|c01fc8c6
- DUP-091 | voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs:146 | check | 8 identical lines also at voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs:185; move them into one shared function in a well-named file | key: dup|voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs|5b4e8d1d
- DUP-092 | voice_rs/tests/flywheel/main.rs:5 | check | 6 identical lines also at voice_rs/tests/local_model_pick/main.rs:7 and 3 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/flywheel/main.rs|4735a478
- DUP-093 | voice_rs/tests/live_teacher/harness.rs:49 | check | 17 identical lines also at voice_rs/tests/reply_wording/turns.rs:39; move them into one shared function in a well-named file | key: dup|voice_rs/tests/live_teacher/harness.rs|c5fed9a8
- DUP-094 | voice_rs/tests/live_teacher/timeout_tests.rs:55 | check | 6 identical lines also at voice_rs/tests/model_choice/model_turn_tests.rs:214; move them into one shared function in a well-named file | key: dup|voice_rs/tests/live_teacher/timeout_tests.rs|8b434c11
- DUP-095 | voice_rs/tests/local_model_pick/lab.rs:25 | check | 8 identical lines also at voice_rs/tests/model_fetch_run/stand_in.rs:115; move them into one shared function in a well-named file | key: dup|voice_rs/tests/local_model_pick/lab.rs|f23d0bd8
- DUP-096 | voice_rs/tests/local_model_pick/lab.rs:26 | check | 10 identical lines also at voice_rs/tests/model_list/main.rs:27; move them into one shared function in a well-named file | key: dup|voice_rs/tests/local_model_pick/lab.rs|a8400b1f
- DUP-097 | voice_rs/tests/local_model_pick/turn_tests.rs:16 | check | 12 identical lines also at voice_rs/tests/model_list/turn_tests.rs:16 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/local_model_pick/turn_tests.rs|f2498879
- DUP-098 | voice_rs/tests/local_model_pick/turn_tests.rs:20 | check | 6 identical lines also at voice_rs/tests/model_choice/turn_rig.rs:24; move them into one shared function in a well-named file | key: dup|voice_rs/tests/local_model_pick/turn_tests.rs|96336417
- DUP-099 | voice_rs/tests/model_bar_guard/download_rules.rs:84 | check | 24 identical lines also at voice_rs/tests/model_bar_guard/local_pick_rules.rs:75 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/download_rules.rs|211df11f
- DUP-100 | voice_rs/tests/model_bar_guard/download_rules.rs:85 | check | 19 identical lines also at voice_rs/tests/model_bar_guard/list_look_rules.rs:123 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/download_rules.rs|0706badf
- DUP-101 | voice_rs/tests/model_bar_guard/download_rules.rs:87 | check | 10 identical lines also at voice_rs/tests/model_bar_guard/main.rs:50; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/download_rules.rs|1e8e3806
- DUP-102 | voice_rs/tests/model_bar_guard/download_rules.rs:92 | check | 6 identical lines also at voice_rs/tests/model_bar_guard/pill_rules.rs:140 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/download_rules.rs|f90fae2d
- DUP-103 | voice_rs/tests/model_bar_guard/download_rules.rs:100 | check | 7 identical lines also at voice_rs/tests/model_bar_guard/main.rs:109 and 5 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/download_rules.rs|5ac5d56d
- DUP-104 | voice_rs/tests/model_bar_guard/list_look_rules.rs:17 | check | 7 identical lines also at voice_rs/tests/model_bar_guard/local_pick_rules.rs:27; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/list_look_rules.rs|08a3b37f
- DUP-105 | voice_rs/tests/model_bar_guard/list_look_rules.rs:140 | check | 9 identical lines also at voice_rs/tests/model_bar_guard/main.rs:111 and 5 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/list_look_rules.rs|cf49793a
- DUP-106 | voice_rs/tests/model_bar_guard/local_pick_rules.rs:105 | check | 7 identical lines also at voice_rs/tests/model_bar_guard/main.rs:204; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/local_pick_rules.rs|85b7cf65
- DUP-107 | voice_rs/tests/model_bar_guard/main.rs:58 | check | 10 identical lines also at voice_rs/tests/model_bar_guard/main.rs:102 and 2 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/main.rs|65334b62
- DUP-108 | voice_rs/tests/model_bar_guard/main.rs:108 | check | 12 identical lines also at voice_rs/tests/model_bar_guard/main.rs:189 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/main.rs|0f834693
- DUP-109 | voice_rs/tests/model_bar_guard/pill_rules.rs:125 | check | 29 identical lines also at voice_rs/tests/model_bar_guard/pill_rules.rs:207 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/pill_rules.rs|11c13bb7
- DUP-110 | voice_rs/tests/model_bar_guard/pill_rules.rs:141 | check | 17 identical lines also at voice_rs/tests/model_bar_guard/pill_rules.rs:223 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/pill_rules.rs|ded00e30
- DUP-111 | voice_rs/tests/model_bar_guard/pill_rules.rs:152 | check | 7 identical lines also at voice_rs/tests/model_bar_guard/pill_rules.rs:234 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_bar_guard/pill_rules.rs|3060ea78
- DUP-112 | voice_rs/tests/model_choice/greeting_turn_tests.rs:69 | check | 7 identical lines also at voice_rs/tests/model_choice/model_turn_tests.rs:142; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_choice/greeting_turn_tests.rs|ad93afec
- DUP-113 | voice_rs/tests/model_drafts/hears_all_tests.rs:222 | check | 6 identical lines also at voice_rs/tests/model_drafts/open_rule_tests.rs:219; move them into one shared function in a well-named file | key: dup|voice_rs/tests/model_drafts/hears_all_tests.rs|a73d9b11
- DUP-114 | voice_rs/tests/multi_turn/scripted_router.rs:60 | check | 7 identical lines also at voice_rs/tests/rule_cards/main.rs:100 and 4 more places; move them into one shared function in a well-named file | key: dup|voice_rs/tests/multi_turn/scripted_router.rs|0b292708
- DUP-115 | voice_rs/tests/rule_cards/main.rs:41 | check | 15 identical lines also at voice_rs/tests/usage_answers/fixtures.rs:29 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|d729dc32
- DUP-116 | voice_rs/tests/rule_cards/main.rs:62 | check | 6 identical lines also at voice_rs/tests/term_help/main.rs:60; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|064ecba4
- DUP-117 | voice_rs/tests/rule_cards/main.rs:88 | check | 63 identical lines also at voice_rs/tests/v1_guided_editing/main.rs:84; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|3a08ce7b
- DUP-118 | voice_rs/tests/rule_cards/main.rs:103 | check | 53 identical lines also at voice_rs/tests/setup_dialogue/main.rs:117 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|f18e5921
- DUP-119 | voice_rs/tests/rule_cards/main.rs:128 | check | 35 identical lines also at voice_rs/tests/v1_guided_editing/main.rs:125; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|fc8be572
- DUP-120 | voice_rs/tests/rule_cards/main.rs:137 | check | 13 identical lines also at voice_rs/tests/setup_dialogue/main.rs:163; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|705d6227
- DUP-121 | voice_rs/tests/rule_cards/main.rs:214 | check | 25 identical lines also at voice_rs/tests/setup_dialogue/main.rs:202 and 1 more place; move them into one shared function in a well-named file | key: dup|voice_rs/tests/rule_cards/main.rs|b5330890
- DUP-122 | voice_rs/tests/setup_dialogue/main.rs:45 | check | 7 identical lines also at voice_rs/tests/term_help/main.rs:38; move them into one shared function in a well-named file | key: dup|voice_rs/tests/setup_dialogue/main.rs|69c3199a
- DUP-123 | voice_rs/tests/setup_dialogue/main.rs:267 | check | 8 identical lines also at voice_rs/tests/term_help/main.rs:218; move them into one shared function in a well-named file | key: dup|voice_rs/tests/setup_dialogue/main.rs|39dbf3d1
- DUP-124 | voice_rs/tests/turn_cancellation/main.rs:65 | check | 10 identical lines also at voice_rs/tests/turn_cancellation/main.rs:89; move them into one shared function in a well-named file | key: dup|voice_rs/tests/turn_cancellation/main.rs|e21f498d
- DUP-125 | voice_rs/tests/ui_bridge_and_idle.rs:123 | check | 14 identical lines also at voice_rs/tests/worker_prespawn.rs:53; move them into one shared function in a well-named file | key: dup|voice_rs/tests/ui_bridge_and_idle.rs|e05b61cc

### Long function (29)

- FUN-001 | data/collector/worker/worker.js:65 | sure | fetch is 60 lines, over 50; split it into named steps | key: fn|data/collector/worker/worker.js|fetch
- FUN-002 | src/blocker-extension/background.js:47 | sure | evaluateWithDaemon is 53 lines, over 50; split it into named steps | key: fn|src/blocker-extension/background.js|evaluateWithDaemon
- FUN-003 | src/blocker-extension/content.js:147 | sure | evaluateCurrentPage is 57 lines, over 50; split it into named steps | key: fn|src/blocker-extension/content.js|evaluateCurrentPage
- FUN-004 | src/blocker-extension/countdown/countdown-circle.js:83 | sure | createCountdown is 92 lines, over 50; split it into named steps | key: fn|src/blocker-extension/countdown/countdown-circle.js|createCountdown
- FUN-005 | src/blocker-extension/countdown/pill-drag.js:39 | sure | createPillDrag is 130 lines, over 50; split it into named steps | key: fn|src/blocker-extension/countdown/pill-drag.js|createPillDrag
- FUN-006 | src/blocker-extension/inspection_curtain.js:25 | sure | mountCurtain is 90 lines, over 50; split it into named steps | key: fn|src/blocker-extension/inspection_curtain.js|mountCurtain
- FUN-007 | tests/js/countdown-circle.test.mjs:33 | check | (arrow function) is 67 lines, over 50; split it into named steps | key: fn|tests/js/countdown-circle.test.mjs|(arrow function)
- FUN-008 | tests/js/extension-heartbeat.test.mjs:11 | check | loadBackground is 59 lines, over 50; split it into named steps | key: fn|tests/js/extension-heartbeat.test.mjs|loadBackground
- FUN-009 | tests/js/snail-loader.test.mjs:70 | check | (arrow function) is 53 lines, over 50; split it into named steps | key: fn|tests/js/snail-loader.test.mjs|(arrow function)
- FUN-010 | tests/js/support/fake-dom-recorder.mjs:51 | check | makeEnv is 66 lines, over 50; split it into named steps | key: fn|tests/js/support/fake-dom-recorder.mjs|makeEnv
- FUN-011 | tests/python/cli/test_addon_runner.py:19 | check | test_guardrails_and_addon_cli_end_to_end_hold is 53 lines, over 50; split it into named steps | key: fn|tests/python/cli/test_addon_runner.py|test_guardrails_and_addon_cli_end_to_end_hold
- FUN-012 | tests/ui/native/cards/pill-native-card.test.mjs:9 | check | (arrow function) is 63 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-card.test.mjs|(arrow function)
- FUN-013 | tests/ui/native/cards/pill-native-corner-menu.test.mjs:55 | check | (arrow function) is 63 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-corner-menu.test.mjs|(arrow function)
- FUN-014 | tests/ui/native/cards/pill-native-corner-menu.test.mjs:56 | check | (arrow function) is 57 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-corner-menu.test.mjs|(arrow function)#2
- FUN-015 | tests/ui/native/cards/pill-native-footer.test.mjs:108 | check | (arrow function) is 65 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-footer.test.mjs|(arrow function)
- FUN-016 | tests/ui/native/cards/pill-native-footer.test.mjs:112 | check | (arrow function) is 60 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-footer.test.mjs|(arrow function)#2
- FUN-017 | tests/ui/native/cards/pill-native-term-hints.test.mjs:43 | check | (arrow function) is 58 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-term-hints.test.mjs|(arrow function)
- FUN-018 | tests/ui/native/cards/pill-native-term-hints.test.mjs:44 | check | (arrow function) is 56 lines, over 50; split it into named steps | key: fn|tests/ui/native/cards/pill-native-term-hints.test.mjs|(arrow function)#2
- FUN-019 | tests/ui/native/flow/pill-native-bridge.test.mjs:10 | check | (arrow function) is 62 lines, over 50; split it into named steps | key: fn|tests/ui/native/flow/pill-native-bridge.test.mjs|(arrow function)
- FUN-020 | tests/ui/native/input/pill-native-anchor.test.mjs:73 | check | (arrow function) is 56 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-anchor.test.mjs|(arrow function)
- FUN-021 | tests/ui/native/input/pill-native-anchor.test.mjs:74 | check | (arrow function) is 54 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-anchor.test.mjs|(arrow function)#2
- FUN-022 | tests/ui/native/input/pill-native-hold-rule.test.mjs:110 | check | (arrow function) is 77 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-hold-rule.test.mjs|(arrow function)
- FUN-023 | tests/ui/native/input/pill-native-hold-rule.test.mjs:188 | check | (arrow function) is 77 lines, over 50; split it into named steps | key: fn|tests/ui/native/input/pill-native-hold-rule.test.mjs|(arrow function)#2
- FUN-024 | tests/ui/native/rule-cards.test.mjs:25 | check | (arrow function) is 66 lines, over 50; split it into named steps | key: fn|tests/ui/native/rule-cards.test.mjs|(arrow function)
- FUN-025 | tests/ui/native/rule-cards.test.mjs:26 | check | (arrow function) is 64 lines, over 50; split it into named steps | key: fn|tests/ui/native/rule-cards.test.mjs|(arrow function)#2
- FUN-026 | tests/ui/pill-web-look/test-pill-states.mjs:226 | check | (arrow function) is 69 lines, over 50; split it into named steps | key: fn|tests/ui/pill-web-look/test-pill-states.mjs|(arrow function)
- FUN-027 | tools/glide-export/compare_variants.py:94 | sure | score_onnx_variant is 73 lines, over 50; split it into named steps | key: fn|tools/glide-export/compare_variants.py|score_onnx_variant
- FUN-028 | tools/glide-export/export_glide.py:259 | sure | run_export is 54 lines, over 50; split it into named steps | key: fn|tools/glide-export/export_glide.py|run_export
- FUN-029 | tools/glide-export/pack_weights.py:78 | sure | pack_weights is 101 lines, over 50; split it into named steps | key: fn|tools/glide-export/pack_weights.py|pack_weights

### Unused (6)

- UNU-001 | data/collector/browser/collector-config.js:2 | likely | "EXTRACTOR_VERSION" is exported but never used anywhere in the project; delete it after checking nothing outside the project calls it | key: symbol|data/collector/browser/collector-config.js|EXTRACTOR_VERSION
- UNU-002 | data/collector/browser/collector-config.js:3 | likely | "CONSENT_VERSION" is exported but never used anywhere in the project; delete it after checking nothing outside the project calls it | key: symbol|data/collector/browser/collector-config.js|CONSENT_VERSION
- UNU-003 | data/collector/browser/collector-config.js:4 | likely | "MAX_CAPTURE_TEXT" is exported but never used anywhere in the project; delete it after checking nothing outside the project calls it | key: symbol|data/collector/browser/collector-config.js|MAX_CAPTURE_TEXT
- UNU-004 | src/page-regions/regions.mjs:331 | likely | "productRegions" is exported but never used anywhere in the project; delete it after checking nothing outside the project calls it | key: symbol|src/page-regions/regions.mjs|productRegions
- UNU-005 | src/page-regions/regions.mjs:345 | likely | "regionFacts" is exported but never used anywhere in the project; delete it after checking nothing outside the project calls it | key: symbol|src/page-regions/regions.mjs|regionFacts
- UNU-006 | tests/ui/native/input/pill-native-input.test.mjs:4 | sure | "readFileSync" is imported from "node:fs" but never used in this file; delete the import | key: import|tests/ui/native/input/pill-native-input.test.mjs|readFileSync

### Broken references (1)

- REF-001 | src/blocker-extension/ui/snail-loader.js:240 | sure | "FontFace()" is called here but this file neither declares nor imports it; add it to the destructure or import | key: call|src/blocker-extension/ui/snail-loader.js|FontFace

### Comment habits (30)

- HAB-001 | glide/src/msi/metal/context.rs:36 | likely | 1 comment line narrate process history (first at line 36); keep the lasting why, move run and round history to the plan log | key: habit|history|glide/src/msi/metal/context.rs
- HAB-002 | glide/src/msi/metal/gemm.rs:3 | likely | 1 comment line narrate process history (first at line 3); keep the lasting why, move run and round history to the plan log | key: habit|history|glide/src/msi/metal/gemm.rs
- HAB-003 | glide/src/msi/metal/scratch.rs:3 | likely | 1 comment line narrate process history (first at line 3); keep the lasting why, move run and round history to the plan log | key: habit|history|glide/src/msi/metal/scratch.rs
- HAB-004 | glide/src/website_speed/custom_rules/mod.rs:1 | likely | 1 comment line narrate process history (first at line 1); keep the lasting why, move run and round history to the plan log | key: habit|history|glide/src/website_speed/custom_rules/mod.rs
- HAB-005 | glide/src/website_speed/mod.rs:1 | likely | 2 comment lines narrate process history (first at line 1); keep the lasting why, move run and round history to the plan log | key: habit|history|glide/src/website_speed/mod.rs
- HAB-006 | glide/src/website_speed/policy_packs/mod.rs:1 | likely | 1 comment line narrate process history (first at line 1); keep the lasting why, move run and round history to the plan log | key: habit|history|glide/src/website_speed/policy_packs/mod.rs
- HAB-007 | ui/src/native/controller/event_state.rs:77 | likely | 1 comment line narrate process history (first at line 77); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/controller/event_state.rs
- HAB-008 | ui/src/native/controller/speech_rest.rs:30 | likely | 1 comment line narrate process history (first at line 30); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/controller/speech_rest.rs
- HAB-009 | ui/src/native/footer/app_discovery/chevron_row.rs:82 | likely | 4 comment lines narrate process history (first at line 82); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/footer/app_discovery/chevron_row.rs
- HAB-010 | ui/src/native/footer/app_discovery/mod.rs:71 | likely | 2 comment lines narrate process history (first at line 71); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/footer/app_discovery/mod.rs
- HAB-011 | ui/src/native/footer/mode.rs:229 | likely | 1 comment line narrate process history (first at line 229); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/footer/mode.rs
- HAB-012 | ui/src/native/footer/payload.rs:119 | likely | 5 comment lines narrate process history (first at line 119); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/footer/payload.rs
- HAB-013 | ui/src/native/inline_rules/card_shell/inner_scroll.rs:108 | likely | 2 comment lines narrate process history (first at line 108); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/inline_rules/card_shell/inner_scroll.rs
- HAB-014 | ui/src/native/inline_rules/card_shell/shell_layout.rs:240 | likely | 2 comment lines narrate process history (first at line 240); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/inline_rules/card_shell/shell_layout.rs
- HAB-015 | ui/src/native/inline_rules/edit_cards/delete_card.rs:129 | likely | 1 comment line narrate process history (first at line 129); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/inline_rules/edit_cards/delete_card.rs
- HAB-016 | ui/src/native/inline_rules/edit_cards/edit_layout.rs:86 | likely | 2 comment lines narrate process history (first at line 86); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/inline_rules/edit_cards/edit_layout.rs
- HAB-017 | ui/src/native/inline_rules/rule_setup/setup_layout.rs:68 | likely | 1 comment line narrate process history (first at line 68); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/inline_rules/rule_setup/setup_layout.rs
- HAB-018 | ui/src/native/inline_rules/rule_targets/picker_layout.rs:103 | likely | 1 comment line narrate process history (first at line 103); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/inline_rules/rule_targets/picker_layout.rs
- HAB-019 | ui/src/native/inline_rules/usage_card/usage_layout.rs:103 | likely | 7 comment lines narrate process history (first at line 103); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/inline_rules/usage_card/usage_layout.rs
- HAB-020 | ui/src/native/model_strip/strip_layout_tests.rs:8 | likely | 4 comment lines narrate process history (first at line 8); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/model_strip/strip_layout_tests.rs
- HAB-021 | ui/src/native/model_strip/strip_mode_tests.rs:14 | likely | 3 comment lines narrate process history (first at line 14); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/model_strip/strip_mode_tests.rs
- HAB-022 | ui/src/native/model_strip/strip_shown_tests.rs:38 | likely | 8 comment lines narrate process history (first at line 38); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/model_strip/strip_shown_tests.rs
- HAB-023 | ui/src/native/rest_pill/saved_spot.rs:155 | likely | 1 comment line narrate process history (first at line 155); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/rest_pill/saved_spot.rs
- HAB-024 | ui/src/native/settings_pages/model_layers.rs:286 | likely | 1 comment line narrate process history (first at line 286); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/settings_pages/model_layers.rs
- HAB-025 | ui/src/native/term_hints/term_spans.rs:113 | likely | 1 comment line narrate process history (first at line 113); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/term_hints/term_spans.rs
- HAB-026 | ui/src/native/term_hints/underlines.rs:162 | likely | 1 comment line narrate process history (first at line 162); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/term_hints/underlines.rs
- HAB-027 | ui/src/native/thread/glide_scroll.rs:65 | likely | 1 comment line narrate process history (first at line 65); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/thread/glide_scroll.rs
- HAB-028 | ui/src/native/thread/reply_thumbs/reply_notes.rs:130 | likely | 8 comment lines narrate process history (first at line 130); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/thread/reply_thumbs/reply_notes.rs
- HAB-029 | ui/src/native/thread/reply_thumbs/reply_ratings.rs:138 | likely | 5 comment lines narrate process history (first at line 138); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/thread/reply_thumbs/reply_ratings.rs
- HAB-030 | ui/src/native/thread/reply_thumbs/thumb_row.rs:195 | likely | 5 comment lines narrate process history (first at line 195); keep the lasting why, move run and round history to the plan log | key: habit|history|ui/src/native/thread/reply_thumbs/thumb_row.rs

### Colors and sizes outside the tokens (2)

- COL-001 | data/collector/browser/ui/popup.css | likely | 2 font-size value(s) written out; Define the size once as a --font-size-... variable in the tokens file and use var(--font-size-...) here. | key: webFontSizeLiteral|data/collector/browser/ui/popup.css
- COL-002 | src/blocker-extension/ui/blocked.css | sure | 16 color value(s) written out outside :root; Define each color once as a --color-... variable in :root in the one tokens file (for example styles/tokens.css), and use var(--color-...) here. transparent, currentColor and inherit are fine. | key: webColorLiteral|src/blocker-extension/ui/blocked.css

### Inline style and script in HTML (2)

- INL-001 | docs/mockups/countdown-circle.html | sure | 1 inline <script> block(s) with a body; JS in an HTML file cannot be checked or reused. Move it to a module file and load it with <script type="module" src="..."></script>. | key: webInlineScript|docs/mockups/countdown-circle.html
- INL-002 | docs/mockups/countdown-circle.html | sure | 1 inline <style> block(s) with CSS rules or @import; CSS in an HTML file splits the styling across two places. Move the rules to a stylesheet and load it with <link rel="stylesheet" href="...">. | key: webInlineStyle|docs/mockups/countdown-circle.html
