# Project overview

1061 code files, 144975 lines.

## Folders

| folder | code files here | lines (with sub-folders) |
|---|---|---|
| . | 0 | 144975 |
| audio/ | 0 | 194 |
|   src/ | 2 | 138 |
|   tests/ | 1 | 56 |
| cli/ | 0 | 11370 |
|   src/ | 4 | 6340 |
|     browser_guard/ | 7 | 1035 |
|       browser_setup/ | 3 | 147 |
|     commands/ | 6 | 1779 |
|       custom_rules/ | 5 | 525 |
|       proofs/ | 5 | 599 |
|     daily_driver/ | 5 | 975 |
|     services/ | 6 | 2249 |
|       output/ | 2 | 126 |
|       penalty_minimize/ | 3 | 214 |
|       usage_clock/ | 6 | 599 |
|   tests/ | 10 | 5030 |
|     proof_flows/ | 5 | 678 |
|     usage_clock/ | 1 | 301 |
|     vocabulary_settings/ | 1 | 65 |
|     vocabulary_usage_loop/ | 1 | 133 |
|     website_rules/ | 8 | 1630 |
| core/ | 0 | 10227 |
|   src/ | 3 | 6996 |
|     domain/ | 6 | 2845 |
|       enforcement_bridge/ | 2 | 1183 |
|         browser_guard/ | 7 | 997 |
|           browser_discovery/ | 3 | 259 |
|       seal_eval/ | 7 | 711 |
|     io/ | 4 | 236 |
|     model_catalog/ | 4 | 649 |
|     models/ | 8 | 567 |
|       vocabulary/ | 1 | 109 |
|     services/ | 8 | 1550 |
|       limit_sharing/ | 1 | 101 |
|       usage_days/ | 4 | 276 |
|     store/ | 8 | 1049 |
|       spec_lock/ | 4 | 352 |
|   tests/ | 13 | 3231 |
|     proof_checks/ | 8 | 664 |
|     usage_days/ | 1 | 188 |
| daemon/ | 0 | 10749 |
|   src/ | 8 | 5798 |
|     custom_rules/ | 2 | 336 |
|     live_cache/ | 3 | 439 |
|       usage_log/ | 2 | 30 |
|     model_ask/ | 7 | 2546 |
|       local_runner/ | 5 | 449 |
|       model_hub/ | 5 | 453 |
|       model_keys/ | 2 | 152 |
|       model_search/ | 7 | 568 |
|       model_services/ | 3 | 311 |
|       model_tools/ | 2 | 177 |
|     model_fetch/ | 7 | 540 |
|       added_model/ | 2 | 77 |
|       download_disk/ | 2 | 106 |
|     site_routes/ | 2 | 345 |
|       usage_site/ | 2 | 117 |
|         countdown/ | 1 | 73 |
|   tests/ | 8 | 4951 |
|     active_site/ | 1 | 113 |
|     http_compat/ | 1 | 106 |
|     model_ask/ | 8 | 1253 |
|     model_fetch/ | 6 | 748 |
|     rule_vocabulary/ | 1 | 118 |
|     site_sections/ | 5 | 277 |
|     wave2/ | 6 | 1253 |
| data/ | 0 | 614 |
|   collector/ | 0 | 614 |
|     browser/ | 4 | 302 |
|       ui/ | 3 | 125 |
|     worker/ | 3 | 312 |
| docs/ | 0 | 176 |
|   mockups/ | 1 | 176 |
| enforcers/ | 0 | 55 |
|   browser/ | 0 | 55 |
|     src/ | 1 | 55 |
| glide/ | 0 | 18344 |
|   src/ | 8 | 13857 |
|     bin/ | 1 | 1600 |
|       glide_cpu_bench/ | 7 | 1426 |
|     msi/ | 4 | 8923 |
|       gemm_blocked/ | 4 | 574 |
|       gemm_q8/ | 7 | 1003 |
|       metal/ | 5 | 1005 |
|       q8_cpu/ | 8 | 2223 |
|         wi_gptq/ | 3 | 735 |
|       speed_ops/ | 5 | 842 |
|       tests/ | 8 | 2460 |
|         q8_gates/ | 6 | 955 |
|     pass_k/ | 6 | 857 |
|     v3_asset/ | 2 | 128 |
|     website_speed/ | 3 | 751 |
|       custom_rules/ | 1 | 104 |
|       message_vocabulary/ | 1 | 65 |
|       policy_packs/ | 3 | 368 |
|   tests/ | 7 | 4487 |
|     parity_math/ | 1 | 135 |
|     router_bench/ | 5 | 798 |
|     rule_vocabulary/ | 1 | 38 |
|     standalone_v3/ | 4 | 652 |
|     website_speed/ | 5 | 892 |
| installer/ | 2 | 97 |
| platform/ | 0 | 1619 |
|   android/ | 0 | 27 |
|     src/ | 1 | 27 |
|   macos/ | 0 | 1592 |
|     src/ | 6 | 1277 |
|       bin/ | 1 | 5 |
|       browser_host/ | 4 | 519 |
|     tests/ | 2 | 315 |
| src/ | 0 | 2762 |
|   blocker-extension/ | 5 | 2376 |
|     adapters/ | 1 | 83 |
|     countdown/ | 2 | 373 |
|     ui/ | 4 | 865 |
|   page-regions/ | 2 | 386 |
| tests/ | 5 | 8309 |
|   audio/ | 5 | 328 |
|   collector/ | 5 | 375 |
|   js/ | 8 | 1169 |
|     support/ | 1 | 116 |
|   python/ | 1 | 227 |
|     cli/ | 5 | 227 |
|   ui/ | 1 | 5165 |
|     native/ | 8 | 4089 |
|       cards/ | 8 | 1530 |
|       flow/ | 5 | 631 |
|       input/ | 5 | 839 |
|       model_pages/ | 2 | 225 |
|     pill-web-input/ | 2 | 230 |
|     pill-web-look/ | 4 | 811 |
|   voice/ | 8 | 966 |
| tools/ | 0 | 859 |
|   contract-runtime/ | 1 | 48 |
|   glide-export/ | 3 | 811 |
|     tests/ | 1 | 79 |
| ui/ | 0 | 28214 |
|   src/ | 7 | 28214 |
|     corner_column/ | 4 | 585 |
|     daily_driver/ | 3 | 440 |
|     native/ | 8 | 24334 |
|       controller/ | 4 | 689 |
|       footer/ | 8 | 1973 |
|         app_discovery/ | 2 | 325 |
|       icon_paths/ | 1 | 215 |
|       inline_rules/ | 4 | 3983 |
|         card_shell/ | 7 | 1206 |
|         edit_cards/ | 3 | 559 |
|         rule_setup/ | 2 | 190 |
|         rule_targets/ | 2 | 346 |
|         rules_viewer/ | 3 | 514 |
|         usage_card/ | 4 | 689 |
|       model_strip/ | 8 | 2234 |
|         local_pick/ | 3 | 223 |
|         models_icons/ | 2 | 76 |
|         wide_bar/ | 2 | 153 |
|       rest_pill/ | 7 | 1519 |
|       reveal/ | 2 | 46 |
|       settings_pages/ | 8 | 8141 |
|         add_model/ | 6 | 2736 |
|           form/ | 8 | 2014 |
|             file_row/ | 2 | 160 |
|             typing_fields/ | 3 | 570 |
|         browse_models/ | 8 | 1577 |
|           scroll_bar/ | 3 | 201 |
|         one_model/ | 8 | 1879 |
|         typing_tests/ | 1 | 104 |
|       term_hints/ | 4 | 529 |
|       thread/ | 7 | 2758 |
|         column_parts/ | 3 | 630 |
|         reply_thumbs/ | 4 | 921 |
|     pill_probes/ | 8 | 1529 |
|       local_pick/ | 1 | 21 |
|       scroll_bar_facts/ | 2 | 150 |
| voice_rs/ | 0 | 51386 |
|   src/ | 8 | 25411 |
|     app_catalog/ | 8 | 842 |
|     bluetooth_output/ | 5 | 678 |
|     browser_guard_voice/ | 3 | 111 |
|     conversation/ | 4 | 1184 |
|       footer/ | 6 | 448 |
|       rule_footer/ | 1 | 198 |
|     custom_rules/ | 5 | 555 |
|     dialog/ | 7 | 11232 |
|       actions/ | 8 | 1900 |
|       candidates/ | 8 | 577 |
|       model_calls/ | 8 | 756 |
|       quick_add/ | 5 | 277 |
|       rule_edit/ | 8 | 1157 |
|       rule_form/ | 8 | 1205 |
|       setup/ | 5 | 498 |
|       slots/ | 3 | 201 |
|       spec/ | 8 | 2202 |
|         dialogue_flow/ | 4 | 1022 |
|           app_discovery/ | 1 | 51 |
|           true_ladder/ | 4 | 387 |
|         spec_lists/ | 2 | 167 |
|         spec_wording/ | 5 | 195 |
|       term_help/ | 6 | 504 |
|       usage_answers/ | 8 | 1002 |
|     dictation/ | 6 | 897 |
|     harness/ | 7 | 1502 |
|       model_reply/ | 2 | 302 |
|     model_choice/ | 8 | 2416 |
|       add_model/ | 5 | 312 |
|       downloads/ | 4 | 445 |
|       local_runner/ | 2 | 124 |
|       removal/ | 3 | 236 |
|     playbook/ | 7 | 855 |
|       teacher_check/ | 3 | 194 |
|     seal_gate/ | 6 | 777 |
|     settings_exit/ | 2 | 69 |
|     teacher/ | 8 | 1999 |
|       flywheel/ | 8 | 675 |
|       live_state/ | 4 | 276 |
|     times_and_lists/ | 4 | 152 |
|     voice_resample/ | 3 | 148 |
|   tests/ | 8 | 25975 |
|     added_models/ | 6 | 1017 |
|     app_catalog/ | 4 | 463 |
|     app_exit/ | 1 | 105 |
|     bluetooth_output/ | 6 | 1106 |
|     capability_lock/ | 1 | 88 |
|     chat_router_replay/ | 1 | 299 |
|     conversation/ | 1 | 215 |
|     dialogue_spec/ | 7 | 1871 |
|       word_checks/ | 4 | 488 |
|     flywheel/ | 7 | 734 |
|     form_questions/ | 4 | 281 |
|     harness_chat/ | 8 | 957 |
|     kroko_harvest/ | 3 | 342 |
|     ladder_guard/ | 5 | 1048 |
|     live_teacher/ | 8 | 1029 |
|     local_model_pick/ | 5 | 483 |
|     model_bar_guard/ | 5 | 1035 |
|     model_choice/ | 4 | 465 |
|     model_drafts/ | 7 | 1283 |
|     model_fetch_run/ | 2 | 340 |
|     model_list/ | 4 | 418 |
|     model_remove/ | 5 | 555 |
|     model_shows/ | 2 | 310 |
|     multi_turn/ | 6 | 687 |
|     pill_footer_bridge/ | 2 | 196 |
|     playbook/ | 6 | 708 |
|     pomodoro_restart_voice/ | 1 | 159 |
|     quick_add_tab/ | 2 | 328 |
|     reply_variety/ | 2 | 202 |
|     reply_wording/ | 4 | 462 |
|     rule_cards/ | 8 | 1578 |
|       sharing_limits/ | 1 | 55 |
|     setup_dialogue/ | 8 | 2038 |
|       apps/ | 1 | 66 |
|       rule_pick/ | 6 | 488 |
|       slots/ | 2 | 167 |
|     site_candidates/ | 4 | 686 |
|     teacher_reply_check/ | 1 | 51 |
|     term_help/ | 6 | 814 |
|     turn_cancellation/ | 1 | 102 |
|     turn_watchdog/ | 1 | 61 |
|     usage_answers/ | 4 | 566 |
|     v1_guided_editing/ | 4 | 743 |
|     website_rules_voice/ | 5 | 497 |

## 10 biggest files

- src/page-regions/regions.mjs: 350 lines
- cli/tests/guardrails.rs: 349 lines
- glide/tests/guardrails.rs: 349 lines
- tests/ui/native/cards/pill-native-corner-menu.test.mjs: 349 lines
- ui/src/native/app.rs: 349 lines
- ui/src/native/card_flow.rs: 349 lines
- ui/src/native/model_strip/strip_layers.rs: 349 lines
- ui/src/native/thread/reply_thumbs/thumb_row.rs: 349 lines
- voice_rs/src/dialog/actions/turn_steps.rs: 349 lines
- voice_rs/tests/added_models/turn_tests.rs: 349 lines

## Entry points

- audio/tests/aec_frames.rs: test file
- cli/src/main.rs: named main
- cli/tests/arguments.rs: test file
- cli/tests/daily_agent_commands.rs: test file
- cli/tests/guardrails.rs: test file
- cli/tests/launch_agent_paths.rs: test file
- cli/tests/output_modes.rs: test file
- cli/tests/proof_flows/main.rs: test file
- cli/tests/proof_flows/pass_request.rs: test file
- cli/tests/proof_flows/pomodoro.rs: test file
- cli/tests/proof_flows/restart_seal.rs: test file
- cli/tests/proof_flows/unseal_and_prove.rs: test file
- cli/tests/rule_edit.rs: test file
- cli/tests/status_evaluate.rs: test file
- cli/tests/store_atomic.rs: test file
- cli/tests/usage_clock/main.rs: test file
- cli/tests/v1_force_minimize.rs: test file
- cli/tests/v1_rule_ids.rs: test file
- cli/tests/vocabulary_settings/main.rs: test file
- cli/tests/vocabulary_usage_loop/main.rs: test file
- cli/tests/website_rules/browser_discovery.rs: test file
- cli/tests/website_rules/browser_guard_decisions.rs: test file
- cli/tests/website_rules/browser_status_cli.rs: test file
- cli/tests/website_rules/custom_rules_cli.rs: test file
- cli/tests/website_rules/guard_fakes.rs: test file
- cli/tests/website_rules/main.rs: test file
- cli/tests/website_rules/policy_packs_cli.rs: test file
- cli/tests/website_rules/zero_rules_packs.rs: test file
- core/tests/banned_words.rs: test file
- core/tests/capability_lock.rs: test file
- core/tests/limit_sharing.rs: test file
- core/tests/native_schedule.rs: test file
- core/tests/native_seals.rs: test file
- core/tests/native_shape.rs: test file
- core/tests/native_store.rs: test file
- core/tests/native_verifier.rs: test file
- core/tests/native_vocabulary.rs: test file
- core/tests/policy_pack_catalog.rs: test file
- core/tests/pomodoro_schedule.rs: test file
- core/tests/proof_checks/clock_mark.rs: test file
- core/tests/proof_checks/delays.rs: test file
- core/tests/proof_checks/main.rs: test file
- core/tests/proof_checks/password.rs: test file
- core/tests/proof_checks/proof_state.rs: test file
- core/tests/proof_checks/restart.rs: test file
- core/tests/proof_checks/typing.rs: test file
- core/tests/proof_checks/windows.rs: test file
- core/tests/usage_days/main.rs: test file
- core/tests/v1_penalty.rs: test file
- core/tests/v1_rules_migration.rs: test file
- daemon/src/main.rs: named main
- daemon/src/model_ask/main.rs: named main
- daemon/src/model_fetch/main.rs: named main
- daemon/tests/active_site/main.rs: test file
- daemon/tests/cli_and_headless.rs: test file
- daemon/tests/guardrails.rs: test file
- daemon/tests/http_compat/main.rs: test file
- daemon/tests/idle_footprint.rs: test file
- daemon/tests/limit_sharing.rs: test file
- daemon/tests/model_ask/add_tests.rs: test file
- daemon/tests/model_ask/chat_tests.rs: test file
- daemon/tests/model_ask/hub_tests.rs: test file
- daemon/tests/model_ask/key_tests.rs: test file
- daemon/tests/model_ask/main.rs: test file
- daemon/tests/model_ask/rig.rs: test file
- daemon/tests/model_ask/runner_tests.rs: test file
- daemon/tests/model_ask/search_tests.rs: test file
- daemon/tests/model_fetch/added_entry.rs: test file
- daemon/tests/model_fetch/download_steps.rs: test file
- daemon/tests/model_fetch/fixture_model.rs: test file
- daemon/tests/model_fetch/main.rs: test file
- daemon/tests/model_fetch/network_checks.rs: test file
- daemon/tests/model_fetch/test_server.rs: test file
- daemon/tests/policy_and_speech.rs: test file
- daemon/tests/rule_vocabulary/main.rs: test file
- daemon/tests/site_sections/facts_golden.rs: test file
- daemon/tests/site_sections/main.rs: test file
- daemon/tests/site_sections/pomodoro_policy.rs: test file
- daemon/tests/site_sections/routes.rs: test file
- daemon/tests/site_sections/sections.rs: test file
- daemon/tests/time_left.rs: test file
- daemon/tests/wave2.rs: test file
- daemon/tests/wave2/cli_pickup.rs: test file
- daemon/tests/wave2/live_rules.rs: test file
- daemon/tests/wave2/mock_glide.rs: test file
- daemon/tests/wave2/page_facts.rs: test file
- daemon/tests/wave2/policy_packs.rs: test file
- daemon/tests/wave2/verdict_cache.rs: test file
- daemon/tests/worker_lifecycle.rs: test file
- glide/src/bin/glide_cpu_bench/main.rs: named main
- glide/src/msi/tests/attention_parity.rs: test file
- glide/src/msi/tests/blocked_gemm_parity.rs: test file
- glide/src/msi/tests/gemm_parity.rs: test file
- glide/src/msi/tests/metal_archive.rs: test file
- glide/src/msi/tests/metal_gemm.rs: test file
- glide/src/msi/tests/mod.rs: test file
- glide/src/msi/tests/ops_simd_parity.rs: test file
- glide/src/msi/tests/q8_gates/kernel_exactness.rs: test file
- glide/src/msi/tests/q8_gates/mod.rs: test file
- glide/src/msi/tests/q8_gates/q8_file_checks.rs: test file
- glide/src/msi/tests/q8_gates/quant_math.rs: test file
- glide/src/msi/tests/q8_gates/self_contained.rs: test file
- glide/src/msi/tests/q8_gates/workspace_reuse.rs: test file
- glide/src/msi/tests/recorded_speed_reports.rs: test file
- glide/tests/benchmark_smoke.rs: test file
- glide/tests/cli_runner.rs: test file
- glide/tests/guardrails.rs: test file
- glide/tests/harvest_q8.rs: test file
- glide/tests/headless_unit.rs: test file
- glide/tests/lifecycle.rs: test file
- glide/tests/metal_parity.rs: test file
- glide/tests/parity_math/main.rs: test file
- glide/tests/router_bench/bench_runner.rs: test file
- glide/tests/router_bench/case_file.rs: test file
- glide/tests/router_bench/main.rs: test file
- glide/tests/router_bench/model_run.rs: test file
- glide/tests/router_bench/outcome_shape.rs: test file
- glide/tests/rule_vocabulary/main.rs: test file
- glide/tests/standalone_v3/commands.rs: test file
- glide/tests/standalone_v3/folders.rs: test file
- glide/tests/standalone_v3/layout.rs: test file
- glide/tests/standalone_v3/main.rs: test file
- glide/tests/website_speed/custom_rules.rs: test file
- glide/tests/website_speed/main.rs: test file
- glide/tests/website_speed/mod.rs: test file
- glide/tests/website_speed/nsfw_streaming_packs.rs: test file
- glide/tests/website_speed/policy_packs.rs: test file
- installer/install.sh: runs as a script (#!)
- installer/uninstall.sh: runs as a script (#!)
- platform/macos/tests/bundle_facts.rs: test file
- platform/macos/tests/native_host.rs: test file
- tests/__init__.py: test file
- tests/audio/audio-echo-bridge.test.mjs: test file
- tests/audio/rnnoise-onset.test.mjs: test file
- tests/audio/silero-onset.test.mjs: test file
- tests/audio/ten-onset.test.mjs: test file
- tests/audio/webrtc-onset.test.mjs: test file
- tests/collector/clean_summaries.test.mjs: test file
- tests/collector/collection-background.test.mjs: test file
- tests/collector/collector-client.test.mjs: test file
- tests/collector/collector-record.test.mjs: test file
- tests/collector/collector-worker.test.mjs: test file
- tests/js/blocked-page-manifest.test.mjs: test file
- tests/js/blocked-page-scenes.test.mjs: test file
- tests/js/blocked-page-store-safety.test.mjs: test file
- tests/js/countdown-circle.test.mjs: test file
- tests/js/countdown-pill.test.mjs: test file
- tests/js/extension-heartbeat.test.mjs: test file
- tests/js/snail-loader.test.mjs: test file
- tests/js/support/fake-dom-recorder.mjs: test file
- tests/js/website-rules-sync.test.mjs: test file
- tests/mock-element.mjs: test file
- tests/onset-detector-scripts.mjs: test file
- tests/python-runner.mjs: test file
- tests/python/__init__.py: test file
- tests/python/cli/__init__.py: test file
- tests/python/cli/test_addon_runner.py: test file
- tests/python/cli/test_device_cli_preview.py: test file
- tests/python/cli/test_enforcement_loop.py: test file
- tests/python/cli/test_native_passes.py: test file
- tests/ui/native/cards/pill-native-add-form.test.mjs: test file
- tests/ui/native/cards/pill-native-add-model.test.mjs: test file
- tests/ui/native/cards/pill-native-browse-scroll.test.mjs: test file
- tests/ui/native/cards/pill-native-card.test.mjs: test file
- tests/ui/native/cards/pill-native-corner-menu.test.mjs: test file
- tests/ui/native/cards/pill-native-footer.test.mjs: test file
- tests/ui/native/cards/pill-native-model-options.test.mjs: test file
- tests/ui/native/cards/pill-native-term-hints.test.mjs: test file
- tests/ui/native/flow/pill-native-bridge.test.mjs: test file
- tests/ui/native/flow/pill-native-states.test.mjs: test file
- tests/ui/native/flow/pill-native-thread-limits.test.mjs: test file
- tests/ui/native/flow/pill-native-thread.test.mjs: test file
- tests/ui/native/flow/pill-native.test.mjs: test file
- tests/ui/native/input/pill-native-anchor.test.mjs: test file
- tests/ui/native/input/pill-native-footer-chevrons.test.mjs: test file
- tests/ui/native/input/pill-native-hold-rule.test.mjs: test file
- tests/ui/native/input/pill-native-input.test.mjs: test file
- tests/ui/native/input/pill-native-interrupt.test.mjs: test file
- tests/ui/native/model_pages/pill-native-browse-search.test.mjs: test file
- tests/ui/native/model_pages/pill-native-models-page.test.mjs: test file
- tests/ui/native/pill-probe.mjs: test file
- tests/ui/native/rule-card-probe.mjs: test file
- tests/ui/native/rule-cards.test.mjs: test file
- tests/ui/native/rules-layout.test.mjs: test file
- tests/ui/native/target-picker.test.mjs: test file
- tests/ui/native/term-clicks.test.mjs: test file
- tests/ui/native/term-probe.mjs: test file
- tests/ui/native/thread-settle.test.mjs: test file
- tests/ui/pill-web-input/test-pill-bridge.mjs: test file
- tests/ui/pill-web-input/test-pill-input.mjs: test file
- tests/ui/pill-web-look/pill-block-handoff.test.mjs: test file
- tests/ui/pill-web-look/test-pill-mono-palette.mjs: test file
- tests/ui/pill-web-look/test-pill-states.mjs: test file
- tests/ui/pill-web-look/test-pill-timings.mjs: test file
- tests/ui/run-ui-tests.mjs: test file
- tests/voice-script-fixtures.mjs: test file
- tests/voice/barge_in_and_cancel.test.mjs: test file
- tests/voice/instance_echo.test.mjs: test file
- tests/voice/preroll_buffer.test.mjs: test file
- tests/voice/push-to-talk-flow.test.mjs: test file
- tests/voice/serialized_turns.test.mjs: test file
- tests/voice/speech_cadence.test.mjs: test file
- tests/voice/speech_verbalizer.test.mjs: test file
- tests/voice/zero_model_turn.test.mjs: test file
- tools/contract-runtime/check_structure.py: runs as a script (#!)
- tools/glide-export/compare_variants.py: runs as a script (#!)
- tools/glide-export/export_glide.py: runs as a script (#!)
- tools/glide-export/pack_weights.py: runs as a script (#!)
- tools/glide-export/tests/test_export.py: test file
- ui/src/main.rs: named main
- voice_rs/src/dialog/spec/dialogue_flow/app_discovery/app_pick.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/mod.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/schedule_answer.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/target_answer.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/text_turn.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/true_ladder/add_pass.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/true_ladder/kind_answer.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/true_ladder/ladder.rs: test file
- voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs: test file
- voice_rs/src/dialog/spec/fill.rs: test file
- voice_rs/src/dialog/spec/footer.rs: test file
- voice_rs/src/dialog/spec/live_file.rs: test file
- voice_rs/src/dialog/spec/merge.rs: test file
- voice_rs/src/dialog/spec/mod.rs: test file
- voice_rs/src/dialog/spec/model.rs: test file
- voice_rs/src/dialog/spec/pick.rs: test file
- voice_rs/src/dialog/spec/spec_lists/mod.rs: test file
- voice_rs/src/dialog/spec/spec_lists/rotation.rs: test file
- voice_rs/src/dialog/spec/spec_wording/boundary.rs: test file
- voice_rs/src/dialog/spec/spec_wording/clock_words.rs: test file
- voice_rs/src/dialog/spec/spec_wording/counts.rs: test file
- voice_rs/src/dialog/spec/spec_wording/mod.rs: test file
- voice_rs/src/dialog/spec/spec_wording/phrases.rs: test file
- voice_rs/src/dialog/spec/store.rs: test file
- voice_rs/src/main.rs: named main
- voice_rs/tests/added_models/description_tests.rs: test file
- voice_rs/tests/added_models/list_tests.rs: test file
- voice_rs/tests/added_models/local_tests.rs: test file
- voice_rs/tests/added_models/main.rs: test file
- voice_rs/tests/added_models/source_scan.rs: test file
- voice_rs/tests/added_models/turn_tests.rs: test file
- voice_rs/tests/app_catalog/background_filter.rs: test file
- voice_rs/tests/app_catalog/fixtures.rs: test file
- voice_rs/tests/app_catalog/main.rs: test file
- voice_rs/tests/app_catalog/save_race.rs: test file
- voice_rs/tests/app_exit/main.rs: test file
- voice_rs/tests/bluetooth_output/main.rs: test file
- voice_rs/tests/bluetooth_output/mic_choice.rs: test file
- voice_rs/tests/bluetooth_output/muted_reply.rs: test file
- voice_rs/tests/bluetooth_output/reply_wait.rs: test file
- voice_rs/tests/bluetooth_output/stop_then_press.rs: test file
- voice_rs/tests/bluetooth_output/wake_tone.rs: test file
- voice_rs/tests/capability_lock/main.rs: test file
- voice_rs/tests/chat_router_replay/main.rs: test file
- voice_rs/tests/cli_and_headless.rs: test file
- voice_rs/tests/conversation/main.rs: test file
- voice_rs/tests/dialogue_spec/app_question.rs: test file
- voice_rs/tests/dialogue_spec/flows.rs: test file
- voice_rs/tests/dialogue_spec/guardrail.rs: test file
- voice_rs/tests/dialogue_spec/live_file.rs: test file
- voice_rs/tests/dialogue_spec/main.rs: test file
- voice_rs/tests/dialogue_spec/scripted_thread.rs: test file
- voice_rs/tests/dialogue_spec/text_turns.rs: test file
- voice_rs/tests/dialogue_spec/word_checks/approved_sentences.rs: test file
- voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs: test file
- voice_rs/tests/dialogue_spec/word_checks/mod.rs: test file
- voice_rs/tests/dialogue_spec/word_checks/reply_text.rs: test file
- voice_rs/tests/flywheel/file_tests.rs: test file
- voice_rs/tests/flywheel/grader_tests.rs: test file
- voice_rs/tests/flywheel/layout_tests.rs: test file
- voice_rs/tests/flywheel/learn_tests.rs: test file
- voice_rs/tests/flywheel/main.rs: test file
- voice_rs/tests/flywheel/rating_notes.rs: test file
- voice_rs/tests/flywheel/rating_tests.rs: test file
- voice_rs/tests/form_questions/command_tests.rs: test file
- voice_rs/tests/form_questions/main.rs: test file
- voice_rs/tests/form_questions/name_tests.rs: test file
- voice_rs/tests/form_questions/question_tests.rs: test file
- voice_rs/tests/guardrails.rs: test file
- voice_rs/tests/harness_chat/answer_tests.rs: test file
- voice_rs/tests/harness_chat/change_tests.rs: test file
- voice_rs/tests/harness_chat/fallback_tests.rs: test file
- voice_rs/tests/harness_chat/lab.rs: test file
- voice_rs/tests/harness_chat/main.rs: test file
- voice_rs/tests/harness_chat/refusal_tests.rs: test file
- voice_rs/tests/harness_chat/source_scan.rs: test file
- voice_rs/tests/harness_chat/talk_tests.rs: test file
- voice_rs/tests/kroko_harvest/idle.rs: test file
- voice_rs/tests/kroko_harvest/main.rs: test file
- voice_rs/tests/kroko_harvest/parity.rs: test file
- voice_rs/tests/ladder_guard/guided_flows.rs: test file
- voice_rs/tests/ladder_guard/main.rs: test file
- voice_rs/tests/ladder_guard/renamed_names.rs: test file
- voice_rs/tests/ladder_guard/spoken_answers.rs: test file
- voice_rs/tests/ladder_guard/value_flows.rs: test file
- voice_rs/tests/live_teacher/ask_tests.rs: test file
- voice_rs/tests/live_teacher/finder_tests.rs: test file
- voice_rs/tests/live_teacher/harness.rs: test file
- voice_rs/tests/live_teacher/main.rs: test file
- voice_rs/tests/live_teacher/policy_tests.rs: test file
- voice_rs/tests/live_teacher/route_tests.rs: test file
- voice_rs/tests/live_teacher/source_scan.rs: test file
- voice_rs/tests/live_teacher/timeout_tests.rs: test file
- voice_rs/tests/local_model_pick/lab.rs: test file
- voice_rs/tests/local_model_pick/main.rs: test file
- voice_rs/tests/local_model_pick/pick_tests.rs: test file
- voice_rs/tests/local_model_pick/turn_tests.rs: test file
- voice_rs/tests/local_model_pick/worker_tests.rs: test file
- voice_rs/tests/maeve_replies.rs: test file
- voice_rs/tests/model_bar_guard/download_rules.rs: test file
- voice_rs/tests/model_bar_guard/list_look_rules.rs: test file
- voice_rs/tests/model_bar_guard/local_pick_rules.rs: test file
- voice_rs/tests/model_bar_guard/main.rs: test file
- voice_rs/tests/model_bar_guard/pill_rules.rs: test file
- voice_rs/tests/model_choice/greeting_turn_tests.rs: test file
- voice_rs/tests/model_choice/main.rs: test file
- voice_rs/tests/model_choice/model_turn_tests.rs: test file
- voice_rs/tests/model_choice/turn_rig.rs: test file
- voice_rs/tests/model_drafts/draft_tests.rs: test file
- voice_rs/tests/model_drafts/hears_all_tests.rs: test file
- voice_rs/tests/model_drafts/main.rs: test file
- voice_rs/tests/model_drafts/open_rule_tests.rs: test file
- voice_rs/tests/model_drafts/press_tests.rs: test file
- voice_rs/tests/model_drafts/question_tests.rs: test file
- voice_rs/tests/model_drafts/waiting_cards.rs: test file
- voice_rs/tests/model_fetch_run/main.rs: test file
- voice_rs/tests/model_fetch_run/stand_in.rs: test file
- voice_rs/tests/model_list/list_tests.rs: test file
- voice_rs/tests/model_list/main.rs: test file
- voice_rs/tests/model_list/switch_tests.rs: test file
- voice_rs/tests/model_list/turn_tests.rs: test file
- voice_rs/tests/model_remove/built_in_tests.rs: test file
- voice_rs/tests/model_remove/folder_tests.rs: test file
- voice_rs/tests/model_remove/main.rs: test file
- voice_rs/tests/model_remove/rig.rs: test file
- voice_rs/tests/model_remove/rule_tests.rs: test file
- voice_rs/tests/model_shows/main.rs: test file
- voice_rs/tests/model_shows/show_tests.rs: test file
- voice_rs/tests/multi_turn/duration.rs: test file
- voice_rs/tests/multi_turn/main.rs: test file
- voice_rs/tests/multi_turn/presence_reply.rs: test file
- voice_rs/tests/multi_turn/scripted_router.rs: test file
- voice_rs/tests/multi_turn/seals.rs: test file
- voice_rs/tests/multi_turn/topic_switch.rs: test file
- voice_rs/tests/pill_footer_bridge/main.rs: test file
- voice_rs/tests/pill_footer_bridge/stale_picks.rs: test file
- voice_rs/tests/playbook/book_setup.rs: test file
- voice_rs/tests/playbook/hits.rs: test file
- voice_rs/tests/playbook/main.rs: test file
- voice_rs/tests/playbook/open_question_first.rs: test file
- voice_rs/tests/playbook/routes_stale_log.rs: test file
- voice_rs/tests/playbook/turn_ids.rs: test file
- voice_rs/tests/pomodoro_restart_voice/main.rs: test file
- voice_rs/tests/quick_add_tab/fake_daemon.rs: test file
- voice_rs/tests/quick_add_tab/main.rs: test file
- voice_rs/tests/reply_variety/main.rs: test file
- voice_rs/tests/reply_variety/variant_lines.rs: test file
- voice_rs/tests/reply_wording/counts_and_times.rs: test file
- voice_rs/tests/reply_wording/main.rs: test file
- voice_rs/tests/reply_wording/names_and_jargon.rs: test file
- voice_rs/tests/reply_wording/turns.rs: test file
- voice_rs/tests/rule_cards/main.rs: test file
- voice_rs/tests/rule_cards/resume_chip.rs: test file
- voice_rs/tests/rule_cards/rule_descriptions.rs: test file
- voice_rs/tests/rule_cards/setup_labels.rs: test file
- voice_rs/tests/rule_cards/setup_review.rs: test file
- voice_rs/tests/rule_cards/sharing_limits/limit_sharing_form.rs: test file
- voice_rs/tests/rule_cards/staged_edits.rs: test file
- voice_rs/tests/rule_cards/target_intake.rs: test file
- voice_rs/tests/rule_cards/viewer_payload.rs: test file
- voice_rs/tests/setup_dialogue/apps/mod.rs: test file
- voice_rs/tests/setup_dialogue/follow_ups.rs: test file
- voice_rs/tests/setup_dialogue/frame.rs: test file
- voice_rs/tests/setup_dialogue/main.rs: test file
- voice_rs/tests/setup_dialogue/open_questions.rs: test file
- voice_rs/tests/setup_dialogue/rule_names.rs: test file
- voice_rs/tests/setup_dialogue/rule_pick/delete_and_seal.rs: test file
- voice_rs/tests/setup_dialogue/rule_pick/in_view.rs: test file
- voice_rs/tests/setup_dialogue/rule_pick/mod.rs: test file
- voice_rs/tests/setup_dialogue/rule_pick/polite_route.rs: test file
- voice_rs/tests/setup_dialogue/rule_pick/switch_many.rs: test file
- voice_rs/tests/setup_dialogue/rule_pick/which_rules.rs: test file
- voice_rs/tests/setup_dialogue/slots/limit_sharing.rs: test file
- voice_rs/tests/setup_dialogue/slots/mod.rs: test file
- voice_rs/tests/setup_dialogue/snapshot.rs: test file
- voice_rs/tests/setup_dialogue/store_safety.rs: test file
- voice_rs/tests/setup_dialogue/turn_off.rs: test file
- voice_rs/tests/site_candidates/flows.rs: test file
- voice_rs/tests/site_candidates/main.rs: test file
- voice_rs/tests/site_candidates/site_list.rs: test file
- voice_rs/tests/site_candidates/test_rig.rs: test file
- voice_rs/tests/stt_persistent_worker.rs: test file
- voice_rs/tests/teacher_reply_check/main.rs: test file
- voice_rs/tests/term_help/clean_definitions.rs: test file
- voice_rs/tests/term_help/focus_and_urge.rs: test file
- voice_rs/tests/term_help/main.rs: test file
- voice_rs/tests/term_help/replies_and_layout.rs: test file
- voice_rs/tests/term_help/term_menu.rs: test file
- voice_rs/tests/term_help/unknown_word.rs: test file
- voice_rs/tests/turn_cancellation/main.rs: test file
- voice_rs/tests/turn_context_and_pass_k.rs: test file
- voice_rs/tests/turn_watchdog/main.rs: test file
- voice_rs/tests/ui_bridge_and_idle.rs: test file
- voice_rs/tests/usage_answers/fixtures.rs: test file
- voice_rs/tests/usage_answers/full_list_tests.rs: test file
- voice_rs/tests/usage_answers/main.rs: test file
- voice_rs/tests/usage_answers/site_recording_tests.rs: test file
- voice_rs/tests/v1_dialogue_wording.rs: test file
- voice_rs/tests/v1_guided_editing/guided_flow.rs: test file
- voice_rs/tests/v1_guided_editing/main.rs: test file
- voice_rs/tests/v1_guided_editing/rule_payloads.rs: test file
- voice_rs/tests/v1_guided_editing/universal_edit.rs: test file
- voice_rs/tests/website_rules_voice/browser_guard_voice.rs: test file
- voice_rs/tests/website_rules_voice/custom_rules.rs: test file
- voice_rs/tests/website_rules_voice/listing.rs: test file
- voice_rs/tests/website_rules_voice/main.rs: test file
- voice_rs/tests/website_rules_voice/packs.rs: test file
- voice_rs/tests/worker_prespawn.rs: test file

## 5 files imported by the most others

- tests/ui/native/pill-probe.mjs: 29
- tests/python-runner.mjs: 12
- tests/ui/native/rule-card-probe.mjs: 4
- tests/js/support/fake-dom-recorder.mjs: 3
- tests/voice-script-fixtures.mjs: 3

## 5 files that import the most others

- tests/js/countdown-pill.test.mjs: 3
- tests/ui/native/term-clicks.test.mjs: 3
- data/collector/browser/background.js: 2
- data/collector/worker/worker.js: 2
- tests/collector/clean_summaries.test.mjs: 2

## Import rings

No import rings found.
