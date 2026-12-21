# Project overview

342 code files, 32267 lines.

## Folders

| folder | code files here | lines (with sub-folders) |
|---|---|---|
| . | 0 | 32267 |
| audio/ | 0 | 194 |
|   src/ | 2 | 138 |
|   tests/ | 1 | 56 |
| cli/ | 0 | 11652 |
|   src/ | 4 | 3475 |
|     add_block/ | 4 | 476 |
|     delayed_changes/ | 7 | 513 |
|     edit_block/ | 2 | 119 |
|     edit_schedule/ | 2 | 237 |
|     enforcement/ | 4 | 305 |
|     launch_agent/ | 3 | 246 |
|     session/ | 5 | 472 |
|     status/ | 5 | 393 |
|     switch_on/ | 3 | 106 |
|     waiting_changes/ | 4 | 184 |
|   tests/ | 90 | 8177 |
|     add_block_runs/ | 1 | 58 |
|     delay_runs/ | 1 | 327 |
|     edit_runs/ | 1 | 25 |
|     launch_agent_mock/ | 1 | 17 |
|     run_capture/ | 1 | 116 |
|     scratch_folder/ | 1 | 59 |
|     settings_builder/ | 1 | 89 |
| core/ | 0 | 10075 |
|   src/ | 2 | 5767 |
|     blocks/ | 6 | 369 |
|     config/ | 8 | 1210 |
|     config_diff/ | 7 | 614 |
|     config_time/ | 4 | 280 |
|     decision/ | 5 | 242 |
|     delayed_changes/ | 5 | 589 |
|     domain/ | 8 | 662 |
|     edit_block/ | 2 | 93 |
|     edit_schedule/ | 3 | 319 |
|     io/ | 3 | 593 |
|     models/ | 1 | 230 |
|     sessions/ | 4 | 201 |
|     sites/ | 2 | 58 |
|     status/ | 1 | 20 |
|     switch_on/ | 2 | 37 |
|     waiting_changes/ | 2 | 51 |
|   tests/ | 42 | 4308 |
|     block_builder/ | 1 | 52 |
|     corpus_zips/ | 1 | 135 |
|     delay_sets/ | 1 | 86 |
|     extension_cases/ | 1 | 84 |
|     vector_files/ | 1 | 27 |
|     zip_writer/ | 1 | 139 |
| tests/ | 47 | 4646 |
| ui/ | 0 | 639 |
|   src/ | 1 | 72 |
|   web/ | 3 | 567 |
|     styles/ | 2 | 222 |
| voice/ | 9 | 5061 |
|   audio_io/ | 9 | 1270 |
|     push_to_talk/ | 1 | 192 |
|   memory/ | 1 | 70 |
|   normalization/ | 1 | 327 |
|   request_state/ | 4 | 479 |
|   routing/ | 1 | 85 |
|   session/ | 5 | 926 |
|   stt/ | 2 | 184 |

## 10 biggest files

- voice/session/runtime.py: 349 lines
- voice/assistant.py: 344 lines
- voice/audio_io/capture_gate.py: 343 lines
- core/src/config/strict_fields.rs: 334 lines
- voice/llm_router.py: 331 lines
- cli/tests/delay_runs/mod.rs: 327 lines
- voice/normalization/speech_text.py: 327 lines
- voice/intent_validation.py: 320 lines
- voice/session/query_flow.py: 316 lines
- cli/tests/voice_phrases.rs: 294 lines

## Entry points

- audio/tests/aec_frames.rs: test file
- cli/src/main.rs: named main
- cli/tests/add_block_arguments.rs: test file
- cli/tests/add_block_device.rs: test file
- cli/tests/add_block_door.rs: test file
- cli/tests/add_block_draft.rs: test file
- cli/tests/add_block_file.rs: test file
- cli/tests/add_block_phone.rs: test file
- cli/tests/add_block_refused.rs: test file
- cli/tests/add_block_repeat.rs: test file
- cli/tests/add_block_replace.rs: test file
- cli/tests/add_block_runs/mod.rs: test file
- cli/tests/add_block_write.rs: test file
- cli/tests/cancel_arguments.rs: test file
- cli/tests/cancel_atomic_save.rs: test file
- cli/tests/cancel_draft.rs: test file
- cli/tests/cancel_files.rs: test file
- cli/tests/cancel_free.rs: test file
- cli/tests/cancel_repeat.rs: test file
- cli/tests/cancel_write.rs: test file
- cli/tests/clock_at_the_edge.rs: test file
- cli/tests/delay_arguments.rs: test file
- cli/tests/delay_atomic_save.rs: test file
- cli/tests/delay_files.rs: test file
- cli/tests/delay_runs/mod.rs: test file
- cli/tests/edit_block_draft.rs: test file
- cli/tests/edit_block_wait.rs: test file
- cli/tests/edit_block_write.rs: test file
- cli/tests/edit_errors.rs: test file
- cli/tests/edit_phone.rs: test file
- cli/tests/edit_runs/mod.rs: test file
- cli/tests/edit_settle.rs: test file
- cli/tests/edit_status.rs: test file
- cli/tests/edit_support.rs: test file
- cli/tests/edit_waiting_conflicts.rs: test file
- cli/tests/enforcement_decisions.rs: test file
- cli/tests/enforcement_loop.rs: test file
- cli/tests/enforcement_startup.rs: test file
- cli/tests/launch_agent_control.rs: test file
- cli/tests/launch_agent_install.rs: test file
- cli/tests/launch_agent_mock/mod.rs: test file
- cli/tests/launch_agent_plist.rs: test file
- cli/tests/launch_agent_status.rs: test file
- cli/tests/launch_agent_uninstall.rs: test file
- cli/tests/parked_change_support.rs: test file
- cli/tests/real_add_block.rs: test file
- cli/tests/real_cancel.rs: test file
- cli/tests/real_delay.rs: test file
- cli/tests/real_edit_block.rs: test file
- cli/tests/real_enforcement.rs: test file
- cli/tests/real_launch_agent.rs: test file
- cli/tests/real_program.rs: test file
- cli/tests/real_schedule_edit.rs: test file
- cli/tests/real_status.rs: test file
- cli/tests/real_switch_on.rs: test file
- cli/tests/run_capture/mod.rs: test file
- cli/tests/schedule_edit_draft.rs: test file
- cli/tests/schedule_edit_errors.rs: test file
- cli/tests/schedule_edit_save.rs: test file
- cli/tests/schedule_edit_settle.rs: test file
- cli/tests/schedule_edit_waiting.rs: test file
- cli/tests/scratch_folder/mod.rs: test file
- cli/tests/session_arguments.rs: test file
- cli/tests/session_command.rs: test file
- cli/tests/session_lengths.rs: test file
- cli/tests/session_output.rs: test file
- cli/tests/settings_builder/mod.rs: test file
- cli/tests/settings_store.rs: test file
- cli/tests/settings_test_support.rs: test file
- cli/tests/settle_halfway.rs: test file
- cli/tests/settle_land.rs: test file
- cli/tests/settle_recheck.rs: test file
- cli/tests/settle_waiting.rs: test file
- cli/tests/status_arguments.rs: test file
- cli/tests/status_command.rs: test file
- cli/tests/status_device.rs: test file
- cli/tests/status_file.rs: test file
- cli/tests/status_next_change.rs: test file
- cli/tests/status_output.rs: test file
- cli/tests/status_support.rs: test file
- cli/tests/status_waiting.rs: test file
- cli/tests/status_waiting_file.rs: test file
- cli/tests/status_waiting_json.rs: test file
- cli/tests/status_zone.rs: test file
- cli/tests/switch_off_draft.rs: test file
- cli/tests/switch_off_park.rs: test file
- cli/tests/switch_off_refused.rs: test file
- cli/tests/switch_off_repeat.rs: test file
- cli/tests/switch_off_write.rs: test file
- cli/tests/switch_on_arguments.rs: test file
- cli/tests/switch_on_atomic_save.rs: test file
- cli/tests/switch_on_draft.rs: test file
- cli/tests/switch_on_files.rs: test file
- cli/tests/switch_on_free.rs: test file
- cli/tests/switch_on_missing.rs: test file
- cli/tests/switch_on_parked.rs: test file
- cli/tests/switch_on_repeat.rs: test file
- cli/tests/switch_on_write.rs: test file
- cli/tests/voice_phrases.rs: test file
- core/tests/block_builder/mod.rs: test file
- core/tests/block_draft.rs: test file
- core/tests/block_draft_rules.rs: test file
- core/tests/block_off_zip.rs: test file
- core/tests/block_on_zip.rs: test file
- core/tests/cancel_waiting.rs: test file
- core/tests/canonical.rs: test file
- core/tests/corpus.rs: test file
- core/tests/corpus_zips/mod.rs: test file
- core/tests/decision_cover.rs: test file
- core/tests/decision_next_change.rs: test file
- core/tests/decision_reading.rs: test file
- core/tests/decision_report.rs: test file
- core/tests/decision_rules.rs: test file
- core/tests/delay_sets/mod.rs: test file
- core/tests/device_block.rs: test file
- core/tests/edit_block_coverage.rs: test file
- core/tests/edit_block_plan.rs: test file
- core/tests/edit_waiting_format.rs: test file
- core/tests/errors.rs: test file
- core/tests/extension_cases/mod.rs: test file
- core/tests/extension_compat.rs: test file
- core/tests/extension_loosening.rs: test file
- core/tests/extension_schema.rs: test file
- core/tests/hostile_input.rs: test file
- core/tests/instant_seal.rs: test file
- core/tests/keys.rs: test file
- core/tests/local_time_text.rs: test file
- core/tests/loosening.rs: test file
- core/tests/no_clock_reads.rs: test file
- core/tests/schedule_edit_plan.rs: test file
- core/tests/schedule_edit_rule.rs: test file
- core/tests/schedule_edit_safety.rs: test file
- core/tests/schedule_overnight_regression.rs: test file
- core/tests/schedule_waiting_format.rs: test file
- core/tests/session_rule.rs: test file
- core/tests/site_coverage.rs: test file
- core/tests/site_matching.rs: test file
- core/tests/status_next_flip.rs: test file
- core/tests/switch_off_plan.rs: test file
- core/tests/switch_on_plan.rs: test file
- core/tests/timed_session.rs: test file
- core/tests/utc_moment_form.rs: test file
- core/tests/vector_files/mod.rs: test file
- core/tests/waiting_file.rs: test file
- core/tests/waiting_for_target.rs: test file
- core/tests/zip_write.rs: test file
- core/tests/zip_writer/mod.rs: test file
- tests/audio-echo-bridge.test.mjs: test file
- tests/barge_in_and_cancel.test.mjs: test file
- tests/bench_llm.py: test file
- tests/clean_summaries.test.mjs: test file
- tests/instance_echo.test.mjs: test file
- tests/mock-element.mjs: test file
- tests/onset-detector-scripts.mjs: test file
- tests/preroll_buffer.test.mjs: test file
- tests/push-to-talk-flow.test.mjs: test file
- tests/python-runner.mjs: test file
- tests/rnnoise-onset.test.mjs: test file
- tests/serialized_turns.test.mjs: test file
- tests/silero-onset.test.mjs: test file
- tests/speech_cadence.test.mjs: test file
- tests/speech_verbalizer.test.mjs: test file
- tests/ten-onset.test.mjs: test file
- tests/test_capture_gate.py: test file
- tests/test_continuation_window.py: test file
- tests/test_conversation.py: test file
- tests/test_device_cli_preview.py: test file
- tests/test_idle_unload.py: test file
- tests/test_intent_router.py: test file
- tests/test_intent_validation.py: test file
- tests/test_lazy_load.py: test file
- tests/test_llm_config.py: test file
- tests/test_llm_server_diagnostics.py: test file
- tests/test_local_llm_eval.py: test file
- tests/test_pipelined_chunking.py: test file
- tests/test_push_to_talk_flow.py: test file
- tests/test_query_flow.py: test file
- tests/test_request_state.py: test file
- tests/test_runtime_busy.py: test file
- tests/test_runtime_confirmation.py: test file
- tests/test_session_logs.py: test file
- tests/test_settings_setup.py: test file
- tests/test_speech_cleanup.py: test file
- tests/test_voice_request_eval.py: test file
- tests/test_warm_cache.py: test file
- tests/turn_taking_ui.test.mjs: test file
- tests/ui_bridge.test.mjs: test file
- tests/ui_confirmation.test.mjs: test file
- tests/ui_rendering.test.mjs: test file
- tests/ui_states.test.mjs: test file
- tests/ui_voice_ipc.test.mjs: test file
- tests/voice-script-fixtures.mjs: test file
- tests/webrtc-onset.test.mjs: test file
- tests/zero_model_turn.test.mjs: test file
- ui/src/main.rs: named main
- ui/web/index.html: named index
- voice/audio_io/__init__.py: named __init__

## 5 files imported by the most others

- tests/python-runner.mjs: 14
- ui/web/app.js: 6
- voice/stt/stt_lifecycle.py: 4
- tests/mock-element.mjs: 3
- tests/test_conversation.py: 3

## 5 files that import the most others

- voice/assistant.py: 12
- voice/llm_router.py: 3
- tests/clean_summaries.test.mjs: 2
- tests/speech_cadence.test.mjs: 2
- tests/speech_verbalizer.test.mjs: 2

## Import rings

No import rings found.
