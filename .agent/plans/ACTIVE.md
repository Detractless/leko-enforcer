# Active plan: one "### <path>" entry per new code file (format: .agent/plans/TEMPLATE.md)
<!-- contract-required -->
This project builds new features under contracts (.agent/contracts/<feature>.md). A new code file needs an entry here whose
Feature has an open contract and whose Criterion names one of that contract's acceptance criteria.

### voice/stt/dictation/background_dictation.py
**Purpose:** Process bounded recording segments in a dedicated background worker with fallback accounting.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n PipelinedChunker voice/stt` shows the existing chunker decodes synchronously and has no live capture integration.
**Failure paths:** Empty input produces no transcript, and a queue overflow or decode failure marks the recording for complete fallback.
**Criterion:** AC-001: A long recording begins Kroko decoding before release without blocking the audio callback.

### voice/stt/dictation/capture_adapter.py
**Purpose:** Connect recording frames and completed turns to the bounded background dictation worker.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n PushToTalkDetector voice/audio_io/push_to_talk` shows the protected detector collects complete turns without a background decoder.
**Failure paths:** Empty captures are ignored, cancelled generations are discarded, and overflow retains the complete recording for fallback.
**Criterion:** AC-005: Queue overflow or worker failures use the complete recording instead of routing partial text.
**Split justification:** Frame capture adaptation and worker decoding have separate responsibilities and failure paths.

### voice/stt/dictation/integration.py
**Purpose:** Coordinate capture setup, shared model access, final assembly, and safe full-turn fallback.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n transcribe_audio voice/core/assistant.py` shows the current path normalizes a completed full turn without segment lifecycle handling.
**Failure paths:** Missing workers use the original transcript path, and decoding failures fall back without routing partial text.
**Criterion:** AC-004: Raw segment text is normalized once after joining, including expressions across boundaries.
**Split justification:** Backend integration and final transcript assembly are separate from capture adaptation and worker scheduling.

### voice/stt/dictation/runtime_bridge.py
**Purpose:** Handle completed voice turns and connect background results to the existing response worker.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n on_handsfree_speech voice/session/runtime.py` shows that transcription and routing currently share an almost full runtime file.
**Failure paths:** Empty, superseded, or failed recordings are not routed, and failed background decoding uses the complete recording.
**Criterion:** AC-003: Release and re-hold yield one ordered final transcript and at most one router submission.
**Split justification:** Turn dispatch is separate from capture adaptation, segmentation, and model lifecycle management.

### voice/stt/dictation/evaluation.py
**Purpose:** Compare retained full-turn and background recognition using supplied recordings and reference text.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n BackgroundDictation voice/stt/dictation` shows no comparative recording evaluation.
**Failure paths:** Invalid audio is rejected and segmentation failures are reported as fallback, never as a successful segmented result.
**Criterion:** AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings.
**Split justification:** Measurement and reporting are independent of live capture and routing.

### voice/stt/dictation/cpu_benchmark.py
**Purpose:** Replay identical reference audio through Kroko on multiple CPU devices and report comparable timings and errors.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n 'from voice.core import assistant' voice/stt/dictation` shows the evaluation CLI imports the live assistant and measures one recording without device or corpus fingerprints.
**Failure paths:** Invalid recordings and missing references stop the run. Failed background recognition includes the complete fallback cost.
**Criterion:** AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings.
**Split justification:** The portable CLI runs independently of the live microphone and UI dependencies.

### .github/workflows/dictation-benchmark.yml
**Purpose:** Run full-turn and background benchmarks on Linux and Windows with identical corpus and model, then publish comparable reports.
**Feature:** kroko-background-dictation
**Existing code checked:** `.github/workflows/structure.yml` only triggers on another branch and has no manual, Python, or Windows steps; `voice/stt/dictation/cpu-benchmark.md` documents the portable runner and its shared corpus.
**Failure paths:** A missing HF token, incomplete model download, or mismatched corpus/model fingerprints fails the job instead of publishing a comparison.
**Criterion:** AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings.

### ui/src/web/kroko-background-dictation/query-preview.js
**Purpose:** Cut long dictated queries to a short preview with an ellipsis and a corner-tab Show more button.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -rn card-query ui/src/web` shows the query bubble holds plain text with no preview or expansion control.
**Failure paths:** Empty or short queries render without a button; expanding restores the full text and the button switches to Show less.
**Criterion:** AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings.
**Split justification:** Preview rendering is separate from the rest of the pill UI event loop and keeps pill.js under the file-size limit.

### src/blocker-extension/ui/scenes.js
**Purpose:** Render and animate the offline Climber and Gardener scenes with scene selection and visibility pause.
**Feature:** native-leko-blocked-page
**Existing code checked:** `grep -rn 'requestAnimationFrame' src/blocker-extension` shows no animation loop in the extension, while the finalized mockup holds both SVG scenes and their players in one 1325-line file.
**Failure paths:** A missing scene or caption falls back to the other scene, and a hidden tab pauses animation instead of running it.
**Criterion:** AC-011: Both scenes are a one-to-one offline port of the user supplied mockup, including SVG structure, captions, and motion, with no remote resources.
**Split justification:** Scene animation is separate from page markup and styling, and keeps every touched file well under 350 lines.

### src/blocker-extension/ui/patrick-hand-regular.woff2
**Purpose:** Provide the bundled handwriting font for both captions without a network request.
**Feature:** native-leko-blocked-page
**Existing code checked:** `grep -rn 'fonts.googleapis\|cdn' src/blocker-extension` finds no external font today, and the mockup loads Patrick Hand from Google Fonts.
**Failure paths:** A missing or corrupt font falls back to a local handwriting or sans font with no request.
**Criterion:** AC-001: The page loads offline, ships Patrick Hand locally with its license, and uses no CDN or remote font.

### src/blocker-extension/ui/patrick-hand-ofl.txt
**Purpose:** Carry the SIL Open Font License text for the bundled Patrick Hand font.
**Feature:** native-leko-blocked-page
**Existing code checked:** `rtk ls src/blocker-extension` shows no license or font files in the extension.
**Failure paths:** A missing license fails the store-safety test even when the font loads.
**Criterion:** AC-001: The page ships the local font and its SIL OFL license without a CDN.

### src/blocker-extension/ui/icons/icon-16.png
**Purpose:** Supply the 16 pixel store and toolbar icon for MV3 packaging.
**Feature:** native-leko-blocked-page
**Existing code checked:** `src/blocker-extension/manifest.json` has no icons block and no PNG assets exist in the repository.
**Failure paths:** A missing or wrong-sized icon fails the manifest check before store packaging.
**Criterion:** AC-007: The MV3 manifest has icons, a Firefox gecko id, and documented host permissions for Unlisted CWS and AMO.

### src/blocker-extension/ui/icons/icon-48.png
**Purpose:** Supply the 48 pixel store and extension management icon for MV3 packaging.
**Feature:** native-leko-blocked-page
**Existing code checked:** `src/blocker-extension/manifest.json` has no icons block and no PNG assets exist in the repository.
**Failure paths:** A missing or wrong-sized icon fails the manifest check before store packaging.
**Criterion:** AC-007: The MV3 manifest has icons, a Firefox gecko id, and documented host permissions for Unlisted CWS and AMO.

### src/blocker-extension/ui/icons/icon-128.png
**Purpose:** Supply the 128 pixel store icon for MV3 packaging.
**Feature:** native-leko-blocked-page
**Existing code checked:** `src/blocker-extension/manifest.json` has no icons block and no PNG assets exist in the repository.
**Failure paths:** A missing or wrong-sized icon fails the manifest check before store packaging.
**Criterion:** AC-007: The MV3 manifest has icons, a Firefox gecko id, and documented host permissions for Unlisted CWS and AMO.

### tests/js/blocked-page-store-safety.test.mjs
**Purpose:** Verify the blocked page has no external resources, no innerHTML, local font and license, theme support, visibility pause, and reduced motion.
**Feature:** native-leko-blocked-page
**Existing code checked:** `tests/js/` does not exist yet and `src/blocker-extension/ui/blocked.html` currently hard-codes a dark card with buttons.
**Failure paths:** A CDN link, remote font, innerHTML write, hidden-tab animation, or missing license fails the test.
**Criterion:** AC-001: The page loads offline, uses no innerHTML, ships the local font and license, follows prefers-color-scheme, pauses when hidden, and reduces motion.

### tests/js/blocked-page-scenes.test.mjs
**Purpose:** Verify both scenes match the finalized mockup, captions, scene selection, page-only rendering, local page open, and directory safety.
**Feature:** native-leko-blocked-page
**Existing code checked:** No extension tests exist, and `blocked.html` is never opened by any extension code.
**Failure paths:** A missing scene detail, wrong caption, repeated page open, or domain text on the page fails the test.
**Criterion:** AC-011: Both scenes are a one-to-one offline port of the finalized mockup with exact SVG details, motion, and captions.
**Split justification:** Scene assertions are separate from store-safety and manifest assertions so each test file stays small.

### tests/js/blocked-page-manifest.test.mjs
**Purpose:** Verify the MV3 manifest has icons, a Firefox gecko id, documented host permissions, and local web accessible resources.
**Feature:** native-leko-blocked-page
**Existing code checked:** `src/blocker-extension/manifest.json:1` is MV3 but has no icons block, no gecko id, and no permission notes.
**Failure paths:** A missing icon, missing gecko id, or undocumented broad permission fails the manifest test.
**Criterion:** AC-007: The manifest is ready for Unlisted CWS and Firefox AMO with icons, gecko id, and documented host permissions.

### tests/ui/pill-block-handoff.test.mjs
**Purpose:** Verify one rich block event produces one spoken explanation and one reply card in the pill UI.
**Feature:** native-leko-blocked-page
**Existing code checked:** `ui/src/main.rs:210` only emits a blocked state and `pill.js:307` shows it for 2.2 seconds with no card or speech.
**Failure paths:** A second card, missing speech, or missing domain and reason fails the test.
**Criterion:** AC-005: The floating pill turns one local block event into one deterministic spoken explanation and reply card with a cooldown.

### tests/python/cli/test_blocked_page.py
**Purpose:** Verify block event payloads, rule reason safety, protected-path hashes, and the planned directory caps.
**Feature:** native-leko-blocked-page
**Existing code checked:** `tests/python/cli/` has seven immediate entries and the five protected digest tests pin 66 files with one shared hash.
**Failure paths:** A hostile reason becomes markup, a protected path outside the approved scope changes, or the directory reaches nine entries.
**Criterion:** AC-006: Domain and reason reach the pill card but never the page, with Pass unlocking left in CLI and pill.
**Split justification:** Handoff and protected-path assertions are combined to keep `tests/python/cli/` at eight immediate entries.

### tests/js/website-rules-sync.test.mjs
**Purpose:** Verify extension policy caching, DNR dynamic rules, fast refresh, allow-only priority, and immediate Pass unblocking.
**Feature:** native-leko-website-rules-sync
**Existing code checked:** `grep -rn 'declarativeNetRequest' src/blocker-extension` finds no DNR use, so instant request-time blocking is not implemented yet.
**Failure paths:** A stale cache keeps a block after a Pass, a catch-all blocks localhost, or a navigation waits for the classifier again.
**Criterion:** AC-003: Blocked domains are stopped at request time with declarativeNetRequest dynamic rules and land on ui/blocked.html without document_idle evaluation.
**Split justification:** Policy sync assertions are separate from scene and manifest assertions so tests/js stays within its entry cap.

### tests/wae-daemon/test_website_policy_endpoint.py
**Purpose:** Verify the daemon v2 policy endpoint, version stream, handoff payload, headless behavior, and bad-file recovery.
**Feature:** native-leko-website-rules-sync
**Existing code checked:** `grep -rn 'api/policy' src/daemon` finds no policy endpoint, so browser blocking still depends on /api/evaluate.
**Failure paths:** A corrupt rules file wipes the last good policy, a version stream stalls, or a test mutates the working checkout.
**Criterion:** AC-001: A local policy endpoint returns the current v2 website block set, rule names, deadlines, remaining time, and active passes with no eight second dependency.
**Split justification:** Endpoint tests are separate from CLI and blocked-page tests so each directory stays at or below eight entries.

### cli/src/daily_driver/mod.rs
**Purpose:** Group the daily-driver CLI modules in one feature folder so existing role folders stay at eight entries.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git ls-files cli/src` lists arguments.rs, clock.rs, lib.rs, main.rs and the commands and services folders, with no daily_driver folder yet.
**Failure paths:** An install with no write flag changes nothing, a settings write with an invalid value is rejected before any file changes, and a missing config uses defaults without overwriting data.
**Criterion:** AC-001: agent install, uninstall, and status manage one canonical set of three LaunchAgents.

### cli/src/daily_driver/launch_agents.rs
**Purpose:** Generate, preview, and atomically install the three canonical LaunchAgent plists with test hooks.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git grep -n -e LimitLoadToSessionType installer cli` shows no Aqua session type and only the single enforcer plist template today.
**Failure paths:** A dry preview leaves the LaunchAgents folder untouched, a second install produces identical bytes, and an unrelated existing plist is refused instead of overwritten.
**Criterion:** AC-001: agent install, uninstall, and status manage one canonical set of three LaunchAgents.
**Split justification:** Plist generation, binary symlinks, and config writing have separate failure paths and stay under the file cap.

### cli/src/daily_driver/binaries.rs
**Purpose:** Install and remove symlinked CLI binaries in a configurable bin directory without stale copies.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git grep -n -e bin_dir cli installer` finds no configurable bin directory hook in the current installer.
**Failure paths:** A missing source binary is reported, an existing unrelated target is not replaced, and uninstall removes only symlinks install created.
**Criterion:** AC-004: A single clean install entry point places leko and leko-pill on a configurable bin dir with symlinks.
**Split justification:** Binary placement is separate from plist generation and config writing.

### cli/src/daily_driver/pill_config.rs
**Purpose:** Read and atomically update pill-config.json with validated theme, anchor, quiet timer, and threshold values.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git grep -n -e pill-config.json cli ui` shows the pill reads this file but the CLI never writes it.
**Failure paths:** A corrupt file falls back to defaults without being overwritten, invalid enum values are rejected before writing, and a crash leaves the previous file readable.
**Criterion:** AC-005: A CLI settings command reads and atomically updates pill-config.json with --json output and no partial writes.
**Split justification:** Config writes have different failure paths from plist and symlink installation.

### cli/src/daily_driver/commands.rs
**Purpose:** Dispatch agent install, uninstall, and status plus settings updates with consistent stdout and --json output.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git grep -n -e settings cli/src/arguments.rs` shows settings is listed as a command but has no nested subcommand parsing.
**Failure paths:** A wrong or missing argument prints usage and exits non-zero, --json emits only machine readable JSON, and a repeated write says what happened.
**Criterion:** AC-001: agent install, uninstall, and status manage one canonical set of three LaunchAgents.
**Split justification:** Command dispatch is separate from plist, symlink, and config mechanics.

### ui/src/daily_driver/mod.rs
**Purpose:** Group the pill hot reload modules so ui/src stays below the file cap and main.rs shrinks.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git ls-files ui/src` lists main.rs, state.rs, timer_poll.rs, move_mode.rs, card.rs, and native_input.rs, with no daily_driver folder yet.
**Failure paths:** A missing config keeps the last good values, an invalid anchor is ignored, and a failed position clear leaves the saved coordinates intact.
**Criterion:** AC-006: leko-pill hot-reloads theme, quiet timer, and timer threshold from pill-config.json without restarting.
**Split justification:** Config refresh and the background poll are separate from UI state and input handling.

### ui/src/daily_driver/settings_refresh.rs
**Purpose:** Snapshot pill settings, detect which fields changed, and apply theme or anchor changes without a restart.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git grep -n -e dataset.theme ui/src/main.rs` shows theme and anchor are applied only at startup in the initialization script.
**Failure paths:** A missing or corrupt config keeps the last good values, a theme-only change preserves the saved position, and an anchor change clears it once.
**Criterion:** AC-006: leko-pill hot-reloads theme, quiet timer, and timer threshold from pill-config.json without restarting.
**Split justification:** Refresh logic is separate from the thread that reads config on a timer.

### ui/src/daily_driver/poll.rs
**Purpose:** Run the 250 ms pill settings poll in a helper module and report only changed fields.
**Feature:** native-leko-daily-driver
**Existing code checked:** `git grep -n -e 250 ui/src/main.rs` shows the settings poll and its sleep are inline in main.rs, which is 347 lines long.
**Failure paths:** A missing events file produces no event, an unchanged config emits nothing, and a failed read keeps the previous snapshot.
**Criterion:** AC-006: leko-pill hot-reloads theme, quiet timer, and timer threshold from pill-config.json without restarting.
**Split justification:** The polling thread is separate from change detection and application.

### voice/routing/glide/config.py
**Purpose:** Resolve engine selection, stock model directory, and private decision log path from environment variables.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n LEKO_ENABLE_LLM_ROUTER voice/routing/deterministic_router.py` shows only the LLM flag, with no GLiDE or decision log configuration.
**Failure paths:** An unknown engine name falls back to deterministic, a missing model directory uses the local cache, and a test override keeps the log out of the app-support dir.
**Criterion:** AC-002: GlideDecisionEngine loads stock weights from LEKO_GLIDE_MODEL_DIR or the local cache with no tuned checkpoint.
**Split justification:** Configuration is separate from classification and from log writing.

### voice/routing/glide/prompts.py
**Purpose:** Hold the verbatim Pass K classifier questions and option labels with no brand names.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n -e 'scope gate' -e 'literal command' /Users/calibro/.t3/scratch/glide-eval/run_pass_k.py` shows the verified prompts live only in scratch runners.
**Failure paths:** A renamed label or softened question breaks the frozen replay, and a brand name in a prompt changes stock model behavior.
**Criterion:** AC-018: A frozen replay reproduces the Pass K results on the unchanged fixtures.
**Split justification:** Verbatim prompt data is separate from the engine that sends it and the stages that interpret it.

### voice/routing/glide/engine.py
**Purpose:** Define the DecisionEngine interface, stock GLiDE implementation, deterministic adapter, and test injection.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n '^class' voice/routing` finds no engine interface, while src/daemon/decision_engine.py is a separate safety classifier.
**Failure paths:** A missing model falls back to deterministic, a mock engine avoids GPU and network, and an invalid engine name never loads weights.
**Criterion:** AC-003: A mock DecisionEngine can be injected at the routing entry point so a whole voice turn runs with zero GPU and zero network calls.
**Split justification:** Engine lifecycle is separate from prompt data and stage logic.

### voice/routing/glide/pivot.py
**Purpose:** Detect pivots, strip pivot words, handle standalone cancels, and clear pending action on weak abort.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n pivot voice/routing` finds no pivot logic, while scratch Pass K implements extraction in run_pass_j.py.
**Failure paths:** An empty stripped payload is ignored, a cancel acts immediately, and a weak abort clears pending action without losing the draft.
**Criterion:** AC-005: A weak-moment pullback routes to pivot_abort_immediate_exit, clears pending_action, and preserves active_draft.
**Split justification:** Pivot preprocessing is separate from the tiered classifier stages that consume its payload.

### voice/routing/glide/stages.py
**Purpose:** Run scope gate, post split, tier loops, capability guard, and borderline literal guard.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n -e 'tier1_outcome' -e 'none_of_these' voice/routing` finds no tiered routing, and Pass K thresholds live only in scratch.
**Failure paths:** A narrow margin loops back once, dual none ejects only closed branches, and a missing retry callback never blocks the reply.
**Criterion:** AC-006: The scope gate exits early only when out_of_scope_or_gibberish wins above probability 0.50.
**Split justification:** Tiered classification is separate from the guards that consume its outcome.

### voice/routing/glide/guards.py
**Purpose:** Implement draft, recent, seal choice, seal method, and question phrasing guards with entity injection.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n -e 'gate0_draft' -e 'stage_seal' voice/routing` finds no gate implementations, though query_flow handles pending requests.
**Failure paths:** A self-contained request keeps its own target, a stale entity is ignored, and a question phrased command is verified.
**Criterion:** AC-011: last_entities is injected only when the downstream intent needs a target not already extracted from the current utterance.
**Split justification:** Multi-turn guards are separate from the single-turn stages and from turn state storage.

### voice/routing/glide/decision_log.py
**Purpose:** Append one atomic JSON line per routing decision to a private configurable log.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n -e 'session_log' -e 'decision_log' voice/session` shows session logs already use private local files with partial-write protection.
**Failure paths:** A crash leaves the old file intact, a corrupt line is skipped, and a test path override avoids production storage.
**Criterion:** AC-016: Each live routing decision is appended as one JSON line with a test-overridable path.
**Split justification:** Logging is separate from decision computation and from model lifecycle.

### voice/session/turn_context/context.py
**Purpose:** Hold per-turn assistant state in RAM with a bounded TTL after speech finishes.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n -e 'pending_action' -e 'last_assistant_reply' voice/session` shows state lives only in the conversation object with no TTL.
**Failure paths:** Expiry drops stale entities, a new session starts empty, and no transcript is written to disk.
**Criterion:** AC-012: TurnContext holds five state fields in RAM for 45 to 60 seconds after Maeve finishes speaking, then expires without writing to disk.
**Split justification:** State expiry is separate from draft construction and verification selection.

### voice/session/turn_context/draft_builder.py
**Purpose:** Pre-fill missing fields, ask for seal choice, and preserve draft state across glossary questions.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n -e 'normalize_written_text' -e 'REQUEST_UPDATE_TOOL' voice` shows ITN and field extraction already exist but no guided builder.
**Failure paths:** A volunteered field is not re-asked, a glossary answer keeps the draft, and a missing seal choice gets one question.
**Criterion:** AC-013: DraftBuilder pre-fills from existing extraction and answers a canonical glossary question mid-draft without losing draft state.
**Split justification:** Draft construction is separate from turn state expiry and verification style selection.

### voice/session/turn_context/verification.py
**Purpose:** Decide when verification is required and rotate through three non-repeating complete-sentence styles.
**Feature:** native-leko-glide-router
**Existing code checked:** `rg -n -e 'verify' -e 'confirmation' voice/session/query_flow.py` shows confirmations are tied to pending actions with no style rotation.
**Failure paths:** Low-risk actions execute immediately, a high-impact one-shot is verified, the last style never repeats, and aborts are never verified.
**Criterion:** AC-015: Verification runs only on the four trigger classes, rotates Styles A, B, and C, and never runs after a weak-moment abort.
**Split justification:** Verification policy is separate from the guard classifiers and from the draft state machine.


### tools/glide-export/export_glide.py
**Purpose:** Export stock GLiDE-0.4B ModernBERT backbone and readout head to FP16 and INT8 ONNX with disk-space cleanup and atomic manifest generation.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e onnx -e export tools` shows only contract-runtime/check_structure.py and no ONNX model exporter.
**Failure paths:** Insufficient free disk space aborts before exporting, missing source snapshots fail closed, and FP32 intermediates are removed after conversion.
**Criterion:** AC-001: Offline export tooling outside the shipped Rust runtime exports stock fastino/GLiDE-0.4B to ONNX, checks disk space, and deletes FP32 intermediates cleanly.

### tools/glide-export/compare_variants.py
**Purpose:** Compare PyTorch BF16, ONNX FP16, and ONNX INT8 variants across probability parity, RSS memory, reload speed, and EP latency.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e compare_variants -e glide-export tools` returns no matches in tools.
**Failure paths:** Missing model files, invalid JSONL fixtures, or parity threshold breaches return non-zero exit codes without modifying models.
**Criterion:** AC-001: Offline export tooling outside the shipped Rust runtime exports stock fastino/GLiDE-0.4B to ONNX, checks disk space, and deletes FP32 intermediates cleanly.
**Split justification:** Parity and benchmark comparison across exported variants is separate from model graph export and quantization.

### glide/src/types.rs
**Purpose:** Define configuration, execution provider selection, manifest metadata, request/result structs, and error types for leko-glide.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e GlideConfig -e ExecutionProvider core cli ui audio` finds no existing GLiDE Rust types.
**Failure paths:** Invalid config values, missing manifest keys, or empty option maps return structured DecisionError values.
**Criterion:** AC-002: leko-glide formats choice and noul prompts identically to stock GLiDE-0.4B and computes softmax probabilities and margin.

### glide/src/prompt.rs
**Purpose:** Render quick-empty-think-medium-v1 chat prompts and choice/noul option blocks matching stock GLiDE-0.4B.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e quick-empty-think -e Prompter core cli ui audio` finds no Rust prompt builder.
**Failure paths:** Empty criteria maps or option counts exceeding 255 fail cleanly with DecisionError.
**Criterion:** AC-002: leko-glide formats choice and noul prompts identically to stock GLiDE-0.4B and computes softmax probabilities and margin.

### glide/src/tokenizer.rs
**Purpose:** Load ModernBERT tokenizer.json with middle truncation and left padding for single and batched ONNX inputs.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e tokenizers -e trunc_head core cli ui audio` finds no Rust tokenizer wrapper.
**Failure paths:** Missing or corrupt tokenizer.json files return DecisionError without panicking or writing disk files.
**Criterion:** AC-002: leko-glide formats choice and noul prompts identically to stock GLiDE-0.4B and computes softmax probabilities and margin.

### glide/src/scoring.rs
**Purpose:** Implement the mockable Scorer trait, temperature-scaled f64 softmax, and choice/noul probability and margin scoring.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e score_choice -e score_noul core cli ui audio` finds no Rust GLiDE scorer.
**Failure paths:** Non-finite logits, mismatched option counts, or empty slices return explicit scoring errors.
**Criterion:** AC-006: Headless unit tests using synthetic fixtures and a mock scorer pass in CI with zero weights, GPU, or network.

### glide/src/lifecycle.rs
**Purpose:** Manage ONNX Runtime sessions, configurable idle unload, background 1 MiB page-cache warming, SHA-256 verification, and RSS measurement.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e warm_model_file -e idle_timeout core cli ui audio` finds no ONNX lifecycle loader.
**Failure paths:** Missing model files, SHA-256 mismatches, or unloaded sessions fail closed or reload atomically without leaking RAM.
**Criterion:** AC-004: GlideEngine unloads its ort::Session after a configurable idle timeout and triggers a 1 MiB OS page-cache pre-warm.

### glide/src/website_verdict.rs
**Purpose:** Run 3-tier streaming, nsfw, and policy-pack website verdict trees with shadow_mode false and non-overridable nsfw invariants.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e TUNED_TREE -e evaluate_pack core cli ui audio` finds no Rust website verdict evaluator.
**Failure paths:** Empty page summaries, invalid pack configs, or classifier failures propagate without enabling shadow mode or bypassing nsfw.
**Criterion:** AC-003: Full 328-case Pass K voice parity and website-verdict parity match src/daemon/decision_engine.py.

### glide/src/pass_k/prompts.rs
**Purpose:** Store verbatim Pass K voice routing questions, option descriptions, and pivot regex patterns in Rust.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e SCOPE_QUESTION -e LITERAL_GUARD core cli ui audio` finds no Rust Pass K prompt definitions.
**Failure paths:** Invalid regex compilation or missing branch gate mappings are prevented at compile/init time.
**Criterion:** AC-003: Full 328-case Pass K voice parity and website-verdict parity match src/daemon/decision_engine.py.

### glide/src/pass_k/pivot.rs
**Purpose:** Detect standalone cancel phrases and strip pre-pivot clauses with at least two non-filler words in zero milliseconds.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e extract_post_pivot_payload -e STANDALONE_CANCELS core cli ui audio` finds no Rust pivot detector.
**Failure paths:** Empty strings, filler-only prefixes, and empty post-pivot payloads exit safely without classifier calls.
**Criterion:** AC-003: Full 328-case Pass K voice parity and website-verdict parity match src/daemon/decision_engine.py.

### glide/src/pass_k/guards.rs
**Purpose:** Implement gate0_draft, gate0_recent, stage_seal_choice, stage_seal_method, and question-phrasing guards.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e gate0_draft -e stage_seal_method core cli ui audio` finds no Rust guard stage functions.
**Failure paths:** Narrow margins, negative lock polarity, or empty utterances fall back to safe non-mutating outcomes.
**Criterion:** AC-003: Full 328-case Pass K voice parity and website-verdict parity match src/daemon/decision_engine.py.

### glide/src/pass_k/stages.rs
**Purpose:** Execute scope gate, post split, Tier 1/2 loopback, capability guard, borderline literal guard, and pivot routing.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e verified_tier1 -e scope_tier1 core cli ui audio` finds no Rust Pass K stage router.
**Failure paths:** Low-margin classifications trigger single loopback or literal guard probes and never execute unverified mutations.
**Criterion:** AC-003: Full 328-case Pass K voice parity and website-verdict parity match src/daemon/decision_engine.py.

### glide/src/pass_k/mod.rs
**Purpose:** Expose the Pass K voice routing pipeline modules and shared TurnRouteOutcome types.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e TurnRouteOutcome -e route_turn core cli ui audio` finds no Rust Pass K module root.
**Failure paths:** Unsupported gate names default safely to deterministic surface grammar checks without mutating state.
**Criterion:** AC-003: Full 328-case Pass K voice parity and website-verdict parity match src/daemon/decision_engine.py.

### glide/src/bin/glide_eval_cli.rs
**Purpose:** Provide the JSON-lines stdin/stdout CLI runner for choice, noul, Pass K, website verdicts, and benchmarking.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e glide-eval-cli -e glide_eval_cli core cli ui audio` finds no existing GLiDE CLI binary.
**Failure paths:** Bad CLI flags, malformed JSON lines, or missing model files print errors to stderr and exit non-zero cleanly.
**Criterion:** AC-007: The glide-eval-cli JSON-lines runner reads requests on stdin, writes JSON verdicts to stdout, and handles empty or bad input safely.

### glide/src/lib.rs
**Purpose:** Export public leko-glide API modules for prompt rendering, tokenization, scoring, lifecycle management, Pass K, and website verdicts.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e leko_glide -e GlideEngine core cli ui audio` finds no existing GLiDE library crate.
**Failure paths:** Invalid configuration, missing weights, or scoring errors surface via DecisionError without panicking.
**Criterion:** AC-002: leko-glide formats choice and noul prompts identically to stock GLiDE-0.4B and computes softmax probabilities and margin.

### glide/src/model_store.rs
**Purpose:** Resolve local ONNX model directories, verify SHA-256 manifests, stream 1 MiB OS page-cache warming, and measure physical memory footprint.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e validate_model_dir -e process_phys_footprint_bytes glide/src` shows lifecycle.rs exceeds the 350-line cap when combining storage verification and session lifecycle.
**Failure paths:** Missing directories, empty assets, or SHA-256 mismatches fail closed without overwriting disk files.
**Criterion:** AC-004: GlideEngine unloads its ort::Session after a configurable idle timeout and triggers a 1 MiB OS page-cache pre-warm.
**Split justification:** On-disk manifest verification and OS footprint probing are separate from ONNX Runtime session lifecycle management.

### glide/src/pass_k/pivot_route.rs
**Purpose:** Execute Pass K pivot reversal routing, stage-cancel fast exits, and read-only info routing after pivot payload extraction.
**Feature:** native-leko-glide-rust
**Existing code checked:** `rg -n -e route_pivot glide/src/pass_k` shows stages.rs exceeds the 350-line cap when holding both Tier 1/2 verification and pivot reversal routing.
**Failure paths:** Empty post-pivot payloads and stage cancels exit immediately with zero classifier calls, and weak-moment aborts mark weak_moment_abort true.
**Criterion:** AC-003: Full 328-case Pass K voice parity and website-verdict parity match src/daemon/decision_engine.py.
**Split justification:** Post-pivot reversal routing is separate from standard scope and Tier 1/2 loopback verification.

### daemon/src/lib.rs
**Purpose:** Export leko-daemon modules for HTTP/SSE serving, in-process leko-core policy evaluation, spoken block copy, and exits-when-idle AI workers.
**Feature:** native-leko-rust-daemon
**Existing code checked:** `rg -n -e leko_daemon -e GlideWorker core cli ui glide` finds no existing Rust daemon crate.
**Failure paths:** Invalid configuration, missing rules, or worker failures surface as structured HTTP/JSON errors without panicking.
**Criterion:** AC-001: leko-daemon serves drop-in HTTP/SSE compatibility on 127.0.0.1:8765 for all extension and runtime endpoints.

### daemon/src/main.rs
**Purpose:** Parse CLI flags (--port, --help) and run the axum HTTP/SSE leko-daemon server with graceful shutdown.
**Feature:** native-leko-rust-daemon
**Existing code checked:** `rg -n -e leko-daemon core cli ui glide` finds no existing daemon binary entrypoint.
**Failure paths:** Invalid CLI flags print usage to stderr and exit non-zero; port bind errors exit cleanly without touching live services.
**Criterion:** AC-006: leko-daemon CLI flags and headless integration tests run with mock workers and zero port-8765 conflicts.

### daemon/src/policy.rs
**Purpose:** Evaluate v2 rules, schedules, usage limits, and passes via leko-core, format spoken block copy, and write block-handoff.json atomically.
**Feature:** native-leko-rust-daemon
**Existing code checked:** `rg -n -e format_block_speech -e emit_block_handoff core cli` finds no Rust spoken block formatter or handoff writer.
**Failure paths:** Missing settings.zip returns empty fail-safe policy; missing handoff parent dirs are created and debounced at 3.0s.
**Criterion:** AC-002: leko-daemon evaluates v2 rules via leko-core, formats spoken block sentences, and atomically writes block-handoff.json.

### daemon/src/workers.rs
**Purpose:** Manage exits-when-idle GlideWorker and LlamaWorker child processes with 1 MiB OS page-cache pre-warming and parallel pre-spawn.
**Feature:** native-leko-rust-daemon
**Existing code checked:** `rg -n -e LlamaWorker -e GlideWorker core cli glide` finds no Rust exits-when-idle child worker manager.
**Failure paths:** Worker crashes or timeouts clean up child processes, return structured errors, and re-warm page cache on exit.
**Criterion:** AC-003: GlideWorker and LlamaWorker spawn on demand, exit after idle timeout, pre-warm OS page cache, and pre-spawn in parallel.

### daemon/src/evaluate.rs
**Purpose:** Run domain-purpose gating, 3600s domain_cache, extract-single-page.mjs, tesseract OCR, LFM3 summarization, GLiDE trees, and evaluations.jsonl logging.
**Feature:** native-leko-rust-daemon
**Existing code checked:** `rg -n -e domain_cache -e evaluate_page core cli glide` finds no Rust page evaluation pipeline.
**Failure paths:** Concurrent URL evaluations deduplicate in-flight work; subprocess timeouts or missing packs fail closed or skip safely.
**Criterion:** AC-001: leko-daemon serves drop-in HTTP/SSE compatibility on 127.0.0.1:8765 for all extension and runtime endpoints.

### daemon/src/server.rs
**Purpose:** Implement the axum HTTP/SSE router, CORS headers, /api/policy-events SSE stream, and JSON error responses.
**Feature:** native-leko-rust-daemon
**Existing code checked:** `rg -n -e policy-events -e block-handoff core cli glide` finds no Rust HTTP/SSE server for port 8765.
**Failure paths:** Invalid JSON returns 400 invalid_json; unknown paths return 404 not_found with CORS headers preserved.
**Criterion:** AC-001: leko-daemon serves drop-in HTTP/SSE compatibility on 127.0.0.1:8765 for all extension and runtime endpoints.

### voice_rs/src/lib.rs
**Purpose:** Export leko-voice modules for UI bridge, exits-when-idle workers, TurnContext, ITN, and calm Maeve replies.
**Feature:** native-leko-rust-voice
**Existing code checked:** `rg -n -e leko_voice -e TurnContext core cli ui glide daemon` finds no existing Rust voice runtime crate.
**Failure paths:** Invalid config, missing models, or worker errors surface cleanly without panicking or touching audio hardware.
**Criterion:** AC-001: leko-voice runs the Option B idle-RAM host with leko-pill JSON events, handoff polling, and TTS RMS levels.

### voice_rs/src/main.rs
**Purpose:** Parse leko-voice CLI flags (--ui, --help) and run the native voice runtime loop.
**Feature:** native-leko-rust-voice
**Existing code checked:** `rg -n -e leko-voice core cli ui glide daemon` finds no existing leko-voice binary entrypoint.
**Failure paths:** Bad CLI flags print usage to stderr and exit non-zero; missing UI binary degrades safely.
**Criterion:** AC-006: leko-voice CLI flags and headless unit/integration tests run with mock backends and zero audio hardware.

### voice_rs/src/ui_bridge.rs
**Purpose:** Emit leko-pill JSON events, poll block-handoff.json every 0.2s, compute 40ms TTS RMS levels, and measure physical footprint.
**Feature:** native-leko-rust-voice
**Existing code checked:** `rg -n -e emit_rms_level -e _consume_block_handoff core cli ui` finds no Rust UI bridge.
**Failure paths:** Missing or malformed block-handoff.json is ignored without overwriting; zeroed PCM yields 0.0 RMS.
**Criterion:** AC-001: leko-voice runs the Option B idle-RAM host with leko-pill JSON events, handoff polling, and TTS RMS levels.

### voice_rs/src/workers.rs
**Purpose:** Pre-spawn glide-eval-cli on ptt_start, manage exits-when-idle SttBackend and TtsBackend workers, and pre-warm OS page cache.
**Feature:** native-leko-rust-voice
**Existing code checked:** `rg -n -e SttBackend -e TtsBackend core cli ui glide daemon` finds no Rust voice worker traits.
**Failure paths:** Worker crashes or missing weights fall back cleanly and trigger 1 MiB sequential page-cache pre-warming on exit.
**Criterion:** AC-002: Pressing the pill pre-spawns glide-eval-cli while speaking, and workers exit after idle timeout with 1 MiB pre-warm.

### voice_rs/src/turn_context.rs
**Purpose:** Maintain 45-60s in-RAM TurnContext, DraftBuilder, Selective Verification Styles A/B/C, and atomic decision_log.jsonl append.
**Feature:** native-leko-rust-voice
**Existing code checked:** `rg -n -e DraftBuilder -e decision_log core cli ui glide` finds no Rust TurnContext or DraftBuilder.
**Failure paths:** Expired TTL resets state without disk writes; corrupt decision_log.jsonl lines never overwrite prior entries.
**Criterion:** AC-003: leko-voice implements Pass K router, TurnContext TTL, DraftBuilder, Selective Verification, and decision_log.jsonl.

### voice_rs/src/spoken_to_written.rs
**Purpose:** Normalize spoken English numbers, ordinals, and units into written text for DraftBuilder and STT post-processing.
**Feature:** native-leko-rust-voice
**Existing code checked:** `rg -n -e normalize_written_text core cli ui glide` finds no Rust ITN normalizer.
**Failure paths:** Empty or non-numeric strings pass through unchanged without panicking.
**Criterion:** AC-003: leko-voice implements Pass K router, TurnContext TTL, DraftBuilder, Selective Verification, and decision_log.

### voice_rs/src/replies.rs
**Purpose:** Route voice turns through Pass K and leko-core, wiring Maeve's calm non-action replies and single Parakeet retry.
**Feature:** native-leko-rust-voice
**Existing code checked:** `rg -n -e weak_moment_abort -e coaching_or_venting core cli ui daemon` finds no Rust Maeve reply router.
**Failure paths:** Gibberish triggers at most one Parakeet retry; weak_moment_abort stays silent and clears pending_action.
**Criterion:** AC-004: Maeve's calm non-action replies are wired directly to speech with single Parakeet retry and mid-draft preservation.

### glide/src/msi/metal/gemm.rs
**Purpose:** Encode the Metal GEMM dispatch in one place and check the kernel against a CPU f64 reference.
**Feature:** glide-metal-gemm
**Existing code checked:** `grep -n dispatch_gemm glide/src/msi/metal/forward.rs` shows the GEMM dispatch is a closure inside the 332-line forward with no kernel-level test.
**Failure paths:** No Metal device skips the test; a shape that is not a tile multiple is bounds-checked in the kernel and covered by the edge shapes.
**Criterion:** AC-001: The Metal GEMM kernel matches a CPU f64 reference fed the same half-rounded inputs within 1e-5 relative max-abs, on every model shape and on edge shapes.

### glide/src/msi/metal/scratch.rs
**Purpose:** Own the reused Metal upload and scratch buffers so forward.rs keeps only the layer loop.
**Feature:** glide-metal-gemm
**Existing code checked:** `grep -n -e "struct Scratch" -e RETAIN_BYTES glide/src/msi/metal/forward.rs` shows the buffers live inside the 332-line forward file.
**Failure paths:** A forward bigger than the kept size gets one-off buffers that are freed after; a failed allocation returns a runtime error.
**Criterion:** AC-003: After the GEMM dispatch moves to gemm.rs and the scratch buffers move to scratch.rs, a reused Metal runner still gives logits bit-identical to a fresh runner.
**Split justification:** gemm.rs encodes GEMM dispatches; buffer sizing, grow-on-demand reuse and the lock held per forward are a separate job, and forward.rs must drop under 349 lines.

### voice_rs/src/dictation/mod.rs
**Purpose:** Declare the Kroko dictation modules and expose the one-shot and persistent speech-to-text entry points.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -rn "mod dictation" voice_rs/src` finds no dictation module; voice_rs/src already holds 8 files, so new code needs a subfolder.
**Failure paths:** Only module declarations and re-exports; a missing module fails the release build, never at runtime.
**Criterion:** AC-010: Kroko decoding uses one worker and the recognizer remains loaded during decoding; the Phonon fallback remains selectable.
**Split justification:** The folder needs its own mod.rs because voice_rs/src is at the 8 file limit enforced by tests/guardrails.rs.

### voice_rs/src/dictation/oneshot.rs
**Purpose:** Hold the existing one-shot sherpa-onnx-offline spawn, WAV write and output parse moved out of audio.rs.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -n -e "fn run_sherpa_offline" -e "fn write_wav_16k_mono" voice_rs/src/audio.rs` shows the one-shot path inside the 348-line audio.rs.
**Failure paths:** Missing binary, timeout, cancel or unparsable output return an error string exactly as before the move.
**Criterion:** AC-010: Kroko decoding uses one worker and the recognizer remains loaded during decoding; the Phonon fallback remains selectable.
**Split justification:** audio.rs has 2 lines of room and owns mic capture; the one-shot spawn becomes the fallback of the persistent worker, a separate job.

### voice_rs/src/dictation/sherpa_ffi.rs
**Purpose:** Load the sherpa-onnx C API library at runtime and wrap recognizer create, stream decode and result calls.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -rn -e SherpaOnnxCreateOfflineRecognizer -e dlopen voice_rs/src` finds no binding to the sherpa C API.
**Failure paths:** A missing library or symbol returns an error and the client falls back to the one-shot path; a null recognizer is an error, never a crash.
**Criterion:** AC-010: Kroko decoding uses one worker and the recognizer remains loaded during decoding; the Phonon fallback remains selectable.
**Split justification:** The unsafe FFI layer and its config layout are separate from the worker loop and the client so the unsafe code stays in one small file.

### voice_rs/src/dictation/worker_main.rs
**Purpose:** Run the persistent Kroko worker loop behind leko-voice --stt-worker, keeping one recognizer loaded across requests.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -rn -e stt-worker -e stt_worker voice_rs/src` finds no worker mode; every turn spawns sherpa-onnx-offline and reloads the model.
**Failure paths:** A bad request header or closed stdin ends the worker; a decode error writes an error line so the client falls back for that turn.
**Criterion:** AC-010: Kroko decoding uses one worker and the recognizer remains loaded during decoding; the Phonon fallback remains selectable.
**Split justification:** The child-process side of the pipe protocol runs in another process from the client and shares no state with it.

### voice_rs/src/dictation/persistent.rs
**Purpose:** Client that spawns, feeds, cancels, reaps and falls back from the persistent Kroko worker for each turn.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -n -e "fn is_loaded" -e "fn unload" voice_rs/src/workers.rs` shows SherpaOnnxSttWorker always reports not loaded and keeps no child.
**Failure paths:** Spawn failure, 15 s timeout, worker exit or bad reply kill and reap the child, then decode that turn with the one-shot path; cancel kills and reaps.
**Criterion:** AC-010: Kroko decoding uses one worker and the recognizer remains loaded during decoding; the Phonon fallback remains selectable.
**Split justification:** workers.rs is at 343 lines and holds the Glide worker; the STT child lifecycle is its own job with its own protocol.

### voice_rs/src/dictation/idle_gate.rs
**Purpose:** Track in-flight STT requests and last use so the idle unload never kills a worker mid-decode.
**Feature:** kroko-background-dictation
**Existing code checked:** `grep -rn -e IdleGate -e maybe_unload_if_idle voice_rs/src` shows only the Glide idle unload at main.rs:274 and workers.rs:257.
**Failure paths:** A held request guard makes the unload skip; a guard dropped by a panic still decrements, so the worker can unload later.
**Criterion:** AC-010: Kroko decoding uses one worker and the recognizer remains loaded during decoding; the Phonon fallback remains selectable.
**Split justification:** The gate is a small reusable counter and clock shared by the client and the UI loop, separate from process handling.

### voice_rs/src/isolation/mod.rs
**Purpose:** Decide per turn whether speaker isolation runs natively, through the Python kill switch, or not at all.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn isolate_and_verify_speaker voice_rs/src` shows the isolation call lives only in ui_bridge.rs and replies.rs, with no isolation module.
**Failure paths:** A missing voiceprint, model file or short recording returns the unchanged turn; any native failure fails open and never starts Python.
**Criterion:** AC-011: `LEKO_ISOLATION_NATIVE=0` sends every turn back to today's Python spawn; with the native path on, no talk-venv process starts.
**Split justification:** The routing entry point is separate from the Python path, the worker process and the client so each failure path stays small.

### voice_rs/src/isolation/oneshot.rs
**Purpose:** Keep today's talk-venv Python isolation spawn, unchanged, as the emergency path behind the kill switch.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -n talk-venv voice_rs/src/ui_bridge.rs` shows the Python spawn and its inline script sit inside ui_bridge.rs, which is at 340 lines.
**Failure paths:** Missing Python, a failed WAV write, a spawn error or the 10 s timeout fail open; cancel kills and reaps the child.
**Criterion:** AC-011: `LEKO_ISOLATION_NATIVE=0` sends every turn back to today's Python spawn; with the native path on, no talk-venv process starts.
**Split justification:** ui_bridge.rs is near the 350 line limit and the Python spawn is its own job with its own child process.

### voice_rs/src/isolation/alkove_files.rs
**Purpose:** Load the three alkove model files with size and sha256 checks and load or reload the user's voiceprint.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn -e alkove-0.5.0 -e voiceprint.json voice_rs/src` hits only isolation/oneshot.rs (lines 34, 36, 50), which passes the voiceprint path to the Python script and never reads models or parses the print, so there is no native loader to reuse.
**Failure paths:** A missing, wrong-size or wrong-hash model, or a missing, corrupt or foreign voiceprint returns a plain error so the worker reports not ready.
**Criterion:** AC-004: A missing, wrong-size or wrong-hash model file, a missing or corrupt voiceprint, a print from another Timbre model, or a worker that dies halfway through a request lets the turn go on unisolated (today's fail-open) with one plain log line, within the 10 s limit, and never starts Python.
**Split justification:** File checks and voiceprint parsing are separate from the request loop and from the verdict math.

### voice_rs/src/isolation/worker_main.rs
**Purpose:** Run the leko-voice --isolation-worker child that keeps alkove models loaded and isolates each request.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn isolation-worker voice_rs/src` finds no isolation worker mode; every turn spawns Python and reloads the models.
**Failure paths:** Bad arguments or a malformed request write one stderr error and exit non-zero; an empty recording replies REJECT.
**Criterion:** AC-013: Bad arguments, a malformed request or an empty recording never crash the worker: bad input gets an error line on stderr and a non-zero exit, an empty recording gets a plain REJECT line on stdout, and the turn goes on unisolated.
**Split justification:** The child side of the pipe protocol runs in another process from the client and shares no state with it.

### voice_rs/src/isolation/verdict.rs
**Purpose:** Compute the MATCH or REJECT verdict, chunk gating and 16-bit rounding exactly as numpy does in the script.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn -e 0.008 -e 0.003 voice_rs/src` shows the thresholds exist only inside the inline Python script string.
**Failure paths:** Empty input gives RMS 0 and a REJECT; non-finite samples are clipped like numpy so no panic is possible.
**Criterion:** AC-002: The verdict math (RMS, ratio, the 0.008 and 0.20 thresholds, the 640-sample gate at 0.003, the 16-bit rounding) matches numpy bit for bit.
**Split justification:** The pure math is tested bit for bit on its own, apart from any process or file handling.

### voice_rs/src/isolation/worker_client.rs
**Purpose:** Spawn, feed, cancel, idle-unload and reap the isolation worker child from the UI process.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn spawn_worker voice_rs/src` shows only the STT client spawns a worker child; nothing spawns an isolation worker.
**Failure paths:** Spawn failure, the 10 s timeout, worker exit or a bad reply kill and reap the child and fail open; cancel kills and reaps.
**Criterion:** AC-005: Push-to-talk start launches the worker in the background; at most one worker runs, and a turn that arrives before the worker is ready waits for it instead of starting a second.
**Split justification:** The client life cycle is its own job, separate from the worker process and the per-turn routing.

### voice_rs/src/isolation/stream_feed.rs
**Purpose:** Feed mic samples to the warm isolation worker during the hold so release only waits for the tail.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -n -e "fn stop" -e samples voice_rs/src/audio.rs` shows MicCapture hands its samples out only when recording stops.
**Failure paths:** A cold worker, gain not 1, a prefix mismatch, cancel or a new press drops the stream and the turn uses the batch request.
**Criterion:** AC-007: Isolating during the hold gives the same output and verdict as the batch path on gain-1 turns, fed in 50 ms blocks and also after a cold start whose first push is a 1.5 s backlog.
**Split justification:** The feeder thread and its offsets are separate from the client process handling and the batch request path.

### voice_rs/src/isolation/worker_reply.rs
**Purpose:** Read and wait for the isolation worker's reply lines and isolated samples on the client side.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn recv_timeout voice_rs/src` hits dictation/persistent.rs:81 and workers.rs:262, which wait for JSON lines from the STT and Glide workers and cannot read a text line followed by raw samples, and isolation/worker_client.rs, whose reply reader moves into this file.
**Failure paths:** A closed pipe, a bad line, an oversize or short sample block, the time limit or cancel each return a plain failure that kills the child, and the turn fails open.
**Criterion:** AC-004: A missing, wrong-size or wrong-hash model file, a missing or corrupt voiceprint, a print from another Timbre model, or a worker that dies halfway through a request lets the turn go on unisolated (today's fail-open) with one plain log line, within the 10 s limit, and never starts Python.
**Split justification:** worker_client.rs is near the 350 line limit once the idle gate and prespawn land; the pipe reader is its own job, apart from the child life cycle.

### voice_rs/tests/isolation_worker/clip_fixtures.rs
**Purpose:** Load the 4 probe clips, name verdicts and hash audio for the isolation test target.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rln -e "fn turn_input" -e "fn sha_i16" voice_rs/tests` hits only tests/isolation_worker/main.rs, whose clip helpers move into this file.
**Failure paths:** A missing or non-16 kHz fixture panics with the file path so the test fails loudly instead of passing on empty audio.
**Criterion:** AC-001: Native isolation gives the same verdict and the same isolated 16-bit audio (same SHA-256) as today's Python path on the 3 s cut, 01-short, 02-medium and 03-long.
**Split justification:** main.rs must hold the worker life cycle tests named by the contract and would pass 350 lines with the clip helpers in it.

### voice_rs/tests/isolation_worker/stream_fixtures.rs
**Purpose:** Feed a clip through a mic buffer or the raw worker pipe as a hold stream, and look up the batch result it must match.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn -e MicSamples -e OP_PUSH voice_rs/tests` finds nothing; no test feeds a hold stream yet.
**Failure paths:** A stream that never starts, a feeder that never catches up (20 s limit) or a worker that sends no verdict panics with the clip name so the test fails loudly.
**Criterion:** AC-007: Isolating during the hold gives the same output and verdict as the batch path on gain-1 turns, fed in 50 ms blocks and also after a cold start whose first push is a 1.5 s backlog.
**Split justification:** streaming.rs must hold the 4 contract tests (stream match, fallback, speed probe, gain gate) and would pass 350 lines with the stream helpers in it.

### voice_rs/tests/isolation_worker/turn_timing.rs
**Purpose:** Time one clip's isolation turn for the speed probe: today's Python spawn, the native batch request, the stream during the hold, and release-to-text with the STT worker.
**Feature:** speaker-isolation-worker
**Existing code checked:** `grep -rn "release_to_text\|fn time_turn" voice_rs/tests` finds only the STT probe's own release-to-text loop in `stt_persistent_worker.rs`, which has no isolation step; `streaming.rs` holds the Python-only timing loop this file takes over.
**Failure paths:** A verdict that changes between runs, a stream that is dropped on a gain-1 turn, or STT text that differs between Python-isolated and native-isolated audio panics with the clip name.
**Criterion:** AC-009: A speed probe records cold, warm median and p95 isolation time per clip before and after, and 01-short release-to-isolated on a gain-1 turn is at most 50 ms warm median.
**Split justification:** streaming.rs holds the 4 contract tests and the footprint probe; with the per-path timing loops it would pass 350 lines.

### glide/src/bin/glide_cpu_bench/main.rs
**Purpose:** Entry point of `glide-cpu-bench`: reads the command (`manifest`, `parity`, `bench`) and its flags, prints a usage line on bad input, and returns the exit code.
**Feature:** x86-parity-bench-baseline
**Existing code checked:** `grep -rn -e glide-cpu-bench -e "fn usage" glide/src glide/Cargo.toml` finds only `glide_eval_cli.rs`, a JSON-lines scorer with no bench, parity or manifest command.
**Failure paths:** An unknown command or flag, a missing flag value, `--runs 0` or a negative number prints the usage line on stderr and exits non-zero with nothing on stdout.
**Criterion:** AC-004: `glide-cpu-bench bench --runs N --threads physical|all|4` runs 1 warm-up pass and N timed passes and prints one JSON line per pass, then one summary line.
**Split justification:** Argument reading and exit codes for all three commands are one job; each command lives in its own file so none passes 350 lines.

### glide/src/bin/glide_cpu_bench/manifest.rs
**Purpose:** The `manifest` command: writes `manifest.json` (format version 1, bare file names, byte size and sha256) for a folder holding the packed model, `tokenizer.json` and `decision_config.json`.
**Feature:** x86-parity-bench-baseline
**Existing code checked:** `grep -rn -e ManifestFileEntry -e sha256_file glide/src tools/glide-export` finds the loader's reader and `sha256_file`, which this file reuses, and no writer.
**Failure paths:** A missing folder or a missing one of the three files is an error on stderr, exit non-zero, and no manifest is written; a second run writes the same bytes.
**Criterion:** AC-003: `glide-cpu-bench manifest --model-dir DIR` writes a `manifest.json` that the normal loader accepts with the sha256 check on.
**Split justification:** Writing the manifest needs no model load and no threads; it is a separate command from the scoring ones in parity.rs and bench.rs.

### glide/src/bin/glide_cpu_bench/parity.rs
**Purpose:** The `parity` command: scores the 12 regression pages on `--ep cpu` at full precision, compares each with the saved M4 reference, and with `--write-reference` saves that reference.
**Feature:** x86-parity-bench-baseline
**Existing code checked:** `grep -rn -e facts_blob_regression_pages -e round3 glide/src glide/tests` finds only the rounded 3-decimal path in `website_verdict.rs` and the Metal speed test in `benchmark_smoke.rs`; neither keeps full precision or compares with a reference.
**Failure paths:** A missing model, a reference with a different page count, an unknown page, changed page text, a score that is not a number, a flipped verdict or a difference over 0.02 all exit non-zero with the reason on stderr.
**Criterion:** AC-006: `glide-cpu-bench parity` prints each page's verdict and absolute difference and exits 0 only when all 12 verdicts match and every difference is 0.02 or less.
**Split justification:** Pairing pages with the reference and judging the differences is a separate job from timing passes in bench.rs.

### glide/src/bin/glide_cpu_bench/bench.rs
**Purpose:** The `bench` command: 1 warm-up pass and N timed passes over the short probe, the long probe, a batch of 8 and the 12 pages on `--ep cpu`, one flushed JSON line per pass and one summary line with the stage split.
**Feature:** x86-parity-bench-baseline
**Existing code checked:** `grep -rn -e SHORT_STATE -e LONG_STATE -e "fn pct" glide/src glide/tests` finds the same probes only inside the test file `benchmark_smoke.rs`, which a binary cannot import and the contract says not to change.
**Failure paths:** A missing model folder or manifest exits non-zero before any pass; a failed pass stops the run with the lines already printed kept on stdout.
**Criterion:** AC-004: one JSON line per pass is printed and flushed, then one summary line with median and p95 per shape, the thread count used and the CPU features found.
**Split justification:** main.rs holds the argument reading; with the probes, pass loop and summary it would pass 350 lines.

### glide/src/bin/glide_cpu_bench/cpu_details.rs
**Purpose:** Works out the thread count for `--threads physical|all|N`, sets the rayon pool once, and reads the CPU name and features (AVX2, AVX-VNNI, AVX-512, FMA, F16C).
**Feature:** x86-parity-bench-baseline
**Existing code checked:** `grep -rn -e is_x86_feature_detected -e build_global -e available_parallelism glide/src daemon/src` finds nothing; threads today come only from rayon's default pool.
**Failure paths:** A count above the machine's logical CPUs is cut to that number with a note on stderr; when the physical-core count cannot be read it falls back to the logical count and says so in the output.
**Criterion:** AC-004: the summary line carries the thread count really used and the CPU features found.
**Split justification:** bench.rs holds the pass loop; the per-OS core counting and CPUID reading are a separate job shared with parity.

### glide/src/msi/gemm_blocked/mod.rs
**Purpose:** Pick the GEMM kernel once at run time and run the cache-blocked MC x KC / KC x NC loops over a 6x16 microkernel with per-worker scratch.
**Feature:** glide-x86-avx2-gemm
**Existing code checked:** `rg -n gemm_tile glide/src` shows only the Accelerate tile and the scalar fold in layers.rs; no blocked driver or kernel choice exists.
**Failure paths:** Zero sizes write zeros and return; short slices panic on the shape assert before any raw pointer is used; a CPU without AVX2, FMA or F16C keeps the scalar loop.
**Criterion:** AC-002: The cache-blocked driver gives the same result as the scalar reference for any M, N, K with the plain 6x16 microkernel.

### glide/src/msi/gemm_blocked/panel_packing.rs
**Purpose:** Pack A rows into zero-padded MR=6 panels and FP16 B rows into zero-padded NR=16 f32 panels, in software and with F16C.
**Feature:** glide-x86-avx2-gemm
**Existing code checked:** `rg -n convert_to_f32_slice glide/src` shows only whole-tile conversion in `gemm_nt_f16`, with no transpose into panels.
**Failure paths:** Row and K tails are zero-padded from checked slices, so a tail never reads past the weights or leaves old scratch data.
**Split justification:** The contract Decisions line names panel_packing.rs as its own file; packing is shared by both microkernels and keeps mod.rs under 350 lines.
**Criterion:** AC-004: Packing turns the FP16 weights into NR=16 f32 micro-panels with `_mm256_cvtph_ps`, equal to the bit to the `half` conversion.

### glide/src/msi/gemm_blocked/avx2_microkernel.rs
**Purpose:** The AVX2 + FMA 6x16 microkernel with 12 YMM sums, made only after the run-time feature check.
**Feature:** glide-x86-avx2-gemm
**Existing code checked:** `rg -n target_feature glide/src` finds no SIMD kernel for x86.
**Failure paths:** Without all three features the kernel value is never made, so the unsafe code cannot run on an older CPU.
**Split justification:** The contract Decisions line names avx2_microkernel.rs; it is the only x86_64-gated unsafe SIMD code, kept apart so the cfg gate covers one file.
**Criterion:** AC-003: The AVX2 + FMA + F16C 6x16 microkernel matches the scalar reference on the same shapes.

### glide/src/msi/gemm_blocked/plain_microkernel.rs
**Purpose:** A plain-Rust 6x16 microkernel with the same panel layout, so packing and blocking are tested on every OS.
**Feature:** glide-x86-avx2-gemm
**Existing code checked:** `rg -n microkernel glide/src` finds no portable microkernel; the scalar fold in layers.rs does not use packed panels.
**Failure paths:** It reads only the packed panels whose sizes the driver checked first.
**Split justification:** The contract Decisions line names plain_microkernel.rs; it is the portable tile the Mac tests run, separate from the block loops.
**Criterion:** AC-002: The cache-blocked driver gives the same result as the scalar reference with a plain-Rust 6x16 microkernel.

### glide/src/msi/tests/blocked_gemm_parity.rs
**Purpose:** Tests for the kernel choice, the plain and AVX2 microkernels, F16C packing, and thread-count determinism.
**Feature:** glide-x86-avx2-gemm
**Existing code checked:** `rg -n fn glide/src/msi/tests` shows gemm_parity.rs only compares the tiled GEMM with the old whole-matrix expansion.
**Failure paths:** On x86_64 with all three features the AVX2 test fails instead of skipping when the fast kernel was not used.
**Split justification:** The contract evidence paths name tests/blocked_gemm_parity.rs; tests stay out of the code files they check.
**Criterion:** AC-005: The output is the same to the bit at 1, 2 and 4 threads and per-thread scratch depends only on the block constants.

### glide/src/msi/speed_ops/mod.rs
**Purpose:** Picks the attention and GeGLU kernel once (avx2_fma, portable or scalar) and sends each (batch, head) pair and each GeGLU row to it.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e LEKO_GLIDE_OPS -e attention_bidirectional glide/src` finds only the scalar attention in layers.rs and no ops switch.
**Failure paths:** The AVX2 kernel value is only made when avx2 and fma are both detected; LEKO_GLIDE_OPS=scalar always wins.
**Split justification:** The kernel choice mirrors gemm_blocked/mod.rs and stays apart from the kernels so the cfg gates cover single files.
**Criterion:** AC-005: The attention and GeGLU kernel is chosen once at run time and glide-cpu-bench prints it as cpu.ops.

### glide/src/msi/speed_ops/exp_erf_poly.rs
**Purpose:** The one exp polynomial and the one erf rational shared by every kernel, plus the GeGLU row loop that uses them.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e erff -e gelu_exact glide/src` shows libm erff on unix and an Abramowitz-Stegun fallback on Windows in layers.rs.
**Failure paths:** Inputs below -88 give exactly 0 and inputs are clamped before the polynomial, so no finite input gives NaN.
**Split justification:** The math is shared by the scalar, portable and AVX2 kernels, so it lives in one file they all import.
**Criterion:** AC-007: The vectorized exp and erf have bounded error and GeGLU gives the same numbers on every OS.

### glide/src/msi/speed_ops/attn_scalar.rs
**Purpose:** The existing scalar per-(batch, head) attention loop, moved out of layers.rs unchanged so LEKO_GLIDE_OPS=scalar keeps today's numbers.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -F saturating_sub(hw) glide/src/msi` shows the window loop only inside attention_bidirectional in layers.rs.
**Failure paths:** A padded query row is skipped and stays 0; padded keys get weight 0.
**Split justification:** layers.rs keeps the dispatch and staging; each kernel body sits in its own file next to its SIMD siblings.
**Criterion:** AC-002: Local layers use exactly the keys with |i-j| <= 64 and windowed attention matches a full masked reference within 1e-6.

### glide/src/msi/speed_ops/attn_portable.rs
**Purpose:** 8-lane safe-Rust attention for one (batch, head) pair that LLVM turns into NEON or SSE, with no unsafe code.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e as_chunks -e chunks_exact glide/src/msi` finds no 8-lane attention code.
**Failure paths:** Slice lengths are asserted once up front; padded keys get weight 0 and padded query rows stay 0.
**Split justification:** The portable kernel runs on every OS and must hold no unsafe code, so it is kept apart from the AVX2 file.
**Criterion:** AC-006: The SIMD attention matches the scalar attention within 1e-4 on windows, padding and tails.

### glide/src/msi/speed_ops/attn_avx2.rs
**Purpose:** AVX2 + FMA attention for one (batch, head) pair: 4-key QK blocks, an 8-wide exp, and register PV sums.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n target_feature glide/src/msi` shows only the GEMM microkernel uses AVX2 today.
**Failure paths:** It is only reachable through the OpsKernel::Avx2Fma value, which is made only after avx2 and fma are detected.
**Split justification:** All x86_64-gated unsafe attention code sits in one file behind one cfg gate.
**Criterion:** AC-006: The SIMD attention matches the scalar attention within 1e-4 on windows, padding and tails.

### glide/src/msi/tests/ops_simd_parity.rs
**Purpose:** Tests for the ops kernel choice, the exp and erf error bounds, and GeGLU against an f64 reference.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e kernel_choice -e erf glide/src/msi/tests` shows only the GEMM kernel choice is tested.
**Failure paths:** On x86_64 with AVX2+FMA the AVX2 exp and GeGLU are checked too, not skipped.
**Split justification:** The contract evidence path names tests/ops_simd_parity.rs; tests stay out of the code they check.
**Criterion:** AC-007: The vectorized exp and erf have bounded error and GeGLU gives the same numbers on every OS.

### glide/src/bin/glide_cpu_bench/compare.rs
**Purpose:** The `glide-cpu-bench compare` command: new/base median ratio per shape and stage, checked against `--max-ratio` limits.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e max-ratio -e compare glide/src/bin/glide_cpu_bench` finds no compare command today.
**Failure paths:** A missing file, an unknown shape or stage, or a bad number prints the usage line and exits 2; a ratio over its limit exits 1.
**Split justification:** main.rs reads the flags of the three run commands; compare reads saved JSON only and has its own flags.
**Criterion:** AC-008: compare checks each new/base ratio, exits 1 when one is over and 2 on a bad limit.

### glide/src/website_speed/mod.rs
**Purpose:** The website_mode switch: `LEKO_GLIDE_WEBSITE=sequential|batched`, the measured default, and the entry that runs both verdict trees in the chosen order.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e LEKO_GLIDE_WEBSITE -e website_mode -e score_batch glide/src` finds no website mode switch today.
**Failure paths:** An unknown or empty switch value falls back to the recorded default; a scorer error in either mode is returned with no verdict.
**Split justification:** website_verdict.rs is at 342 lines and holds the tuned prompts; the mode switch and round order are a separate job.
**Criterion:** AC-003: batched website_mode asks both roots in one round and `LEKO_GLIDE_WEBSITE=sequential` brings back today's order.

### glide/src/website_speed/tree_rounds.rs
**Purpose:** Builds the scorer question for one verdict node, reads its probability back, and runs both trees in at most 3 batched rounds.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e eval_node -e run_verdict_tree -e score_choice_batch glide/src` finds only the one-question-at-a-time tree runner.
**Failure paths:** A scorer error or a wrong answer count or kind in any round returns an error and no partial verdict.
**Split justification:** mod.rs only picks the mode; this file holds the round logic and the node question builder both modes share.
**Criterion:** AC-003: round 1 holds both roots (B = 2), later rounds only the triggered follow-ups, at most 3 rounds.

### glide/tests/website_speed/mod.rs
**Purpose:** Test support for the batched website_mode tests: a scripted scorer that records every round, and the real-weights engines for the 12 regression pages.
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e score_batch -e HeadlessParityMock -e facts_blob_regression_pages glide/tests` finds one fixed-answer mock and no round recorder.
**Failure paths:** Missing weights make the real-weights helper return None so the test prints no page count; a scripted failure returns an error in the chosen round.
**Split justification:** pass_k_parity.rs is at 217 lines; the recorder and engine setup would push it past 349, and glide/tests already holds 8 test files.
**Criterion:** AC-004: batched website_mode matches sequential on the 12 regression pages with real weights on CPU and Metal.

### glide/src/msi/tests/recorded_speed_reports.rs
**Purpose:** Checks the two saved wave 1a measurement reports: the green x86 GitHub run (AC-010) and the same-Mac A/B run (AC-011).
**Feature:** glide-speed-wave1a
**Existing code checked:** `rg -n -e x86_avx2_gemm_ci_report -e speed_wave1a -e recorded_ glide/src glide/tests` finds only the Pass 1 x86 report test in guardrails.rs.
**Failure paths:** A missing report, a red run, a ratio over its limit, a missing shape or stage, or a private path in a report fails the test.
**Split justification:** The contract evidence path names msi/tests/recorded_speed_reports.rs, and guardrails.rs is at 348 lines.
**Criterion:** AC-010: one green x86 run shows avx2_fma ops, 12 of 12 pages within 0.001 in both modes, and the 0.40 and 0.85 ratios.

### daemon/src/page_facts.rs
**Purpose:** Rust port of src/page-regions/extract-single-page.mjs: title, block and tag stripping, JS whitespace collapse, entity decode, 20000 UTF-16 unit cut, sentence count and the exact JSON line node printed.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn -e extract_page_facts -e extract-single-page daemon/src` finds only the node spawn in evaluate.rs.
**Failure paths:** No failure path: every input string gives a JSON line; empty html still goes to the caller's text fallback in evaluate.rs.
**Criterion:** AC-001: For every case in the saved golden set, the Rust page-facts extractor returns the exact bytes today's node extractor printed.

### daemon/src/custom_rules/mod.rs
**Purpose:** Merges caller custom_rules with active file rules, builds the one glide custom_rules batch request, picks the first blocking rule and hashes the rule state for the cache.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -n evaluate_custom_rules daemon/src/policy.rs` finds the one-call-per-rule loop this replaces.
**Failure paths:** A glide error or a bad reply gives ALLOW and marks the result not cacheable.
**Split justification:** policy.rs is at 324 lines and evaluate.rs at 299; rule merging and batching are their own job.
**Criterion:** AC-008: With R active rules and a website verdict of ALLOW, the daemon makes exactly one glide batch call for all R rules.

### daemon/src/custom_rules/rules_file.rs
**Purpose:** Reads the live rules.json through core's loader when its mtime or size changes, keeps the last good rules on a bad read, and filters active CustomWebsiteRule entries with core's decide_tracked.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn -e rules.json -e store::load daemon/src` finds no rules file reader in the daemon.
**Failure paths:** Missing file gives zero rules; empty, corrupt or half-written file keeps the last good rules and logs one line; the file is never written.
**Split justification:** File stat, reparse and last-good bookkeeping is its own job, apart from rule merging and batching in mod.rs.
**Criterion:** AC-006: An edit to the live rules.json (mtime or size change) is used on the very next evaluate, with no daemon restart.

### daemon/src/live_cache/mod.rs
**Purpose:** The content-aware verdict cache: 512 domains by 8 slots, LRU, 1 h TTL, exact_hash or Jaccard near-match hits under the same rules_hash.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -n domain_cache daemon/src/evaluate.rs` finds the domain-only 1 h map this replaces.
**Failure paths:** Expired or other-rules slots never hit; non-cacheable results (glide errors, PENDING) are never stored.
**Split justification:** evaluate.rs is at 299 lines; the bounded cache store is a separate job from request flow.
**Criterion:** AC-014: A cache hit needs the same domain and the same rules_hash; an exact_hash match hits, and a near match hits only above both Jaccard bars.

### daemon/src/live_cache/page_tokens.rs
**Purpose:** Page signatures for the cache: exact hash of the glide input and capped sorted u32 token hashes for title and body with number and timestamp tokens removed, plus Jaccard.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn -i jaccard daemon/src` finds nothing.
**Failure paths:** An empty token set on either side gives Jaccard 0.0, so empty or number-only pages only hit by exact hash.
**Split justification:** Tokenizing and set math are separate from the LRU bookkeeping in mod.rs.
**Criterion:** AC-014: a near match hits only when title Jaccard is at least 0.75 and body Jaccard is at least 0.78 after number and timestamp tokens are removed.

### daemon/src/live_cache/in_flight.rs
**Purpose:** In-flight dedupe keyed by (domain, exact_hash, rules_hash): one owner computes, waiters get its result, and a drop guard removes the key and frees waiters on failure or panic.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -n in_flight daemon/src/evaluate.rs` finds the URL-keyed Notify map that can leak.
**Failure paths:** Owner failure or panic drops the guard: key removed, waiters wake at once and compute themselves.
**Split justification:** Concurrency guard logic is separate from the cache storage.
**Criterion:** AC-016: In-flight dedupe uses the key (domain, exact_hash, rules_hash) and never leaks.

### glide/src/website_speed/custom_rules/mod.rs
**Purpose:** The custom_rules mode: every rule's Yes/No question in one score_batch call, optional yes and no descriptions replacing only that rule's option text, first rule at or over its threshold blocks.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn -e custom_rule_request -e evaluate_custom_rule_choice glide/src` finds the one-rule-per-call path only.
**Failure paths:** A scorer error or a wrong answer count returns an error and no verdict.
**Split justification:** website_verdict.rs is at 328 lines; glide/src already holds 8 files.
**Criterion:** AC-009: Batched custom-rule scores match one-at-a-time scores within 1e-4 with equal verdicts on CPU and Metal.

### daemon/tests/wave2.rs
**Purpose:** Test root for wave 2: declares the page_facts, live_rules, verdict_cache and mock_glide test modules.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `ls daemon/tests` shows 6 test files and no wave2 root.
**Failure paths:** None; it only declares modules.
**Split justification:** One test root for the wave keeps the daemon tests folder at 8 files or fewer.
**Criterion:** AC-001: For every case in the saved golden set, the Rust page-facts extractor returns the exact bytes today's node extractor printed.

### daemon/tests/wave2/page_facts.rs
**Purpose:** Golden parity, golden hash and coverage, daemon glide input parity, no node spawn, and the 150k page timing.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn page_facts daemon/tests` finds nothing.
**Failure paths:** A missing golden file or case fails the test.
**Split justification:** Page facts parity and timing tests are separate from the rules and cache tests.
**Criterion:** AC-004: Evaluating pages with html starts no node, python or llama process.

### daemon/tests/wave2/live_rules.rs
**Purpose:** Live rules.json reload, active-rule merge, one batch call, safe bad files and the CustomWebsiteRule store round trip.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn CustomWebsiteRule daemon core cli` finds nothing.
**Failure paths:** A rule file write failure in the test fails the test.
**Split justification:** Rules file and batch call tests are separate from the page facts and cache tests.
**Criterion:** AC-006: An edit to the live rules.json (mtime or size change) is used on the very next evaluate, with no daemon restart.

### daemon/tests/wave2/verdict_cache.rs
**Purpose:** Cache timing, hit rules, bounds, TTL, memory and in-flight dedupe tests.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn verdict_cache daemon/tests` finds nothing.
**Failure paths:** A leaked in-flight key or a 30 s wait fails the test.
**Split justification:** Cache and dedupe tests are separate from the page facts and rules tests.
**Criterion:** AC-013: A cache lookup on a full cache (512 domains by 8 slots) has a median under 0.05 ms in a release build.

### daemon/tests/wave2/mock_glide.rs
**Purpose:** Test support: a scripted shell glide worker that records each request line and answers website and custom_rules modes, and a service builder.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn -e write_worker -e mock daemon/tests` shows worker_lifecycle.rs builds its mock workers inline per test.
**Failure paths:** A missing shell fails the test at spawn.
**Split justification:** Shared by the three wave2 test files.
**Criterion:** AC-008: the daemon makes exactly one glide batch call for all R rules; after a website BLOCK it makes none.

### glide/tests/website_speed/custom_rules.rs
**Purpose:** Batched custom rules vs one-at-a-time scores on CPU and Metal for the 12 regression pages and a 3 rule mix, the default prompt bytes, and description option replacement.
**Feature:** live-app-rules-zeronode-wave2
**Existing code checked:** `grep -rn custom_rule glide/tests` finds only the single-rule CLI checks.
**Failure paths:** Missing weights skip the real-weights part with a printed note; the scripted scorer part always runs.
**Split justification:** Real-weights and scripted tests stay out of the library file, next to the wave 1a website tests.
**Criterion:** AC-010: Optional yes_description and no_description on a rule replace only that rule's option text.

### cli/src/commands/custom_rules/mod.rs
**Purpose:** Shared parts of the four custom website rule commands: the daemon rules path, safe load and save, flag checks and replies.
**Feature:** custom-rules-and-mono-pill
**Existing code checked:** `grep -rn -e add-custom-rule -e CustomWebsiteRule cli/src` shows only target names in usage_tracker, enforcement_loop and output_human; no command makes these rules.
**Failure paths:** A missing rules file loads as empty; an empty or corrupt file is reported in one line and never written; a failed save leaves the old file.
**Criterion:** AC-005: The four commands write the file the daemon reads by default: LEKO_RULES_PATH when set, else core's rules_path_in(default_pill_config_dir()); `--store PATH` overrides both.
**Split justification:** The commands folder already holds 8 files, so the custom rule commands get their own folder.

### cli/src/commands/custom_rules/add.rs
**Purpose:** The add-custom-rule command: check the text and descriptions, pick a readable id, and save one enabled rule.
**Feature:** custom-rules-and-mono-pill
**Existing code checked:** `grep -rn -e add-custom-rule -e CustomWebsiteRule cli/src` shows usage_tracker.rs:73 and enforcement_loop.rs:285 matching the target to skip it, output_human.rs:17 naming it, and the usage line in custom_rules/mod.rs; those only read or name the target, so add.rs is where the rule gets built.
**Failure paths:** Blank text or a blank description is a usage error with exit 2; a repeated text or id exits 1 and saves nothing.
**Criterion:** AC-001: `leko add-custom-rule --text TEXT` with optional `--yes-desc`, `--no-desc`, `--name` and `--id` saves one enabled CustomWebsiteRule (AlwaysOnSchedule, ForceClosePenalty, no seal) and prints its id.
**Split justification:** Adding is separate from listing and from the seal-checked changes.

### cli/src/commands/custom_rules/list.rs
**Purpose:** The list-custom-rules command: print only custom website rules in file order, as text or as a JSON array.
**Feature:** custom-rules-and-mono-pill
**Existing code checked:** `grep -rn -e list-custom-rules cli/src` shows the usage line in custom_rules/mod.rs; list_rules.rs prints every rule kind with the old cwd store, so list.rs filters custom rules from the daemon store.
**Failure paths:** A missing or empty store prints "No custom website rules." with exit 0; a corrupt file is reported in one line with exit 1.
**Criterion:** AC-002: `leko list-custom-rules` prints only CustomWebsiteRule entries in file order, `--json` prints a JSON array with the same fields, and an empty or missing store prints "No custom website rules." with exit 0.
**Split justification:** Listing only reads the store and never writes it.

### cli/src/commands/custom_rules/change.rs
**Purpose:** The toggle-custom-rule and remove-custom-rule commands, which turn off and remove only through core's allow_edit seal check.
**Feature:** custom-rules-and-mono-pill
**Existing code checked:** `grep -rn -e ChangeDirection::Pause cli/src` shows only edit_rule.rs, which takes the direction from the user.
**Failure paths:** A blocked seal exits 1 and leaves the file; a queued seal adds one queued edit; an unknown id or a rule of another kind exits 1.
**Criterion:** AC-003: `leko toggle-custom-rule --id ID` turns an Off rule On at once, and turns an On rule Off only through core's allow_edit as a Pause.
**Split justification:** The seal-checked changes are separate from adding and listing.

### cli/tests/custom_rules_cli.rs
**Purpose:** Tests for adding, listing, toggling and removing custom website rules, their default store, errors, repeats and safe saves.
**Feature:** custom-rules-and-mono-pill
**Existing code checked:** `grep -rn -e custom-rule cli/tests` finds nothing.
**Failure paths:** Every test uses its own temp folder and an explicit store or environment, so the live rules file is never touched.
**Criterion:** AC-001: `leko add-custom-rule --text TEXT` with optional `--yes-desc`, `--no-desc`, `--name` and `--id` saves one enabled CustomWebsiteRule (AlwaysOnSchedule, ForceClosePenalty, no seal) and prints its id.
**Split justification:** CLI tests live apart from the command code.

### daemon/tests/wave2/cli_pickup.rs
**Purpose:** Checks that custom rule changes made through the leko CLI reach the next evaluate of an already running daemon service.
**Feature:** custom-rules-and-mono-pill
**Existing code checked:** `grep -rn -e leko_cli::run daemon/tests` finds nothing.
**Failure paths:** A missing custom_rules call or a wrong rule list fails the test with the batch it saw.
**Criterion:** AC-006: After an add, a toggle and a remove made through leko_cli::run on the daemon's rules file, the very next evaluate on an already running DaemonService sends glide exactly the active custom rule texts and descriptions in one batch, with no restart.
**Split justification:** The CLI to daemon pickup test uses the wave2 mock glide worker, so it sits next to it.

### tests/ui/test-pill-mono-palette.mjs
**Purpose:** Checks that the pill runtime files use only neutral colors, that only color values changed from main, and that states stay distinct and readable.
**Feature:** custom-rules-and-mono-pill
**Existing code checked:** `grep -rln -e #3ECF8E tests/ui` shows only test-pill-states.mjs, which pins the old hues.
**Failure paths:** A missing file or a git read failure fails the test with the path; an unparsed color fails as not neutral.
**Criterion:** AC-010: Every color in the runtime pill files (tokens.css, pill.css, card.css, pill.js, pill.html) is neutral (red, green and blue equal; any alpha), in both themes.
**Split justification:** Palette checks read files only and are separate from the headless state tests.

### voice_rs/src/seal_gate/mod.rs
**Purpose:** Route a spoken rule change (off, on, seal, delete, pass, create) to one action after loading the rules file, reporting a corrupt file instead of overwriting it.
**Feature:** seal-gaps-and-ui-tests
**Existing code checked:** `rg -n execute_core_command voice_rs/src` shows the rule branches live in turn_context.rs (337 of 350 lines), load a corrupt file as empty and save over it.
**Failure paths:** A corrupt or unreadable rules file is reported in the reply and left untouched; a command naming no known rule changes nothing.
**Criterion:** AC-006: Voice "seal", "delete" and "pass" never get around a seal; a corrupt rules file is reported in the reply and never overwritten.
**Split justification:** The module root only loads the rules file, picks the spoken action and saves; the match, gate and pass steps live in their own files.

### voice_rs/src/seal_gate/rule_match.rs
**Purpose:** Match voice keywords as whole words and find the rules a spoken site names.
**Feature:** seal-gaps-and-ui-tests
**Existing code checked:** `rg -n "lower.contains" voice_rs/src/turn_context.rs` shows substring checks, so "credit" matches "edit" and a missing site falls back to the first rule.
**Failure paths:** No site named or no rule matching it returns no rules, so nothing changes.
**Criterion:** AC-005: A command that names no known rule changes nothing.
**Split justification:** Matching is shared by every action and has its own failure path (no named rule).

### voice_rs/src/seal_gate/gated_change.rs
**Purpose:** Apply voice off, on, seal and delete through core direction_of and allow_edit at the real time.
**Feature:** seal-gaps-and-ui-tests
**Existing code checked:** `grep -rn -e allow_edit -e direction_of voice_rs/src` shows voice never calls the seal gate.
**Failure paths:** A blocked change leaves the rule as it was and says so; a queued seal gets a pending edit instead of the change.
**Criterion:** AC-005: Voice "turn off" or "disable" of a rule goes through allow_edit as a Pause.
**Split justification:** Seal-gated rule edits are separate from pass recording, which touches a different state file.

### voice_rs/src/seal_gate/pass_grant.rs
**Purpose:** Record a voice pass only through core's pass functions, for the named rule, at the real time, when core state shows the requirement is met.
**Feature:** seal-gaps-and-ui-tests
**Existing code checked:** `rg -n "2026-12-02" voice_rs/src/turn_context.rs` shows voice writes a fixed time for the first rule with no requirement check.
**Failure paths:** NoPass, an unmet requirement, a reached cap or an unreadable pass file record nothing and say why.
**Criterion:** AC-006: "pass" is recorded only through core's pass functions for the named rule, at the real time, and only when core says its requirement is met.
**Split justification:** Pass recording uses the pass and usage state files and core's cap check, apart from rule edits.

### glide/src/msi/gemm_q8/mod.rs
**Purpose:** Run the blocked W8A8 GEMM driver that splits panels and row blocks over threads and writes i32 or f32 output.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn gemm_blocked" -e "AtomicUsize" glide/src/msi/gemm_blocked` shows the FP16 blocked driver and its work queue, which converts weights to f32 and has no i8 path.
**Failure paths:** A zero-size shape writes nothing past the output, and an unsupported kernel on this CPU panics before any SIMD code runs.
**Criterion:** AC-004: A portable Rust q8 GEMM computes exact i32 dot products, then the f32 epilogue, equal to a naive loop on edge and real shapes.
**Split justification:** Splitting work over threads and writing the output is separate from the tile kernels and the layout.

### glide/src/msi/gemm_q8/kernel_choice.rs
**Purpose:** Pick the q8 kernel once from detected CPU features, with no environment variable or flag.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn choose_microkernel" -e "OnceLock" glide/src/msi/gemm_blocked` shows the FP16 kernel choice, which honors an environment switch that q8 must not have.
**Failure paths:** A CPU with no matching feature gets the portable kernel, and a kernel the CPU lacks is never reported or run.
**Criterion:** AC-006: The q8 kernel is chosen once at run time from detected CPU features, with no switch.
**Split justification:** Feature detection and the choice order are separate from the GEMM driver and are tested on their own.

### glide/src/msi/gemm_q8/layout.rs
**Purpose:** Quantize weight and activation rows symmetrically and pack weight panels in the shared k4-interleaved order.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn pack_b" -e "NR" glide/src/msi/gemm_blocked` shows FP16 panel packing at run time, with no i8 quantizer or column sums.
**Failure paths:** An all-zero row gets scale 0 and zero codes, and padded channels and K positions are always written as zeros.
**Criterion:** AC-001: pack-q8 quantizes each encoder matrix per output channel and stores i8 panels, f32 scales and i32 column sums in panel order.
**Split justification:** The quantizer and panel layout are shared by the file packer, the tests and every kernel, apart from the driver.

### glide/src/msi/gemm_q8/portable.rs
**Purpose:** Compute one 6 by 16 i32 tile of q8 dot products in plain Rust for any CPU.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn tile" -e "Microkernel" glide/src/msi/gemm_blocked` shows only f32 tiles, with no integer kernel.
**Failure paths:** A zero K leaves every sum at zero, and repeated padding rows only produce results the driver discards.
**Criterion:** AC-004: A portable Rust q8 GEMM computes exact i32 dot products equal to a naive loop.
**Split justification:** The reference tile kernel is separate from the driver so each SIMD kernel can be checked against it.

### glide/src/msi/gemm_q8/arm_dotprod.rs
**Purpose:** Compute the 6 by 16 i32 q8 tile with aarch64 sdot on i8 activations and i8 weights.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "vdotq" -e "dotprod" glide/src` shows no dot-product kernel in the crate yet.
**Failure paths:** The kernel is only called after dotprod is detected, and a zero K stores zero sums.
**Criterion:** AC-005: Every SIMD q8 kernel gives the same i32 sums as the portable kernel, including the aarch64 dotprod kernel.
**Split justification:** Each SIMD kernel compiles under its own target features and architecture gate.

### glide/src/msi/gemm_q8/x86_avx2.rs
**Purpose:** Compute the 6 by 16 i32 q8 tile on plain AVX2 with exact i16 widening and madd.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "_mm256_madd_epi16" -e "_mm256_cvtepi8_epi16" glide/src/msi/speed_ops glide/src/msi/gemm_blocked` lists only f32 FMA kernels there, so the widening integer kernel is added here.
**Failure paths:** The kernel is only called after AVX2 is detected, and it never uses saturating byte madds.
**Criterion:** AC-005: Every SIMD q8 kernel gives the same i32 sums as the portable kernel, including plain avx2 with exact widening.
**Split justification:** The plain AVX2 kernel reads widened activations and has its own target features, apart from the VNNI kernels.

### glide/src/msi/gemm_q8/x86_vnni.rs
**Purpose:** Compute the 6 by 16 i32 q8 tile with AVX-512 VNNI or AVX-VNNI dpbusd and the column-sum fix.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "avx512" glide/src/bin/glide_cpu_bench` lists the CPU report feature flags in cpu_details.rs, which only report features and run no kernel.
**Failure paths:** Each kernel is only called after its features are detected, and the 128 times column-sum fix keeps sums exact.
**Criterion:** AC-005: Every SIMD q8 kernel gives the same i32 sums as the portable kernel, including avx512_vnni and avx_vnni.
**Split justification:** The two VNNI kernels share the unsigned-offset trick and differ from the widening AVX2 kernel.

### glide/src/msi/q8_cpu/mod.rs
**Purpose:** Declare the q8 CPU modules (loader, packer, workspace, forward) and re-export their public items.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "pub mod" glide/src/msi/mod.rs` lists the msi modules, with gemm_q8 but no q8 loader, packer, workspace or forward module.
**Failure paths:** Only declarations and re-exports, so it fails at compile time, never at run time.
**Criterion:** AC-007: The CPU engine uses the q8 file automatically when a matching .glidem-q8 sits next to the FP16 model.
**Split justification:** The folder groups the q8 CPU files so the msi folder stays small and named for the feature.

### glide/src/msi/q8_cpu/q8_weights.rs
**Purpose:** Memory-map and validate a .glidem-q8 file and hand out q8 matrices and FP16 tensors by layer and kind.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "GLIDEM01" -e "fn open" glide/src/msi/packed_weights.rs` shows the FP16 loader, which must stay unchanged and reject q8 files.
**Failure paths:** A missing, short, corrupt or wrong-model file returns an error, never a panic, and the engine falls back to FP16.
**Criterion:** AC-003: A separate Q8Weights loader memory-maps the q8 file and checks magic, version, table and sizes before use.
**Split justification:** Reading and validating the q8 format is separate from quantizing and from writing the file.

### glide/src/msi/q8_cpu/q8_pack.rs
**Purpose:** Convert an FP16 .glidem into a .glidem-q8 through a temp file that is renamed into place.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "rename" glide/src/msi/metal` lists the Metal archive writer in context.rs, which writes shader archives through a temp file and rename, not weights.
**Failure paths:** A bad input, a NaN or infinite weight, or a failed write removes the temp file and leaves any existing output unchanged.
**Criterion:** AC-001: pack-q8 writes the q8 file to a temp file and renames it, keeps FP16 tensors bit-exact, and is deterministic.
**Split justification:** Writing the file is separate from loading it and from the bench command line.

### glide/src/msi/q8_cpu/workspace.rs
**Purpose:** Hold every forward buffer in one reusable workspace with ping-pong hidden and norm and fixed slots.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "vec!" glide/src/msi/engine.rs` shows the forward allocates its buffers on every call.
**Failure paths:** A larger call grows the slots once, a call never reads data from an earlier one, and an oversized workspace is trimmed after the call.
**Criterion:** AC-008: One workspace holds all forward buffers and is reused across layers and calls with zero allocations in the layer loop.
**Split justification:** Buffer sizing and reuse are separate from the layer math in the forward pass.

### glide/src/msi/q8_cpu/forward_pass.rs
**Purpose:** Run the CPU encoder forward in the workspace, using q8 matrices when loaded and FP16 otherwise.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn forward_group" glide/src/msi/engine.rs` shows the CPU forward lives in the session file with FP16 only.
**Failure paths:** A bad token id returns an error, and a session without a valid q8 file runs the FP16 path as before.
**Criterion:** AC-007: The CPU engine uses the q8 file automatically when it matches the FP16 model, and keeps 12 of 12 verdicts.
**Split justification:** The layer loop over the workspace is separate from session loading and Metal dispatch in the engine file.

### glide/src/bin/glide_cpu_bench/pack_q8.rs
**Purpose:** Parse the pack-q8 command, run the packer and map every failure to a stderr message and exit 2.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn parse_options" -e "pack" glide/src/bin/glide_cpu_bench` shows the bench commands, with no pack command yet.
**Failure paths:** Missing or unknown arguments print the usage line, and any packer error prints a plain message, both exiting 2.
**Criterion:** AC-002: A pack-q8 run with bad input or arguments prints a usage line or plain error and exits 2 with no partial file.
**Split justification:** The command-line wrapper is separate from the packer library code it calls.

### glide/src/msi/tests/q8_kernel_parity.rs
**Purpose:** Check the q8 packer, the portable GEMM against a naive loop, every detected SIMD kernel and the kernel choice.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn " glide/src/msi/tests/blocked_gemm_parity.rs` shows FP16 GEMM parity tests, with no integer kernel checks.
**Failure paths:** A mismatch names the kernel, shape and index, and on this Mac the SIMD test fails if dotprod did not run.
**Criterion:** AC-005: Every SIMD q8 kernel gives the same i32 sums as the portable kernel, and each test prints Q8_KERNEL_TESTED only when it ran.
**Split justification:** Kernel and packer tests need no model file, apart from the forward tests that do.

### glide/src/msi/tests/q8_forward_parity.rs
**Purpose:** Check the q8 loader, the q8 forward verdicts, the workspace allocation count and bit-identical reuse.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "fn " glide/src/msi/tests/recorded_speed_reports.rs` shows saved speed report checks, with no workspace or q8 forward tests.
**Failure paths:** A missing model or q8 file prints a skip line, and a verdict flip, extra allocation or bit change fails with the numbers.
**Criterion:** AC-007: On the 12 reference pages the q8 CPU forward gives 12 of 12 verdicts within 0.015.
**Split justification:** Forward tests need the real model and a counting allocator, apart from the kernel tests.

### glide/tests/q8_gates/main.rs
**Purpose:** Gate the pack-q8 command, the x86 workflow steps, the saved CI report and the Metal and layout limits.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "x86-parity-and-bench" glide/tests` shows the existing workflow checks in guardrails.rs, which must not be edited.
**Failure paths:** A missing step, ratio limit, report field or changed Metal file fails with the name of what is missing.
**Criterion:** AC-010: The x86 workflow builds the q8 file, checks the avx2 kernel ran, and gates q8 parity, speed and disk.
**Split justification:** Gate tests run the built binary and read repo files, apart from the library unit tests.

### glide/tests/q8_gates/tiny_model.rs
**Purpose:** Write a tiny synthetic FP16 .glidem file so the pack-q8 gate tests need no real model.
**Feature:** glide-speed-wave3a-q8
**Existing code checked:** `rg -n -e "GLIDEM01" glide/tests` shows no test writes a synthetic weights file yet.
**Failure paths:** Each file goes to a fresh temp folder that the tests remove, and a write error fails the test plainly.
**Criterion:** AC-002: A pack-q8 run with a missing, short or corrupt input, a q8 input or a NaN weight exits 2 with no partial file.
**Split justification:** The synthetic model writer is separate from the gate tests that use it.

## policy-packs-and-voice-custom-rules

### glide/src/website_speed/policy_packs/mod.rs
**Purpose:** Build one two-option Choice per active pack, score packs and custom rules in one batch, and compose the verdict from the exemption map.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " glide/src/website_speed/custom_rules/mod.rs` shows custom rule batch scoring with no pack questions or exemption logic.
**Failure paths:** An unknown pack id is an error, and a website BLOCK or custom rule is never set aside by an allow pack.
**Criterion:** AC-005: All active packs and all active custom website rules for one page are scored in one score_batch call.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### glide/src/website_speed/policy_packs/block_wording.rs
**Purpose:** Hold the contrastive Yes and No wording for the 9 block packs.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "yes_description" glide/src/website_speed` shows custom rule descriptions only, with no built-in pack wording.
**Failure paths:** A missing pack has no wording and the request fails instead of guessing.
**Criterion:** AC-004: Every active pack is sent to GLiDE as its own two-option Choice with contrastive wording.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### glide/src/website_speed/policy_packs/allow_wording.rs
**Purpose:** Hold the contrastive Yes and No wording and exemption lists for the 6 allow packs.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "exempt" glide/src/website_speed` shows no exemption map in glide yet.
**Failure paths:** An allow pack lists only block pack ids, checked against the core catalog in tests.
**Criterion:** AC-007: Composition follows the catalog.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### glide/tests/website_speed/main.rs
**Purpose:** Make the website speed folder its own test target so the pack evidence tests compile and run.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "mod website_speed" glide/tests` shows the folder is only pulled in as a module by another test file.
**Failure paths:** A missing model prints a skip line in the real model tests instead of a false pass.
**Criterion:** AC-004: Every active pack is sent to GLiDE as its own two-option Choice with contrastive wording.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### glide/tests/website_speed/policy_packs.rs
**Purpose:** Check pack wording, one batch scoring, accuracy on the saved fixture, composition and Metal latency.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " glide/tests/website_speed/custom_rules.rs` shows custom rule tests with no pack tests.
**Failure paths:** A recall miss, near miss block or slow median fails with the pack and numbers.
**Criterion:** AC-006: On the saved pack fixture the real model matches at least 90% of each block pack's Yes cases and blocks zero near-miss pages.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### daemon/src/custom_rules/pack_rules.rs
**Purpose:** Read the active pack ids from the live rules file for the glide batch and the cache key.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn active_rules" daemon/src/custom_rules/rules_file.rs` shows only custom website rules are read today.
**Failure paths:** A bad rules file keeps the last good packs, like custom rules.
**Criterion:** AC-009: rules_hash includes the sorted ids of the active packs and a pack-wording tag.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### daemon/tests/wave2/policy_packs.rs
**Purpose:** Check packs get the exact Facts Blob, thin pages are scored, toggles clear the cache, and file edits land without restart.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " daemon/tests/wave2/live_rules.rs` shows custom rule hot reload tests with no packs.
**Failure paths:** A stale cached verdict or a changed blob fails with the request that glide saw.
**Criterion:** AC-008: The daemon sends GLiDE the exact same Facts Blob string for packs as for the website check.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/commands/custom_rules/packs.rs
**Purpose:** Run leko list-packs, enable-pack and disable-pack on the daemon rules file through core change_pack.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn run" cli/src/commands/custom_rules/change.rs` shows the seal checked toggle pattern for custom rules only.
**Failure paths:** Hard safety and unknown ids exit 1 with the file unchanged, and missing flags exit 2 with usage.
**Criterion:** AC-011: leko list-packs, enable-pack and disable-pack work on the daemon's rules file.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/main.rs
**Purpose:** Make the website rules folder one test target for the custom rule and pack CLI tests.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "custom_rules_cli" cli/tests` shows the custom rules CLI test sits loose in a full folder.
**Failure paths:** Each test uses its own temp rules file, so a failure leaves no shared state.
**Criterion:** AC-011: leko list-packs, enable-pack and disable-pack work on the daemon's rules file.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/custom_rules_cli.rs
**Purpose:** Keep the existing custom rule CLI tests, moved into the website rules folder.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " cli/tests/custom_rules_cli.rs` shows the tests being moved unchanged.
**Failure paths:** The move keeps every test name, so a lost test shows as a missing name.
**Criterion:** AC-011: leko list-packs, enable-pack and disable-pack work on the daemon's rules file.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/policy_packs_cli.rs
**Purpose:** Check the pack CLI commands against seals, hard safety, unknown ids and missing arguments.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " cli/tests/custom_rules_cli.rs` shows custom rule CLI tests with no pack commands.
**Failure paths:** Each refusal checks the exit code and that the file bytes did not change.
**Criterion:** AC-011: leko list-packs, enable-pack and disable-pack work on the daemon's rules file.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/custom_rules/mod.rs
**Purpose:** Catch custom website rule and pack phrases inside the change and inspect turns and route them.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn run" voice_rs/src/seal_gate/mod.rs` shows the change turn falls through to a SpecificWebsites rule.
**Failure paths:** A corrupt rules file replies that it cannot be read and writes nothing.
**Criterion:** AC-012: By voice, Block websites about sports streaming saves one CustomWebsiteRule.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/custom_rules/resolve.rs
**Purpose:** Match spoken pack names and synonyms on whole words, and spot hard safety words.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn has_any" voice_rs/src/seal_gate/rule_match.rs` shows whole word matching with no pack names.
**Failure paths:** Common words need a verb plus sites, pack or category, so stray words match nothing.
**Criterion:** AC-013: By voice, Block social media turns the matching pack on with whole-word matching.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/custom_rules/pack_change.rs
**Purpose:** Turn packs and custom rules on, off or remove them through core seal checks.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " voice_rs/src/seal_gate/gated_change.rs` shows the seal pattern for app rules only.
**Failure paths:** A seal block or queue uses the existing seal replies and writes nothing else.
**Criterion:** AC-015: Voice turning packs and custom rules off goes strictly through allow_edit.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/custom_rules/rule_create.rs
**Purpose:** Pull the topic out of a spoken custom website rule and save it with core's atomic save.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "SpecificWebsites" voice_rs/src/seal_gate/mod.rs` shows the current fallthrough creates a site rule instead.
**Failure paths:** An empty topic asks what to block and a duplicate says it already exists, saving nothing.
**Criterion:** AC-012: By voice, Block websites about sports streaming saves one CustomWebsiteRule.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/custom_rules/list_reply.rs
**Purpose:** Answer list my custom rules and what packs are on in one or two short sentences.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " voice_rs/src/turn_context.rs` shows the inspect path with no custom rule or pack listing.
**Failure paths:** An empty list says nothing is on, and a long list stops at 5 names.
**Criterion:** AC-014: By voice, List my custom rules answers from the real rules file briefly.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/tests/website_rules_voice/main.rs
**Purpose:** Make the voice website rules folder one test target.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "fn " voice_rs/tests/maeve_replies.rs` shows reply tests with no website rule turns.
**Failure paths:** Each test uses its own temp rules file.
**Criterion:** AC-012: By voice, Block websites about sports streaming saves one CustomWebsiteRule.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/tests/website_rules_voice/custom_rules.rs
**Purpose:** Check voice custom website rule creation, empty topics and duplicates.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "SpecificWebsites" voice_rs/tests` shows no voice custom website rule tests.
**Failure paths:** A wrong rule kind or extra rule fails with the saved file.
**Criterion:** AC-012: By voice, Block websites about sports streaming saves one CustomWebsiteRule.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/tests/website_rules_voice/packs.rs
**Purpose:** Check voice pack on and off turns, whole word matching, hard safety and seals.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "seal_gate" voice_rs/tests` shows seal tests for app rules only.
**Failure paths:** A breaker phrase that changes the file fails with the phrase.
**Criterion:** AC-013: By voice, Block social media turns the matching pack on with whole-word matching.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/tests/website_rules_voice/listing.rs
**Purpose:** Check voice listing of custom rules and active packs.
**Feature:** policy-packs-and-voice-custom-rules
**Existing code checked:** `rg -n -e "inspect" voice_rs/tests` shows no listing tests for custom rules or packs.
**Failure paths:** An empty or long list checks the exact short reply.
**Criterion:** AC-014: By voice, List my custom rules answers from the real rules file briefly.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

## unprotected-browser-guard

### core/src/domain/enforcement_bridge/mod.rs
**Purpose:** Hold the existing enforcement bridge states and mount the browser guard submodules.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-005: Running browsers come from the macOS running-app list matched by exact bundle id against one known-browser list, with helper processes folded into their main app.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/browser_catalog.rs
**Purpose:** Name the known browsers by exact bundle id and fold helper bundle ids into their main app.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-005: Running browsers come from the macOS running-app list matched by exact bundle id against one known-browser list, with helper processes folded into their main app.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/heartbeat_file.rs
**Purpose:** Save and read one heartbeat file per browser atomically; a bad file reads as bad and is never rewritten by the reader.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-002: Each browser's heartbeat is saved atomically in its own file under ~/Library/Application Support/Leko/browser-heartbeats/.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/heartbeat_judge.rs
**Purpose:** Judge one browser's newest heartbeat against the pinned extension, incognito access and the 15 s freshness window.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-004: A browser counts as protected only when its newest heartbeat came from the pinned extension, reports incognito access allowed, and is at most 15 s old.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/guard_files.rs
**Purpose:** Atomic JSON files for guard status, guard events and countdown state shared by the enforcer, CLI and voice.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-011: Each countdown start is saved atomically, so an enforcer restart in the middle of a countdown resumes the time left instead of starting over.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs
**Purpose:** Turn guard events and guard status into short plain spoken lines.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-012: Maeve speaks the grace warning and the close notice from the guard's event file, each at most 2 sentences and 25 words.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/host_manifests.rs
**Purpose:** Write the native host manifest for every installed supported browser, idempotently, and summarise what changed.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-015: Recovery needs no Terminal: leko agent install, every enforcer start, and the voice phrase fix browser protection write the native host manifest for every installed supported browser.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### platform/macos/src/browser_host/mod.rs
**Purpose:** Run the native host loop: read framed messages, record heartbeats, reply with the seq.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-001: The native messaging host stops echoing and records a heartbeat only when the caller origin equals the pinned Leko extension id and the message is a well-formed heartbeat.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### platform/macos/src/browser_host/parent_browser.rs
**Purpose:** Walk the parent process chain to the enclosing known browser bundle id.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-001: The browser identity comes from the host's parent process bundle id, never from the message.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### platform/macos/src/browser_host/heartbeat_message.rs
**Purpose:** Parse and validate one heartbeat message and the caller origin.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-001: The host records a heartbeat only when the caller origin equals the pinned Leko extension id and the message is a well-formed heartbeat (seq, sent_at, extension_version, incognito_allowed).
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### platform/macos/tests/native_host.rs
**Purpose:** Check the host records heartbeats under the parent browser and rejects forged ones.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-001: The native messaging host records a heartbeat only for the pinned origin and a well-formed message, keyed by the parent browser.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### tests/js/extension-heartbeat.test.mjs
**Purpose:** Check the extension heartbeat port, 5 s beat and reconnect with backoff.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-003: The extension opens one native port to com.leko.enforcer, sends a heartbeat every 5 s while connected, and reconnects with backoff after a disconnect.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/mod.rs
**Purpose:** Wire the browser guard into the enforcer tick and write the status file.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-007: When an armed guard sees an unprotected browser, it emits one grace warning and starts a 30 s countdown.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/guard_tick.rs
**Purpose:** Pure guard decisions per tick: grace, countdown, cancel, close.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-010: A healthy browser is never falsely warned or closed: startup grace of 20 s and a reset after a clock jump of more than 30 s.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/running_browsers.rs
**Purpose:** List running known browsers from the OS app list and skip protected apps by exact bundle id.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-009: Finder, Dock, loginwindow, SystemUIServer, every Leko binary, the enforcer's own pid, apps with no bundle id and non-browsers are never warned about or closed.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/browser_closer.rs
**Purpose:** Quit a browser, then force-quit after 5 s, rechecking the pid's bundle id before each step.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-008: Closing asks the app to quit, then force-quits it after 5 s if it is still running, and checks the bundle id of the pid again right before each step.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/countdown_store.rs
**Purpose:** Save and resume countdown starts atomically across enforcer restarts.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-011: Each countdown start is saved atomically, so an enforcer restart resumes the time left; a missing or corrupt state file starts a fresh 30 s countdown.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/guard_arming.rs
**Purpose:** Decide whether the guard is armed from the website rules and hard safety.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-006: The guard is armed whenever any enabled website rule is enforced right now and also by hard safety alone.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/browser_status.rs
**Purpose:** Print each running known browser's protection state for leko browser-status.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-014: leko browser-status [--json] lists each running known browser as Protected, Unprotected, Starting up, or Closing in N s, with its last heartbeat age.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/host_install.rs
**Purpose:** Link ~/bin/leko-nmh and repair native host manifests during agent install.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-015: leko agent install writes the native host manifest for every installed supported browser pointing at ~/bin/leko-nmh with the pinned extension id.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/browser_guard_decisions.rs
**Purpose:** Check heartbeat files, protection, arming, countdown, close and grace decisions.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-007: An unprotected browser is warned once, then closed after 30 s, and a heartbeat cancels it.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/browser_status_cli.rs
**Purpose:** Check leko browser-status, manifest repair and the enforcer LaunchAgent flags.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-014: leko browser-status [--json] lists each running known browser and rejects bad arguments.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/browser_guard_voice/mod.rs
**Purpose:** Poll the guard event file and route browser protection phrases.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-012: Maeve speaks the grace warning and the close notice from the guard's event file.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/browser_guard_voice/event_poller.rs
**Purpose:** Read new guard events since the last spoken id.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-012: Maeve speaks the grace warning and the close notice from the guard's event file.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/src/browser_guard_voice/status_reply.rs
**Purpose:** Answer is my browser protected and fix browser protection with whole-word matching.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-013: Asking Maeve is my browser protected or browser protection status gives a short spoken answer from the same status the enforcer uses.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### voice_rs/tests/website_rules_voice/browser_guard_voice.rs
**Purpose:** Check Maeve's guard warning, close notice and status replies.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" -e "NativeMessaging" core cli platform voice_rs` shows only the old echo host and an unused heartbeat map keyed by a struct.
**Failure paths:** Missing, empty or corrupt input is reported and treated as unprotected, never as protected and never rewritten.
**Criterion:** AC-012: Maeve speaks the grace warning and the close notice from the guard's event file, each at most 2 sentences and 25 words.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/mod.rs
**Purpose:** Mount the shared browser guard modules for the host, enforcer, CLI and voice.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "heartbeat" core/src` shows only the old bridge states.
**Failure paths:** None of its own; it only re-exports.
**Criterion:** AC-002: Each browser's heartbeat is saved atomically in its own file under ~/Library/Application Support/Leko/browser-heartbeats/.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/guard_fakes.rs
**Purpose:** Fake OS, clock and heartbeat sources shared by the browser guard decision tests.
**Feature:** unprotected-browser-guard
**Existing code checked:** `rg -n -e "Fake" cli/tests/website_rules` shows no browser guard fakes.
**Failure paths:** A fake that is asked about an unknown pid answers that the app is gone.
**Criterion:** AC-008: Closing asks the app to quit, then force-quits it after 5 s if it is still running, and checks the bundle id of the pid again right before each step.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

## real-seal-proofs-and-passes

### core/src/domain/seal_eval/mod.rs
**Purpose:** Decide whether a seal is satisfied from proofs Leko gathered itself; moved from seal_eval.rs to make room for the proof modules.
**Split justification:** This file has its own single job, separate from the others: Decide whether a seal is satisfied from proofs Leko gathered itself; moved from seal_eval.rs to make room for the proof modules.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n seal_satisfied core/src` shows seal_eval.rs trusts caller-set proof flags and hard-codes edit windows off.
**Failure paths:** Any missing proof leaves the seal locked.
**Criterion:** AC-012: An edit-window seal allows a weakening only inside one of its windows in the system zone.

### core/src/domain/seal_eval/windows.rs
**Purpose:** Check edit windows and the active schedule buffer, including windows that wrap past midnight.
**Split justification:** This file has its own single job, separate from the others: Check edit windows and the active schedule buffer, including windows that wrap past midnight.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n in_windows core/src` shows the window check ignores the previous day for overnight windows and nothing reads buffer_minutes.
**Failure paths:** An empty window list or day list never opens the seal.
**Criterion:** AC-012: An edit-window seal allows a weakening only inside one of its windows in the system zone.

### core/src/domain/seal_eval/countdown.rs
**Purpose:** Work out whether a stored unseal request has waited long enough, using the uptime clock on the same boot.
**Split justification:** This file has its own single job, separate from the others: Work out whether a stored unseal request has waited long enough, using the uptime clock on the same boot.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n unseal_requested_at core cli voice_rs` shows the start time is never written by any command.
**Failure paths:** No request, an expired request, or a clock behind the high-water mark keeps the seal locked.
**Criterion:** AC-002: `leko request-unseal RULE` stores the start time from the real clock.

### core/src/domain/seal_eval/typing_challenge.rs
**Purpose:** Issue a random typing challenge and check one answer against it at human pace.
**Split justification:** This file has its own single job, separate from the others: Issue a random typing challenge and check one answer against it at human pace.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n typing_ok core cli` shows typing is proven only by the --proof-typing flag.
**Failure paths:** A wrong, reused, expired or too fast answer is refused.
**Criterion:** AC-006: The typing check issues a random challenge of `length` characters with a nonce.

### core/src/domain/seal_eval/password_hash.rs
**Purpose:** Hash a partner password with PBKDF2-HMAC-SHA256 and a salt, and check it in constant time.
**Split justification:** This file has its own single job, separate from the others: Hash a partner password with PBKDF2-HMAC-SHA256 and a salt, and check it in constant time.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n password_hash core cli` shows the field is stored raw and never compared.
**Failure paths:** A malformed hash string never matches; legacy raw values are flagged for rehash.
**Criterion:** AC-008: A partner password is saved as a salted PBKDF2-HMAC-SHA256 string.

### core/src/domain/seal_eval/queued_apply.rs
**Purpose:** Apply only the queued edits that are due, one by one, for the enforcer tick.
**Split justification:** This file has its own single job, separate from the others: Apply only the queued edits that are due, one by one, for the enforcer tick.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n queued_edits_due cli daemon voice_rs` finds no production caller, so due edits never land.
**Failure paths:** An edit that would not validate is dropped and reported, never half applied.
**Criterion:** AC-005: A queued-delay seal lets only the queued edit that is due land.

### core/src/store/proof_state.rs
**Purpose:** Load and atomically save STEM.proof-state.json with unseal requests, password tries and the clock mark.
**Split justification:** This file has its own single job, separate from the others: Load and atomically save STEM.proof-state.json with unseal requests, password tries and the clock mark.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n proof-state core cli` finds no proof state file.
**Failure paths:** A missing file means nothing started; a corrupt file is reported, refuses unlocks and is never overwritten.
**Criterion:** AC-016: Proof state is saved atomically in `STEM.proof-state.json`.

### core/src/io/clock_mark.rs
**Purpose:** Read the real wall clock, the continuous uptime clock, the boot session and the system time zone.
**Split justification:** This file has its own single job, separate from the others: Read the real wall clock, the continuous uptime clock, the boot session and the system time zone.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n SystemClock core/src/io` shows only a wall clock with a caller-chosen zone.
**Failure paths:** An unreadable zone falls back to UTC; an unreadable boot id counts as a new boot.
**Criterion:** AC-003: On the same boot a wait is measured with the monotonic uptime clock.

### core/tests/proof_checks/main.rs
**Purpose:** Test harness for the real seal and pass proof checks.
**Split justification:** This file has its own single job, separate from the others: Test harness for the real seal and pass proof checks.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `ls core/tests` shows 8 entries, so native_passes.rs moves in here.
**Failure paths:** Each module uses temp folders and fixed clocks only.
**Criterion:** AC-002: `leko request-unseal RULE` stores the start time from the real clock.

### core/tests/proof_checks/passes.rs
**Purpose:** The existing pass tests, moved from native_passes.rs.
**Split justification:** This file has its own single job, separate from the others: The existing pass tests, moved from native_passes.rs.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `wc -l core/tests/native_passes.rs` shows 115 lines.
**Failure paths:** Unchanged pass expiry and cap checks.
**Criterion:** AC-013: `request-pass` uses only the rule's own pass.

### core/tests/proof_checks/delays.rs
**Purpose:** Countdown and queued delay tests.
**Split justification:** This file has its own single job, separate from the others: Countdown and queued delay tests.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n countdown core/tests` shows only caller-set start times.
**Failure paths:** Fixed clocks only.
**Criterion:** AC-002: `leko request-unseal RULE` stores the start time from the real clock.

### core/tests/proof_checks/clock_mark.rs
**Purpose:** Clock jump tests for waits.
**Split justification:** This file has its own single job, separate from the others: Clock jump tests for waits.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n monotonic core` finds nothing.
**Failure paths:** Fixed clocks only.
**Criterion:** AC-003: On the same boot a wait is measured with the monotonic uptime clock.

### core/tests/proof_checks/typing.rs
**Purpose:** Typing challenge and task seal tests.
**Split justification:** This file has its own single job, separate from the others: Typing challenge and task seal tests.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n typing core/tests` shows only flag-set proofs.
**Failure paths:** Fixed clocks only.
**Criterion:** AC-006: The typing check issues a random challenge of `length` characters with a nonce.

### core/tests/proof_checks/password.rs
**Purpose:** Password hash, rate limit and legacy rehash tests.
**Split justification:** This file has its own single job, separate from the others: Password hash, rate limit and legacy rehash tests.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n password core/tests` finds no hash tests.
**Failure paths:** Low iteration counts keep the tests fast.
**Criterion:** AC-008: A partner password is saved as a salted PBKDF2-HMAC-SHA256 string.

### core/tests/proof_checks/windows.rs
**Purpose:** Edit window and active schedule buffer tests, overnight windows included.
**Split justification:** This file has its own single job, separate from the others: Edit window and active schedule buffer tests, overnight windows included.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n EditWindowSeal core/tests` shows no window unlock test.
**Failure paths:** Fixed clocks only.
**Criterion:** AC-012: An edit-window seal allows a weakening only inside one of its windows in the system zone.

### core/tests/proof_checks/proof_state.rs
**Purpose:** Proof state save, corrupt file and repeat request tests.
**Split justification:** This file has its own single job, separate from the others: Proof state save, corrupt file and repeat request tests.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n proof_state core` finds nothing.
**Failure paths:** Temp folders only.
**Criterion:** AC-016: Proof state is saved atomically in `STEM.proof-state.json`.

### cli/src/commands/proofs/mod.rs
**Purpose:** The proof commands folder: request-pass, request-unseal and the proof gathering every unlock command uses.
**Split justification:** This file has its own single job, separate from the others: The proof commands folder: request-pass, request-unseal and the proof gathering every unlock command uses.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `find cli/src/commands -maxdepth 1 -name "*.rs"` shows the folder is full, so request_pass.rs moves in here.
**Failure paths:** Each command fails closed with a plain message.
**Criterion:** AC-013: `request-pass` uses only the rule's own pass.

### cli/src/commands/proofs/request_pass.rs
**Purpose:** `leko request-pass` using only the rule's own pass and real checks.
**Split justification:** This file has its own single job, separate from the others: `leko request-pass` using only the rule's own pass and real checks.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n elapsed-seconds cli/src` shows the caller can claim focus time and supply the pass.
**Failure paths:** NoPass, Physical, Mental and an empty cap are refused.
**Criterion:** AC-013: `request-pass` uses only the rule's own pass.

### cli/src/commands/proofs/request_unseal.rs
**Purpose:** `leko request-unseal` saving the countdown start from the real clock.
**Split justification:** This file has its own single job, separate from the others: `leko request-unseal` saving the countdown start from the real clock.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n request-unseal cli` finds no such command.
**Failure paths:** A rule without a countdown seal or a corrupt proof state is refused.
**Criterion:** AC-002: `leko request-unseal RULE` stores the start time from the real clock.

### cli/src/commands/proofs/proof_input.rs
**Purpose:** Ask a typing challenge or password on stderr and read one answer from stdin with a time limit.
**Split justification:** This file has its own single job, separate from the others: Ask a typing challenge or password on stderr and read one answer from stdin with a time limit.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n stdin cli/src/commands` finds no prompt reader.
**Failure paths:** EOF, an empty answer or no answer within the limit fails closed.
**Criterion:** AC-007: `leko edit-rule` on a typing-sealed rule prints the challenge on stderr.

### cli/src/commands/proofs/gather.rs
**Purpose:** Build the proof for one rule's seal from real checks only, for every unlock command.
**Split justification:** This file has its own single job, separate from the others: Build the proof for one rule's seal from real checks only, for every unlock command.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n proof_of cli/src` shows proofs come from --proof-* flags.
**Failure paths:** A failed or missing check leaves that proof false.
**Criterion:** AC-007: `leko edit-rule` on a typing-sealed rule prints the challenge on stderr.

### cli/tests/proof_flows/main.rs
**Purpose:** Test harness for the CLI proof flows.
**Split justification:** This file has its own single job, separate from the others: Test harness for the CLI proof flows.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `find cli/tests -maxdepth 1 -name "*.rs"` shows the folder is full, so pass_request.rs moves in here.
**Failure paths:** Temp stores and in-process clock seams only.
**Criterion:** AC-004: Commands that can unlock refuse `--at` and `--zone`.

### cli/tests/proof_flows/pass_request.rs
**Purpose:** The existing request-pass tests, moved and changed to the real pass flow.
**Split justification:** This file has its own single job, separate from the others: The existing request-pass tests, moved and changed to the real pass flow.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n elapsed-seconds cli/tests` shows tests that claim focus time.
**Failure paths:** Temp stores only.
**Criterion:** AC-013: `request-pass` uses only the rule's own pass.

### cli/tests/proof_flows/unseal_and_prove.rs
**Purpose:** request-unseal, typing prompt and clock flag tests.
**Split justification:** This file has its own single job, separate from the others: request-unseal, typing prompt and clock flag tests.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n request-unseal cli/tests` finds nothing.
**Failure paths:** Temp stores only.
**Criterion:** AC-007: `leko edit-rule` on a typing-sealed rule prints the challenge on stderr.

### voice_rs/src/seal_gate/unlock_start.rs
**Purpose:** Maeve's "start unlock for RULE": stores a countdown start and gives voice the passive countdown proof.
**Split justification:** This file has its own single job, separate from the others: starting a countdown unlock by voice and reading its passive proof.
**Feature:** real-seal-proofs-and-passes
**Existing code checked:** `rg -n start_unseal voice_rs` finds nothing; gated_change.rs uses an empty proof.
**Failure paths:** A corrupt proof state or a clock behind the mark refuses and changes nothing.
**Criterion:** AC-015: Maeve's "start unlock for RULE" stores the countdown request.

## native-pill-and-daily-polish (F6a)

### ui/src/native/mod.rs
**Purpose:** Index of the native AppKit pill modules and the GUI entry point.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e WebViewBuilder ui/src` showed the only window is a wry WebView inside an NSPanel, so nothing native draws the pill yet.
**Failure paths:** No settings file or no screen falls back to defaults; stdin close ends the app.
**Criterion:** AC-001: `leko-pill` builds with no wry or tao and starts no WebKit helper.
**Split justification:** This file has one job (native-pill-entry), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/native/controller.rs
**Purpose:** Pure pill state controller ported from `pill.js` on a virtual clock: states, hold, stop press, move mode, hold watchdog, silent thinking timeout.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e releaseHold ui/src` showed the hold, stop press and move logic only exists in the JS file pill.js today.
**Failure paths:** Bad or unknown messages are ignored; a lost mouse-up or a 5 min hold ends the hold.
**Criterion:** AC-010: a long hold or a lost mouse-up never leaves the pill stuck.
**Split justification:** This file has one job (native-pill-controller), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/native/card_flow.rs
**Purpose:** Pure reply card flow: word and letter reveal timings, collapse timers, hover pause, dismiss fade.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e startTokenStream ui/src` showed the word reveal and collapse timers only exist in the JS file pill.js today.
**Failure paths:** An empty reply opens no card; missing timings fall back to weighted pacing.
**Criterion:** AC-006: the reply card reveals words with the same timings and closes with X, Escape or an outside click.
**Split justification:** This file has one job (native-card-flow), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/native/palette.rs
**Purpose:** Monochrome light and dark colors and the audio bar animation math.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e color-dark-fill ui/src` showed the gray colors only exist as CSS variables in tokens.css today.
**Failure paths:** An unknown theme name uses dark.
**Criterion:** AC-005: light and dark palettes are pure gray and follow the settings file.
**Split justification:** This file has one job (native-palette), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/pill_probes/controller_replay.rs
**Purpose:** `--controller-probe` replays input on a virtual clock through the app wake rule, so tests see posts, sizes, timeouts and idle wake counts with no window.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e input-probe ui/src` showed the existing probe modes only cover the old headless snapshot model.
**Failure paths:** Bad input lines are skipped; the probe exits when stdin closes.
**Criterion:** AC-004: every pill state has the same size, marks and timing as the web pill.
**Split justification:** ui/src/native/ already holds 8 code files; the probes get their own folder and each probe mode its own file.

### ui/src/pill_probes/render_check.rs
**Purpose:** `--render-probe` draws the real pill and card layers offscreen into an sRGB bitmap and counts any pixel whose red, green and blue differ.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e renderInContext -e CGBitmapContextCreate ui/src` finds nothing.
**Failure paths:** A bitmap that cannot be made prints an error line; bad input lines are skipped; the probe exits when stdin closes.
**Criterion:** AC-005: every drawn pixel is gray (red, green and blue equal) in both themes.
**Split justification:** ui/src/native/ already holds 8 code files; the render check is macOS only and separate from the pure controller replay.

### ui/src/native/panel.rs
**Purpose:** The non-activating NSPanel, its frames, click-through and focus, on objc2 0.6.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e create_nonactivating_panel ui/src` showed the panel code uses objc2 0.5 and a wry window handle wrapper.
**Failure paths:** No main screen falls back to a 1440x900 frame.
**Criterion:** AC-008: clicks pass through the clear area and hover is reported once.
**Split justification:** This file has one job (native-panel), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/native/pill_layers.rs
**Purpose:** Core Animation layer tree for the capsule, 7 bars, 3 thinking dots, label and idle dash.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e state-thinking ui/src` showed the capsule, bars and dots are drawn only by CSS rules in pill.css.
**Failure paths:** Layers are made once and reused, so repeated states never add layers.
**Criterion:** AC-004: every pill state has the same size, marks and timing as the web pill.
**Split justification:** This file has one job (native-pill-layers), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/native/card_layers.rs
**Purpose:** Core Animation layers for the reply card: text, aligned table columns, scroll and the close X.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e card-table ui/src` showed the card text, table and close button are drawn only by CSS in card.css.
**Failure paths:** Text taller than the screen scrolls; a closed card frees its text.
**Criterion:** AC-002: memory stays at or under 14 MB after a reply card.
**Split justification:** This file has one job (native-card-layers), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/native/app.rs
**Purpose:** NSApplication loop, main-thread dispatch, stdin and settings threads, mouse monitors, event-driven wake timer.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e PollTick ui/src` showed the old tao loop wakes on a permanent cursor polling thread all the time.
**Failure paths:** stdin close terminates the app; a busy state borrow defers the event.
**Criterion:** AC-003: the native pill speaks the same message protocol as the web pill.
**Split justification:** This file has one job (native-app-loop), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/pill_probes/mod.rs
**Purpose:** The existing `--headless`, `--timer-probe` and `--input-probe` modes moved out of `main.rs`, plus the probe flag dispatch.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e fn.headless ui/src` showed the headless, timer and input probes live inside main.rs beside the WebView code.
**Failure paths:** Bad input lines are skipped.
**Criterion:** AC-003: the native pill speaks the same message protocol as the web pill.
**Split justification:** This file has one job (pill-probe-modes), kept apart so every file stays under 350 lines and each folder under 8 code files.

### tests/ui/native/pill-probe.mjs
**Purpose:** Shared spawn helpers for the native pill tests (controller probe, render probe, process memory).
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e spawnSync tests/ui` showed each old test file repeats its own spawn helper for the pill binary.
**Failure paths:** A missing binary fails the test with a clear message.
**Criterion:** AC-004: every pill state has the same size, marks and timing as the web pill.
**Split justification:** This file has one job (native-pill-test-kit), kept apart so every file stays under 350 lines and each folder under 8 code files.

### tests/ui/native/pill-native.test.mjs
**Purpose:** No WebView, no WebKit helpers, idle and post-card memory.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e phys_footprint tests` found no test that measures the pill memory or its WebKit helpers today.
**Failure paths:** The spawned pill is killed in a finally block.
**Criterion:** AC-002: idle memory stays at or under 12 MB and returns after a reply card.
**Split justification:** This file has one job (native-pill-memory-test), kept apart so every file stays under 350 lines and each folder under 8 code files.

### tests/ui/native/pill-native-bridge.test.mjs
**Purpose:** Message protocol parity, bad lines ignored, exit on stdin close.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e audio_level tests/ui` showed the old bridge test checks source files, not the live message protocol.
**Failure paths:** Time-boxed spawn.
**Criterion:** AC-003: the native pill speaks the same message protocol as the web pill.
**Split justification:** This file has one job (native-bridge-test), kept apart so every file stays under 350 lines and each folder under 8 code files.

### tests/ui/native/pill-native-states.test.mjs
**Purpose:** State sizes, marks, timings and gray palettes with theme reload.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e headless tests/ui` showed the old state test covers only the headless model and CSS strings.
**Failure paths:** Temp settings folders only.
**Criterion:** AC-005: light and dark palettes are pure gray and follow the settings file.
**Split justification:** This file has one job (native-states-test), kept apart so every file stays under 350 lines and each folder under 8 code files.

### tests/ui/native/pill-native-card.test.mjs
**Purpose:** Card reveal timings, tables, wrap and scroll, close paths, empty reply.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e streamText tests/ui` showed the old card timing test runs the removed JS inside a node VM.
**Failure paths:** Probe only, no window.
**Criterion:** AC-006: the reply card reveals, lays out tables and closes like the web card.
**Split justification:** This file has one job (native-card-test), kept apart so every file stays under 350 lines and each folder under 8 code files.

### tests/ui/native/pill-native-input.test.mjs
**Purpose:** Move mode, click-through and hover, push-to-talk paths, stuck hold recovery.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e move_toggle tests/ui` showed the old move and input tests check the removed JS and tao strings.
**Failure paths:** Temp position files only.
**Criterion:** AC-010: a long hold or a lost mouse up never leaves the pill stuck.
**Split justification:** This file has one job (native-input-test), kept apart so every file stays under 350 lines and each folder under 8 code files.

### ui/src/lib.rs
**Purpose:** The pill modules as the `leko_pill` library, so `main.rs` and the voice turn watchdog test share one controller.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -n -e "\[lib\]" ui/Cargo.toml` finds no library target; the controller is reachable only inside the pill binary.
**Failure paths:** None at run time; it only declares modules and the start function, which runs a probe or the native pill.
**Criterion:** AC-011: a panicking or silent turn returns the pill to idle.
**Split justification:** main.rs stays a one-line entry point; the voice test needs the controller without starting a window.

### voice_rs/tests/turn_watchdog/main.rs
**Purpose:** A panicking turn sends error, and a silent thinking pill returns to idle.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e catch_unwind voice_rs/src` found nothing, so a panicking turn thread sends no event today.
**Failure paths:** Bounded waits only.
**Criterion:** AC-011: a panicking or silent turn returns the pill to idle.
**Split justification:** This file has one job (turn-watchdog-test), kept apart so every file stays under 350 lines and each folder under 8 code files.

### tests/ui/run-ui-tests.mjs
**Purpose:** One runner for every tests/ui file and the tests/ui/native suite, counting failures.
**Feature:** native-pill-and-daily-polish
**Existing code checked:** `grep -rn -e tests/ui .github scripts` found no runner, so each test file was started by hand in a shell loop.
**Failure paths:** A failing or crashing test file is counted and the runner exits non zero.
**Criterion:** AC-004: every pill state has the same size, marks and timing as the web pill.
**Split justification:** This file has one job (ui-test-runner), kept apart so every file stays under 350 lines and each folder under 8 code files.

### voice_rs/src/bluetooth_output/mic_choice.rs
**Purpose:** Decide which microphone a press records from, given the default devices and their transports.
**Feature:** bluetooth-reply-audio
**Existing code checked:** `grep -rn -e default_input_device voice_rs/src` shows only voice_rs/src/audio.rs opening the system default mic with no device check, so a rule is needed.
**Failure paths:** A missing default device, an empty device list or no built-in mic all answer "keep the default mic".
**Criterion:** AC-001: the built-in mic is used when one Bluetooth headset is both default mic and default speaker.
**Split justification:** This file has one job (the mic rule), kept apart from the CoreAudio reads and the tone so the rule is tested with made-up devices.

### voice_rs/src/bluetooth_output/device_lookup.rs
**Purpose:** Read the default input, default output and device transports from CoreAudio in one snapshot.
**Feature:** bluetooth-reply-audio
**Existing code checked:** `grep -rn -e AudioObjectGetPropertyData -e kAudioDevicePropertyTransportType voice_rs/src ui/src audio/src` found nothing, so no code reads a device transport today.
**Failure paths:** Any failed property read gives an empty snapshot, which the callers treat as not Bluetooth.
**Criterion:** AC-011: a failed Bluetooth check never blocks or delays a reply.
**Split justification:** This file has one job (the unsafe CoreAudio reads), kept apart from the pure mic rule so that rule can be tested with made-up devices.

### voice_rs/src/bluetooth_output/warm_window.rs
**Purpose:** Hold the warm-up timing: when the tone started, when it must stop, and how long a reply still has to wait.
**Feature:** bluetooth-reply-audio
**Existing code checked:** `grep -rn -e warm_duration -e preroll -e pre_roll voice_rs/src` found nothing, so no warm-up timing exists in the Rust voice code.
**Failure paths:** A window that is off or failed to open reports a wait of zero and no release time.
**Criterion:** AC-007: a cold reply waits only the missing warm-up and a warm reply waits nothing.
**Split justification:** This file has one job (pure timing with the clock passed in), kept apart from the audio thread so the 5 s, 30 s and 0.65 s rules are tested without sound.

### voice_rs/src/bluetooth_output/wake_tone.rs
**Purpose:** Make the faint 180 Hz tone and play it on a short-lived thread that exits at release.
**Feature:** bluetooth-reply-audio
**Existing code checked:** `grep -rn -e build_output_stream -e default_output_device voice_rs/src ui/src audio/src` found nothing, so no code opens an output stream today.
**Failure paths:** A stream that cannot open marks the window as failed and the thread exits; nothing is retried.
**Criterion:** AC-004: the wake tone is a faint 180 Hz sine that fades in.
**Split justification:** This file has one job (tone samples and the stream thread), kept apart so every file stays under 350 lines.

### voice_rs/src/bluetooth_output/mod.rs
**Purpose:** Tie the press, release, stop and reply steps to the mic rule, the tone and the wait, with the two off switches.
**Feature:** bluetooth-reply-audio
**Existing code checked:** `grep -rn -e LEKO_BT_MIC -e LEKO_BT_WARM voice_rs/src` found nothing, so neither switch nor any Bluetooth step exists yet.
**Failure paths:** With a switch off, a failed check or a failed stream the steps do nothing and replies play as before.
**Criterion:** AC-008: the reply card and the sound start together after the wait.
**Split justification:** This file has one job (the order of steps in a turn), kept apart from device reads, timing and sound so each part stays small.

### voice_rs/src/conversation/mod.rs
**Purpose:** Hold one conversation: its number, the live turn number and the turn context, and decide which late results are dropped.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -rn -e active_id -e turn_id voice_rs/src` shows only `TurnRunner` in voice_rs/src/ui_bridge.rs, whose `cancel()` leaves `active_id` live, and `grep -rn "TurnContext::default" voice_rs/src/main.rs` shows the context is never reset by any action.
**Failure paths:** A result whose conversation or turn number is not the live one is dropped and writes nothing; a reset with no turn running only bumps the number.
**Criterion:** AC-019: context is kept after `hush`, empty after `stop`, `ptt_cancel` or `thread_end`, and every turn carries its own turn number next to the conversation number.
**Split justification:** This file has one job (the conversation boundary), kept out of voice_rs/src/main.rs, which is 326 lines and pinned at 8 files in its folder.

### voice_rs/src/conversation/mute_setting.rs
**Purpose:** Read and save the `muteVoice` choice in `pill-config.json`.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -rn -i mute voice_rs/src ui/src` found no mute setting; `update_pill_config` in voice_rs/src/turn_context.rs is the only config writer (temp file and rename) and ignores a corrupt file silently.
**Failure paths:** A missing, empty or corrupt config loads as voice on, is reported in the log and is not overwritten; a failed write leaves the old file whole.
**Criterion:** AC-007: the mute choice is saved as `muteVoice` with a temp file and rename, and a bad config is never overwritten.
**Split justification:** This file has one job (one setting on disk), kept apart from the conversation rules so it is tested with files alone.

### voice_rs/src/conversation/pill_actions.rs
**Purpose:** Map each pill action (`stop`, `ptt_cancel`, `hush`, `thread_end`, `mute_on`, `mute_off`) to what is cancelled, kept, reset and sent back.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n '"ptt_cancel" | "stop"' voice_rs/src/main.rs` shows one branch that cancels and never resets the context, and every other action falls into `_ => {}`.
**Failure paths:** An unknown action changes nothing; `hush` or `thread_end` with no turn running is a quiet no-op apart from the reset.
**Criterion:** AC-020: a hold that continues keeps one wake tone, and a quick tap or a closed thread leaves none.
**Split justification:** This file has one job (the action table), kept apart from the state it acts on so each action is tested without audio.

### ui/src/native/thread/mod.rs
**Purpose:** Tie the turn list, bubble layers, capsule, menu and glide into the card, and report the thread to the probes.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n "query\|tokens" ui/src/native/card_flow.rs` shows `CardFlow` holds one question and one reply with no list.
**Failure paths:** An empty thread shows no card; a reply with no open turn still gets its own turn.
**Criterion:** AC-010: a follow-up turn keeps the earlier bubbles and adds the new ones underneath.
**Split justification:** This file has one job (wiring the thread parts), because ui/src/native/ has one free slot and its files are within 24 lines of the limit.

### ui/src/native/thread/turns.rs
**Purpose:** Keep the list of turns (user text, reply text, table), capped at 12, with the newest reply for copying.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -rn "Vec<Turn\|struct Turn" ui/src` found nothing, so no turn list exists.
**Failure paths:** A 13th turn drops the oldest; removing an unanswered follow-up leaves earlier turns untouched; clearing frees all text.
**Criterion:** AC-014: the thread keeps at most 12 turns and closing the card frees them all.
**Split justification:** This file has one job (pure thread data), kept apart from layers so the 12 turn rule is tested without a window.

### ui/src/native/thread/bubble_layers.rs
**Purpose:** Draw one bubble pair per turn from a small pool of layers and lay them out top to bottom.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n "query_bg\|body_bg" ui/src/native/card_layers.rs` shows exactly one question layer and one reply layer.
**Failure paths:** Layers of dropped or cleared turns are removed from the tree and their text blanked; an empty reply adds no bubble.
**Criterion:** AC-013: no bubble ever touches or passes under the twin capsule.
**Split justification:** This file has one job (bubble layers and their layout), kept out of card_layers.rs, which is at 344 lines.

### ui/src/native/thread/corner_capsule.rs
**Purpose:** Draw the 53 x 24 pt twin capsule with its divider and hover state, and hit test its two halves.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n "CardHit::Close\|close_hovered" ui/src/native/*.rs` shows only the 22 pt round close button and its single hit rectangle.
**Failure paths:** A point outside the capsule hits neither half; the divider pixel belongs to neither half.
**Criterion:** AC-001: the corner shows one twin capsule, 53 x 24 pt, 6 pt from the top and right edges.
**Split justification:** This file has one job (the capsule), kept apart from the menu it opens.

### ui/src/native/thread/corner_menu.rs
**Purpose:** Hold the 3 row menu: its open state, row labels (Mute or Unmute voice, Copy last reply or Copied, Move pill), dimming, layers and hit test.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -rn -i "menu" ui/src/native` found no menu code.
**Failure paths:** A click on a dimmed row does nothing; closing the menu never touches the thread; the 0.9 s Copied label ends with the menu closed and no timer left.
**Criterion:** AC-003: the menu opens inside the card with exactly 3 rows in order, fully visible on a 120 pt card.
**Split justification:** This file has one job (the menu), kept apart from the capsule and from the actions the rows trigger.

### ui/src/native/thread/glide_scroll.rs
**Purpose:** Ease the view to the newest message, follow the reply as it appears, and pause while the user has scrolled up.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n "scroll" ui/src/native/card_layers.rs ui/src/native/app.rs` shows only wheel scrolling with a clamp and no automatic scroll.
**Failure paths:** With nothing to scroll the glide does nothing; when the glide ends its timer is gone; a user scroll stops the follow until the next turn.
**Criterion:** AC-011: the view glides to the newest message within 300 ms and keeps the newest words in view.
**Split justification:** This file has one job (pure scroll motion with the clock passed in), so it is tested without a window.

### ui/src/native/thread/clipboard.rs
**Purpose:** Put plain text on the system clipboard, or on a named test pasteboard in debug mode, and read it back.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -rn -i "pasteboard\|clipboard" ui/src` found nothing.
**Failure paths:** Empty text is never written; a failed write reports false and the row does not read Copied.
**Criterion:** AC-008: Copy last reply puts the full plain text of the newest reply on the clipboard.
**Split justification:** This file has one job (the pasteboard calls), the only unsafe AppKit code of the feature outside drawing.

### ui/src/native/thread/hold_rule.rs
**Purpose:** Decide from what is drawn whether a press, tap or close cancels (`stop`), continues (`hush`) or ends the thread (`thread_end`).
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n '"stop"' ui/src/native/controller.rs` shows a press with a card open always posts `stop` and closes the card.
**Failure paths:** A press with no card posts only `ptt_start`; a hold that posts `stop` never also posts `thread_end`.
**Criterion:** AC-017: a hold during a follow-up's thinking sends `hush` then `ptt_start`, never `stop`.
**Split justification:** This file has one job (one pure decision table), kept out of controller.rs, which is at 336 lines.

### ui/src/native/reveal/tokens.rs
**Purpose:** Split a reply into words (or letters) with a reveal weight each, and read word timings from a voice message.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n "fn tokenize\|fn token_weight\|fn timings_of" ui/src/native/card_flow.rs` found them at the top of the card flow, which is at 332 lines and must give code away.
**Failure paths:** Empty text gives no tokens; missing timings give an empty list and the weights drive the reveal.
**Criterion:** AC-016: the text of a silenced reply finishes appearing within 260 ms (the card flow gains the silence step by giving this code away).
**Split justification:** This file has one job (turn text into reveal tokens), moved whole out of card_flow.rs so that file stays under 350 lines.

### ui/src/pill_probes/debug_hooks.rs
**Purpose:** Hold the debug pill's stdin commands (mouse, slot, scroll, outside, snapshot) so the app file stays under its line limit.
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n "fn on_debug" ui/src/native/app.rs` shows the commands live inside app.rs, which is at 348 lines.
**Failure paths:** Commands run only when LEKO_PILL_DEBUG=1; an unknown command prints its own name and changes nothing.
**Criterion:** AC-022: the debug snapshot reports the outside click watcher and next_wake so the test can prove they stop when the card closes.
**Split justification:** This file has one job (the test commands), moved out of app.rs, which cannot grow.

### ui/src/native/controller/thread_actions.rs
**Purpose:** The controller's thread steps: keep or drop earlier turns, close the thread with `stop` and `thread_end`, and run the corner menu rows (mute, copy, move).
**Feature:** pill-thread-and-corner-menu
**Existing code checked:** `grep -n "dismiss_card\|close_click" ui/src/native/controller.rs` shows every close path ends in `dismiss_card` and nothing keeps earlier turns.
**Failure paths:** Copy with no reply does nothing and never writes an empty clipboard; a closed card clears the menu and the thread in one step; `thread_end` goes out only when a card was open.
**Criterion:** AC-004: a click outside the menu or Esc closes only the menu and leaves the thread alone; a second Esc closes the card.
**Split justification:** This file has one job (thread and menu steps of the controller), a child module of the controller so it reaches its private state, kept out of controller.rs at 336 lines.

### glide/src/msi/q8_cpu/q8_source.rs
**Purpose:** Read the FP16 table of contents and hash FP16 tensors, moved out of q8_weights.rs so that file stays under 350 lines.
**Feature:** harvest-glide-q8
**Existing code checked:** `grep -rn -e fp16_toc -e fp16_tensor_sha glide/src` shows them in q8_weights.rs (347 lines) and q8_pack.rs; moved whole.
**Failure paths:** A short or cut FP16 file returns a plain CorruptModel error, never a panic; behaviour is unchanged (code moved whole, re-exported).
**Criterion:** AC-003: `pack-q8 --self-contained` writes a version 3 `.glidem-q8` that also stores the FP16 token embeddings, embedding norm, final norm, readout and every norm the q8 path reads.
**Split justification:** This file has one job (read the FP16 table and hash FP16 tensors), moved whole out of q8_weights.rs, which is at 347 lines.

### glide/src/msi/q8_cpu/q8_container.rs
**Purpose:** The v3 part of a `.glidem-q8`: the extension descriptor, the embedded FP16 image of the non-quantized tensors, and the view that opens it.
**Feature:** harvest-glide-q8
**Existing code checked:** `grep -rn -e fp16_at -e kept_ranges glide/src/msi/metal` shows Metal reads the FP16 payload by tensor offset, so an embedded FP16 image can serve it; q8_weights.rs v2 header has no free bytes.
**Failure paths:** Bad descriptor, misaligned or short image, or an image whose model header differs from the q8 header returns a plain CorruptModel error; v2 files report no image.
**Criterion:** AC-003: both a Mac Metal session and a CPU session open and answer from that one file when no FP16 `.glidem` exists in the folder.

### glide/src/msi/q8_cpu/q8_select.rs
**Purpose:** Choose the weights for a session: v3 self-contained file, then v2 file with its FP16 file, then FP16 alone.
**Feature:** harvest-glide-q8
**Existing code checked:** `grep -rn -e load_q8 glide/src` shows one loader in engine.rs (v2 plus check_source, logs `glide: ignoring ...`) used for CPU and Metal.
**Failure paths:** A bad, cut or unknown-version q8 file is logged on stderr, never written, and the loader falls back; with no FP16 file left it returns a plain error.
**Criterion:** AC-006: The loader picks a self-contained v3 file first, then a v2 file with its FP16 file, then FP16 alone.
**Split justification:** This file has one job (choose v3, v2 or FP16 weights for a session), kept out of engine.rs and q8_container.rs, which each have another job.

### glide/src/msi/tests/q8_gates/self_contained.rs
**Purpose:** Real-model gates: two-file q8 vs FP16 verdicts, self-contained q8 on Metal and CPU, bit equality with two-file q8, bad q8 files, and the Facts Blob prompt.
**Feature:** harvest-glide-q8
**Existing code checked:** `grep -rn -e LEKO_GLIDE_Q8_GATES_DIR glide/src` shows workspace_reuse.rs reads it and skips when unset; the new tests fail instead.
**Failure paths:** LEKO_GLIDE_Q8_GATES_DIR unset makes the real-model tests fail with a clear message; folders are built under that directory and the live folder is never written.
**Criterion:** AC-002: With a two-file q8 setup, all 12 recorded verdict cases give the same verdict as the FP16 path and every class probability differs by 0.015 or less.
**Split justification:** This file has one job (the real-model gates of this feature), kept apart from the unit checks in q8_file_checks.rs.

### glide/tests/harvest_q8.rs
**Purpose:** Integration gates for the merge, the pack-q8 command (arguments, determinism, failed write, live folder), git hygiene, FP16 parity and layout rules.
**Feature:** harvest-glide-q8
**Existing code checked:** `grep -rn -e real_model_dir -e cpu_bench glide/tests` shows the helpers in cli_runner.rs that run glide-cpu-bench.
**Failure paths:** Real-model tests fail with a clear message when LEKO_GLIDE_Q8_GATES_DIR is unset; the failed-write test checks no final or temp file remains.
**Criterion:** AC-005: `pack-q8` with a missing or wrong argument prints its usage line to stderr and exits 2; a good run prints the output path, size and SHA-256 to stdout and exits 0; packing the same input twice gives byte-identical files.
**Split justification:** This file has one job (integration gates of this feature through the CLI and git), kept apart from cli_runner.rs, which tests other commands.

### voice_rs/src/dictation/idle_settings.rs
**Purpose:** Read the two idle-unload settings: speech 15 s (`LEKO_STT_IDLE_UNLOAD_SECONDS`) and isolation 300 s (`LEKO_ISOLATION_IDLE_UNLOAD_SECONDS`).
**Feature:** harvest-kroko-and-alkove
**Existing code checked:** `grep -rn default_idle_timeout voice_rs` shows persistent.rs defines one 300 s default and isolation/worker_client.rs reuses it, so one change would move both.
**Failure paths:** A missing, empty, text or negative value falls back to that setting's default; 0 stays 0 (never unload).
**Criterion:** AC-006: Speech unloads after 15 idle seconds by default while the isolation worker keeps 300 s under its own setting.
**Split justification:** One job (idle defaults), kept out of persistent.rs, which is 338 lines and may not pass 349.

### voice_rs/src/dictation/kroko_model_file.rs
**Purpose:** Find the `.krokom` model file in the model folder and give one plain error naming the file and `LEKO_KROKO_MODEL_DIR` when it is missing, empty or cut short.
**Feature:** harvest-kroko-and-alkove
**Existing code checked:** `grep -rn model_ready voice_rs/src` shows persistent.rs checks tokens.txt and encoder.onnx only; the old one-shot path reported the missing files in oneshot.rs, which is removed.
**Failure paths:** Missing, empty, short or corrupt files return Err with the path and the setting name; the file is only opened read only, never created or written.
**Criterion:** AC-005: A missing, cut short or corrupt `.krokom` file gives one plain error naming the file and LEKO_KROKO_MODEL_DIR and writes nothing.
**Split justification:** One job (locate and vet the model file), shared by the host check and the worker, kept apart from persistent.rs and worker_main.rs.

### voice_rs/tests/kroko_harvest/main.rs
**Purpose:** Gates for the Kroko swap: sherpa gone and crate pinned, stuck decode timeout and fast cancel, bad model file errors, layout rules.
**Feature:** harvest-kroko-and-alkove
**Existing code checked:** `grep -rn sherpa voice_rs/tests` shows stt_persistent_worker.rs and others use the old worker type; the mock-worker pattern is in tests/ui_bridge_and_idle.rs.
**Failure paths:** The model folder is only read; the bad-file tests copy into a temp folder and compare bytes before and after.
**Criterion:** AC-001: sherpa is gone and kroko is pinned
**Split justification:** One test target for this feature, with parity.rs and idle.rs as its modules.

### voice_rs/tests/kroko_harvest/parity.rs
**Purpose:** Kroko transcripts of the 3 corpus clips equal the recorded sherpa transcripts byte for byte.
**Feature:** harvest-kroko-and-alkove
**Existing code checked:** `voice_rs/tests/stt_persistent_worker.rs` reads baseline-transcripts.json from the .agent folder; this copy is a tracked fixture.
**Failure paths:** A missing model or fixture fails with a message naming the path and LEKO_KROKO_MODEL_DIR.
**Criterion:** AC-002: Kroko transcript text is byte-identical to the recorded sherpa transcripts.
**Split justification:** One job (transcript parity), separate from the timing and layout tests in main.rs.

### voice_rs/tests/kroko_harvest/idle.rs
**Purpose:** The idle defaults (15 s speech, 300 s isolation, overrides, bad values) and that an idle unload never stops a running decode.
**Feature:** harvest-kroko-and-alkove
**Existing code checked:** `tests/ui_bridge_and_idle.rs` and `tests/isolation_worker/main.rs` have mock-worker idle tests with 50 ms timeouts; none checks the default values.
**Failure paths:** Env vars are set and cleared inside one test, run with `--test-threads=1`.
**Criterion:** AC-006: speech unloads after fifteen idle seconds and isolation keeps three hundred
**Split justification:** One job (idle timeouts), separate from parity.rs and main.rs.

### voice_rs/src/dialog/mod.rs
**Purpose:** Hold the open thread's dialog state (turn history and the block draft) and route a turn through GLiDE with that state.
**Feature:** multi-turn-voice-router
**Existing code checked:** `grep -n route_turn voice_rs/src/replies.rs` shows the router is called with the bare text; `glide/src/pass_k/stages.rs` already has `route_turn_with_state`; `conversation/mod.rs` resets the whole TurnContext on stop, ptt_cancel and thread_end.
**Failure paths:** Empty history calls `route_turn` unchanged so the prompt is byte identical; a router error is passed up as before.
**Criterion:** AC-009: With empty history the router prompt is byte-identical to today
**Split justification:** voice_rs/src is full (8 files) and replies.rs and main.rs are near the cap, so the dialog code lives in its own folder.

### voice_rs/src/dialog/history.rs
**Purpose:** Keep the last 12 turns of the thread and render them as the GLiDE state text.
**Feature:** multi-turn-voice-router
**Existing code checked:** `ui/src/native/thread/turns.rs` MAX_TURNS is 12; TurnContext keeps only the last reply.
**Failure paths:** The oldest turn is dropped first; each line is cut to a fixed length so the prompt stays short.
**Criterion:** AC-006: History holds at most the last 12 turns

### voice_rs/src/dialog/spoken_length.rs
**Purpose:** Read a spoken block length (two hours, 3 hours, 90 minutes, an hour and a half, half an hour) into minutes.
**Feature:** multi-turn-voice-router
**Existing code checked:** `grep -rn "minutes" voice_rs/src` shows no spoken length parser; spoken_to_written.rs only converts digits words in ITN.
**Failure paths:** Anything unreadable, zero or over 24 hours returns Unclear so Maeve asks again; it never guesses.
**Criterion:** AC-004: spoken lengths are read and unknown lengths are asked again

### voice_rs/src/dialog/block_sites.rs
**Purpose:** Find the sites a sentence names, keeping section targets such as youtube.com/shorts whole, and say them back in plain words.
**Feature:** multi-turn-voice-router
**Existing code checked:** `extract_domain` in turn_context.rs is private and collapses YouTube Shorts to youtube.com.
**Failure paths:** No named site gives an empty list; an explicit domain with a path is kept as said.
**Criterion:** AC-001: the site YouTube Shorts is filled

### voice_rs/src/dialog/block_draft.rs
**Purpose:** The pending block draft (sites and length), how a sentence edits it, and Maeve's replies for it.
**Feature:** multi-turn-voice-router
**Existing code checked:** `build_draft` in turn_context.rs only pre-fills strings and cannot edit them; custom_rules/rule_create.rs shows the rule shape.
**Failure paths:** A length that cannot be read leaves the draft as it was and asks again; no reply holds an em or en dash.
**Criterion:** AC-002: a correction changes the length and keeps the site

### voice_rs/src/dialog/block_step.rs
**Purpose:** One dialog turn: start a draft, edit it, confirm it into a rule, or hand an applied block to the edit gate.
**Feature:** multi-turn-voice-router
**Existing code checked:** `seal_gate::create` makes plain site rules with no length; `custom_rules::handle` runs before it.
**Failure paths:** An unreadable or unsaveable rules file is reported and the draft is kept; cancel words drop the draft.
**Criterion:** AC-003: add too puts a second site on the same draft

### voice_rs/src/dialog/applied_edit.rs
**Purpose:** Edit a block that was already applied in this thread, through core::allow_edit with the real direction of the change.
**Feature:** multi-turn-voice-router
**Existing code checked:** `seal_gate/gated_change.rs` uses allow_edit for off, on, seal, delete; `direction_of` reads any schedule or target change as Weaken, so longer lengths need their own direction.
**Failure paths:** Blocked and queued edits leave the rule unchanged or queue it; a rule that is gone or not a timed site block is reported and nothing is written.
**Criterion:** AC-008: follow ups that loosen a sealed block are refused and tightening is allowed

### voice_rs/tests/multi_turn/main.rs
**Purpose:** Gates for the multi turn router: follow ups build one draft, history clears and caps, empty history is byte identical, layout rules.
**Feature:** multi-turn-voice-router
**Existing code checked:** `voice_rs/tests/maeve_replies.rs` has the mock scorer pattern; tests/conversation/main.rs covers hush and stop on the old context.
**Failure paths:** Mock scorer records every prompt; all files are in a temp folder.
**Criterion:** AC-001: a follow up fills the site and length of the pending block draft
**Split justification:** voice_rs/tests has 8 files, so a folder target.

### voice_rs/tests/multi_turn/duration.rs
**Purpose:** The spoken length parser cases and the ask again path.
**Feature:** multi-turn-voice-router
**Existing code checked:** No earlier length tests exist.
**Failure paths:** Unknown lengths must produce Unclear and a question, never a number.
**Criterion:** AC-004: spoken lengths are read and unknown lengths are asked again

### voice_rs/tests/multi_turn/seals.rs
**Purpose:** Follow ups on an applied block: loosening is refused while sealed and tightening is allowed.
**Feature:** multi-turn-voice-router
**Existing code checked:** tests/seal_gate/main.rs shows how sealed rules are written to a temp rules file.
**Failure paths:** The rules file is read back after each refusal and compared to what it was.
**Criterion:** AC-008: follow ups that loosen a sealed block are refused and tightening is allowed

### voice_rs/tests/multi_turn/scripted_router.rs
**Purpose:** Scripted history-aware router and thread driver shared by the multi turn tests.
**Feature:** multi-turn-voice-router
**Existing code checked:** voice_rs/tests/maeve_replies.rs mock scorer, stt and tts; replies::handle_voice_turn_with_paths.
**Failure paths:** Router out of scope without history so lost context fails the tests; temp dir keeps the rules file isolated.
**Criterion:** AC-001: a follow up fills the site and length of the pending block

### glide/src/v3_asset/mod.rs
**Purpose:** Module root that exposes the model file choice for v3-only model folders.
**Feature:** glide-v3-standalone-asset
**Existing code checked:** `grep -rn "fn validate_model_dir" glide/src` showed the only loader check, in `model_store.rs`, which demanded the FP16 file.
**Failure paths:** No logic of its own; it only re-exports the choice functions.
**Criterion:** AC-008: the warm file is the file the loader will open
**Split justification:** Rust needs a module root for the folder; it holds only the module line and re-exports.

### glide/src/v3_asset/model_file_choice.rs
**Purpose:** Pick the weights file the loader opens for a folder (v3 q8 alone, or the FP16 file) and read the q8 header without changing anything.
**Feature:** glide-v3-standalone-asset
**Existing code checked:** `grep -rn "fn select" glide/src/msi/q8_cpu` showed `q8_select.rs` picks q8 or FP16 only after the outer FP16 check already passed.
**Failure paths:** Empty, cut short, wrong magic, unknown version and length mismatch each give one error naming the q8 file; a v2 file with no FP16 file names the FP16 file.
**Criterion:** AC-001: a folder with only the v3 q8 file opens and gives the same answers on metal and cpu
**Split justification:** `model_store.rs` keeps the manifest checks; this file owns only the weights choice.

### glide/tests/standalone_v3/main.rs
**Purpose:** Real-model and file tests for a v3-only model folder, built in a temp folder from `LEKO_GLIDE_Q8_GATES_DIR`.
**Feature:** glide-v3-standalone-asset
**Existing code checked:** `grep -rn "fn folders" glide/src/msi/tests/q8_gates` showed `self_contained.rs` builds linked folders the same way, but only through crate-internal calls.
**Failure paths:** A missing variable prints NOT RUN; a set variable with missing files fails; any folder under the live models folder is refused.
**Criterion:** AC-013: the live model folder is never opened or changed by these tests
**Split justification:** `glide/tests` already has 8 files, so the new target is a folder.

### glide/tests/standalone_v3/folders.rs
**Purpose:** Builds the linked temp model folders (v3 only, v2 only, FP16 only, two file) and the live folder guard for the standalone tests.
**Feature:** glide-v3-standalone-asset
**Existing code checked:** `grep -rn "fn link" glide/src/msi/tests/q8_gates` showed the link helper is crate-internal and cannot be used from `glide/tests`.
**Failure paths:** Refuses roots inside the live models folder and fails when a needed lab file is missing.
**Criterion:** AC-013: the live model folder is never opened or changed by these tests
**Split justification:** Keeps `main.rs` under 349 lines.

### glide/tests/standalone_v3/commands.rs
**Purpose:** Runs `glide-eval-cli` and `glide-cpu-bench` on the temp folders and checks their output, exit codes and written files.
**Feature:** glide-v3-standalone-asset
**Existing code checked:** `grep -rln "glide-eval-cli" glide/tests` showed `cli_runner.rs` drives the CLI against the live folder only.
**Failure paths:** A missing binary or a hung child fails the test with its stderr.
**Criterion:** AC-005: glide eval cli starts and answers on a v3 only folder on metal and cpu
**Split justification:** Keeps `main.rs` under 349 lines.

### cli/tests/launch_agent_paths.rs
**Purpose:** Checks that the pill LaunchAgent points `LEKO_KROKO_MODEL_DIR` at the folder that holds `kroko-asr-xl-en.krokom`.
**Feature:** glide-v3-standalone-asset
**Existing code checked:** `grep -rn "kroko-asr-xl-en-offline" cli/src` showed `daily_driver/mod.rs:96-98` returns the removed sherpa folder.
**Failure paths:** The plist is written into a temp home only.
**Criterion:** AC-011: The LaunchAgent that `leko agent install` writes for the pill sets `LEKO_KROKO_MODEL_DIR` to the folder that holds `kroko-asr-xl-en.krokom`

### glide/tests/standalone_v3/layout.rs
**Purpose:** Checks the files changed on the queue branch against the line, name, folder and dash rules, the protected paths and the tracked model files.
**Feature:** glide-v3-standalone-asset
**Existing code checked:** `grep -rn "MODEL_EXTENSIONS" glide/tests` showed `harvest_q8.rs` checks tracked model files for the last queue only.
**Failure paths:** A git command that fails stops the test with its stderr.
**Criterion:** AC-014: changed files keep the layout rules and protected paths are untouched
**Split justification:** Keeps `main.rs` under 349 lines with the git checks in their own file.

### glide/tests/router_bench/main.rs
**Purpose:** The router benchmark test target: loads the tracked case files and shares the case type with the check files.
**Feature:** glide-layer-bench-and-routing
**Existing code checked:** `git ls-files glide/tests` showed only `pass_k_parity.rs` routes phrases, and it reads an untracked scratch folder.
**Failure paths:** A bad case line fails the test with the file and line number.
**Criterion:** AC-001: the case files hold at least 120 well formed cases in eight slices
**Split justification:** `glide/tests` already has 8 files, so the new target is a folder.

### glide/tests/router_bench/case_file.rs
**Purpose:** Checks the case files, the baseline file, the absence of outside data paths, and the layout rules.
**Feature:** glide-layer-bench-and-routing
**Existing code checked:** `grep -rn "glide-eval" glide/tests` showed `pass_k_parity.rs` is the only test reading outside data.
**Failure paths:** Every check names the case id or file that broke it.
**Criterion:** AC-001: the case files hold at least 120 well formed cases in eight slices
**Split justification:** File checks need no model, so they stay apart from the model runs.

### glide/tests/router_bench/bench_runner.rs
**Purpose:** Runs one case through the router with a recording scorer and scores the labels and the per stage leads.
**Feature:** glide-layer-bench-and-routing
**Existing code checked:** `grep -rn "impl Scorer for" glide/tests` showed only mock scorers, none that records real results.
**Failure paths:** A router error is a failed case with its message, never a skip.
**Criterion:** AC-004: the router meets the overall slice and holdout limits on real q8
**Split justification:** Keeps `model_run.rs` under 349 lines.

### glide/tests/router_bench/model_run.rs
**Purpose:** Finds the v3 q8 model, opens it from a temp folder of links, and runs the limit, guard and anchor checks.
**Feature:** glide-layer-bench-and-routing
**Existing code checked:** `grep -rn "resolve_model_dir(None)" glide/tests` showed `cli_runner.rs` and `pass_k_parity.rs` open the live folder directly.
**Failure paths:** A set variable with no usable model fails; only no model anywhere prints the NOT RUN line.
**Criterion:** AC-002: the bench runs on the real q8 model whenever one is found
**Split justification:** The model runs need the engine; the file checks do not.

### glide/tests/router_bench/outcome_shape.rs
**Purpose:** Checks with a mock scorer that the route outcome keeps the Tier 2 sub label and that the eval CLI prints it.
**Feature:** glide-layer-bench-and-routing
**Existing code checked:** `grep -rn "sub_label" glide/src voice_rs/src` showed no such field anywhere yet.
**Failure paths:** A missing field fails with the outcome JSON.
**Criterion:** AC-007: the tier 2 sub label is kept in the route outcome
**Split justification:** A mock only check, apart from the real model runs.

### voice_rs/tests/multi_turn/topic_switch.rs
**Purpose:** Mock router checks for the sub label replies, the absent chat log, Stage 0 and the parsers in front of it.
**Feature:** glide-layer-bench-and-routing
**Existing code checked:** `grep -rn "Earlier in this conversation" voice_rs` showed `dialog/history.rs` builds the raw log the router sees.
**Failure paths:** Each check names the phrase and the prompt that broke it.
**Criterion:** AC-009: the raw chat log never reaches a router prompt
**Split justification:** `multi_turn/main.rs` holds the earlier contract's checks; this file holds this contract's.

### voice_rs/src/dialog/setup/mod.rs
**Purpose:** The live setup snapshot and its in-memory cache keyed on the rules, proof and pass file stamps.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** seal_gate/mod.rs load_rules and core's store loaders; nothing cached the setup before.
**Failure paths:** A corrupt rules file marks the snapshot unreadable; missing proof or pass files read as empty.
**Criterion:** AC-002: a turn gets the snapshot in under one millisecond and sees a changed rules file
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/setup/rule_view.rs
**Purpose:** One rule as Maeve sees it: target parts, schedule, seal state, pass and running unlock, plus the one sentence unlock step.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** seal_gate/unlock_start.rs starts unlocks but never describes one; core's countdown_state and pass_active are reused.
**Failure paths:** An unreadable time gives no end time instead of a guess.
**Criterion:** AC-001: the snapshot holds rules seals schedules passes unlocks and apps
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/setup/installed_apps.rs
**Purpose:** The installed apps catalog: scans .app folders once and refreshes outside the turn path.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** No app scan existed in voice_rs; enforcement matches bundle ids.
**Failure paths:** An unreadable folder or plist skips that app.
**Criterion:** AC-008: installed apps become app rules and a name clash is asked about
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/setup/plist_read.rs
**Purpose:** Reads CFBundleIdentifier from an XML or binary Info.plist with no new dependency.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** No plist reader in the workspace.
**Failure paths:** A malformed plist gives None and the app is skipped.
**Criterion:** AC-001: the snapshot holds rules seals schedules passes unlocks and apps
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/setup/running_apps.rs
**Purpose:** The running apps provider: ps at refresh time only, or a fixed list in tests.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** Nothing listed running apps before.
**Failure paths:** A failed ps gives an empty list.
**Criterion:** AC-002: a turn gets the snapshot in under one millisecond and sees a changed rules file
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/slots/mod.rs
**Purpose:** The slot readers for one sentence: target and length.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** block_draft::Said reads sites and minutes only.
**Failure paths:** None.
**Criterion:** AC-006: spoken sites and sections become the right targets
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/slots/target_slot.rs
**Purpose:** Reads the target: sites, sections, subreddits, installed apps, packs and custom text, and flags a clash or an unknown name.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** block_sites::named_sites and custom_rules::resolve are reused.
**Failure paths:** An unknown name is reported, never guessed.
**Criterion:** AC-008: installed apps become app rules and a name clash is asked about
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/slots/length_slot.rs
**Purpose:** Reads the length: minutes, until a clock time, or until turned off.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** spoken_length::parse_length is reused for minutes.
**Failure paths:** An unreadable length is Unclear and asked once.
**Criterion:** AC-009: spoken lengths become one time schedules
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/src/dialog/actions/mod.rs
**Purpose:** The typed DialogueFrame: pending question, draft, last rule id, undo step and expiry.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e pending_action voice_rs/src/turn_context.rs` shows the loose pending_action value this frame replaces.
**Failure paths:** Expiry drops the pending question and an unapplied draft and marks a late yes as timed out.
**Criterion:** AC-011: the frame expires fifty seconds after the last reply
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/src/dialog/actions/turn_clock.rs
**Purpose:** The injected turn clock: real or scripted wall time, uptime and instant.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e "fn real_time" voice_rs/src/dialog` shows block_step reading the real clock directly with no way to script it.
**Failure paths:** A poisoned scripted clock lock still reads its last offset; the real clock never fails.
**Criterion:** AC-011: the frame expires fifty seconds after the last reply
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/src/dialog/actions/apply_block.rs
**Purpose:** Turns a complete target and length into website and app rules saved atomically.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e "fn apply" voice_rs/src/dialog/block_step.rs` shows the old site-only apply with a fixed minutes length.
**Failure paths:** An unreadable rules file or a failed save changes nothing and says so; an invalid rule is not saved.
**Criterion:** AC-010: a complete tightening command applies at once and echoes its specifics
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/src/dialog/actions/turn_off.rs
**Purpose:** Turn off a named site from the live setup: offer, turn off, or name the seal and its unlock step.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e "Change::TurnOff" voice_rs/src/seal_gate` shows the seal gate change this file reuses for the actual turn off.
**Failure paths:** No covering rule gives the offer; a sealed rule is left on; a failed save says nothing changed.
**Criterion:** AC-003: turn off youtube answers from the real setup in all three cases
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/src/dialog/actions/setup_answers.rs
**Purpose:** Answers is X blocked and what rules do I have from the live snapshot.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e "fn execute_core_command" voice_rs/src` shows the old inspect path that listed rule names only.
**Failure paths:** An unreadable rules file gives the unreadable reply; no rules gives an offer to make one.
**Criterion:** AC-004: is youtube blocked tells a full block from a section block
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/src/dialog/actions/confirm_steps.rs
**Purpose:** Seal and delete questions that name the stakes, and their yes actions through the seal gate.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e VOICE_SEAL_SECONDS voice_rs/src` shows the old instant 5 minute seal with no question.
**Failure paths:** No rule to act on says so; a sealed rule is kept with its unlock step; a failed save changes nothing.
**Criterion:** AC-014: seal that asks first and names what is at stake
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/src/dialog/actions/undo_step.rs
**Purpose:** Records the rules a thread change touched and puts them back once, through the seal check.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e "pub fn save" core/src/store/atomic.rs` shows the atomic save this file reuses to write the restored rules; direction_of and allow_edit in core decide each restore.
**Failure paths:** Nothing recorded says so; a rule changed since is left alone; a sealed loosening is refused with the unlock step.
**Criterion:** AC-017: undo that restores the earlier state and respects seals
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/src/dialog/actions/turn_steps.rs
**Purpose:** The turn flow around the router: answers to pending questions first, then change and inspect steps.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** `grep -rn -e "fn answer_pending" voice_rs/src` shows the old before-route step this file replaces.
**Failure paths:** A sentence that answers nothing drops the pending question and is routed fresh; empty paths fall back to the old command path.
**Criterion:** AC-012: yes and no answer the pending question and a new request never runs the old action
**Split justification:** One job per file so each stays under 349 lines; the actions folder holds 7 counted files.

### voice_rs/tests/setup_dialogue/main.rs
**Purpose:** Test harness: scripted router, temp config folder, temp Applications folders and a scripted clock.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** multi_turn/scripted_router.rs pattern.
**Failure paths:** None.
**Criterion:** AC-019: no test reads the real config folder
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/tests/setup_dialogue/snapshot.rs
**Purpose:** Snapshot content and speed checks.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** None.
**Failure paths:** None.
**Criterion:** AC-001: the snapshot holds rules seals schedules passes unlocks and apps
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/tests/setup_dialogue/turn_off.rs
**Purpose:** Turn off, is blocked and rule list checks.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** None.
**Failure paths:** None.
**Criterion:** AC-003: turn off youtube answers from the real setup in all three cases
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/tests/setup_dialogue/slots.rs
**Purpose:** Target, pack, custom and length slot checks.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** None.
**Failure paths:** None.
**Criterion:** AC-006: spoken sites and sections become the right targets
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/tests/setup_dialogue/apps.rs
**Purpose:** Installed app rules and the name clash question.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** None.
**Failure paths:** None.
**Criterion:** AC-008: installed apps become app rules and a name clash is asked about
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/tests/setup_dialogue/frame.rs
**Purpose:** Instant apply, expiry, yes and no, and the no-target create.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** None.
**Failure paths:** None.
**Criterion:** AC-010: a complete tightening command applies at once and echoes its specifics
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/tests/setup_dialogue/follow_ups.rs
**Purpose:** Seal, delete, length and site follow ups, and undo.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** None.
**Failure paths:** None.
**Criterion:** AC-016: make it three hours and add reddit too change the last rule through the seal check
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

### voice_rs/tests/setup_dialogue/store_safety.rs
**Purpose:** Atomic saves, broken files, the old file shape, the real folder guard and layout rules.
**Feature:** setup-aware-dialogue-and-actions
**Existing code checked:** glide/tests/standalone_v3/layout.rs check_branch.
**Failure paths:** None.
**Criterion:** AC-018: saves are atomic and a broken rules file is reported and left alone
**Split justification:** One job per file to stay under 349 lines and 8 files per folder.

## Feature: term-help-and-pill-tooltips

### docs/vocab/leko-terms.json
**Purpose:** The seven Leko terms with forms, spoken and tooltip definitions.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** docs/vocab/USER_VOCABULARY.md pillar table.
**Failure paths:** A malformed file fails the build and the test, never at run time.
**Criterion:** AC-001: one term file holds seven short dash free definitions
**Split justification:** Data file shared by voice and the pill.

### voice_rs/src/dialog/term_help/mod.rs
**Purpose:** Pre-route help answers: term questions, capability, focus help and cravings.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/src/replies.rs help_reply and voice_rs/src/browser_guard_voice pre-route answer.
**Failure paths:** A sentence that is not a help question returns None and routes as before.
**Criterion:** AC-002: each of the seven terms is explained and a real example is added
**Split justification:** dialog/ and dialog/actions/ are near their caps; one subfolder holds the help feature.

### voice_rs/src/dialog/term_help/terms.rs
**Purpose:** Compiles docs/vocab/leko-terms.json in and finds a term by name.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** ui/src/native/palette.rs include style; serde_json already a voice_rs dependency.
**Failure paths:** A bad file panics in the test and in the first lookup, caught by AC-001.
**Criterion:** AC-017: the spoken definition matches the tooltip source
**Split justification:** One job: load and look up terms.

### voice_rs/src/dialog/term_help/explain.rs
**Purpose:** Term questions: the definition plus one example from the setup; unknown words get the term list.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/src/dialog/actions/setup_answers.rs and rule_view.rs.
**Failure paths:** An unreadable rules file gives the definition with no example.
**Criterion:** AC-003: an unknown word is not explained with a made up meaning
**Split justification:** One job: explain a term.

### voice_rs/src/dialog/term_help/capability.rs
**Purpose:** The capability reply naming real actions and one real rule.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/src/replies.rs REPLY_CAPABILITY.
**Failure paths:** No rules or an unreadable file gives the reply with no example.
**Criterion:** AC-004: the capability reply names real actions and a real rule
**Split justification:** One job: say what Maeve can do.

### voice_rs/src/dialog/term_help/focus_offer.rs
**Purpose:** Focus help offers built from the setup and carried out on yes.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/src/dialog/actions/turn_steps.rs answer_yes and apply_block.rs.
**Failure paths:** A save that fails gives UNSAVED and changes nothing.
**Criterion:** AC-005: focus help offers a concrete action from the setup
**Split justification:** One job: offer and run focus help.

### voice_rs/src/dialog/term_help/urge_reply.rs
**Purpose:** The calm urge reply for a craving on a blocked site, with no way out offered.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/src/dialog/actions/setup_answers.rs is_blocked.
**Failure paths:** A site that is not blocked goes to the focus offer instead.
**Criterion:** AC-006: a craving on a blocked site gets the calm reply and no way out
**Split justification:** One job: answer a craving.

### voice_rs/tests/term_help/main.rs
**Purpose:** Term, capability, plain reply, shared source and layout checks.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/tests/setup_dialogue/main.rs harness.
**Failure paths:** None.
**Criterion:** AC-001: one term file holds seven short dash free definitions
**Split justification:** Test crate entry with its own small harness.

### voice_rs/tests/term_help/focus_and_urge.rs
**Purpose:** Focus offer and craving checks.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/tests/setup_dialogue/follow_ups.rs.
**Failure paths:** None.
**Criterion:** AC-005: focus help offers a concrete action from the setup
**Split justification:** One job per test file.

### ui/src/native/term_hints/mod.rs
**Purpose:** Term hints for Maeve's reply bubbles: spans, underlines and the tooltip.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** `grep -rn -e term ui/src/native` found nothing; bubble_layers.rs reply and card_layers.rs hit are the hooks.
**Failure paths:** No term means no layer and no tooltip.
**Criterion:** AC-008: terms and plurals are found as whole words only
**Split justification:** ui/src/native and ui/src/native/thread are at 8 files.

### ui/src/native/term_hints/term_spans.rs
**Purpose:** Finds whole-word, case-blind term spans in reply text.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** `grep -rn -e leko-terms ui/src` found no reader in the pill; voice_rs/src/dialog/term_help/terms.rs reads the same file for voice.
**Failure paths:** Malformed text gives no spans.
**Criterion:** AC-008: terms and plurals are found as whole words only
**Split justification:** One job: find spans.

### ui/src/native/term_hints/underlines.rs
**Purpose:** Lays out the reply text with CoreText and draws dotted underlines under term spans.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** `grep -rn -e CTFramesetter ui/src` showed only pill_layers.rs measure, which sizes text but gives no line positions.
**Failure paths:** A line layout failure draws no underline and leaves the bubble as it is.
**Criterion:** AC-009: underlines sit under their words and the bubble size does not change
**Split justification:** One job: underline geometry and layers.

### ui/src/native/term_hints/tooltip.rs
**Purpose:** The click-through monochrome tooltip panel, made on first hover and freed on close.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** `grep -rn -e NSPanel ui/src` showed only panel.rs, the pill window, which must keep its size and place.
**Failure paths:** No screen gives no tooltip.
**Criterion:** AC-010: hovering a term shows its definition and leaving hides it
**Split justification:** One job: the tooltip window.

### tests/ui/native/pill-native-term-hints.test.mjs
**Purpose:** On-screen checks for underlines, tooltip, frames, memory and CPU.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** tests/ui/native/pill-probe.mjs and pill-native-thread-limits.test.mjs.
**Failure paths:** A pill that does not start or a debug command with no reply fails the test with the pill's error output.
**Criterion:** AC-009: underlines sit under their words and the bubble size does not change
**Split justification:** One job per test file.

### voice_rs/tests/term_help/replies_and_layout.rs
**Purpose:** Help reply limits, the shared term file and the layout checks.
**Feature:** term-help-and-pill-tooltips
**Existing code checked:** voice_rs/tests/setup_dialogue/store_safety.rs.
**Failure paths:** A missing git gives a failed test.
**Criterion:** AC-007: help replies are short plain and dash free
**Split justification:** Keeps term_help/main.rs under the line cap.

### voice_rs/src/dialog/spec/mod.rs
**Purpose:** The public face of the dialogue file: say a reply by key, read a node, keep the live store.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -rn -e "const REPLY" voice_rs/src` lists the sentences this replaces.
**Failure paths:** An unknown key speaks nothing and logs one line; it never panics.
**Criterion:** AC-001: One tracked file holds every sentence leko-voice speaks and every open question
**Split justification:** One job: the entry points other modules call.

### voice_rs/src/dialog/spec/model.rs
**Purpose:** The typed shape of the dialogue file and the reader that turns TOML into it.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -rn toml core/Cargo.toml` shows toml 0.8 is already locked through leko-core.
**Failure paths:** A syntax error returns the line and the problem, never a half read file.
**Criterion:** AC-001: One tracked file holds every sentence leko-voice speaks and every open question
**Split justification:** One job: file shape and reading.

### voice_rs/src/dialog/spec/fill.rs
**Purpose:** Finds the placeholders in a sentence and fills them from the slots a caller gives.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -rn "format!(" voice_rs/src/dialog` shows the ad hoc filling this replaces.
**Failure paths:** A placeholder with no value is dropped with its braces, never spoken.
**Criterion:** AC-006: No raw placeholder is ever spoken
**Split justification:** One job: placeholder work.

### voice_rs/src/dialog/spec/merge.rs
**Purpose:** Builds the words in use from the default, the live file and the last good words, one key at a time.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -rn "fn load" voice_rs/src/dialog/setup` shows the cached file reads this follows.
**Failure paths:** A broken key keeps the last good words and adds one log line with file, line and problem.
**Criterion:** AC-006: A broken live file never breaks Maeve
**Split justification:** One job: the per key fallback rules.

### voice_rs/src/dialog/spec/store.rs
**Purpose:** Holds the words in use, checks the live file time once per turn and parses again only on a change.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n stamp voice_rs/src/dialog/setup/mod.rs` shows the file stamp cache this mirrors.
**Failure paths:** A missing or unreadable file keeps the last good words.
**Criterion:** AC-005: An edit is used on the next turn with no restart
**Split justification:** One job: the live store, which holds state and file time checks apart from the rules in merge.rs.

### voice_rs/src/dialog/spec/live_file.rs
**Purpose:** Finds the live file path and writes the default there once with a temp file and a rename.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -rn -e "pub fn atomic" -e "fn save" core/src/store/atomic.rs` shows the temp then rename pattern.
**Failure paths:** A failed write is logged and Maeve keeps using the default; an existing file is never touched.
**Criterion:** AC-004: A missing live file is created once and an existing one is never overwritten
**Split justification:** One job: the live file on disk.

### voice_rs/src/dialog/spec/footer.rs
**Purpose:** Builds the footer the pill shows for the open question: node id and options.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n event_reply_card voice_rs/src/ui_bridge.rs` shows the card has no options yet.
**Failure paths:** No open question gives an empty list.
**Criterion:** AC-015: Every reply card carries the open question's options
**Split justification:** One job: the footer payload.

### voice_rs/src/dialog/spec/pick.rs
**Purpose:** Matches a spoken or typed answer to one option of a node by its label or its hears words.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n YES voice_rs/src/dialog/block_step.rs` shows the router word lists, which stay.
**Failure paths:** No match returns None so the caller can re-ask or fall through.
**Criterion:** AC-009: Spoken target kinds pick the right next question
**Split justification:** One job: option matching.

### voice_rs/src/dialog/spec/dialogue_flow/mod.rs
**Purpose:** The open question of a thread and the answer step for the guided target flow.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n OfferStart voice_rs/src -r` shows the jump to a site question this replaces.
**Failure paths:** An answer to a closed question returns None and changes nothing.
**Criterion:** AC-008: Yes to a first rule asks for the target kind not a site
**Split justification:** One job: guided flow entry.

### voice_rs/src/dialog/spec/dialogue_flow/target_answer.rs
**Purpose:** Reads the answer to ask_target_kind, pick_site, pick_app, pick_pack and speak_custom.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n "pub fn" voice_rs/src/dialog/slots/target_slot.rs` shows the site and app readers reused.
**Failure paths:** An unknown name re-asks the same question once.
**Criterion:** AC-010: Each target kind asks its own question with its own options
**Split justification:** One job: reading target answers, kept apart from the schedule answer and the flow entry.

### voice_rs/src/dialog/spec/dialogue_flow/schedule_answer.rs
**Purpose:** Reads the answer to ask_schedule and applies the rule for every target kind.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n "pub fn" voice_rs/src/dialog/actions/apply_block.rs` shows the site and app apply this extends.
**Failure paths:** An unclear length asks again and saves nothing.
**Criterion:** AC-011: The schedule question applies the rule for every target kind
**Split justification:** One job: reading schedule answers, kept apart from the target answers and the flow entry.

### voice_rs/src/dialog/spec/dialogue_flow/text_turn.rs
**Purpose:** One entry for a picked option or typed text that runs the same turn as speech after speech to text.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n handle_voice_turn_cancellable voice_rs/src/replies.rs` shows the turn this shares.
**Failure paths:** A pick for a node that is not open returns None with no reply and no history entry.
**Criterion:** AC-013: A picked option gives the same reply as saying it
**Split justification:** One job: the shared text turn, kept apart from the guided answer steps.

### voice_rs/tests/dialogue_spec/main.rs
**Purpose:** Default file, spoken wording table and layout checks.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** voice_rs/tests/term_help/main.rs for the evidence name convention.
**Failure paths:** Any mismatch fails the test with the key or file named.
**Criterion:** AC-001: The default file holds every reply and every open question
**Split justification:** One test target per feature; helpers live in sibling modules.

### voice_rs/tests/dialogue_spec/guardrail.rs
**Purpose:** Scans voice_rs/src for hardcoded spoken sentences and for say calls with unknown keys or slots.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** voice_rs/tests/guardrails.rs for the scan style.
**Failure paths:** A match fails the test with file and line.
**Criterion:** AC-002: No spoken reply is hardcoded in voice_rs src
**Split justification:** One job: source scans.

### voice_rs/tests/dialogue_spec/live_file.rs
**Purpose:** Creation, hot reload, broken file and older build file checks.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** voice_rs/tests/setup_dialogue/store_safety.rs for scratch folder use.
**Failure paths:** A failed step fails the test and prints the numbers.
**Criterion:** AC-004: A missing live file is created once and an existing one is never overwritten
**Split justification:** One job: live file behavior.

### voice_rs/tests/dialogue_spec/flows.rs
**Purpose:** The guided target flow, schedule apply for four kinds, add seal and the ten minute seal.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** voice_rs/tests/setup_dialogue for the scripted scorer.
**Failure paths:** A wrong reply fails the test with the turn text.
**Criterion:** AC-008: Yes to a first rule asks for the target kind not a site
**Split justification:** One job: flow checks.

### voice_rs/tests/dialogue_spec/text_turns.rs
**Purpose:** Picked options, stale picks and footer payload checks.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** voice_rs/tests/ui_bridge_and_idle.rs for event checks.
**Failure paths:** A wrong reply or history fails the test.
**Criterion:** AC-013: A picked option gives the same reply as saying it
**Split justification:** One job: text turn checks.

### voice_rs/tests/dialogue_spec/scripted_thread.rs
**Purpose:** One scripted pill thread for the flow and text turn tests, plus a lock that keeps tests from sharing the words in use.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n "pub struct Thread" voice_rs/tests/setup_dialogue/main.rs`
**Failure paths:** A turn that errors fails the test with the turn text.
**Criterion:** AC-008: Yes to a first rule asks for the target kind not a site
**Split justification:** One job: the shared thread rig, kept apart from the three test files that use it so each stays small.

### voice_rs/tests/dialogue_spec/word_checks.rs
**Purpose:** Checks on the default words: old sentences by key, sentence length, known slots, and the layout rules of the changed files.
**Feature:** editable-maeve-dialogue-spec
**Existing code checked:** `grep -n "fn rust_files" voice_rs/tests/dialogue_spec/guardrail.rs`
**Failure paths:** A word or layout rule that fails names the key or file in the assert message.
**Criterion:** AC-016: The default words match today's replies except the approved edits
**Split justification:** One job: word and layout checks, kept out of main.rs so each of the five evidence tests there stays short.

### voice_rs/src/dialog/candidates/mod.rs
**Purpose:** The tab candidates of the website question: the type that holds them, and the one call that computes them when pick_site opens.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "fn footer_of" voice_rs/src/conversation/mod.rs` shows where generated option lists are filled.
**Failure paths:** A missing or broken history gives no candidates and no spoken error.
**Criterion:** AC-001: When the front app is a known browser and the daemon's evaluation log ends with a normal web page, pick_site lists Active tab first.
**Split justification:** One job: the candidates type and its settle call, apart from the log reading and picking files.

### voice_rs/src/dialog/candidates/history_tail.rs
**Purpose:** Read only the last 64 KB of the daemon's evaluations.jsonl and turn it into page rows.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "evaluations.jsonl" cli/src/services/os_executor.rs` shows the cli's log path rule.
**Failure paths:** A missing, unreadable or corrupt file gives no rows.
**Criterion:** AC-004: Candidates come from the same log path the cli reads and only the last 64 KB is read.
**Split justification:** One job: reading the log tail, apart from picking candidates out of it.

### voice_rs/src/dialog/candidates/front_app.rs
**Purpose:** Tell whether a known browser is the front app, through an injectable lookup.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "pub fn frontmost" platform/macos/src/applications.rs` shows the NSWorkspace lookup.
**Failure paths:** A lookup error means no browser is in front.
**Criterion:** AC-003: With no browser in front, the tab options are left out.
**Split justification:** One job: the front app check, so tests can replace it.

### voice_rs/src/dialog/candidates/tab_pick.rs
**Purpose:** Choose the active tab and the most used tab from the page rows and the saved rules.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "SpecificWebsites" core/src/models/target.rs` shows how a rule holds its sites.
**Failure paths:** An unreadable rules file blocks nothing, so no site is wrongly left out.
**Criterion:** AC-002: Most-used tab is the domain with the most rows in the last 200 log rows, not the active one, not blocked, ties to the newer.
**Split justification:** One job: choosing, apart from reading the log.

### voice_rs/src/dialog/candidates/site_list.rs
**Purpose:** The one parser for typed and uploaded site lists.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "pub fn named_sites" voice_rs/src/dialog/block_sites.rs` shows the spoken name matcher this does not replace.
**Failure paths:** An entry that is not a valid domain is skipped and counted.
**Criterion:** AC-006: One site list parser serves typed and uploaded lists.
**Split justification:** One job: cleaning site lists, apart from file reading and the turn.

### voice_rs/src/dialog/candidates/list_file.rs
**Purpose:** Read an uploaded .txt or .csv list with the type, size and encoding limits.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "fn load" voice_rs/src/conversation/mute_setting.rs` shows the plain file read style.
**Failure paths:** A wrong type, a big file, a missing file or bad UTF-8 gives one refusal and no read of the rest.
**Criterion:** AC-008: Only .txt and .csv files are read and a file over 256 KB is refused.
**Split justification:** One job: safe file reading, apart from parsing and the turn.

### voice_rs/src/dialog/candidates/topic_list.rs
**Purpose:** The one parser for spoken, typed and uploaded topics of a custom rule.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "fn topic_of" voice_rs/src/dialog/spec/dialogue_flow/target_answer.rs` shows the single topic reader this replaces.
**Failure paths:** A topic that is too short or too long is dropped.
**Split justification:** One job: cleaning topic lists, apart from site lists and the turn.
**Criterion:** AC-011: Upload topic list and Type custom rule read one topic per line or comma, at most 20 topics of 2 to 60 characters.

### voice_rs/src/dialog/candidates/upload_turn.rs
**Purpose:** The turn for an uploaded list file: fill the draft, show the short list as the user's bubble and ask the schedule.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "pub fn run" voice_rs/src/dialog/spec/dialogue_flow/text_turn.rs` shows the text turn this mirrors.
**Failure paths:** A refused file gives one plain reply and leaves the draft and the open question as they were.
**Criterion:** AC-009: An uploaded site list fills the target and moves on to the schedule question.
**Split justification:** One job: the upload turn, apart from reading and parsing.

### voice_rs/tests/site_candidates/main.rs
**Purpose:** Candidate choice, empty history, log tail and layout checks, plus the shared thread rig.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "pub struct Thread" voice_rs/tests/dialogue_spec/scripted_thread.rs`.
**Failure paths:** A failed check prints the reply or the numbers.
**Criterion:** AC-001: When the front app is a known browser and the daemon's evaluation log ends with a normal web page, pick_site lists Active tab first.

### voice_rs/tests/site_candidates/flows.rs
**Purpose:** Picked tab candidates, uploaded and typed lists, and typed app, pack and duration answers.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "fn pick" voice_rs/tests/dialogue_spec/scripted_thread.rs`.
**Failure paths:** A wrong reply fails the test with the turn text.
**Criterion:** AC-005: Picking Active tab by click or by saying it fills the target.
**Split justification:** One job: flow checks.

### voice_rs/tests/site_candidates/site_list.rs
**Purpose:** The list parser, bad lines, file limits and topic lists.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "tempfile" voice_rs/Cargo.toml`.
**Failure paths:** A wrong parse fails the test with the parsed list.
**Criterion:** AC-006: One site list parser serves typed and uploaded lists.
**Split justification:** One job: list and file checks.

### voice_rs/tests/site_candidates/test_rig.rs
**Purpose:** A scripted pill thread with a front app and a log fixture, shared by the three test files.
**Feature:** tab-candidates-and-site-list-import
**Existing code checked:** `grep -n "pub struct Thread" voice_rs/tests/dialogue_spec/scripted_thread.rs` shows the rig this copies.
**Failure paths:** A failed setup panics with the step.
**Criterion:** AC-001: When the front app is a known browser and the daemon's evaluation log ends with a normal web page, pick_site lists Active tab first.
**Split justification:** One job: the shared rig.

### voice_rs/src/conversation/footer/line.rs
**Purpose:** Parse the pill's footer_pick, footer_text and footer_file lines and name the spoken words of a picked option.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-006: Voice reads footer_pick, footer_text and footer_file lines from the pill and turns each into a plain user turn.
**Split justification:** This file has one job, the line format and the option words, and no other file does it.

### voice_rs/src/conversation/footer/turn.rs
**Purpose:** Run one footer line as a plain text turn on the turn runner, the same turn speech takes.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-006: Voice reads footer_pick, footer_text and footer_file lines from the pill and turns each into a plain user turn.
**Split justification:** This file has one job, starting the footer turn, and no other file does it.

### voice_rs/src/conversation/footer/pill_lines.rs
**Purpose:** Read the pill's stdout lines and forward the action word, or the whole line for a footer action.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-006: Voice reads footer_pick, footer_text and footer_file lines from the pill and turns each into a plain user turn.
**Split justification:** This file has one job, the pill stdout reader moved out of main.rs, and no other file does it.

### voice_rs/tests/pill_footer_bridge/main.rs
**Purpose:** Footer lines become the same turn as speech, and every option has a spoken form.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-006: Voice reads footer_pick, footer_text and footer_file lines from the pill and turns each into a plain user turn.
**Split justification:** This file has one job, bridge checks, and no other file does it.

### ui/src/native/footer/mod.rs
**Purpose:** Module list and the footer state the controller holds.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-001: The footer is 0 px tall with no options and 31 px with 1 or more.
**Split justification:** This file has one job, module wiring, and no other file does it.

### ui/src/native/footer/layout.rs
**Purpose:** Pure footer geometry: height, cells, hairlines, chevrons, counter and card fit.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-001: The footer is 0 px tall with no options and 31 px with 1 or more.
**Split justification:** This file has one job, geometry, and no other file does it.

### ui/src/native/footer/options.rs
**Purpose:** Cycling with wrap, the trackpad step counter and label truncation.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-004: Chevrons, arrow keys and the scroll wheel move one option at a time and wrap.
**Split justification:** This file has one job, option cycling, and no other file does it.

### ui/src/native/footer/mode.rs
**Purpose:** The footer state machine: option view, type mode, reset on new reply, barge-in.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-008: Picking a type option morphs the footer into a text input.
**Split justification:** This file has one job, footer modes, and no other file does it.

### ui/src/native/footer/payload.rs
**Purpose:** Parse and check the footer field and build the footer_pick, footer_text and footer_file lines.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-005: A click writes exactly one footer_pick line per question.
**Split justification:** This file has one job, the payload, and no other file does it.

### ui/src/native/footer/footer_layers.rs
**Purpose:** Draw the footer cells with layers in palette colors.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-013: Every footer color comes from the existing monochrome palette.
**Split justification:** This file has one job, drawing, and no other file does it.

### ui/src/native/footer/type_field.rs
**Purpose:** The real text field shown only in type mode.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-009: The panel can become key only while the type input is active.
**Split justification:** This file has one job, the text field, and no other file does it.

### ui/src/native/footer/upload_panel.rs
**Purpose:** The file picker limited to txt and csv, with the test path hook.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-010: Picking an upload option opens a file picker limited to .txt and .csv.
**Split justification:** This file has one job, the picker, and no other file does it.

### ui/src/native/controller/speech_rest.rs
**Purpose:** The visual state that rests as soon as speech ends, with the card still open.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-014: The pill returns to its resting look as soon as spoken audio ends.
**Split justification:** This file has one job, the resting state, and no other file does it.

### ui/src/native/controller/footer_actions.rs
**Purpose:** Controller glue for the footer: replies, clicks, keys, scroll, barge-in.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-011: A new reply replaces the footer and resets it to option 1.
**Split justification:** This file has one job, footer glue, and no other file does it.

### ui/src/native/footer/footer_window.rs
**Purpose:** App glue for the footer: layers, hit tests, key focus, the field and the picker.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-009: The panel can become key only while the type input is active.
**Split justification:** This file has one job, app side of the footer, and no other file does it.

### tests/ui/native/pill-native-footer.test.mjs
**Purpose:** On-screen checks for the footer: bubbles, key focus, picker, pill frame, idle cost.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "hold_spoken" ui/src/native/controller.rs` shows the animation root cause and no footer code yet.
**Failure paths:** A failed check prints the numbers or the reply.
**Criterion:** AC-007: Chat bubbles never hold a button and a picked answer is a plain bubble.
**Split justification:** This file has one job, footer on-screen checks, and no other file does it.

### voice_rs/src/conversation/footer/mod.rs
**Purpose:** Module list of the footer bridge.
**Feature:** native-pill-flush-footer
**Existing code checked:** `grep -n "pub mod" voice_rs/src/conversation/mod.rs` shows only mute_setting and pill_actions today.
**Failure paths:** None here, it only lists the modules of the folder.
**Criterion:** AC-006: Voice reads footer_pick, footer_text and footer_file lines from the pill and turns each into a plain user turn.
**Split justification:** This file has one job, module wiring, and no other file does it.


### voice_rs/tests/ladder_guard/main.rs
**Purpose:** Guard tests that keep the ladder file, core names, maeve.toml and the user doc in agreement.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `ls voice_rs/tests` shows no ladder test; `grep -n "pick_pack" voice_rs/tests` shows the old flat flow only in dialogue_spec.
**Failure paths:** A failed check prints the rung, node or option that disagrees.
**Criterion:** AC-001: docs/vocab/leko-ladder.json lists every rung once with id, layer, parent, display_name, rust and aliases.

### voice_rs/tests/ladder_guard/guided_flows.rs
**Purpose:** Talk tests for the ladder questions: target, schedule, whole device, allow-only, routine, usage limits, add pass and rule names.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `sed -n 1,260p voice_rs/tests/dialogue_spec/flows.rs` shows the old kind, site and schedule talk this replaces.
**Failure paths:** A failed check prints the reply or the saved rule.
**Criterion:** AC-007: "What target should I use?" offers exactly Apps, Websites and Whole Device and each pick opens the next rung's question.

### voice_rs/src/dialog/spec/dialogue_flow/ladder.rs
**Purpose:** Loads docs/vocab/leko-ladder.json and finds the rung a spoken or tapped answer names.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "pick_option" voice_rs/src/dialog/spec/pick.rs` shows label and hears matching only, with no deeper-rung or alias matching.
**Failure paths:** A file that cannot be read gives no rung, so the question asks again.
**Criterion:** AC-008: The spoken aliases still land on the right rung.

### voice_rs/src/dialog/spec/dialogue_flow/kind_answer.rs
**Purpose:** Answers the target, app, website and device questions one rung at a time.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `sed -n 78,90p voice_rs/src/dialog/spec/dialogue_flow/mod.rs` shows the old single kind_answer for four flat kinds.
**Failure paths:** An answer that names no rung asks again once, then gives up to normal routing.
**Criterion:** AC-007: each pick, clicked or spoken, opens the next rung's question.

### voice_rs/src/dialog/spec/dialogue_flow/value_parse.rs
**Purpose:** Reads typed routine hours, minutes a day and sessions a day.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "pub fn parse_length" voice_rs/src/dialog/spoken_length.rs` shows one length reader and no routine, minutes or sessions reader.
**Failure paths:** Zero, a non-number or an unreadable routine returns None so the question asks again and nothing is saved.
**Criterion:** AC-016: zero or a non-number asks again.

### voice_rs/src/dialog/spec/dialogue_flow/add_pass.rs
**Purpose:** Handles Add Pass and the pass kind question, saving an Earn Pass through the seal check.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `sed -n 1,92p voice_rs/src/seal_gate/gated_change.rs` shows the seal check pattern with allow_edit and no pass path.
**Failure paths:** A sealed rule replies that the seal blocks adding a pass, or queues it; nothing else is written.
**Criterion:** AC-017: on a sealed rule Add Pass goes through the seal check like any other loosening.

### voice_rs/src/dialog/spec/dialogue_flow/ladder.rs
**Purpose:** Loads docs/vocab/leko-ladder.json and finds the rung a spoken or tapped answer names.
**Feature:** dialogue-flow-ladder
**Existing code checked:** `grep -n "pick_option" voice_rs/src/dialog/spec/pick.rs` shows label and hears matching only, with no deeper-rung or alias matching.
**Failure paths:** A file that cannot be read gives no rung, so the question asks again.
**Criterion:** AC-008: The spoken aliases still land on the right rung.

### voice_rs/src/dialog/spec/dialogue_flow/kind_answer.rs
**Purpose:** Answers the target, app, website and device questions one rung at a time.
**Feature:** dialogue-flow-ladder
**Existing code checked:** `sed -n 78,90p voice_rs/src/dialog/spec/dialogue_flow/mod.rs` shows the old single kind_answer for four flat kinds.
**Failure paths:** An answer that names no rung asks again once, then gives up to normal routing.
**Criterion:** AC-007: each pick, clicked or spoken, opens the next rung's question.

### voice_rs/src/dialog/spec/dialogue_flow/value_parse.rs
**Purpose:** Reads typed routine hours, minutes a day and sessions a day.
**Feature:** dialogue-flow-ladder
**Existing code checked:** `grep -n "pub fn parse_length" voice_rs/src/dialog/spoken_length.rs` shows one length reader and no routine, minutes or sessions reader.
**Failure paths:** Zero, a non-number or an unreadable routine returns None so the question asks again and nothing is saved.
**Criterion:** AC-016: zero or a non-number asks again.

### voice_rs/src/dialog/spec/dialogue_flow/add_pass.rs
**Purpose:** Handles Add Pass and the pass kind question, saving an Earn Pass through the seal check.
**Feature:** dialogue-flow-ladder
**Existing code checked:** `sed -n 1,92p voice_rs/src/seal_gate/gated_change.rs` shows the seal check pattern with allow_edit and no pass path.
**Failure paths:** A sealed rule replies that the seal blocks adding a pass, or queues it; nothing else is written.
**Criterion:** AC-017: on a sealed rule Add Pass goes through the seal check like any other loosening.

### voice_rs/src/dialog/spec/dialogue_flow/true_ladder/ladder.rs
**Purpose:** Loads docs/vocab/leko-ladder.json and finds the rung a spoken or tapped answer names.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "pick_option" voice_rs/src/dialog/spec/pick.rs` shows label and hears matching only, with no deeper-rung or alias matching.
**Failure paths:** A file that cannot be read gives no rung, so the question asks again.
**Criterion:** AC-008: The spoken aliases still land on the right rung.
**Split justification:** The folder holds the new ladder steps AC-025 allows under dialogue_flow; this file is the only one that reads the ladder file.

### voice_rs/src/dialog/spec/dialogue_flow/true_ladder/kind_answer.rs
**Purpose:** Answers the target, app, website and device questions one rung at a time.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `sed -n 78,90p voice_rs/src/dialog/spec/dialogue_flow/mod.rs` shows the old single kind_answer for four flat kinds.
**Failure paths:** An answer that names no rung asks again once, then gives up to normal routing.
**Criterion:** AC-007: each pick, clicked or spoken, opens the next rung's question.
**Split justification:** Only this file answers the target-side questions.

### voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs
**Purpose:** Reads typed routine hours, minutes a day and sessions a day.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "pub fn parse_length" voice_rs/src/dialog/spoken_length.rs` shows one length reader and no routine, minutes or sessions reader.
**Failure paths:** Zero, a non-number or an unreadable routine returns None so the question asks again and nothing is saved.
**Criterion:** AC-016: zero or a non-number asks again.
**Split justification:** Only this file reads typed values.

### voice_rs/src/dialog/spec/dialogue_flow/true_ladder/add_pass.rs
**Purpose:** Handles Add Pass and the pass kind question, saving an Earn Pass through the seal check.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `sed -n 1,92p voice_rs/src/seal_gate/gated_change.rs` shows the seal check pattern with allow_edit and no pass path.
**Failure paths:** A sealed rule replies that the seal blocks adding a pass, or queues it; nothing else is written.
**Criterion:** AC-017: on a sealed rule Add Pass goes through the seal check like any other loosening.
**Split justification:** Only this file saves a pass.

### voice_rs/src/dialog/spec/dialogue_flow/true_ladder/kind_answer.rs
**Purpose:** Answers the target, app, website and device questions one rung at a time.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "fn kind_answer" voice_rs/src/dialog/spec/dialogue_flow/mod.rs` shows the old single kind_answer for four flat kinds.
**Failure paths:** An answer that names no rung asks again once, then gives up to normal routing.
**Criterion:** AC-007: each pick, clicked or spoken, opens the next rung's question.
**Split justification:** Only this file answers the target-side questions.

### voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs
**Purpose:** Reads typed routine hours, minutes a day and sessions a day.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "pub fn parse_length" voice_rs/src/dialog/spoken_length.rs` shows one length reader and no routine, minutes or sessions reader.
**Failure paths:** Zero, a non-number or an unreadable routine returns None so the question asks again and nothing is saved.
**Criterion:** AC-016: zero or a non-number asks again.
**Split justification:** Only this file reads typed values.

### voice_rs/src/dialog/spec/dialogue_flow/true_ladder/add_pass.rs
**Purpose:** Handles Add Pass and the pass kind question, saving an Earn Pass through the seal check.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "allow_edit" voice_rs/src/seal_gate/gated_change.rs` shows the seal check pattern with no pass path.
**Failure paths:** A sealed rule replies that the seal blocks adding a pass, or queues it; nothing else is written.
**Criterion:** AC-017: on a sealed rule Add Pass goes through the seal check like any other loosening.
**Split justification:** Only this file saves a pass.

### voice_rs/tests/ladder_guard/value_flows.rs
**Purpose:** Talk tests for the values at the bottom of the ladder: whole device, allow-only, routine, usage limits, add pass and rule names.
**Feature:** true-ladder-pill-and-voice
**Existing code checked:** `grep -n "fn " voice_rs/tests/ladder_guard/guided_flows.rs` shows only the target, schedule and old-word walks, no value or naming test.
**Failure paths:** A failed check prints the reply or the saved rule.
**Criterion:** AC-013: a Whole Device rule saves with no penalty.
**Split justification:** guided_flows.rs would pass 350 lines, so the value tests have their own file.

### cli/tests/daily_agent_commands.rs
**Purpose:** Tests the agent and install commands, moved out of arguments.rs to keep it under the cap.
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files cli/tests` shows the folder before this file; the renames in this contract need it.
**Failure paths:** A failed check prints the command output.
**Criterion:** AC-019: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** arguments.rs is at the line cap, so these tests have their own file.

### core/src/models/vocabulary/mod.rs
**Purpose:** Holds the policy pack catalog moved out of target.rs.
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files core/src/models` shows target.rs holds both the target kinds and the pack catalog.
**Failure paths:** An unknown pack id returns None; nothing is written.
**Criterion:** AC-019: files near the cap are split before renames grow them.
**Split justification:** target.rs keeps the target kinds; this file keeps only the pack catalog.

### cli/tests/vocabulary_usage_loop/main.rs
**Purpose:** Holds the two usage limit enforcement tests moved out of status_evaluate.rs so it can take the AC-009 test
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files cli/tests/vocabulary_usage_loop` shows the folder before this file; the renames in this contract need it.
**Failure paths:** A temp dir that cannot be made fails the test loudly; the moved tests keep their asserts
**Criterion:** AC-009: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** status_evaluate.rs is at 349 lines and must receive a new test, so a self-contained group of two tests and their helpers moves out

### cli/tests/vocabulary_settings/main.rs
**Purpose:** Holds the settings service tests moved out of output_modes.rs so it can take the AC-007 test
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files cli/tests/vocabulary_settings` shows the folder before this file; the renames in this contract need it.
**Failure paths:** A bad settings value or a corrupt config file is refused with a non-zero code and leaves the file as it was
**Criterion:** AC-007: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** output_modes.rs is at 343 lines and must receive a new test, so the two settings tests move out

### core/tests/policy_pack_catalog.rs
**Purpose:** Holds the policy pack catalog test moved out of native_vocabulary.rs
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files core/tests` shows the folder before this file; the renames in this contract need it.
**Failure paths:** none new: pure move
**Criterion:** AC-001: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** native_vocabulary.rs would pass 349 lines with the new evidence tests

### glide/src/website_speed/message_vocabulary/cli_request.rs
**Purpose:** Moves the worker request enum out of the bin so old and new message keys can be tested; adds aliases
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files glide/src/website_speed/message_vocabulary` shows the folder before this file; the renames in this contract need it.
**Failure paths:** unknown mode or key still fails with invalid json request
**Criterion:** AC-012: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** the bin would be untestable and the lib file count is capped

### glide/tests/rule_vocabulary/main.rs
**Purpose:** Tests that glide reads old and new message keys and still writes the old keys
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files glide/tests/rule_vocabulary` shows the folder before this file; the renames in this contract need it.
**Failure paths:** an unknown mode still fails; the written verdict keeps policy_triggered
**Criterion:** AC-012: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** evidence path fixed by the contract

### daemon/src/rule_speech.rs
**Purpose:** Holds the spoken rule sentence moved out of policy.rs so renames there stay under the cap
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files daemon/src` shows the folder before this file; the renames in this contract need it.
**Failure paths:** none new: pure move
**Criterion:** AC-019: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** policy.rs is at 317 lines before the rename

### daemon/tests/rule_vocabulary/main.rs
**Purpose:** Tests the old and new extension policy keys and the old and new routes give the same answers
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files daemon/tests/rule_vocabulary` shows the folder before this file; the renames in this contract need it.
**Failure paths:** a missing old key or a 404 on an old route fails the test
**Criterion:** AC-010: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** evidence path fixed by the contract

### voice_rs/tests/ladder_guard/renamed_names.rs
**Purpose:** Test that the rule-noun names are renamed in voice and both handoff events apply the rule.
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files voice_rs/tests/ladder_guard` shows the folder before this file; the renames in this contract need it.
**Failure paths:** A handoff file with an unknown event or a repeated id is still ignored; the old event name keeps working.
**Criterion:** AC-013: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** The ladder_guard main.rs is at 339 lines, so this test lives in its own file next to guided_flows.rs and value_flows.rs.

### ui/src/native/controller/event_state.rs
**Purpose:** Rule-on events: a blocked event and an enforced event show the same pill state and the flash text names the rule.
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files ui/src/native/controller` shows the folder before this file; the renames in this contract need it.
**Failure paths:** An unknown event name changes nothing; a missing or long rule name falls back to 'Rule is on'.
**Criterion:** AC-014: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** controller.rs is 347 lines; the rule-on handling lives in its own file next to thread_actions.rs and speech_rest.rs.

### ui/src/native/controller/pill_look.rs
**Purpose:** Moves pill_size and the pill label out of controller.rs so the file has room for the rule-on events.
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files ui/src/native/controller` shows the folder before this file; the renames in this contract need it.
**Failure paths:** None: a pure move with the same output.
**Criterion:** AC-014: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** controller.rs is 347 lines and must not pass 349 after the rule-on change.

### ui/src/native/controller/event_state.rs
**Purpose:** Rule-on events: a blocked event and an enforced event show the same pill state and the flash text names the rule.
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files ui/src/native/controller` shows the folder before this file; the renames in this contract need it.
**Failure paths:** An unknown event name changes nothing; a missing or long rule name falls back to 'Rule is on'.
**Criterion:** AC-014: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** controller.rs is 347 lines; the rule-on handling lives in its own file next to thread_actions.rs and speech_rest.rs.

### ui/src/native/controller/pill_look.rs
**Purpose:** Moves pill_size and the pill label out of controller.rs so the file has room for the rule-on events.
**Feature:** controller-rule-on-event
**Existing code checked:** `git ls-files ui/src/native/controller` shows the folder before this file; the renames in this contract need it.
**Failure paths:** None: a pure move with the same output.
**Criterion:** AC-014: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** controller.rs is 347 lines and must not pass 349 after the rule-on change.
 

### core/tests/banned_words.rs
**Purpose:** Scans tracked source for banned legacy words and checks the python tests and root agent notes.
**Feature:** codebase-vocabulary-alignment
**Existing code checked:** `git ls-files core/tests` shows the folder before this file; the renames in this contract need it.
**Failure paths:** A missing git or an unreadable file fails the test loudly; a planted word proves the scan catches it.
**Criterion:** AC-015: see .agent/contracts/codebase-vocabulary-alignment.md
**Split justification:** One job: the naming guardrail; core/tests is a test folder and native_vocabulary.rs is full.

### voice_rs/src/voice_resample/mod.rs
**Purpose:** Declare the voice resample module that holds the streaming resampler and the Kroko pad.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e push_mono_16k -- voice_rs/src` shows the only resampler is the nearest-sample pick inside audio.rs.
**Failure paths:** A module declaration only; it has no input and no failure path of its own.
**Criterion:** AC-001: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** voice_rs/src holds exactly 8 files, so the resampler needs its own folder.

### voice_rs/src/voice_resample/stream_resampler.rs
**Purpose:** Resample mic audio to 16 kHz with a windowed sinc low pass whose history and phase carry across callbacks.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e TARGET_RATE -- voice_rs/src/audio.rs` shows the nearest-sample pick that folds a 9 kHz hiss into the speech band.
**Failure paths:** Empty input gives empty output, a rate of 0 passes audio through, and a 16 kHz input is returned unchanged.
**Criterion:** AC-002: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** The filter state is a separate responsibility from the capture callback in audio.rs, which is near its size limit.

### voice_rs/src/voice_resample/kroko_pad.rs
**Purpose:** Add 250 ms of silence before and after a turn only at the Kroko hand off.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e is_silent -- voice_rs/src/dictation/persistent.rs` shows the Kroko hand off decodes the turn with no padding.
**Failure paths:** An empty turn stays empty so silence is never sent to the decoder as speech.
**Criterion:** AC-004: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** dictation holds no new file by decision D9, so the pad lives in the resample folder.

### voice_rs/src/isolation/speaker_focus/mod.rs
**Purpose:** Declare the speaker focus module that holds the warm Focus and its prime.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e Processor -- voice_rs/src/isolation/worker_main.rs` shows a Processor is built and dropped on every turn.
**Failure paths:** A module declaration only; it has no input and no failure path of its own.
**Criterion:** AC-005: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** voice_rs/src/isolation already holds 8 files, so the warm Focus needs its own folder.

### voice_rs/src/isolation/speaker_focus/warm_focus.rs
**Purpose:** Keep one alkove Focus warm across turns with a reset, a prime, hop stepping and a lag flush.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e Stream::open -- voice_rs/src/isolation/worker_main.rs` shows each turn opens a fresh Processor and reads the sample again.
**Failure paths:** A turn with no samples gives no output, a sample under one second leaves Focus on the print alone, and a model error is returned as text.
**Criterion:** AC-007: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** The warm Focus is one job; the prime and the gate are separate files so each stays small.

### voice_rs/src/isolation/speaker_focus/prime.rs
**Purpose:** Cut the loudest 300 ms of the voice sample plus 64 ms of faint noise into whole Focus hops.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e quiet_speech_gain -- voice_rs/src` shows the one level rule the prime must share with the turn.
**Failure paths:** A sample shorter than 300 ms gives an empty prime and the turn runs unprimed.
**Criterion:** AC-006: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** The prime audio is built from the sample alone, separate from the stepping in warm_focus.rs.

### voice_rs/src/isolation/speaker_gate/mod.rs
**Purpose:** Declare the speaker gate module that holds the timbre gate, the blend and the turn engine.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e judge -- voice_rs/src/isolation` shows the RMS ratio verdict that still decides today.
**Failure paths:** A module declaration only; it has no input and no failure path of its own.
**Criterion:** AC-009: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** voice_rs/src/isolation already holds 8 files, so the gate needs its own folder.

### voice_rs/src/isolation/speaker_gate/gate.rs
**Purpose:** Verify a turn against the voiceprint with alkove timbre at the lenient level and log one line.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e MIN_RATIO -- voice_rs/src/isolation/verdict.rs` shows the RMS ratio test the gate replaces.
**Failure paths:** A turn shorter than the timbre minimum is passed with a short log line, and an embed error passes the turn with its reason logged.
**Criterion:** AC-009: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** The speaker check is one job, apart from the blend and the file watching.

### voice_rs/src/isolation/speaker_gate/turn_blend.rs
**Purpose:** Apply the one whole turn quiet speech gain and blend the split with the gained input.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e apply_gain -- voice_rs/src/isolation/worker_main.rs` shows the gain applied after isolation today.
**Failure paths:** An empty turn gives an empty blend and every sample is clamped to plus or minus 0.98.
**Criterion:** AC-012: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** The gain and blend arithmetic is pure and tested alone, apart from the gate and the files.

### voice_rs/src/isolation/speaker_gate/focus_files.rs
**Purpose:** Read the voiceprint and voice sample from disk, rebuild Focus when either file changes, and report broken files.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e PrintCache -- voice_rs/src` shows today's cache reads only the print and never the sample.
**Failure paths:** A missing file is treated as absent, a broken file is logged with its path and renamed to bad, and nothing here panics.
**Criterion:** AC-008: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** File stamps and loading are separate from turn processing in turn_engine.rs.

### voice_rs/src/isolation/speaker_gate/turn_engine.rs
**Purpose:** Run one push to talk turn through the warm Focus, the timbre gate and the blend, and report the reply.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e verdict_reply -- voice_rs/src/isolation/worker_main.rs` shows the reply is built from the old verdict.
**Failure paths:** A turn that cannot be processed returns an error text and the worker keeps running; an empty turn is rejected.
**Criterion:** AC-013: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** worker_main.rs has no room, so the turn logic moves here and the worker keeps only the protocol.

### voice_rs/src/speaker_enrollment/mod.rs
**Purpose:** Declare the speaker enrollment module that holds the ring, the files and the refresh rule.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e voiceprint.json -- voice_rs/src` shows the Rust side only reads the print and never writes it.
**Failure paths:** A module declaration only; it has no input and no failure path of its own.
**Criterion:** AC-015: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** voice_rs/src holds exactly 8 files, so enrollment needs its own folder.

### voice_rs/src/speaker_enrollment/ring.rs
**Purpose:** Decide which turns are clean solo speech and keep the recent accepted turns in memory only.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e rolling -- voice_rs/src` shows no Rust enrollment ring exists yet.
**Failure paths:** A turn that is short, quiet, fails the gate, keeps too little of its input or has no real text is refused and never stored.
**Criterion:** AC-015: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** The acceptance rules are pure and separate from file writing and the refresh rule.

### voice_rs/src/speaker_enrollment/store.rs
**Purpose:** Read and write voice_sample.wav and voiceprint.json atomically with prev copies and bad file renames.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e write_wav_16k_mono -- voice_rs/src` shows the plain wav writer that is not atomic.
**Failure paths:** An empty, cut off or wrong model file is logged with its path and renamed to bad; a failed write leaves the old pair in place.
**Criterion:** AC-018: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** Disk handling is separate from the ring rules and the refresh rule.

### voice_rs/src/speaker_enrollment/refresh.rs
**Purpose:** Seed the first voice sample and print from accepted turns and refresh them every 20 turns when safe.
**Feature:** v11-voice-clarity-and-speaker-gate
**Existing code checked:** `git grep -n -e Voiceprint -- voice_rs/src` shows the print is only read today and never rebuilt.
**Failure paths:** A candidate that fails the Balanced check or the sample check is refused and both files stay byte for byte the same.
**Criterion:** AC-017: see .agent/contracts/v11-voice-clarity-and-speaker-gate.md
**Split justification:** The seeding and promote rules are one job and need the timbre model, apart from the ring and the store.

### ui/src/native/robot_art/mod.rs
**Purpose:** Build the robot mascot layer tree from robot.svg and expose the state and test hooks.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e robot_art -e SvgDocument -- ui/src` shows nothing, the pill only loads a baked robot picture today.
**Failure paths:** A broken svg logs why and the pill draws a plain rounded shape; nothing panics and nothing stays blank.
**Criterion:** AC-001: The robot on screen is drawn from the vector data in ui/assets/robot.svg at runtime, and no robot picture ships in the app.
**Split justification:** This is the public entry that owns load, scale redraw, state and fallback; the other files only parse, paint or build layers.

### ui/src/native/robot_art/xml_tree.rs
**Purpose:** Parse the small XML subset of robot.svg into a plain element tree without any crate.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e xml_tree -e roxmltree -- ui/src` shows no XML reader exists in the pill.
**Failure paths:** Unclosed tags, bad quotes and empty text return an error string that the caller logs; no panic.
**Criterion:** AC-006: An unknown element or attribute is skipped with one log line, and a broken SVG never crashes the app.
**Split justification:** Text parsing is separate from path math, paint and layer building.

### ui/src/native/robot_art/path_data.rs
**Purpose:** Turn SVG path data and basic shapes into Core Graphics paths, including arcs.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e path_data -e add_curve_to_point -- ui/src` shows only hand made line and rounded rect paths.
**Failure paths:** A bad command, a missing number or a bad arc flag returns an error string; the caller falls back to the plain shape.
**Criterion:** AC-002: The native drawing of the whole robot at 2x matches a WebKit render of the same SVG.
**Split justification:** Geometry parsing is separate from paint, gradients and layer building.

### ui/src/native/robot_art/transform_list.rs
**Purpose:** Parse SVG transform lists such as translate and scale into one affine matrix.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e transform_list -e CGAffineTransform -- ui/src` shows no transform parsing exists.
**Failure paths:** An unknown function or a bad number returns an error string and the element is skipped with a log line.
**Criterion:** AC-002: The native drawing of the whole robot at 2x matches a WebKit render of the same SVG.
**Split justification:** Matrix parsing is a small pure job apart from path data and paint.

### ui/src/native/robot_art/gradient_defs.rs
**Purpose:** Read gradients, masks and clip paths from the svg defs into plain data for painting.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e gradient_defs -e CGGradient -- ui/src` shows no gradient reading or drawing exists.
**Failure paths:** A missing stop list, bad offset or unknown unit is logged and that paint falls back to a flat color.
**Criterion:** AC-002: The native drawing of the whole robot at 2x matches a WebKit render of the same SVG.
**Split justification:** Definition reading is separate from drawing and from the layer tree.

### ui/src/native/robot_art/paint.rs
**Purpose:** Draw svg elements into a Core Graphics context with fills, gradients, opacity, masks and clips.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e robot_paint -e draw_linear_gradient -- ui/src` shows no gradient painting exists.
**Failure paths:** A missing reference or unsupported paint is skipped with one log line, never a panic.
**Criterion:** AC-002: The native drawing of the whole robot at 2x matches a WebKit render of the same SVG.
**Split justification:** Painting needs Core Graphics state and is separate from parsing and layers.

### ui/src/native/robot_art/part_layers.rs
**Purpose:** Split the drawn robot into one layer per named part, stacked in svg paint order.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e part_layers -e CALayer::new -- ui/src/native/robot_art` shows nothing, the robot is one layer today.
**Failure paths:** A missing named part is reported as an error so the caller uses the plain shape.
**Criterion:** AC-003: Each of the 20 named parts in the SVG is its own layer, stacked in SVG paint order at its SVG position.
**Split justification:** Layer assembly and scale redraw are separate from painting and parsing.

### ui/src/native/robot_art/antenna_glow.rs
**Purpose:** Show listening, thinking and speaking on the antenna cap layer with a glow or a pulse.
**Feature:** robot-vector-mascot
**Existing code checked:** `git grep -n -e antenna_glow -e dot_pulse -- ui/src` shows only the gray dot pulse in the picture version.
**Failure paths:** An unknown state counts as idle and removes any running pulse so nothing keeps animating.
**Criterion:** AC-008: The antenna cap glows steadily while listening and pulses while thinking or speaking; it returns to normal when idle.
**Split justification:** State animation is separate from drawing and from the layer tree.

### ui/src/native/thread/reply_thumbs/mod.rs
**Purpose:** Declare the reply thumbs modules: the rating rule and save, and the thumb row drawing and hit math.
**Feature:** reply-thumbs
**Existing code checked:** `git grep -n -e reply_ratings -e thumb_row -e reply_id -- ui/src` finds nothing; replies carry no id or rating today.
**Failure paths:** None of its own; it only declares the two modules.
**Criterion:** AC-008: The layout rules hold: no touched code file over 350 lines, both folders at most 8 code files, no new crate, no voice or daemon change.
**Split justification:** A subfolder keeps `thread/` at 6 code files and gives the plan gate a folder named for the feature.

### ui/src/native/thread/reply_thumbs/reply_ratings.rs
**Purpose:** Hold the rating toggle rule, give each reply one id, build the saved JSON line and append it to `reply_ratings.jsonl`.
**Feature:** reply-thumbs
**Existing code checked:** `git grep -n -e reply_ratings -e OpenOptions -- ui/src` finds no append-only writer in the pill.
**Failure paths:** An open or write error returns an error string; the caller logs one line and the thumb still shows; the file is never read, rewritten or truncated.
**Criterion:** AC-004: Each click appends one line to `~/Library/Application Support/Leko/reply_ratings.jsonl` with the full query, reply and earlier turns, oldest first.
**Split justification:** Pure data rules and file append stay apart from Core Animation drawing so they test headlessly.

### ui/src/native/thread/reply_thumbs/thumb_row.rs
**Purpose:** Draw the thumbs up and down row under a finished reply and find which thumb a card click hits at any scroll position.
**Feature:** reply-thumbs
**Existing code checked:** `git grep -n -e thumb_row -e CardHit::Thumb -- ui/src` finds nothing; `bubble_layers.rs` draws replies with no row under them.
**Failure paths:** A click outside every thumb returns none, so the card falls back to its normal click handling.
**Criterion:** AC-007: Each finished reply grows by exactly one thumb row, below any "Show more" tab with no click-area overlap.
**Split justification:** Icon paths, row layers and hit math are one drawing job, apart from the bubble layout file that is near its cap.

### ui/src/native/thread/reply_thumbs/reply_notes.rs
**Purpose:** Hold the note mode a thumb click opens: which reply and rating it is for, the set-aside draft, the start, save, skip and leave rules, the note line and its save.
**Feature:** reply-feedback
**Existing code checked:** `git grep -n -e reply_notes -e "\"note\"" -- ui/src` finds nothing; ratings carry no note today.
**Failure paths:** An append error returns an error string; the caller logs one line, note mode ends and the box is freed; the file is only appended to.
**Criterion:** AC-002: Return in note mode with text appends one line to `reply_ratings.jsonl` with the rating line's fields plus `note`; nothing is sent to leko-voice and the box empties.
**Split justification:** Pure note rules and the line stay apart from the AppKit box glue so they test headlessly, and `reply_ratings.rs` stays well under its cap.

### voice_rs/src/app_catalog/mod.rs
**Purpose:** Hold the app catalog: the last good app list, its background rescans and the cheap change check a turn makes.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Returns the last good list on any scan error; an incomplete scan never replaces a good cache; a poisoned lock gives an empty list.
**Criterion:** AC-007: Nothing on a turn walks a folder; a change is picked up by a background rescan
**Split justification:** The catalog type is the one public face of the folder, kept apart from the walk and the matcher.

### voice_rs/src/app_catalog/scan.rs
**Purpose:** Walk the four app folders and the running list into a raw list of apps, noting unreadable folders.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** An unreadable folder is skipped with one stderr line and marks the scan incomplete; a missing folder is skipped silently.
**Criterion:** AC-001: The scan finds apps in /Applications (3 deep), ~/Applications, /System/Applications and Utilities, never inside a bundle
**Split justification:** The folder walk is the only code that reads folders, so a test counts its reads.

### voice_rs/src/app_catalog/bundle_names.rs
**Purpose:** Name an app by display name, then bundle name, then file name, and read its bundle id.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** A missing or broken Info.plist gives the file name and an empty bundle id; nothing returns an error.
**Criterion:** AC-003: An app is named by display name, bundle name, file name; a broken Info.plist is still listed by file name
**Split justification:** Naming rules are one job apart from the walk.

### voice_rs/src/app_catalog/app_list.rs
**Purpose:** Dedupe a raw scan by bundle id and tell same named apps apart by folder.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Pure function over a list; an app with no bundle id is deduped by path.
**Criterion:** AC-002: One app found twice is listed once; two apps with one name are both kept and told apart by folder
**Split justification:** Dedupe and naming rules are pure and test without a disk.

### voice_rs/src/app_catalog/scan_cache.rs
**Purpose:** Read and atomically write app-catalog.json with a version and the folder change stamps.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** A missing file is a first scan; an empty or broken file is reported once on stderr with its path; a write error is logged and the old file stays.
**Criterion:** AC-004: The catalog is saved by writing a temp file and renaming it
**Split justification:** File format and temp-and-rename write are one job.

### voice_rs/src/app_catalog/edit_distance.rs
**Purpose:** Hand-written edit distance and a 0 to 1 similarity.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Pure; empty strings give 0 or 1 without panicking.
**Criterion:** AC-008: close spelling scored by a hand-written edit distance with a floor of 0.8
**Split justification:** Keeps the 30 line algorithm apart from matching rules; no crate is added.

### voice_rs/src/app_catalog/name_match.rs
**Purpose:** Score a spoken or typed name against the app list and find one app, a tie to ask about, or none.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** No match above the floor returns Nothing; never guesses.
**Criterion:** AC-008: exact or alias, then whole word or prefix, then close spelling with a floor of 0.8; a running app wins a near tie
**Split justification:** Matching is pure and is shared with the next contract.

### voice_rs/src/app_catalog/aliases.rs
**Purpose:** Load the aliases and everyday words from voice_rs/dialogue/app-aliases.toml.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** A broken compiled-in file gives empty tables and one stderr line.
**Criterion:** AC-010: The words that need the cue live in app-aliases.toml, not in Rust
**Split justification:** Data loading is apart from scoring.

### voice_rs/src/dialog/spec/dialogue_flow/app_pick.rs
**Purpose:** Answer the app question by close name, and answer ask_which_app.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Unknown name keeps pick_app open and says it can't find the app; a miss asks again once.
**Criterion:** AC-009: When two apps score within 0.05 Maeve asks Which one? in ask_which_app
**Split justification:** target_answer.rs is near its cap; app answers are one job.

### voice_rs/tests/app_catalog/main.rs
**Purpose:** Prove the app catalog criteria with temp folders.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Each test uses a temp dir and never the real Leko folder.
**Criterion:** AC-001..AC-008, AC-010, AC-016..AC-018
**Split justification:** Evidence file named by the contract.

### voice_rs/tests/app_catalog/fixtures.rs
**Purpose:** Build fake Applications folders and bundles in a temp dir for the catalog tests.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Panics on a temp dir error, which fails the test.
**Criterion:** AC-001: scan fixtures
**Split justification:** Keeps main.rs under the cap.

### voice_rs/tests/dialogue_spec/app_question.rs
**Purpose:** Prove the app question lists every app, asks which one on a tie and never guesses an unknown name.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Uses the scripted thread in a temp dir.
**Criterion:** AC-009, AC-011, AC-012
**Split justification:** Evidence file named by the contract.

### ui/src/native/footer/long_list/mod.rs
**Purpose:** Counter text, label cut and letter jump for footers of up to 512 options.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Pure; an empty list or a letter with no match changes nothing.
**Criterion:** AC-014: With 84 options the counter is never cut; AC-015: a letter jumps to the first option that starts with it
**Split justification:** layout.rs and mode.rs are near the cap; this is the folder the contract names.

### voice_rs/src/dialog/spec/dialogue_flow/app_discovery/app_pick.rs
**Purpose:** Answer the app question by close name, and answer ask_which_app.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Unknown name keeps pick_app open and says it can't find the app; a miss asks again once.
**Criterion:** AC-009: When two apps score within 0.05 Maeve asks Which one? in ask_which_app
**Split justification:** target_answer.rs is near its cap; app answers are one job. Sits in app_discovery/ so the folder matches the feature.

### voice_rs/tests/dialogue_spec/app_question.rs
**Purpose:** Prove the app question lists every app, asks which one on a tie and never guesses an unknown name.
**Feature:** dialogue-spec
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; the old scan is `voice_rs/src/dialog/setup/installed_apps.rs`, one level deep and in-memory only.
**Failure paths:** Uses the scripted thread in a temp dir.
**Criterion:** AC-009, AC-011, AC-012
**Split justification:** Evidence file named by the contract; the folder is the dialogue spec test folder the contract names.

### ui/src/native/footer/long_list/mod.rs
**Purpose:** Counter text, label cut and letter jump for footers of up to 512 options.
**Feature:** long-list
**Existing code checked:** `git grep -n -e app_catalog -e edit_distance -e name_match -e scan_cache -e long_list -- '*.rs'` finds nothing; `layout.rs` has `label_with_counter` and `mode.rs` has `FooterState::cycle`, both reused here.
**Failure paths:** Pure; an empty list or a letter with no match changes nothing and returns false.
**Criterion:** AC-014: With 84 options the counter is never cut; AC-015: a letter jumps to the first option that starts with it
**Split justification:** layout.rs and mode.rs are near the cap; this is the folder the contract names.

### ui/src/native/footer/long_list/mod.rs
**Purpose:** Counter text, label cut and letter jump for footers of up to 512 options.
**Feature:** native-pill-flush-footer
**Existing code checked:** `git grep -n -e long_list -e label_with_counter -- '*.rs'` shows `layout.rs` has `label_with_counter` and `mode.rs` has `FooterState::cycle`, both reused here.
**Failure paths:** Pure; an empty list or a letter with no match changes nothing and returns false.
**Criterion:** AC-014: With 84 options the counter is never cut; AC-015: a letter jumps to the first option that starts with it
**Split justification:** layout.rs and mode.rs are near the cap; this is the folder the full-app-discovery contract names for its evidence.

### ui/src/native/footer/long_list/mod.rs
**Purpose:** Counter text, label cut and letter jump for footers of up to 512 options.
**Feature:** full-app-discovery-long-list
**Existing code checked:** `git grep -n -e long_list -e label_with_counter -- '*.rs'` shows `layout.rs` has `label_with_counter` and `mode.rs` has `FooterState::cycle`, both reused here.
**Failure paths:** Pure; an empty list or a letter with no match changes nothing and returns false.
**Criterion:** AC-014: With 84 options the counter is never cut; AC-015: a letter jumps to the first option that starts with it
**Split justification:** layout.rs and mode.rs are near the cap; this is the folder the full-app-discovery contract names for its evidence.

### ui/src/native/footer/app_discovery/mod.rs
**Purpose:** Counter text that is never cut and the letter jump for footers of up to 512 app options.
**Feature:** full-app-discovery
**Existing code checked:** `git grep -n -e label_with_counter -e fn cycle -- '*.rs'` shows `layout.rs` has `label_with_counter` and `mode.rs` has `FooterState::cycle`, both reused here.
**Failure paths:** Pure; an empty list or a letter with no match changes nothing and returns false.
**Criterion:** AC-014, AC-015
**Split justification:** layout.rs and mode.rs are near the cap; the gate rejects the contract's long_list folder name for this Feature.

### voice_rs/src/dialog/spec/spec_lists/mod.rs
**Purpose:** Reads a TOML list of 2 to 5 lines for the 12 variety keys and checks a live list against the built-in one.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn flatten" -e "fn placeholders" -- 'voice_rs/src/*.rs'` shows model.rs flattens single lines and fill.rs has `placeholders`; both are reused, nothing here repeats them.
**Failure paths:** A list of 1 or 6 lines, a non text item, or a list on a non variety key is reported as a problem and the built-in line is kept.
**Criterion:** AC-001: a key is one line or a list; AC-005: only the 12 variety keys may be lists; AC-006: a bad live list is ignored
**Split justification:** model.rs is 150 lines and merge.rs 128; the spec folder holds 8 files already, so the list rules get their own folder.

### voice_rs/src/dialog/spec/spec_lists/rotation.rs
**Purpose:** Picks which line of a list to say: in order per thread in tests, from a per-launch offset in the live program.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e rotate -e round_robin -e "thread_local" -- 'voice_rs/src/*.rs'` shows no rotation code in the crate.
**Failure paths:** An empty list returns index 0; a list that shrinks between turns is wrapped with a modulo; a repeat of the last line is stepped past.
**Criterion:** AC-002: a key never repeats back to back and uses every line; AC-003: tests start at the first line
**Split justification:** a separate file keeps the state (thread local and live) away from the reading code in mod.rs.

### voice_rs/tests/reply_variety/main.rs
**Purpose:** Tests for the list keys: shape, rotation order and the fixed-order helper.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn say_in" -e "fn default_spec" -- 'voice_rs/src/*.rs'` shows the real reader and sayer these tests call.
**Failure paths:** Each test names its breaker in a failed assert message.
**Criterion:** AC-001, AC-002, AC-003
**Split justification:** new test folder named by the contract.

### voice_rs/tests/reply_variety/variant_lines.rs
**Purpose:** Tests for the wording rules of every line of a list and for which keys may be lists.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn reply_problems" -e BANNED -- 'voice_rs/tests/*.rs'` shows word_checks.rs has the shared checks, reused here.
**Failure paths:** Each test names its breaker in a failed assert message.
**Criterion:** AC-004, AC-005
**Split justification:** keeps main.rs under the cap.

### voice_rs/src/dialog/spec/spec_lists/rotation.rs
**Purpose:** Picks which line of a list to say: in order per thread in tests, from a per-launch offset in the live program.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e rotate -e round_robin -e "thread_local" -- 'voice_rs/src/*.rs'` returned one hit, `voice_rs/src/dialog/candidates/front_app.rs:8: thread_local!`, which holds the front app name for the tab picker; it has no per-key counters, so it does not fit and this file keeps its own state.
**Failure paths:** An empty list returns index 0; a list that shrinks between turns is wrapped with a modulo; a repeat of the last line is stepped past.
**Criterion:** AC-002: a key never repeats back to back and uses every line; AC-003: tests start at the first line
**Split justification:** a separate file keeps the state (thread local and live) away from the reading code in mod.rs.

### voice_rs/tests/term_help/term_menu.rs
**Purpose:** Checks for the rule term and the six option terms question, driven through the real turn path with a router that picks the explain label.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "explain_term" -- 'voice_rs/tests/*.rs'` returned `voice_rs/tests/multi_turn/topic_switch.rs:77` (a scripted router for another test crate that cannot be imported here) and `voice_rs/tests/term_help/replies_and_layout.rs:93` (compares text only), so neither can drive the question; this file holds a small router for this crate.
**Failure paths:** A wrong option reply, a missing option, a term that is underlined or has no spoken line fails an assert naming the id.
**Criterion:** AC-010: rule is a term with a spoken definition; AC-012: the terms question has six options and each gives its definition
**Split justification:** main.rs is near the cap, so the bodies live here and main.rs holds the named tests.

### voice_rs/src/spoken_wording/mod.rs
**Purpose:** Module root for the spoken wording helpers: phrase matching for greetings, boundary replies, counts and clock phrases.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e spoken_wording -- 'voice_rs/src/*.rs' 'core/src/*.rs'` found nothing, so no such module exists.
**Failure paths:** None of its own; it only re-exports the four modules below.
**Criterion:** AC-007, AC-008, AC-013, AC-014, AC-016
**Split justification:** a small root keeps each helper in its own file.

### voice_rs/src/spoken_wording/phrases.rs
**Purpose:** Reads voice_rs/dialogue/spoken_phrases.toml and says whether a sentence is a greeting, a presence check or an acknowledgement.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn is_greeting" -e "fn is_ack" -- 'voice_rs/src/*.rs'` hits voice_rs/src/replies.rs:28 and :35, two exact-match helpers with the lists hard coded; they do not fit (no presence phrases, no data file), so they are removed and replies.rs calls this file instead.
**Failure paths:** A broken phrase file falls back to an empty list (no canned reply, the router answers); a sentence with a command after the greeting never matches.
**Criterion:** AC-007: hello is anyone there gets a presence reply and a command after hello still routes
**Split justification:** one job: phrase matching from data.

### voice_rs/src/spoken_wording/boundary.rs
**Purpose:** After the router says a request is unsupported, picks boundary.online, boundary.device, boundary.notifications or general.unsupported from keyword lists in the phrase file.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e unsupported_feature_request -- 'voice_rs/src/*.rs'` hits voice_rs/src/replies.rs:231, the one arm that says general.unsupported; it is the caller of this file and keeps no keyword logic of its own.
**Failure paths:** No keyword gives general.unsupported; the check runs only after the router, never before.
**Criterion:** AC-008: unsupported requests get an honest reply and online device and notification ones get their own
**Split justification:** one job: choose the boundary key.

### voice_rs/src/spoken_wording/counts.rs
**Purpose:** One place for singular and plural spoken counts: minutes, seconds and focus time, and the key variant for a count of one.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn minutes" -e "div_ceil(60)" -- 'voice_rs/src/*.rs'` hits voice_rs/src/seal_gate/unlock_start.rs:39 and voice_rs/src/dialog/setup/rule_view.rs:157 (both compute minutes only, and the text adds the unit) and voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs:25 (parses minutes from speech); none of them speaks a count, so they call this file for the rounding and the key.
**Failure paths:** Zero seconds says "0 seconds"; 60 seconds says "1 minute".
**Criterion:** AC-013, AC-014
**Split justification:** one job: spoken counts.

### voice_rs/src/spoken_wording/clock_words.rs
**Purpose:** Says a clock time with its day: the time alone for today, "tomorrow at" for the next calendar day, the weekday after that.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn clock_time" -- 'voice_rs/src/*.rs'` hits voice_rs/src/dialog/setup/rule_view.rs:145, which only formats the time; it now calls this file so every spoken deadline gets the day.
**Failure paths:** A time exactly at midnight counts as the next calendar day; a time in the past says the time alone.
**Criterion:** AC-016: a time after midnight says tomorrow
**Split justification:** one job: day words for a time.

### voice_rs/tests/reply_wording/main.rs
**Purpose:** The named tests for reply wording: presence, boundaries, Leko app, counts, focus time, refused pass, tomorrow, rule names, jargon, trimmed tails.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "scripted_thread" -- 'voice_rs/tests/*.rs'` hits voice_rs/tests/ladder_guard and term_help, which pull the harness by path; this crate does the same for the thread.
**Failure paths:** Each test names its breaker in an assert message.
**Criterion:** AC-007, AC-008, AC-009, AC-013, AC-014, AC-015, AC-016, AC-017, AC-018, AC-019
**Split justification:** new test folder named by the contract.

### voice_rs/tests/reply_wording/turns.rs
**Purpose:** A small router that returns a chosen label and a runner for one turn, used by the wording tests.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "struct KeywordRouter" -e "struct ScriptedRouter" -- 'voice_rs/tests/*.rs'` hits dialogue_spec/scripted_thread.rs and multi_turn/scripted_router.rs; neither can be told to answer unsupported_feature_request, so this file wraps the keyword router.
**Failure paths:** An unknown label falls through to the keyword router.
**Criterion:** AC-008
**Split justification:** keeps main.rs under the cap.

### voice_rs/tests/reply_wording/counts_and_times.rs
**Purpose:** Test bodies for singular counts, focus time, refused passes and the tomorrow phrase.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "unlock.step_countdown" -e "pass.needs_focus" -- 'voice_rs/tests/*.rs'` found no test of these replies' counts.
**Failure paths:** Each check names the reply that is wrong.
**Criterion:** AC-013, AC-014, AC-015, AC-016
**Split justification:** keeps main.rs under the cap.

### voice_rs/src/dialog/spec/spec_wording/mod.rs
**Purpose:** Module root for the spoken wording helpers: phrase matching for greetings, boundary replies, counts and clock phrases.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e spec_wording -- 'voice_rs/src/*.rs' 'core/src/*.rs'` found nothing, so no such module exists (the earlier plan path under voice_rs/src/spoken_wording was refused by the folder rule and moved here).
**Failure paths:** None of its own; it only re-exports the modules below.
**Criterion:** AC-007, AC-008, AC-013, AC-014, AC-016
**Split justification:** a small root keeps each helper in its own file.

### voice_rs/src/dialog/spec/spec_wording/phrases.rs
**Purpose:** Reads voice_rs/dialogue/spoken_phrases.toml and says whether a sentence is a greeting, a presence check or an acknowledgement.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn is_greeting" -e "fn is_ack" -- 'voice_rs/src/*.rs'` hits voice_rs/src/replies.rs:28 and :35, two exact-match helpers with the lists hard coded; they do not fit (no presence phrases, no data file), so they are removed and replies.rs calls this file instead.
**Failure paths:** A broken phrase file gives no lists (no canned reply, the router answers); a sentence with a command after the greeting never matches.
**Criterion:** AC-007: hello is anyone there gets a presence reply and a command after hello still routes
**Split justification:** one job: phrase matching from data.

### voice_rs/src/dialog/spec/spec_wording/boundary.rs
**Purpose:** After the router says a request is unsupported, picks boundary.online, boundary.device, boundary.notifications or general.unsupported from keyword lists in the phrase file.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e unsupported_feature_request -- 'voice_rs/src/*.rs'` hits voice_rs/src/replies.rs:231, the one arm that says general.unsupported; it is the caller of this file and keeps no keyword logic of its own.
**Failure paths:** No keyword gives general.unsupported; the check runs only after the router, never before.
**Criterion:** AC-008: unsupported requests get an honest reply and online device and notification ones get their own
**Split justification:** one job: choose the boundary key.

### voice_rs/src/dialog/spec/spec_wording/counts.rs
**Purpose:** One place for singular and plural spoken counts: minutes and focus time, and the key variant for a count of one.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn minutes" -e "div_ceil(60)" -- 'voice_rs/src/*.rs'` hits voice_rs/src/seal_gate/unlock_start.rs:39 and voice_rs/src/dialog/setup/rule_view.rs:157 (both only compute minutes, and the text adds the unit) and voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs:25 (parses minutes from speech); none speaks a count, so they call this file for the rounding and the key.
**Failure paths:** Zero seconds says "0 seconds"; 60 seconds says "1 minute".
**Criterion:** AC-013, AC-014
**Split justification:** one job: spoken counts.

### voice_rs/src/dialog/spec/spec_wording/clock_words.rs
**Purpose:** Says a clock time with its day: the time alone for today, "tomorrow at" for the next calendar day, the weekday after that.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn clock_time" -- 'voice_rs/src/*.rs'` hits voice_rs/src/dialog/setup/rule_view.rs:145, which only formats the time; it now calls this file so every spoken deadline gets the day.
**Failure paths:** A time exactly at midnight counts as the next calendar day; a time in the past says the time alone.
**Criterion:** AC-016: a time after midnight says tomorrow
**Split justification:** one job: day words for a time.

### voice_rs/src/dialog/spec/spec_wording/counts.rs
**Purpose:** One place for singular and plural spoken counts: minutes and focus time, and the key variant for a count of exactly one.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn minutes" -e "div_ceil(60)" -- 'voice_rs/src/*.rs'` hits voice_rs/src/seal_gate/unlock_start.rs:39 and voice_rs/src/dialog/setup/rule_view.rs:157 (both only compute minutes, and the text adds the unit) and voice_rs/src/dialog/spec/dialogue_flow/true_ladder/value_parse.rs:25 (parses minutes from speech); none of them speaks a count, so they call this file for the rounding and the key.
**Failure paths:** Zero seconds says "0 seconds"; 60 seconds says "1 minute"; a count of one picks the `_one` key.
**Criterion:** AC-013: one minute one second and one recorded pass are singular; AC-014: focus time is spoken in minutes
**Split justification:** counting words is a separate job from phrase matching, boundary choice and clock words, and the unlock, pass and browser code all call this one file so the plural is never fixed in one place only.

### voice_rs/tests/reply_wording/turns.rs
**Purpose:** A router that answers one chosen label and a runner for one turn, used by the wording tests.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "struct KeywordRouter" -e "struct ScriptedRouter" -- 'voice_rs/tests/*.rs'` hits voice_rs/tests/dialogue_spec/scripted_thread.rs:53, voice_rs/tests/multi_turn/scripted_router.rs:16, voice_rs/tests/setup_dialogue/main.rs:64 and voice_rs/tests/term_help/main.rs:52; none can be told to answer unsupported_feature_request, so this file wraps the keyword router of scripted_thread.rs.
**Failure paths:** A label the router does not offer falls through to the keyword router.
**Criterion:** AC-008: unsupported requests get an honest reply and online device and notification ones get their own
**Split justification:** keeps main.rs under the line cap and holds the one router these tests share.

### voice_rs/tests/reply_wording/counts_and_times.rs
**Purpose:** Test bodies for singular counts, focus time, refused passes and the tomorrow phrase.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "unlock.step_countdown" -e "pass.needs_focus" -- 'voice_rs/tests/*.rs'` hits voice_rs/tests/dialogue_spec/word_checks.rs:48, a table row that only lists the key for the placeholder check; no test reads the spoken count, so these bodies are new.
**Failure paths:** Each check names the reply that is wrong.
**Criterion:** AC-013, AC-014, AC-015, AC-016
**Split justification:** keeps main.rs under the line cap and groups the number and time checks apart from the phrase checks.

### voice_rs/tests/reply_wording/names_and_jargon.rs
**Purpose:** Test bodies for rule names, the rules list, jargon-free pill replies and the trimmed tails.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pill.theme_light" -e "rule_gone" -- 'voice_rs/tests/*.rs'` hits voice_rs/tests/dialogue_spec/word_checks.rs (approved-edit rows only) and found no test of the replies themselves.
**Failure paths:** Each check names the key whose wording is wrong.
**Criterion:** AC-017, AC-018, AC-019
**Split justification:** keeps main.rs under the line cap and groups the name and wording checks apart from the number checks.

### core/src/capability/mod.rs
**Purpose:** Module root for the capability list, the edit gate table and the compiled-in policy file.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod capability" -- 'core/src/*.rs'` finds no hit; core/src/models and core/src/services are full (contract decision), so the capability code gets its own folder.
**Failure paths:** None: it only declares the three modules.
**Criterion:** AC-021, AC-022, AC-023
**Split justification:** a module root that only declares the children of this one feature folder.

### core/src/capability/kinds.rs
**Purpose:** The capability list: one exhaustive match per model enum (no catch-all arm) plus one sample of every variant, so a new variant fails the build until it is listed.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn seal_kind" -- 'voice_rs/src/*.rs'` hits voice_rs/src/dialog/setup/rule_view.rs:44, which names seals for speech and has a different job; `git grep -n -e "ALL_SEALS" -e "all_variants" -- 'core/src/*.rs'` finds no list of variants anywhere in core.
**Failure paths:** A new variant is a compile error in the match; a missing sample fails the count test.
**Criterion:** AC-021: the capability list names every variant and has no catch all arm
**Split justification:** the variant names and samples are one job, apart from the gate table and the hashes.

### core/src/capability/gate_table.rs
**Purpose:** The edit gate as 80 rows (4 directions by 10 seals by met or not met), computed by calling allow_edit, plus its canonical text for the hash.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "allow_edit(" -- 'core/tests/*.rs'` hits core/tests/native_seals.rs, which checks single cases of the gate, not the whole table; no file lists all 80 combinations.
**Failure paths:** A seal that cannot be made met by its proof gives a Blocked row, which the pinned table shows.
**Criterion:** AC-022: the edit gate table has eighty rows and matches allow edit
**Split justification:** the table builder is one job; the variant list and the hashes live in their own files.

### core/src/capability/policy.rs
**Purpose:** Reads the compiled-in docs/spec/teacher_policy.toml (spec_version and the 10 part hashes) and hashes the core parts.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "Sha256" -- 'core/src/*.rs'` hits core/src/io/snapshot.rs:5 and core/src/services/snapshot_pin.rs:5, which hash bundle files for pins and have no policy file; this file reuses the sha2 crate they use.
**Failure paths:** A broken policy file gives an empty policy and a logged line, so every playbook entry reads as stale and none is served.
**Criterion:** AC-023: the policy file hashes match the code the terms the ladder and the dialogue
**Split justification:** policy reading and hashing are one job apart from the lists and the table.

### core/tests/capability_lock.rs
**Purpose:** Evidence for the capability list, the edit gate table and the checked callers of the pass and usage saves.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "allow_edit" -- 'core/tests/*.rs'` hits core/tests/native_seals.rs, which tests single seal cases, not the whole gate or the callers; no test scans callers.
**Failure paths:** A new caller of a save function names its file in the failure.
**Criterion:** AC-021, AC-022, AC-025
**Split justification:** the three tests share one file by the contract's evidence path and stay far below the line cap.

### core/src/spec_lock/mod.rs
**Purpose:** Module root for the capability list, the edit gate table and the policy hashes; the hook refused the folder name capability, so it is spec_lock.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod domain" -- 'core/src/lib.rs'` hits core/src/lib.rs, which only declares modules; no module holds a capability list or policy hashes.
**Failure paths:** None here; it only re-exports the three files below.
**Criterion:** AC-021, AC-022, AC-023
**Split justification:** a module root that only declares and re-exports the three single job files below it.

### core/src/spec_lock/kinds.rs
**Purpose:** Name functions with one arm per variant and no catch-all arm, plus one sample of every variant, for targets, schedules, usage limits, seals, passes, penalty, directions and decisions.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn seal_name" -e "fn target_name" -- 'core/src/*.rs'` finds no list of variant names; core/src/models holds the enums only, so a new variant has no place that forces a decision.
**Failure paths:** A new variant stops the build here until it is named and sampled.
**Criterion:** AC-021: the capability list names every variant and has no catch all arm
**Split justification:** the variant names and samples are one job, apart from the gate table and the hashes.

### core/src/spec_lock/gate_table.rs
**Purpose:** The edit gate as 80 rows (4 directions by 10 seals by met or not met), computed by calling allow_edit, plus its canonical text for the hash.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "allow_edit(" -- 'core/tests/*.rs'` hits core/tests/native_seals.rs, which checks single cases of the gate, not the whole table; no file lists all 80 combinations.
**Failure paths:** A seal that cannot be made met by its proof gives a Blocked row, which the pinned table shows.
**Criterion:** AC-022: the edit gate table has eighty rows and matches allow edit
**Split justification:** the table builder is one job; the variant list and the hashes live in their own files.

### core/src/spec_lock/policy.rs
**Purpose:** Reads the compiled-in docs/spec/teacher_policy.toml (spec_version and the 10 part hashes) and hashes the core parts.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "Sha256" -- 'core/src/*.rs'` hits core/src/io/snapshot.rs:5 and core/src/services/snapshot_pin.rs:5, which hash bundle files for pins and have no policy file; this file reuses the sha2 crate they use.
**Failure paths:** A broken policy file gives an empty policy and a logged line, so every playbook entry reads as stale and none is served.
**Criterion:** AC-023: the policy file hashes match the code the terms the ladder and the dialogue
**Split justification:** policy reading and hashing are one job apart from the lists and the table.

### voice_rs/src/frontier/mod.rs
**Purpose:** Module root for the teacher reply checker, the gate every learned reply line passes before it can be spoken.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod" -- 'voice_rs/src/lib.rs'` hits voice_rs/src/lib.rs, which lists the crate modules; none holds a reply checker, and the dialog folder only reads the fixed dialogue file.
**Failure paths:** None here; it only re-exports the checker.
**Criterion:** AC-034
**Split justification:** a module root that only declares and re-exports the two single job files below it.

### voice_rs/src/frontier/closed_words.rs
**Purpose:** The closed word list and the verbs, nouns and markers the reply checker tests a line against.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "STOP_WORDS" -e "fn words" -- 'voice_rs/src/*.rs'` hits voice_rs/src/seal_gate/rule_match.rs (words splits a sentence for rule matching) which has no allowed vocabulary; this file holds the allowed vocabulary only.
**Failure paths:** A word missing from the list rejects the line, which is the safe side; extra_words in the policy file widen it.
**Criterion:** AC-034: a reply may name what the user said or what leko sees and never describe an outside app
**Split justification:** word data is long and changes on its own, apart from the checking steps in the checker file.

### voice_rs/src/frontier/teacher_reply_check.rs
**Purpose:** Accepts a reply line only when it has at most two sentences, no URL, no markdown, only the five live values, no claim that Maeve changed something, no outside app description, and only allowed words and numbers.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "placeholders(" -- 'voice_rs/src/*.rs'` hits voice_rs/src/dialog/spec/fill.rs which lists the placeholder names of a line; this file reuses it and adds the other checks no existing code makes.
**Failure paths:** Each failing check returns a named reason, and the playbook loader drops that line and keeps the others.
**Criterion:** AC-034
**Split justification:** the checking steps are one job; the word data lives in closed_words.rs.

### voice_rs/src/playbook/mod.rs
**Purpose:** The learned playbook as the turn path sees it: the entry points the turn calls to answer a sentence before the router.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn canned" -e "fn before_route" -- 'voice_rs/src/*.rs'` hits voice_rs/src/dialog/spec/spec_wording/phrases.rs (fixed greeting and thanks lists) and voice_rs/src/dialog/actions/turn_steps.rs (answers to a waiting question); neither reads a learned file, marks entries stale or fills live values.
**Failure paths:** A broken file is reported once and the seed alone answers; an unfillable entry is skipped and the turn goes on to the router.
**Criterion:** AC-026, AC-028, AC-029, AC-030, AC-032, AC-033
**Split justification:** the entry points are one job; types, file handling, matching, live values and logging each sit in their own file.

### voice_rs/src/playbook/entry.rs
**Purpose:** The playbook entry and route shapes, reading one entry from a TOML value, and writing entries back, with unreadable entries kept as they were.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "struct Node" -e "struct OptionDef" -- 'voice_rs/src/dialog/spec/model.rs'` hits voice_rs/src/dialog/spec/model.rs, the dialogue file shape; it has no status, hashes or templates, so the playbook needs its own entry type.
**Failure paths:** An entry that does not read is kept as a raw value and written back unchanged on the next save.
**Criterion:** AC-027, AC-031, AC-033
**Split justification:** the entry shape and its reading are one job apart from the file store and the matching.

### voice_rs/src/playbook/file_store.rs
**Purpose:** Finds the support folder, reads learned_playbook.toml only when its mtime or size changed, reports a broken file once, and saves by temp file and rename.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn cached" -e "fn stamp" -- 'voice_rs/src/dialog/setup/mod.rs'` hits voice_rs/src/dialog/setup/mod.rs, which caches the rules file by stamp for the setup view; it is private to that module and holds rules, so this file keeps its own cache for the playbook file.
**Failure paths:** A missing file means the seed only; an empty or broken file is reported once with its path and never written; a failed save leaves the old file.
**Criterion:** AC-026, AC-027, AC-036
**Split justification:** file reading and saving are one job apart from entry shapes and matching.

### voice_rs/src/playbook/live_values.rs
**Purpose:** Fills the five live values on the turn from the clock, the saved rules and the scanned apps, with wording from maeve.toml.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub fn clock_time" -e "pub fn snapshot" -- 'voice_rs/src/dialog/setup/*.rs'` hits voice_rs/src/dialog/setup/rule_view.rs (clock text) and voice_rs/src/dialog/setup/mod.rs (rules snapshot); this file calls both and adds no second copy.
**Failure paths:** A value that cannot be read gives None, so the entry is skipped.
**Criterion:** AC-030
**Split justification:** the five fillers are one job apart from matching and file handling.

### voice_rs/src/playbook/part_hashes.rs
**Purpose:** Hashes the terms, ladder and dialogue structure and joins them to core's seven hashes, then marks entries stale when a stored hash differs from the policy file.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "TERM_FILE" -- 'voice_rs/src/*.rs'` hits voice_rs/src/dialog/term_help/terms.rs, which compiles the terms file in; this file hashes that same text and the ladder file, and the dialogue Spec from voice_rs/src/dialog/spec.
**Failure paths:** A part that cannot be hashed gives an empty hash, which never equals a stored one, so its entries read as stale.
**Criterion:** AC-023, AC-024, AC-033
**Split justification:** the hashing is one job apart from the entry shapes and the matching.

### voice_rs/src/playbook/turn_hit.rs
**Purpose:** Matches a sentence exactly against live entries, applies the waiting-question rule, rotates and fills template lines, and gives back the reply or the route.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn next_index" -- 'voice_rs/src/dialog/spec/spec_lists/rotation.rs'` hits voice_rs/src/dialog/spec/spec_lists/rotation.rs, the rotation this file reuses for template lines; matching of learned patterns exists nowhere else.
**Failure paths:** No match, an unfillable value or a waiting question that the entry does not name gives None and the router answers.
**Criterion:** AC-028, AC-029, AC-030, AC-031, AC-032
**Split justification:** matching and filling are one job apart from the file store and the entry shapes.

### voice_rs/src/playbook/turn_log.rs
**Purpose:** The decision-log row of every reply turn, with version, time, turn id, spec version and playbook id, and a reader that accepts older rows.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "append_decision_log" -- 'voice_rs/src/*.rs'` hits voice_rs/src/turn_context.rs (the append) and voice_rs/src/replies.rs (the one router row); canned and playbook replies wrote no row, and the old row has no version or turn id.
**Failure paths:** A failed append is ignored as before and the reply is still spoken.
**Criterion:** AC-035
**Split justification:** the row shape and reader are one job apart from matching and file handling.

### voice_rs/src/playbook/teacher_check/mod.rs
**Purpose:** Module root for the teacher reply checker, the gate every learned reply line passes before it can be spoken; the hook refused the folder name frontier, so it sits under playbook.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod" -- 'voice_rs/src/lib.rs'` hits voice_rs/src/lib.rs, which lists the crate modules; none holds a reply checker, and the dialog folder only reads the fixed dialogue file.
**Failure paths:** None here; it only re-exports the checker.
**Criterion:** AC-034
**Split justification:** a module root that only declares and re-exports the two single job files below it.

### voice_rs/src/playbook/teacher_check/closed_words.rs
**Purpose:** The closed word list and the verbs, nouns and markers the reply checker tests a line against.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "STOP_WORDS" -e "fn words" -- 'voice_rs/src/*.rs'` hits voice_rs/src/seal_gate/rule_match.rs (words splits a sentence for rule matching) which has no allowed vocabulary; this file holds the allowed vocabulary only.
**Failure paths:** A word missing from the list rejects the line, which is the safe side; extra_words in the policy file widen it.
**Criterion:** AC-034: a reply may name what the user said or what leko sees and never describe an outside app
**Split justification:** word data is long and changes on its own, apart from the checking steps in the checker file.

### voice_rs/src/playbook/teacher_check/teacher_reply_check.rs
**Purpose:** Accepts a reply line only when it has at most two sentences, no URL, no markdown, only the five live values, no claim that Maeve changed something, no outside app description, and only allowed words and numbers.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "placeholders(" -- 'voice_rs/src/*.rs'` hits voice_rs/src/dialog/spec/fill.rs:36 (the definition, which this file calls) and voice_rs/src/dialog/spec/merge.rs lines 45, 55 and 118, which only compare the placeholder sets of a live copy against the default; none checks the names against an allowed list, sentence count, URLs, markdown or claims, so this file adds those checks on top of the same function.
**Failure paths:** Each failing check returns a named reason, and the playbook loader drops that line and keeps the others.
**Criterion:** AC-034
**Split justification:** the checking steps are one job; the word data lives in closed_words.rs.

### voice_rs/tests/capability_lock/main.rs
**Purpose:** Recomputes the ten policy hashes from the code and fails naming the part with its new hash, checks the dialogue hash covers structure only, and checks the spec lock keeps the layout caps, the lock file and the protected files.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "teacher_policy" -- 'voice_rs/tests/*.rs'` returns no hits: no voice test reads the policy file, and core/tests/capability_lock.rs only checks the seven core hashes.
**Failure paths:** A changed part, a reworded line that moves the dialogue hash, or a changed protected file fails the named test.
**Criterion:** AC-023, AC-024, AC-037
**Split justification:** one test target for the lock, with the three lock checks in one file under the cap.

### voice_rs/tests/teacher_reply_check/main.rs
**Purpose:** Checks the teacher reply checker accepts a line that names what the user said or what Leko sees and refuses one that describes an outside app, claims a change, runs long, holds a URL, markdown or an unknown value.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "check_line" -- 'voice_rs/tests/*.rs'` returns no hits: nothing tests the reply checker yet.
**Failure paths:** Each refused line must give its named reason; a wrongly accepted line fails the test.
**Criterion:** AC-034
**Split justification:** one test target for the checker, in one file under the cap.

### voice_rs/tests/playbook/main.rs
**Purpose:** The playbook file tests: a broken file is reported once and left alone, an older file loads and unknown entries are kept; it declares the other playbook test modules.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "learned_playbook" -- 'voice_rs/tests/*.rs'` returns no hits: no test reads a learned playbook yet.
**Failure paths:** A rewritten broken file, a dropped unreadable entry or a second report fails the named test.
**Criterion:** AC-026, AC-027
**Split justification:** the file tests share the folder with three other modules, so each stays under the cap.

### voice_rs/tests/playbook/book_setup.rs
**Purpose:** Builds a temporary support folder with a decision log path, writes a playbook file and runs one turn through the real turn path with a router that counts its calls.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn turn_with" -- 'voice_rs/tests/*.rs'` hits voice_rs/tests/reply_wording/turns.rs, which runs a turn with no decision log path; the playbook tests need a log path in a temp folder, so this file adds that and reuses the same router.
**Failure paths:** Every path is inside the temp folder, so a test cannot write to the real support folder.
**Criterion:** AC-026, AC-029, AC-036
**Split justification:** the setup is one job apart from the checks.

### voice_rs/tests/playbook/hits.rs
**Purpose:** Hit tests: the seed answers what time is it, a hit skips the router, a waiting question is not hijacked, live values are filled on the turn, and a bad template line is dropped.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "playbook::answer" -- 'voice_rs/tests/*.rs'` returns no hits: nothing tests the playbook step.
**Failure paths:** A near miss that matches, a router call on a hit or a served bad line fails the test.
**Criterion:** AC-028, AC-029, AC-030, AC-031
**Split justification:** hit checks are one job apart from the file and log checks.

### voice_rs/tests/playbook/routes_stale_log.rs
**Purpose:** Route, staleness, log and read counting tests: a learned route on a sealed rule is still refused, only live entries are served, every reply writes a log row, and an unchanged file is not re-read.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "turn_log" -- 'voice_rs/tests/*.rs'` returns no hits: nothing tests the decision log row.
**Failure paths:** A route that skips the seal, a stale entry served, a turn without a row or a re-read of an unchanged file fails the test.
**Criterion:** AC-032, AC-033, AC-035, AC-036
**Split justification:** these checks are one job apart from the hit and file checks.

### voice_rs/tests/playbook/book_setup.rs
**Purpose:** Builds a temporary support folder with a decision log path, writes a playbook file and runs one turn through the real turn path with a router that counts its calls.
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "fn turn_with" -- 'voice_rs/tests/*.rs'` hits voice_rs/tests/multi_turn/scripted_router.rs:94, a method of that folder's own scripted router that passes no decision log path, and voice_rs/tests/reply_wording/turns.rs:55, a function that runs a turn with no decision log path; the playbook tests need a log path in a temp folder, so this file adds that and reuses the keyword router of dialogue_spec/scripted_thread.rs.
**Failure paths:** Every path is inside the temp folder, so a test cannot write to the real support folder.
**Criterion:** AC-026, AC-029, AC-036
**Split justification:** the setup is one job apart from the checks.

### core/src/store/spec_lock/mod.rs
**Purpose:** The same spec lock file as core/src/spec_lock/mod.rs, moved under store because core/src may hold only 8 entries (core/tests/native_shape.rs counts 9 with the spec_lock folder).
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod store" -- 'core/src/lib.rs'` hits core/src/lib.rs, which only declares modules; no store file holds a capability list, a gate table or policy hashes.
**Failure paths:** A new variant, a changed gate row or a changed policy file fails the capability_lock tests and names the part.
**Criterion:** AC-021, AC-022, AC-023
**Split justification:** one job per file as before the move: variant names, gate table, policy hashes, module root.

### core/src/store/spec_lock/kinds.rs
**Purpose:** The same spec lock file as core/src/spec_lock/kinds.rs, moved under store because core/src may hold only 8 entries (core/tests/native_shape.rs counts 9 with the spec_lock folder).
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod store" -- 'core/src/lib.rs'` hits core/src/lib.rs, which only declares modules; no store file holds a capability list, a gate table or policy hashes.
**Failure paths:** A new variant, a changed gate row or a changed policy file fails the capability_lock tests and names the part.
**Criterion:** AC-021, AC-022, AC-023
**Split justification:** one job per file as before the move: variant names, gate table, policy hashes, module root.

### core/src/store/spec_lock/gate_table.rs
**Purpose:** The same spec lock file as core/src/spec_lock/gate_table.rs, moved under store because core/src may hold only 8 entries (core/tests/native_shape.rs counts 9 with the spec_lock folder).
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod store" -- 'core/src/lib.rs'` hits core/src/lib.rs, which only declares modules; no store file holds a capability list, a gate table or policy hashes.
**Failure paths:** A new variant, a changed gate row or a changed policy file fails the capability_lock tests and names the part.
**Criterion:** AC-021, AC-022, AC-023
**Split justification:** one job per file as before the move: variant names, gate table, policy hashes, module root.

### voice_rs/src/teacher/mod.rs
**Purpose:** Module list and the few calls the turn path uses: turn guard, warm up, reply turn id.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n -e "teacher_queue" -e "cli_call" -e "flywheel_router" -- voice_rs ui core docs tools` finds nothing; `voice_rs/src/playbook/` holds only the offline playbook.
**Failure paths:** No support folder (empty decision log path) means the Teacher is off and nothing is read or written.
**Criterion:** AC-001, AC-009, AC-019
**Split justification:** module root only; each job below has its own file.

### voice_rs/src/teacher/cli_call.rs
**Purpose:** The only file that starts a child process: empty temp folder, short environment, stdin, timeout, cancel, process group kill.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "Command::new" -- voice_rs/src` shows other callers in unrelated modules; none run a model CLI.
**Failure paths:** Spawn failure, timeout, cancel, non-zero exit and oversized output each give a named outcome; the temp folder and the process group are removed in every case.
**Criterion:** AC-005, AC-006, AC-008, AC-009, AC-027
**Split justification:** one job, the child process; AC-027 pins it as the only spawner.

### voice_rs/src/teacher/policy.rs
**Purpose:** Reads the teacher and backend tables of `docs/spec/teacher_policy.toml` into plain data and refuses refused flags.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "teacher_policy" -- core voice_rs` shows only `spec_lock` reading hashes; it ignores other keys.
**Failure paths:** An unknown key type, a refused flag or a broken table gives an error string and the Teacher stays off.
**Criterion:** AC-004, AC-005, AC-006, AC-029
**Split justification:** one job, the shipped policy as data.

### voice_rs/src/teacher/settings.rs
**Purpose:** Merges `teacher.toml` over the policy, validates backend, effort and flags, caches by file stamp, reports a broken file once.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "teacher.toml" -- voice_rs core` finds nothing.
**Failure paths:** Broken or empty file, wrong key type, unknown backend, unlisted effort or a refused flag turn the Teacher off with one log line; the file is never written.
**Criterion:** AC-002, AC-004, AC-007, AC-029
**Split justification:** one job, the effective settings.

### voice_rs/src/teacher/cli_finder.rs
**Purpose:** Finds the CLI binary (absolute command, policy folders, PATH), cached per session; the debug-only fake override.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n -e is_executable -e search_dirs -- voice_rs/src` finds nothing.
**Failure paths:** A missing file, a folder or a non-executable file counts as not found.
**Criterion:** AC-001, AC-003, AC-027
**Split justification:** one job, locating the CLI binary, apart from the settings and the child process.

### voice_rs/src/teacher/reply_json.rs
**Purpose:** Takes the model text out of the CLI output by shape and accepts only the agreed JSON.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n -e parse_reply -e stream_result -- voice_rs/src` finds nothing.
**Failure paths:** Prose, a fenced block, an extra field, a wrong type or empty output gives a named reason and is never spoken.
**Criterion:** AC-013
**Split justification:** one job, turning raw output into one typed reply, apart from the child process.

### voice_rs/src/teacher/prompt.rs
**Purpose:** Builds the fixed prompt and the allowed-fields payload, and its hash.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "capability_list" -- voice_rs/src core/src` shows the spec lock only.
**Failure paths:** An unreadable rules file gives an empty rule summary; nothing outside the allowed fields is read.
**Criterion:** AC-011, AC-012
**Split justification:** one job, building the request bytes and their hash, apart from the call and the turn hook.

### voice_rs/src/teacher/turn_step.rs
**Purpose:** The step the turn calls after the router gives up: decides, calls, checks, speaks or hands a route to the dispatch, learns.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "playbook::answer" -- voice_rs/src` shows the only caller in `replies.rs`.
**Failure paths:** Every failure gives the local fallback and one queue row with the reason; a cancel returns an error and saves nothing.
**Criterion:** AC-009, AC-010, AC-013, AC-014, AC-015, AC-016, AC-017
**Split justification:** one job, the turn hook; calls and files are in their own modules.

### voice_rs/src/teacher/live_state/mod.rs
**Purpose:** Module list for the per support folder state.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "live_state" -- voice_rs` finds nothing.
**Failure paths:** None; declarations only, so nothing here can fail at runtime.
**Criterion:** AC-001
**Split justification:** module root for the state folder; each state job has its own file.

### voice_rs/src/teacher/live_state/session.rs
**Purpose:** One session per support folder: settings, cached CLI lookup, lookup count, turn flag, grader stop flag.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n -e OnceLock -e HashMap -- voice_rs/src/playbook/file_store.rs` shows the playbook file store uses the same pattern.
**Failure paths:** A poisoned lock is taken over; a restart drops the session and keeps the files.
**Criterion:** AC-001, AC-002, AC-022
**Split justification:** one job, the per support folder session state and its cache.

### voice_rs/src/teacher/live_state/health.rs
**Purpose:** Failure streak, 10 minute pause and logged out switch.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n -e paused_until -e logged_out -- voice_rs/src` finds nothing.
**Failure paths:** Output with a logged out phrase turns the Teacher off with one log line that holds no user words.
**Criterion:** AC-026
**Split justification:** one job, failure streaks, the pause and the logged out switch.

### voice_rs/src/teacher/live_state/counter_file.rs
**Purpose:** `teacher_counter.json`: the day's call counts, grader progress and ratings offset, saved by temp file and rename.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "teacher_counter" -- voice_rs` finds nothing.
**Failure paths:** A missing or broken counter reads as zero; a failed save logs one line.
**Criterion:** AC-024, AC-025
**Split justification:** one job, the small counter file that survives a restart.

### voice_rs/src/teacher/flywheel/mod.rs
**Purpose:** Module list for learning, ratings, queue and grader.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "flywheel" -- voice_rs/src` finds nothing.
**Failure paths:** None; declarations only, so nothing here can fail at runtime.
**Criterion:** AC-017
**Split justification:** module root for the flywheel folder; each flywheel job has its own file.

### voice_rs/src/teacher/flywheel/queue_file.rs
**Purpose:** Append one whole line to the queue and flywheel files; read lines, skipping and reporting a torn one once.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "fn append_decision_log" -- voice_rs/src` shows the decision log appender; it does not guard a torn last line.
**Failure paths:** A torn last line gets a leading newline on the next append; unreadable lines are skipped and counted.
**Criterion:** AC-024
**Split justification:** one job, appending and reading the jsonl files safely.

### voice_rs/src/teacher/flywheel/learn.rs
**Purpose:** Writes live, pending, rejected and abstain entries into `learned_playbook.toml` with hashes and spec version.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "file_store::save" -- voice_rs/src` shows the playbook saves only stale marks.
**Failure paths:** A broken book file is left as it is and nothing is written; a refused pattern writes nothing.
**Criterion:** AC-016, AC-017, AC-020
**Split justification:** one job, writing learned entries into the playbook file.

### voice_rs/src/teacher/flywheel/pattern_check.rs
**Purpose:** Refuses a learned pattern that is too short or equals a canned phrase or an option phrase.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "fn canned" -- voice_rs/src` shows the canned phrase source; `pick_option` shows option phrases.
**Failure paths:** A refused pattern gives a named reason and no entry.
**Criterion:** AC-018
**Split justification:** one job, the gate a learned pattern must pass.

### voice_rs/src/teacher/flywheel/ratings_sync.rs
**Purpose:** Reads new thumbs rows at the start of a turn, rejects served entries and queues regrade or grader rows.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "reply_ratings" -- voice_rs/src` finds nothing; only the pill writes the file.
**Failure paths:** A torn or old row is skipped; a missing file does nothing; the offset is saved after each pass.
**Criterion:** AC-020, AC-021
**Split justification:** one job, turning thumbs down rows into queue rows and rejections.

### voice_rs/src/teacher/flywheel/grader.rs
**Purpose:** Drains the queue one item at a time between turns with the grader model and writes results through the same checks.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "grade_timeout" -- voice_rs core docs` finds nothing.
**Failure paths:** A turn in progress stops it; a failed call leaves the item for later; the daily cap stops it.
**Criterion:** AC-022, AC-023
**Split justification:** one job, grading queued items between turns.

### voice_rs/src/teacher/flywheel/flywheel_rows.rs
**Purpose:** Builds the version stamped rows for `flywheel_router.jsonl` and `flywheel_talking.jsonl`.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `git grep -n "flywheel_talking" -- voice_rs` finds nothing.
**Failure paths:** A failed append logs one line and the graded entry stays.
**Criterion:** AC-023
**Split justification:** one job, the shape of one stamped flywheel row.

### voice_rs/tests/live_teacher/main.rs
**Purpose:** Test target root for the live Teacher criteria.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `ls voice_rs/tests` shows no live_teacher folder.
**Failure paths:** Each test fails with the case it covers.
**Criterion:** AC-001
**Split justification:** module list only.

### voice_rs/tests/live_teacher/harness.rs
**Purpose:** Temp support folder, fake CLI script writer, scripted router and turn runner for the tests.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `voice_rs/tests/playbook/book_setup.rs` holds a similar setup without a Teacher.
**Failure paths:** Never touches the real support folder or a real CLI.
**Criterion:** AC-001
**Split justification:** shared test setup, one job.

### voice_rs/tests/live_teacher/finder_tests.rs
**Purpose:** Lookup, on and off switch, folder order and broken file tests.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** no earlier test names these.
**Failure paths:** Asserts the process count, lookup count and file bytes.
**Criterion:** AC-001, AC-002, AC-003, AC-007
**Split justification:** one topic, finding the CLI.

### voice_rs/tests/live_teacher/policy_tests.rs
**Purpose:** Backend data, stdin only, sandbox flags and effort tests.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** no earlier test names these.
**Failure paths:** Asserts recorded argv, stdin, cwd and environment of the fake CLI.
**Criterion:** AC-004, AC-005, AC-006, AC-029
**Split justification:** one topic, what the child is given.

### voice_rs/tests/live_teacher/timeout_tests.rs
**Purpose:** Timeout, cancel, cap and failure streak tests.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `voice_rs/tests/turn_watchdog` covers turn timing without a Teacher.
**Failure paths:** Asserts child and helper pids are gone and queue rows exist.
**Criterion:** AC-008, AC-009, AC-025, AC-026
**Split justification:** one topic, call lifecycle.

### voice_rs/tests/live_teacher/ask_tests.rs
**Purpose:** When the Teacher is asked, the payload, the prompt hash, output shapes and the reply check.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `voice_rs/tests/teacher_reply_check` tests the checker alone.
**Failure paths:** Asserts nothing raw is spoken and queue reasons.
**Criterion:** AC-010, AC-011, AC-012, AC-013, AC-014
**Split justification:** one topic, request and reply.

### voice_rs/tests/live_teacher/route_tests.rs
**Purpose:** Confident, sealed and unsure route tests through the real turn.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `voice_rs/tests/playbook/routes_stale_log.rs` covers playbook routes.
**Failure paths:** Asserts rules bytes, entry status and spoken words.
**Criterion:** AC-015, AC-016
**Split justification:** one topic, routes.

### voice_rs/tests/live_teacher/source_scan.rs
**Purpose:** Scans `voice_rs/src/teacher` for spawn sites, the debug-only override, forbidden words and crates.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** no earlier source scan covers this folder.
**Failure paths:** Names the file and line of each violation.
**Criterion:** AC-027, AC-004
**Split justification:** one topic, source rules.

### voice_rs/tests/flywheel/main.rs
**Purpose:** Test target root for the flywheel criteria.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `ls voice_rs/tests` shows no flywheel folder.
**Failure paths:** Each test fails with the case it covers.
**Criterion:** AC-017
**Split justification:** module list only.

### voice_rs/tests/flywheel/learn_tests.rs
**Purpose:** Good reply goes live and a swallowing pattern is refused.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** no earlier test names these.
**Failure paths:** Asserts CLI call counts and entry fields.
**Criterion:** AC-017, AC-018
**Split justification:** one topic, learning.

### voice_rs/tests/flywheel/rating_tests.rs
**Purpose:** Thumbs down on a served entry and on a local reply.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `ui/src/native/thread/reply_thumbs/reply_ratings.rs` writes the rows.
**Failure paths:** Asserts entry status, queue rows and that clearing restores nothing.
**Criterion:** AC-020, AC-021
**Split justification:** one topic, ratings.

### voice_rs/tests/flywheel/grader_tests.rs
**Purpose:** Grader promote, replace, override, turn gating and flywheel rows.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** no earlier test names these.
**Failure paths:** Asserts fake CLI calls, entry status and row fields.
**Criterion:** AC-022, AC-023
**Split justification:** one topic, grader.

### voice_rs/tests/flywheel/file_tests.rs
**Purpose:** Torn last line handling in the queue.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** no earlier test names these.
**Failure paths:** Asserts the earlier bytes are unchanged and rows after the tear are used.
**Criterion:** AC-024
**Split justification:** one topic, jsonl files.

### voice_rs/tests/flywheel/layout_tests.rs
**Purpose:** Line caps, structure check and protected files unchanged.
**Feature:** live-teacher-and-flywheel
**Existing code checked:** `tools/contract-runtime/check_structure.py` holds the structure rules.
**Failure paths:** Names each file over the cap and each changed protected path.
**Criterion:** AC-028
**Split justification:** one topic, layout.

### core/src/store/spec_lock/policy.rs
**Purpose:** The same spec lock file as core/src/spec_lock/policy.rs, moved under store because core/src may hold only 8 entries (core/tests/native_shape.rs counts 9 with the spec_lock folder).
**Feature:** teacher-spec-lock-and-playbook
**Existing code checked:** `git grep -n -e "pub mod store" -- 'core/src/lib.rs'` hits core/src/lib.rs, which only declares modules; no store file holds a capability list, a gate table or policy hashes.
**Failure paths:** A new variant, a changed gate row or a changed policy file fails the capability_lock tests and names the part.
**Criterion:** AC-021, AC-022, AC-023
**Split justification:** one job per file as before the move: variant names, gate table, policy hashes, module root.

### voice_rs/src/conversation/footer/target_kind.rs
**Purpose:** Opens the target question for a create sentence that names no target, jumps to the named kind's question, and answers "what targets can I pick".
**Feature:** live-footer-and-questions
**Existing code checked:** `grep -rn -e new_block voice_rs/src` showed `turn_steps.rs` `new_block` only asks when the word "block" is said; `voice_rs/src/seal_gate/mod.rs` `create` speaks the question without opening it.
**Failure paths:** A sentence that names a target, a length or the word block is left to the old paths; no match returns None and changes nothing.
**Criterion:** AC-001, AC-002, AC-003, AC-005 of this contract
**Split justification:** one topic, the target question; turn_steps.rs is at 307 of 350 lines.

### voice_rs/src/conversation/footer/stale_pick.rs
**Purpose:** A footer pick for a node that is not open is replayed or answered with the timed out reply, never dropped.
**Feature:** live-footer-and-questions
**Existing code checked:** `grep -rn -e Ignored voice_rs/src` showed `run_line` returns None for a stale node and `start` ends the turn as Ignored; `text_turn.rs` does the same.
**Failure paths:** An unknown node or option id falls to the timed out reply and the empty footer; each path writes one decision row.
**Criterion:** AC-009 of this contract
**Split justification:** one topic, late picks; turn.rs is the in-time path.

### voice_rs/tests/setup_dialogue/open_questions.rs
**Purpose:** Evidence tests for the target question: opening, naming the kind, natural answers, what-targets and the 15 minute life.
**Feature:** live-footer-and-questions
**Existing code checked:** `grep -rn -e ScriptedClock voice_rs/tests/setup_dialogue` showed frame.rs covers the 50 second timer and the block path only.
**Failure paths:** Each test names the sentence that failed.
**Criterion:** AC-001, AC-002, AC-003, AC-004, AC-005, AC-007 of this contract
**Split justification:** one topic, open questions.

### voice_rs/tests/playbook/open_question_first.rs
**Purpose:** An open question is answered before any learned entry.
**Feature:** live-footer-and-questions
**Existing code checked:** `grep -rn -e fn voice_rs/tests/playbook/book_setup.rs` showed book_setup.rs and hits.rs build the test playbook.
**Failure paths:** Asserts the pick and that no playbook id is logged.
**Criterion:** AC-006 of this contract
**Split justification:** one topic, order of steps.

### voice_rs/tests/pill_footer_bridge/stale_picks.rs
**Purpose:** A late footer pick is replayed or answered, with one decision row.
**Feature:** live-footer-and-questions
**Existing code checked:** `grep -rn -e run_line voice_rs/tests/pill_footer_bridge` showed main.rs asserts a stale click returns None from `run_line`, which stays true.
**Failure paths:** Asserts reply, open node, footer and decision log rows.
**Criterion:** AC-009 of this contract
**Split justification:** one topic, late picks.

### voice_rs/tests/multi_turn/presence_reply.rs
**Purpose:** A before_route reply is spoken once and returned as speech.
**Feature:** live-footer-and-questions
**Existing code checked:** `grep -rn -e mod voice_rs/tests/multi_turn/main.rs` showed the scripted thread rig.
**Failure paths:** Asserts spoken count and returned speech.
**Criterion:** AC-015 of this contract
**Split justification:** one topic, presence reply.

### ui/src/native/footer/app_discovery/chevron_row.rs
**Purpose:** The chevron row in the real composer layout: the previous cell, the counted chip and the next cell, and the rule for when it shows.
**Feature:** footer-questions-and-app-discovery
**Existing code checked:** `grep -rn -e chevron_row ui/src` showed `select_layout`, `chevron_row` and `Cell::Prev` exist only unwired; `footer_click` uses `composer_layout_for`.
**Failure paths:** An option never goes missing: too many or too wide chips switch to the chevron row; wrap-around at both ends.
**Criterion:** AC-010, AC-011, AC-012 of this contract
**Split justification:** one topic, chevron row; layout.rs is at 328 of 350 lines.

### tests/ui/native/cards/pill-native-footer-chevrons.test.mjs
**Purpose:** On screen test of the terms menu chevrons.
**Feature:** live-footer-and-questions
**Existing code checked:** `grep -rn -e footer tests/ui/native/cards` showed pill-native-footer.test.mjs drives the footer window.
**Failure paths:** Fails with the chip text read from the screen.
**Criterion:** AC-014 of this contract
**Split justification:** one topic, chevrons on screen.

### voice_rs/tests/app_catalog/background_filter.rs
**Purpose:** Test that agent and background-only bundles and helper or system service paths never enter the app catalog.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e is_background -e path_allowed voice_rs/src` showed the new filter in `app_catalog/bundle_names.rs`, used by `scan.rs` and `running_apps.rs`; no test covers it.
**Failure paths:** A LSUIElement or LSBackgroundOnly bundle, a helper inside another app, a Frameworks bundle or a CoreServices path is listed as an app.
**Criterion:** AC-001, AC-002 of this contract
**Split justification:** test file for AC-001 and AC-002; `tests/app_catalog/main.rs` is near the line limit.

### voice_rs/tests/app_catalog/save_race.rs
**Purpose:** Test that eight overlapping cache saves all land with no error and no temp file left.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e scan_cache::save voice_rs/src voice_rs/tests` showed `save` in `app_catalog/scan_cache.rs` and `mod.rs`, with no race test.
**Failure paths:** Two saves share a temp name, so one fails or leaves a `.tmp` file behind.
**Criterion:** AC-003 of this contract
**Split justification:** test file for AC-003.

### voice_rs/src/teacher/flywheel/rating_notes.rs
**Purpose:** Carry a thumbs down note, the earlier turns and the open question from a rating row into the queue row and the grader request.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e note -e earlier -e waiting_question voice_rs/src/teacher` showed `ratings_sync.rs` skips a seen turn and no queue row holds a note; `prompt.rs` `Payload` has `waiting_question_id` only for live turns.
**Failure paths:** A note row for a seen turn is lost; an older row with no `earlier` field must still queue with empty context; a queue row already graded gets a new `rated_note` row.
**Criterion:** AC-004, AC-005 of this contract
**Split justification:** `ratings_sync.rs` and `grader.rs` stay small; one job, note and context handling.

### voice_rs/tests/flywheel/rating_notes.rs
**Purpose:** Test that a note row reaches the queue and the grader prompt holds the note, earlier turns and open question.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e rated_down voice_rs/tests` showed `flywheel/rating_tests.rs` covers plain rows only.
**Failure paths:** A note row for a seen turn is dropped; the prompt lacks the context.
**Criterion:** AC-004, AC-005 of this contract
**Split justification:** test file for AC-004 and AC-005.

### voice_rs/tests/playbook/turn_ids.rs
**Purpose:** Test that turn ids continue across a restart and each decision row holds the reply and open question.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e last_turn_id -e turn_count voice_rs/src` showed `playbook/turn_log.rs` seeds from the last log row only.
**Failure paths:** A restart repeats turn ids; a half-written last log line; both files missing.
**Criterion:** AC-009, AC-010 of this contract
**Split justification:** test file for AC-009 and AC-010.

### voice_rs/tests/term_help/clean_definitions.rs
**Purpose:** Test that every term answer is the plain definition with no rule example.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e example voice_rs/src/dialog/term_help` showed `explain.rs` appends `example()` from the user's rules.
**Failure paths:** A term answer says "Your" or names a rule or target.
**Criterion:** AC-011 of this contract
**Split justification:** test file for AC-011.

### voice_rs/tests/term_help/unknown_word.rs
**Purpose:** Test that "What is X?" for an app gives its local status and an unknown word never gets the terms menu.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e ask_term -e explain_term voice_rs/src` showed `label_reply("explain_term")` opens the menu when no term is found.
**Failure paths:** An unknown word opens the terms menu; an app with a rule is not reported.
**Criterion:** AC-015 of this contract
**Split justification:** test file for AC-015.

### voice_rs/tests/setup_dialogue/rule_names.rs
**Purpose:** Test that a new rule is named by its target and the rule list strips old names.
**Feature:** flywheel-catalog-and-wording
**Existing code checked:** `grep -rn -e "Block {" -e list_item voice_rs/src` showed `seal_gate/mod.rs` names a rule "Block {site}" and `setup_answers.rs` prints `status.list_item`.
**Failure paths:** A rule named "Block X" or "the X app"; two rules with the same clean name read the same.
**Criterion:** AC-012, AC-013 of this contract
**Split justification:** test file for AC-012 and AC-013.

### core/src/store/rules_migration.rs
**Purpose:** Normalize stored rule ids and write a one-time backup before any rules.json rewrite.
**Feature:** v1-core-penalty-and-migration
**Existing code checked:** `rg -n -e free_id -e CURRENT_VERSION core/src cli/src` shows id generation in apply_rule.rs and the version check in core/src/store/version.rs, so a migration module is needed.
**Failure paths:** A missing rules.json produces an empty store; a corrupt one is reported and left on disk; a second startup does not back up again.
**Split justification:** File migration (backup, id renumbering, persisted counter) is a separate responsibility from pure name text cleanup in rule_name_cleanup.rs.
**Criterion:** AC-004: On first startup, an existing rules.json is copied to rules.pre-v1-migration.json before any rewrite, then stored ids become rule-001, rule-002, ... with a persisted monotonic next_rule_number so a deleted number is never reused.

### core/src/store/rule_name_cleanup.rs
**Purpose:** Strip legacy Block prefixes and the app wrapper from stored rule names and disambiguate duplicates.
**Feature:** v1-core-penalty-and-migration
**Existing code checked:** `rg -n -e 'Block ' -e 'name_sites' voice_rs/dialogue/maeve.toml` shows the old Block wording retained only in comments and the current name templates, so a cleanup helper is needed.
**Failure paths:** An empty name is skipped, a name without a legacy wrapper is unchanged, and two cleaned equal names get a numeric suffix.
**Criterion:** AC-005: Migration strips a leading "Block " prefix and a "the … app" wrapper from stored names ("Block YouTube" -> "YouTube", "Block the Vivaldi app" -> "Vivaldi") and disambiguates collisions with a numeric suffix ("Anki 2").

### cli/src/services/penalty_minimize/mod.rs
**Purpose:** Group the Force Minimize penalty enforcement modules so services stays within the file cap.
**Feature:** v1-core-penalty-and-migration
**Existing code checked:** `rg -n -e terminate_apps -e penalty cli/src/services/enforcement_loop.rs` shows a hardcoded terminate path that never reads rule.penalty, so a minimize module is needed.
**Failure paths:** A missing AX API is reported, an already hidden app is a no-op, and a failed hide leaves the app blocked rather than terminating it.
**Split justification:** This module only groups the penalty_minimize files so services stays under the folder file cap.
**Criterion:** AC-003: With Force Minimize Penalty, the enforcer never calls terminate or force-quit; it minimizes or hides every window of the blocked app (kAXMinimizedAttribute / NSRunningApplication.hide()) and re-hides it whenever it is focused or unminimized, until the pass or schedule ends the block.

### cli/src/services/penalty_minimize/action.rs
**Purpose:** Choose the enforcement action from the rule penalty and guarantee Force Minimize never terminates a process.
**Feature:** v1-core-penalty-and-migration
**Existing code checked:** `rg -n -e ForceClosePenalty -e terminate_app core/src cli/src` shows the single penalty variant and the terminate calls, so a penalty dispatch is needed.
**Failure paths:** An unknown penalty falls back to close, a whole device rule has no penalty, and a minimize action never calls terminate.
**Split justification:** Penalty dispatch is pure headless policy and must stay testable apart from the unsafe macOS calls in platform.rs.
**Criterion:** AC-003: With Force Minimize Penalty, the enforcer never calls terminate or force-quit; it minimizes or hides every window of the blocked app and re-hides on refocus until the pass or schedule ends the block.

### cli/src/services/penalty_minimize/platform.rs
**Purpose:** Hide or minimize every window of a blocked app through macOS APIs without killing the process.
**Feature:** v1-core-penalty-and-migration
**Existing code checked:** `rg -n -e NSRunningApplication -e kAXMinimizedAttribute cli/src platform` shows NSRunningApplication used only for app identity and no minimized attribute, so a platform helper is needed.
**Failure paths:** A missing window list hides nothing and keeps the rule active; a denied permission is reported; a hidden app stays hidden on refocus.
**Split justification:** The macOS FFI calls (AX minimized attribute, NSRunningApplication hide) are a separate unsafe-code responsibility from the headless penalty dispatch in action.rs.
**Criterion:** AC-003: With Force Minimize Penalty, the enforcer never calls terminate or force-quit; it minimizes or hides every window of the blocked app and re-hides on refocus.

### cli/tests/v1_rule_ids.rs
**Purpose:** Test that a rule made through the command line gets rule-NNN and a deleted number is never reused.
**Feature:** v1-core-penalty-and-migration
**Existing code checked:** `rg -n -e allocate_rule_id -e free_id cli/src voice_rs/src` shows every creation path now calls the saved counter, so one end-to-end test through `leko_cli::run` is needed.
**Failure paths:** Delete the newest rule then add one; the new rule must not take the deleted number.
**Split justification:** Entry-point test for AC-004, separate from the core migration tests in core/tests/v1_rules_migration.rs.
**Criterion:** AC-004: persisted monotonic next_rule_number so a deleted number is never reused.

### core/src/domain/dialogue_lookup.rs
**Purpose:** Resolve Pomodoro and browser-guard sentences by key from voice_rs/dialogue/maeve.toml so core holds no English literals.
**Feature:** v1-core-penalty-and-migration
**Existing code checked:** `rg -n -e guard_speech -e pomodoro_started_text core voice_rs cli` shows the literals in guard_speech.rs and schedule_eval.rs and the matching keys already present in maeve.toml, so a key lookup is needed.
**Failure paths:** An unknown key returns an empty line and logs once; a voice-side resolver can replace the compiled default so live dialogue edits apply.
**Split justification:** Dialogue key lookup is a separate responsibility from schedule evaluation and browser guard rules, and both callers need it.
**Criterion:** AC-006: No user-facing English sentence remains hardcoded in guard_speech.rs or schedule_eval.rs; all roughly fourteen Pomodoro and browser-guard strings resolve from voice_rs/dialogue/maeve.toml.

### voice_rs/src/dialog/rule_form/guided_finish.rs
**Purpose:** After the schedule is chosen in the guided flow, ask the Penalty question for App rules and the Rule Name question, then save with the chosen penalty and name.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n -e apply_rule::apply -e ask_schedule voice_rs/src` shows schedule_answer.rs applies the draft straight away and apply_rule names it from its target, so a step between schedule and save is needed.
**Failure paths:** An empty typed name falls back to the suggested name; a draft with no target goes back to the site question; an unreadable penalty answer asks again once.
**Split justification:** The penalty and name steps are a separate responsibility from reading schedule answers, and schedule_answer.rs and target_answer.rs both end in them.
**Criterion:** AC-002: The guided flow offers Penalty for App rules, Seal and Pass, and an explicit Rule Name step before final save with the suggested name, the Rule NNN default or a typed name; no rule is silently named in guided setup.

### voice_rs/src/dialog/rule_form/shortcut.rs
**Purpose:** Read the extra words of a one-turn command: "call it NAME", "Minimize ..." and routine hours such as "weekdays 9 to 5".
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n -e call_it -e minimize voice_rs/src` finds nothing, and read_span in slots does not read routine days and hours, so the one-turn shortcut cannot carry a name, a penalty or a routine yet.
**Failure paths:** "call it" with no name after it gives no name so the Rule NNN default is used; a sentence with no routine hours reads as none.
**Split justification:** Sentence reading for the shortcut is separate from saving the rule and from building the form payload.
**Criterion:** AC-003: A one-turn spoken shortcut such as "Block YouTube for 1 hour" or "Minimize Discord weekdays 9 to 5, call it Work Focus" still completes in one turn, shows the populated Rule Form, and lets any field be tweaked or renamed afterwards.

### voice_rs/src/dialog/rule_form/payload.rs
**Purpose:** Build the structured rule_form and rules_table payloads for reply_card, and hold the payload of the last reply the way the footer is held.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n -e event_reply_card -e set_footer voice_rs/src` shows reply_card carries text and footer only, and the footer is a global set in Conversation::complete, so the payload follows the same path.
**Failure paths:** A missing rule gives no payload; an empty rules file gives an empty table; the global is cleared when a reply has no payload.
**Split justification:** Payload building is data shaping for the pill, separate from the dialogue turns that decide when to show it.
**Criterion:** AC-006: reply_card carries a structured rule_form payload during guided create/edit and a rules_table payload on "What rules do I have?".

### voice_rs/src/dialog/rule_edit/read_edit.rs
**Purpose:** Read one spoken edit sentence into what it changes: rename, on or off, penalty, length, routine, Pomodoro, usage limit, sites, apps, device action.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n -e timed_block -e only_timed voice_rs/src` shows applied_edit.rs reads only the length and sites of a timed site block, so a reader for every rule type is needed.
**Failure paths:** A sentence that names no change reads as nothing; an unreadable number reads as nothing instead of a guess.
**Split justification:** Reading words is separate from building the edited rule and from the gate call.
**Criterion:** AC-004: applied_edit edits every rule type, Apps, Websites, Routines, Pomodoros, Usage Limits, Whole Device and Penalties, and renames rules, by direct spoken command or interactive edit mode.

### voice_rs/src/dialog/rule_edit/build_edit.rs
**Purpose:** Apply a read edit to a copy of a rule and work out its direction for the edit gate.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n -e direction_of -e proposal voice_rs/src/dialog` shows applied_edit.rs builds only a timed site proposal and add_pass.rs uses core direction_of, so one builder over all rule types is needed.
**Failure paths:** An edit the rule type cannot take (a penalty on a Whole Device rule) builds nothing; a rename of a sealed rule is a weakening so the seal decides.
**Split justification:** Rule building is pure data work, separate from reading words and from the save.
**Criterion:** AC-005: Every edit, including a rename, passes through core::allow_edit; a weakening edit on a sealed rule must not land immediately.

### voice_rs/src/dialog/rule_edit/edit_turn.rs
**Purpose:** Find the rule a sentence or row action is about and run the edit through the one edit gate call in applied_edit.rs.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n -e applied_edit::run -e follow_up voice_rs/src` shows follow_up edits only the last timed site block, so a turn step that picks any rule by name or by edit mode is needed.
**Failure paths:** A sentence that names two rules edits none and asks which; a rule that is gone says so; a sealed rule gets the seal reply.
**Split justification:** Picking the rule and the turn replies are separate from reading and building the edit.
**Criterion:** AC-004: applied_edit edits every rule type and renames rules, by direct spoken command or interactive edit mode; the "I can only change timed site blocks" line is gone.

### voice_rs/src/conversation/rule_footer/rule_action.rs
**Purpose:** Apply the pill's jump_field and table row actions (edit, rename, toggle, delete) to the rule they name.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n -e footer_pick -e FooterLine voice_rs/src` shows footer picks only answer the open question, so a pick for rule_form or rules_table needs its own handler.
**Failure paths:** A malformed line, an unknown field and an unknown rule id are ignored; an action on one row never touches another rule.
**Split justification:** Row and field actions are not answers to the open question, so they stay out of turn.rs and stale_pick.rs.
**Criterion:** AC-006: pill-side jump_field and table row actions edit, rename, toggle and delete are parsed and applied cleanly; a missing or malformed payload is ignored.

### voice_rs/tests/v1_guided_editing/main.rs
**Purpose:** Root of the v1-guided-rule-editing evidence tests and their thread harness.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n "struct Thread" voice_rs/tests` shows the harness in setup_dialogue/main.rs, which is copied here.
**Failure paths:** Each thread uses its own temporary rules folder.
**Split justification:** One test folder for the contract, with one file per area.
**Criterion:** AC-001: The guided flow reaches every Target and Schedule sub-option.

### voice_rs/tests/v1_guided_editing/guided_flow.rs
**Purpose:** Evidence for the guided flow: every sub-option, penalty, seal, pass, name step and the one-turn shortcut.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n "ask_time_kind" voice_rs/tests` shows ladder_guard checks the nodes but no test walks every path.
**Failure paths:** Each path asserts the saved rule, not only the reply.
**Split justification:** Guided flow evidence is one area of the three.
**Criterion:** AC-001: The guided flow reaches every Target and Schedule sub-option, One-Time, Always On, Routine, Pomodoro, Time Limit and Session Limit across Daily, Weekly and Monthly.

### voice_rs/tests/v1_guided_editing/universal_edit.rs
**Purpose:** Evidence for editing every rule type, renaming, and the edit gate.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n "only_timed" voice_rs/tests` shows only the old sentence list mentions the limit.
**Failure paths:** A sealed rule is edited and the saved file must not change.
**Split justification:** Edit evidence is one area of the three.
**Criterion:** AC-004: applied_edit edits every rule type and renames rules; AC-005: every edit passes through core::allow_edit.

### voice_rs/tests/v1_guided_editing/rule_payloads.rs
**Purpose:** Evidence for the rule_form and rules_table payloads, the pill actions and the rules question.
**Feature:** v1-guided-rule-editing
**Existing code checked:** `rg -n "reply_card" voice_rs/tests ui/tests` shows no test of a structured payload.
**Failure paths:** Malformed lines and unknown fields change nothing; a row action must leave the other rules unchanged.
**Split justification:** Payload evidence is one area of the three.
**Criterion:** AC-006: reply_card carries rule_form and rules_table payloads and pill actions are applied cleanly; AC-007: the rules question gives one sentence and a table.

### ui/src/native/inline_rules/mod.rs
**Purpose:** Pure state of the inline Rule Form and Rules Table: parse the reply_card payload, the field and row hit type, the footer chips of a clicked row and the action lines.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n -e rule_form -e rules_table ui/src/native` shows no native handling; `ui/src/card.rs` only parses them for the old card state.
**Failure paths:** A payload with no fields or rows clears the view; unknown actions are dropped; a missing key reads as empty text.
**Split justification:** State and parsing stay apart from geometry, colors and layers, so each file has one job.
**Criterion:** AC-001: A rule_form reply renders under the reply bubble and a payload with no fields clears it; AC-006: a clicked row loads only the allowed chips.

### ui/src/native/inline_rules/form_layout.rs
**Purpose:** Pure geometry of the Rule Form grid: 540 wide, 12/14 padding, 2 columns by 3 rows, 14 and 10 gaps, 11 pt label over a 30 tall box.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n -e CONTENT_W -e PAD_LEFT ui/src/native/thread` shows the width constants only; no grid math exists.
**Failure paths:** A form with fewer than six fields (Whole Device has no penalty) fills the grid in order and leaves the last cell empty.
**Split justification:** Geometry is headless and unit tested; layers are macOS only.
**Criterion:** AC-002: The form is a 2-column by 3-row grid with 14 px column gap and 10 px row gap; AC-003: each field has a label above a 30 px box.

### ui/src/native/inline_rules/table_layout.rs
**Purpose:** Pure geometry and cell text of the Rules Table: five columns, row rects, the `#001 YouTube` name, On/Off/Sealed state.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n "fn table" ui/src/native/thread/bubble_layers.rs` shows a generic table with measured widths and no row hit rects.
**Failure paths:** An empty rule list gives no rows; a rule id without digits keeps its id as the tag.
**Split justification:** Headless geometry apart from layers.
**Criterion:** AC-005: rules_table renders a 540 wide table with RULE, TARGET, SCHEDULE, MODIFIER, STATE; AC-006: row rects for hover and click.

### ui/src/native/inline_rules/rule_colors.rs
**Purpose:** Pure colors of the inline views: recessed box fill, label and Pending inks, and the monochrome check.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n -e bot_bubble -e listen_border ui/src/native/palette.rs` shows the palette tokens reused here.
**Failure paths:** None; every color is a Gray so red, green and blue stay equal.
**Split justification:** Colors in one small tested file.
**Criterion:** AC-003: box fill #151515 dark and #FAFAFA light, Pending muted at 0.62; AC-007: R=G=B palette in both themes.

### ui/src/native/inline_rules/form_layers.rs
**Purpose:** Core Animation layers of the Rule Form and the layer store that keeps hit rects and hover borders.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n -e "fn shape" -e "fn text_layer" ui/src/native/pill_layers.rs` shows the helpers reused; no window shadow is added.
**Failure paths:** Long values truncate with an ellipsis; an empty form draws nothing and returns the same top.
**Split justification:** Drawing apart from the table drawing.
**Criterion:** AC-001: renders the 540 wide view; AC-003: label, recessed box, Pending and listen_border; AC-007: Core Animation layers only.

### ui/src/native/inline_rules/table_layers.rs
**Purpose:** Core Animation layers of the Rules Table: headers, cells, dividers and the selected row.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n "kCAAlignmentRight" ui/src/native` shows the right-aligned last column in the old table only.
**Failure paths:** Cells truncate with an ellipsis inside their column; many rows scroll with the card.
**Split justification:** Drawing apart from the form drawing.
**Criterion:** AC-005: 10.5 pt weight 0.4 uppercase headers, 11.5 pt cells, mono right-aligned STATE, 1 px p.border dividers; AC-006: row highlight.

### ui/src/native/inline_rules/card_hooks.rs
**Purpose:** The CardLayers methods for the inline views: hit test, hover tooltip and the probe report.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n -e hover_terms -e "fn hit" ui/src/native/card_layers.rs` shows the card hit test and term hover that these join.
**Failure paths:** A pointer outside the thread hides the note tooltip; a rebuild keeps no stale hover.
**Split justification:** card_layers.rs is near its cap, so the new methods live here as a child module.
**Criterion:** AC-004: hover shows the term_hints tooltip; AC-006: row hover shows rule detail; AC-007: pure rect hit tests.

### ui/src/native/inline_rules/app_hooks.rs
**Purpose:** The App methods for inline clicks: a field click emits a jump line, a row click selects it and loads the gated chips.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n -e thumb_click -e footer_pick ui/src/native` shows clicks routed in app.rs and chips from the footer state.
**Failure paths:** A click on a row with no allowed action loads no chips; a field click with no id emits nothing.
**Split justification:** app.rs is near its cap, so the new methods live here as a child module.
**Criterion:** AC-004: click emits a field-jump action; AC-006: click highlights the row and loads live chips.

### tests/ui/native/rule-form.test.mjs
**Purpose:** On-screen evidence of the Rule Form: no header, grid order, Pending and listen_border, hover tooltip and click jump.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n "withDebugPill" tests/ui/native` shows the harness pattern in tests/ui/native/cards.
**Failure paths:** Each test fails on a wrong rect, color or missing action line.
**Split justification:** One test file per contract evidence file.
**Criterion:** AC-001, AC-002, AC-003, AC-004: the form tests.

### tests/ui/native/rules-table.test.mjs
**Purpose:** On-screen evidence of the Rules Table: typography, columns, hover detail, row click and gated chips.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n "footer_pick" tests/ui/native` shows chips asserted through the footer report.
**Failure paths:** A denied action found as a chip fails the test.
**Split justification:** One test file per contract evidence file.
**Criterion:** AC-005, AC-006: the table tests.

### tests/ui/native/rules-layout.test.mjs
**Purpose:** Static evidence: monochrome layers, no shadows, three near-cap files untouched against c34c0c1, and the inline_rules folder caps.
**Feature:** rule-form-and-table
**Existing code checked:** `rg -n "c34c0c1" tests` shows no earlier test of these three files.
**Failure paths:** An added line in a protected file, a ninth code file or a line over 350 fails the test.
**Split justification:** One test file per contract evidence file.
**Criterion:** AC-007, AC-008: layout and untouched files.

### voice_rs/src/dialog/rule_form/review_step.rs
**Purpose:** The review stage after the name answer: Save Rule, Add Seal, Add Pass and Cancel chips.
**Feature:** rule-cards-voice-intake
**Existing code checked:** `rg -n "apply_rule::apply" voice_rs/src/dialog` shows guided_finish saves right after the name today.
**Failure paths:** Cancel must drop the draft with nothing saved, and a failed save keeps the draft open.
**Split justification:** The review stage answers four chips of its own node, separate from payload building.
**Criterion:** AC-001

### voice_rs/src/dialog/rule_form/draft_jump.rs
**Purpose:** Jump back to one setup step on an unsaved draft and keep every other answer.
**Feature:** rule-cards-voice-intake
**Existing code checked:** `rg -n "fn reply_for" voice_rs/src/conversation` shows jumps need a saved rule id today.
**Failure paths:** A jump with no rules file or no rule id must still work, and unknown fields are ignored.
**Split justification:** Draft jumps clear and re-ask one step, a job apart from building card payloads.
**Criterion:** AC-002

### voice_rs/src/dialog/rule_form/target_ids.rs
**Purpose:** Read the ids of a footer_targets line into the draft in one turn, apps or websites.
**Feature:** rule-cards-voice-intake
**Existing code checked:** `rg -n "pick_app" voice_rs/src/dialog/spec/dialogue_flow` shows one name per turn today.
**Failure paths:** An empty list, more than 50 ids, or a wrong node changes nothing and keeps the question open.
**Split justification:** Matching ids to catalog apps and typed names is its own parser, apart from payloads.
**Criterion:** AC-003

### voice_rs/src/dialog/rule_form/card_payloads.rs
**Purpose:** Build the draft rule_form, the target_picker, the delete_confirm and the outcome card payloads.
**Feature:** rule-cards-voice-intake
**Existing code checked:** `rg -n "pub fn rule_form" voice_rs/src/dialog/rule_form` shows the saved rule form builder only.
**Failure paths:** A missing catalog or page log yields an empty list, never a panic or a missing settle summary.
**Criterion:** AC-004

### voice_rs/src/dialog/rule_edit/staged_edits.rs
**Purpose:** Stage edit card picks and save them in one write with one undo step after the gate check.
**Feature:** rule-cards-voice-intake
**Existing code checked:** `rg -n "pub fn commit" voice_rs/src/dialog` shows applied_edit is the one gate call.
**Failure paths:** A seal that starts before Save Changes refuses, names the blocked field and writes nothing.
**Split justification:** Staging and saving edits meets the edit gate, a job apart from card payloads.
**Criterion:** AC-006

### voice_rs/src/dialog/rule_edit/undo_chips.rs
**Purpose:** Answer the Undo and Show Rules chips of an outcome reply and restore a deleted rule in place.
**Feature:** rule-cards-voice-intake
**Existing code checked:** `rg -n "pub fn undo" voice_rs/src/dialog/actions` shows the one slot undo that appends deleted rules.
**Failure paths:** Undo after a newer change undoes only the newest, and an empty slot says there is nothing to undo.
**Split justification:** Outcome chips are answered by their own dispatcher, apart from staging and saving.
**Criterion:** AC-007

### voice_rs/src/dialog/rule_edit/resume_chip.rs
**Purpose:** Offer Continue after a vocabulary question and reopen the same step or edit card.
**Feature:** rule-cards-voice-intake
**Existing code checked:** `rg -n "pub fn answer" voice_rs/src/dialog/term_help` shows the term answer leaves no footer today.
**Failure paths:** After the 50 second expiry Continue says it timed out and opens nothing.
**Split justification:** Resuming after a vocabulary question has its own state and chip, apart from undo.
**Criterion:** AC-008

### ui/src/native/inline_rules/card_shell/mod.rs
**Purpose:** Hold the shared unified card shell module that groups layout, layers, scroll and search pieces.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "mod form_layers" ui/src/native/inline_rules/mod.rs` finds the Wave 1 module this shell replaces.
**Failure paths:** An unreadable payload builds no scene so the normal reply bubble stays and nothing is drawn.
**Split justification:** This file only declares the card_shell submodules, so the shell folder has one entry point and no logic.
**Criterion:** AC-001

### ui/src/native/inline_rules/card_shell/shell_layout.rs
**Purpose:** Compute the one 540 wide container, prompt, hairline and body scene as plain testable rectangles.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn view_h" ui/src/native/inline_rules` finds the Wave 1 form layout this replaces.
**Failure paths:** A zero height body or empty prompt still yields a container with the two padded sections.
**Split justification:** Pure layout math is kept apart from the layer drawing so it runs in fast headless tests.
**Criterion:** AC-001

### ui/src/native/inline_rules/card_shell/shell_layers.rs
**Purpose:** Turn a computed card scene into Core Animation layers and keep them between rebuilds.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn line_text" ui/src/native/inline_rules` finds the Wave 1 text layer helper copied here.
**Failure paths:** A missing layer parent draws nothing and a stale layer list is reset before every rebuild.
**Split justification:** Drawing talks to Core Animation and stays apart from the layout math and the hit tests.
**Criterion:** AC-001

### ui/src/native/inline_rules/card_shell/inner_scroll.rs
**Purpose:** Scroll only an inner list on a wheel and make row hit tests follow the list offset.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn scroll_by" ui/src/native/card_layers.rs` finds the thread scroll that stays for other wheels.
**Failure paths:** A list shorter than its viewport ignores the wheel so the thread scrolls instead.
**Split justification:** Inner list scrolling is its own job and has its own test apart from the shell layout.
**Criterion:** AC-006

### ui/src/native/inline_rules/card_shell/search_box.rs
**Purpose:** Lay out the 30 pixel inline search box with placeholder, caret and the clear button.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn box_fill" ui/src/native/inline_rules/rule_colors.rs` finds the search fill color reused here.
**Failure paths:** A long query is cut with an ellipsis so it never overruns the clear button.
**Split justification:** The viewer and the picker share one search box so it lives in its own file.
**Criterion:** AC-005

### ui/src/native/inline_rules/card_shell/card_icons.rs
**Purpose:** Hold the small stroke point tables for check, trash, pencil, lock, plus, x and magnifier icons.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn lines" ui/src/native/pill_layers.rs` finds the line path helper the icons feed.
**Failure paths:** An unknown icon kind draws nothing instead of failing.
**Split justification:** Icon point data is static tables and would bloat the layout and layer files.
**Criterion:** AC-004

### ui/src/native/inline_rules/rule_setup/mod.rs
**Purpose:** Read the guided setup payload into steps and map a click to its jump or review action.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "fn jump_line" ui/src/native/inline_rules/mod.rs` finds the Wave 1 jump line this replaces.
**Failure paths:** A payload without a stage or fields parses to nothing so the normal reply bubble shows.
**Split justification:** Each card kind owns its parse and click mapping so no single file passes the cap.
**Criterion:** AC-002

### ui/src/native/inline_rules/rule_setup/setup_layout.rs
**Purpose:** Lay out the setup rail with done and active nodes and the review bottom bar.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn all" ui/src/native/inline_rules/rule_colors.rs` finds the grey palette helper reused.
**Failure paths:** A review with no steps still shows the bar and a step label wraps instead of truncating.
**Split justification:** Setup rail geometry is separate from the payload parse and the shared shell.
**Criterion:** AC-002

### ui/src/native/inline_rules/rules_viewer/mod.rs
**Purpose:** Read the rules table payload, filter by search, and map clicks to toggle, edit and delete lines.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "rules_table" ui/src/native/inline_rules/mod.rs` finds the Wave 1 table parse this replaces.
**Failure paths:** A sealed rule still sends its toggle so the voice explains the refusal out loud.
**Split justification:** The viewer owns its state and click mapping apart from the setup and edit cards.
**Criterion:** AC-003

### ui/src/native/inline_rules/rules_viewer/viewer_layout.rs
**Purpose:** Lay out the viewer search, 212 and 327 pane split, 32 pixel rows, toggles and inspector.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn table_h" ui/src/native/inline_rules` finds the Wave 1 table layout this replaces.
**Failure paths:** No match shows the empty state and the inspector keeps its minimum height of 192.
**Split justification:** Viewer geometry is separate from payload parsing and toggle state handling.
**Criterion:** AC-003

### ui/src/native/inline_rules/edit_cards/mod.rs
**Purpose:** Read the edit card payload and map row and choice clicks to staged picks and bar buttons.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "editing" ui/src/native/inline_rules/mod.rs` finds the Wave 1 editing flag this replaces.
**Failure paths:** A locked row never expands and a row with no choices sends nothing.
**Split justification:** The edit card has its own staged state apart from the viewer and the setup card.
**Criterion:** AC-007

### ui/src/native/inline_rules/edit_cards/edit_layout.rs
**Purpose:** Lay out the edit rail, locked rows, inline choice pills and the changes ready bottom bar.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "pub fn rule_colors" ui/src/native/inline_rules` finds nothing so the shell colors are used directly.
**Failure paths:** Locked fields stay flat with a faint lock and zero staged changes reads as no changes ready.
**Split justification:** Edit rail geometry is separate from the delete card and the payload parse.
**Criterion:** AC-007

### ui/src/native/inline_rules/edit_cards/delete_card.rs
**Purpose:** Lay out the delete confirmation with its target box and the Cancel and Delete NAME buttons.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "delete_confirm" voice_rs/src/dialog/rule_form/card_payloads.rs` finds the settle for the payload read here.
**Failure paths:** A missing name still draws the confirmation with a plain Delete button.
**Split justification:** The delete card is a different layout from the edit rail and stays small on its own.
**Criterion:** AC-007

### ui/src/native/inline_rules/rule_targets/mod.rs
**Purpose:** Read the target picker payload, keep checked ids and custom targets, and build the one footer targets line.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "footer_targets" voice_rs/src` finds the voice side that parses the one line sent here.
**Failure paths:** Zero chosen targets sends nothing and the button is dimmed.
**Split justification:** The picker owns checked state and a custom target list apart from the other cards.
**Criterion:** AC-008

### ui/src/native/inline_rules/rule_targets/picker_layout.rs
**Purpose:** Lay out the target picker search, two column checklist and the Use N bottom bar.
**Feature:** rule-cards-native-drawing
**Existing code checked:** `rg -n "target_picker" voice_rs/src/dialog/rule_form/card_payloads.rs` finds the payload shape laid out here.
**Failure paths:** An empty list shows no rows and a long name is cut with an ellipsis.
**Split justification:** Picker geometry is separate from its payload parse and checked state.
**Criterion:** AC-008

### ui/src/native/term_hints/term_click.rs
**Purpose:** Hit-test a term under the pointer, tint it while hot and turn a click into the one What is TERM question line.
**Feature:** term-clicks-thread-settle
**Existing code checked:** `rg -n "fn mark_at" ui/src/native/term_hints` finds the private hit test and the tooltip hover this replaces.
**Failure paths:** A double click sends one question, a stale mark index sends nothing and a rebuilt thread drops the tint.
**Split justification:** Hover tint and click wiring are separate from the underline finder and its mark storage.
**Criterion:** AC-002

### ui/src/native/thread/settle_bubble.rs
**Purpose:** Parse a card settle summary and outcome icon, keep it on the archived turn and draw its icon in the agent bubble.
**Feature:** term-clicks-thread-settle
**Existing code checked:** `rg -n "settle" ui/src/native --glob "*.rs"` finds nothing before this change, so no summary code exists.
**Failure paths:** A broken or missing settle archives as a normal reply bubble with no icon and an unknown icon name is dropped.
**Split justification:** bubble_layers.rs is near its cap and the summary data is separate from the layer drawing.
**Criterion:** AC-005

### voice_rs/tests/dialogue_spec/word_checks/mod.rs
**Purpose:** Join the three parts of the old word_checks.rs and share the crate root path.
**Feature:** usage-day-store
**Existing code checked:** `wc -l voice_rs/tests/dialogue_spec/word_checks.rs` shows 349 lines, the cap; `rg word_checks voice_rs/tests` shows only main.rs uses it.
**Failure paths:** A check lost in the move would pass unnoticed, so the layout part counts the checks.
**Criterion:** AC-001: split word_checks.rs into mod.rs plus three parts, every check kept, each at most 349 lines.

### voice_rs/tests/dialogue_spec/word_checks/approved_sentences.rs
**Purpose:** Old sentence table, approved edits and the check that default words match them.
**Feature:** usage-day-store
**Existing code checked:** `rg -n APPROVED voice_rs/tests` finds the table only in the old word_checks.rs.
**Failure paths:** A bad row or a missing key is reported with its key.
**Criterion:** AC-001: every check that ran before still runs and passes.

### voice_rs/tests/dialogue_spec/word_checks/reply_text.rs
**Purpose:** Reply length, dash, slot and reworded-source checks plus the capability answer test.
**Feature:** usage-day-store
**Existing code checked:** `rg -n "fn reply_problems|fn reworded_source" voice_rs/tests` finds them in the old word_checks.rs only.
**Failure paths:** A reply with a dash, three sentences or an unfilled slot is listed by name.
**Criterion:** AC-001: every check that ran before still runs and passes.

### voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs
**Purpose:** Layout, protected path and Cargo.lock checks, plus the split and usage-day-store layout tests.
**Feature:** usage-day-store
**Existing code checked:** `rg -n "fn layout_problems" voice_rs/tests` finds it in the old word_checks.rs only.
**Failure paths:** An over-cap file, a folder with too many files or a changed protected path is listed.
**Criterion:** AC-001 and AC-012: the split keeps every check, and the new store files stay in caps and off protected paths.

### core/src/services/usage_days/mod.rs
**Purpose:** Public surface of the per-day usage store.
**Split justification:** This is the core crate day store, a different crate and job than the voice test files.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e pub_mod -e "pub mod" core/src/services/mod.rs` shows 7 modules and no day store; usage_state.rs holds only per-rule counters.
**Failure paths:** None, it only re-exports.
**Criterion:** AC-012: new core code lives in core/src/services/usage_days/.

### core/src/services/usage_days/atomic_write.rs
**Purpose:** Write a file as temp, sync, rename so a cut write leaves the last good file.
**Split justification:** The safe write is one job shared by the day files and the usage state file in core.
**Feature:** usage-day-store
**Existing code checked:** `rg -n "sync_all" core/src` finds only usage_state.rs save with its own temp and rename.
**Failure paths:** A write that fails halfway removes the temp file and keeps the old file readable; the error is returned.
**Criterion:** AC-006: day files and usage-state.json are written to a temp file, synced and renamed.

### core/src/services/usage_days/day_record.rs
**Purpose:** Day file shape (apps and sites maps) and the domain name normalizer.
**Split justification:** The file shape and domain naming are plain data apart from the store logic and the daemon.
**Feature:** usage-day-store
**Existing code checked:** `rg -n "fn normalize_domain" cli/src core/src` finds only the cli one that keeps www and ports.
**Failure paths:** An empty or non-web value gives no domain.
**Criterion:** AC-002: apps keyed by bundle id, sites by lowercase domain without www, Mac total is sum of apps only.

### core/src/services/usage_days/day_store.rs
**Purpose:** Add seconds to the local day file, roll over at midnight, keep 35 days, set aside corrupt files.
**Split justification:** Load, rollover and pruning of day files is the store job, apart from the file shape and writes.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e usage-days -e corrupt- core cli daemon --glob "*.rs"` finds nothing.
**Failure paths:** A missing, empty or invalid day file is renamed with a corrupt suffix, logged once and replaced; a failed write keeps the old file.
**Criterion:** AC-004, AC-005: midnight split by tick date, 35 day prune, corrupt file set aside.

### core/tests/usage_days/main.rs
**Purpose:** Prove the day store, atomic writes and old usage-state loading.
**Split justification:** These are integration tests of the core crate, a separate test target from the voice checks.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e DayStore core/tests` finds no day store tests.
**Failure paths:** Each test names the broken promise in its assert message.
**Criterion:** AC-002, AC-004, AC-005, AC-006, AC-011.

### daemon/src/site_routes/usage_site/active_site.rs
**Purpose:** Hold the last evaluated web domain in memory and answer GET /api/active-site.
**Split justification:** This is a daemon route with its own memory, a different crate and job than the voice tests.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e active-site -e active_site daemon/src --glob "*.rs"` finds nothing.
**Failure paths:** chrome://, about: and file: pages are never stored; before any page the domain is null.
**Criterion:** AC-007: the daemon returns the last evaluated domain from memory and it never expires.

### daemon/src/live_cache/usage_log/page_log.rs
**Purpose:** Append one line to evaluations.jsonl and rotate it to evaluations.1.jsonl past 5 MB.
**Split justification:** Log rotation is its own daemon job, and evaluate.rs is near its 349 line cap.
**Feature:** usage-day-store
**Existing code checked:** `rg -n "evaluations.jsonl" daemon/src --glob "*.rs"` finds the plain append in evaluate.rs.
**Failure paths:** A failed rename or write is ignored so a page verdict is never held up.
**Criterion:** AC-009: the page log rotates at 5 MB and keeps one old copy.

### daemon/src/site_routes/usage_site/mod.rs
**Purpose:** Declare the usage site folder inside site_routes (the folder name carries the usage feature).
**Split justification:** The folder rule needs a feature named folder, so the route sits in its own submodule.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e "pub mod" daemon/src/site_routes/mod.rs` shows only section_match declared.
**Failure paths:** None, it only declares a module.
**Criterion:** AC-012: new daemon code goes under daemon/src/site_routes/.

### daemon/src/live_cache/usage_log/mod.rs
**Purpose:** Declare the usage log folder inside live_cache (the folder name carries the usage feature).
**Split justification:** The folder rule needs a feature named folder, so the log sits in its own submodule.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e "pub mod" daemon/src/live_cache/mod.rs` shows in_flight and page_tokens declared.
**Failure paths:** None, it only declares a module.
**Criterion:** AC-012: new daemon code goes under daemon/src/live_cache/.

### daemon/tests/active_site/main.rs
**Purpose:** Prove the active site route and the page log rotation.
**Split justification:** These are integration tests of the daemon crate, a separate test target from the voice checks.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e active-site daemon/tests` finds no active site tests.
**Failure paths:** Each test names the broken promise in its assert message.
**Criterion:** AC-007, AC-009.

### cli/src/services/usage_clock/mod.rs
**Purpose:** Public surface of the enforce loop usage clock.
**Split justification:** The clock lives in the cli crate in its own folder so usage_tracker.rs stays under its cap.
**Feature:** usage-day-store
**Existing code checked:** `rg -c -e "" cli/src/services/enforcement_loop.rs cli/src/services/usage_tracker.rs` shows 338 and 347 lines, both near the cap.
**Failure paths:** None, it only declares modules.
**Criterion:** AC-012: clock code stays out of usage_tracker.rs.

### cli/src/services/usage_clock/daemon_site.rs
**Purpose:** Read the active site from the daemon with a plain TCP GET and a 300 ms limit.
**Split justification:** The daemon call is a network job apart from the clock, locking and write gating.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e reqwest -e TcpStream cli/src --glob "*.rs"` finds no HTTP client in cli.
**Failure paths:** Daemon down, slow, or sending bad JSON gives no site within 300 ms.
**Criterion:** AC-008: no domain or an unreachable daemon within 300 ms adds app time only.
### ui/src/corner_column/mod.rs
**Purpose:** The one source of the chat column's sizes (340 wide, 12 side, 316 content, 640 tallest, 16 screen edge, 8 pill gap) and the corner it opens in.
**Split justification:** Sizes and the corner choice are shared by drawing, placement and the cards, so they live apart from all three.
**Feature:** thread-corner-column
**Existing code checked:** `rg -n -e "CARD_W" -e "CONTENT_W" ui/src --glob "*.rs"` shows 600 and 540 written out in 6 places and no corner type.
**Failure paths:** An unknown or missing corner value reads as bottom-right.
**Criterion:** AC-001, AC-002, AC-023.

### ui/src/corner_column/placement.rs
**Purpose:** Works out where the column sits on the pill's screen, how tall it may be, the window that holds pill and column, and which points take clicks.
**Split justification:** Placement math with no drawing, kept apart from the sizes so its six evidence tests fit one file.
**Feature:** thread-corner-column
**Existing code checked:** `rg -n -e "fn card_placement" -e "fn card_space" ui/src/move_mode.rs` shows the card centred on the pill, with no corner rule.
**Failure paths:** A screen too small for the column shortens it to the room left; a pill in the column's corner moves the column, never the pill.
**Criterion:** AC-001, AC-002, AC-003, AC-004, AC-005, AC-006.

### ui/src/native/thread/column_parts/mod.rs
**Purpose:** The column's look with no box: what the root draws, the fade edges, the bubble and table spans, the bar parts and where thumbs show.
**Split justification:** `ui/src/native/thread/` already holds 8 code files, and these look rules are separate from the bubble drawing.
**Feature:** thread-corner-column
**Existing code checked:** `rg -n -e "setBorderWidth" -e "set_fade" -e "fn blocks" ui/src/native/card_layers.rs` shows the box, the fades and thumbs on every finished turn.
**Failure paths:** A thread shorter than its view draws no fade; a turn still being answered shows no thumbs.
**Criterion:** AC-007, AC-010, AC-011, AC-012, AC-014, AC-015.

### ui/src/native/thread/column_parts/part_backing.rs
**Purpose:** The solid backing of each part of the column (bubbles, table, thumbs row, chips, message bar, capsule) with its colour and corner radius.
**Split justification:** One list of backings so a test can check every part is fully solid, apart from the layout rules beside it.
**Feature:** thread-corner-column
**Existing code checked:** `rg -n -e "user_bubble" -e "bot_bubble" ui/src/native --glob "*.rs"` shows see-through grays drawn over the card fill and no per-part backing.
**Failure paths:** A part with no backing colour fails the solid check instead of drawing see-through.
**Criterion:** AC-008.

### ui/src/native/thread/column_parts/drawn_column.rs
**Purpose:** Test-only fixture: builds the real column the app draws for one thread and reads back its layer frames, text layers and drawn pixels.
**Split justification:** The six column tests share one fixture; kept apart so the rules file and its tests stay under the 349 line cap.
**Feature:** thread-corner-column
**Existing code checked:** `rg -n "fn build" ui/src/native/thread/reply_thumbs/thumb_row.rs` shows a thumbs-only fixture with no pixel reading and no table or footer support.
**Failure paths:** A column that cannot be drawn to a bitmap fails the test with "a bitmap" instead of passing on empty pixels.
**Criterion:** AC-007, AC-010, AC-011, AC-012, AC-014, AC-015.

### ui/src/pill_probes/png_writer.rs
**Purpose:** Writes the render probe's pixels to a PNG file with stored (uncompressed) data, so real pictures can be shown without a new package.
**Split justification:** File writing is separate from drawing the picture in `render_check.rs`.
**Feature:** thread-corner-column
**Existing code checked:** `rg -n -e png -e PNG ui/src --glob "*.rs"` finds no picture writer; `render_check.rs` returns raw pixels only.
**Failure paths:** A pixel count that does not match the size, or a path that cannot be written, returns an error and writes nothing partial.
**Criterion:** AC-025.


### cli/src/services/usage_clock/screen_lock.rs
**Purpose:** Tell whether the screen is locked through CGSessionCopyCurrentDictionary.
**Split justification:** The macOS lock probe is one small system call apart from the other clock parts.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e CGSession -e ScreenIsLocked cli platform --glob "*.rs"` finds nothing.
**Failure paths:** A missing dictionary or key reads as not locked.
**Criterion:** AC-003: nothing is added while the screen is locked.

### cli/src/services/usage_clock/tick_credit.rs
**Purpose:** Turn two tick times into at most 2 whole seconds, none when locked.
**Split justification:** The seconds credit is plain time math and is tested apart from files and the network.
**Feature:** usage-day-store
**Existing code checked:** `rg -n "max_gap" cli/src --glob "*.rs"` finds the 10 s clamp in enforcement_loop.rs.
**Failure paths:** A clock that goes back or a 10 minute gap adds 0 to 2 s.
**Criterion:** AC-003: each tick adds at most 2 s; sleep gaps and a locked screen add nothing more.

### cli/src/services/usage_clock/write_gate.rs
**Purpose:** Decide when usage-state.json (30 s) and the day file (60 s or a change) are written.
**Split justification:** Write timing is a rule of its own, kept apart from the credit math and the file store.
**Feature:** usage-day-store
**Existing code checked:** `rg -n "save_usage_safe" cli/src --glob "*.rs"` finds a save on every tick.
**Failure paths:** A forced flush on trip, rollover or stop ignores the interval.
**Criterion:** AC-010: writes happen only when needed.

### cli/src/services/usage_clock/tick_recorder.rs
**Purpose:** Run one tick of rule counters and the day file from one place and flush on trip, rollover and stop.
**Split justification:** This joins the clock parts for the loop so enforcement_loop.rs stays under its cap.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e update_tick -e load_usage_state cli/src --glob "*.rs"` finds the per-tick reload and save in enforcement_loop.rs.
**Failure paths:** A corrupt usage state is never overwritten; a failed save is reported once.
**Criterion:** AC-003, AC-008, AC-010: capped credit, site time from the daemon, dirty writes.

### cli/tests/usage_clock/main.rs
**Purpose:** Prove the tick clamp, lock skip, site time, write gating and flushes through enforce_with.
**Split justification:** These are integration tests of the cli crate, a separate test target from the voice checks.
**Feature:** usage-day-store
**Existing code checked:** `rg -n -e UsageClock cli/tests` finds no usage clock tests.
**Failure paths:** Each test names the broken promise in its assert message.
**Criterion:** AC-003, AC-008, AC-010.

### voice_rs/src/dialog/usage_answers/mod.rs
**Purpose:** Entry of the usage answers: reads one question and returns the spoken reply or a usage card.
**Split justification:** The module entry only wires the question reader to the answer writers; each of those is its own file.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e setup_answers voice_rs/src --glob "*.rs"` finds the setup answers called from turn_steps; they cover setup questions only, none reads usage.
**Failure paths:** No rules path or no match returns None so the router handles the words; unreadable day files give the plain unreadable state.
**Criterion:** AC-001: spent, top and left answers with 0 Teacher calls.

### voice_rs/src/dialog/usage_answers/ask_reader.rs
**Purpose:** Turns the words of a usage question into spent, top, left or card.
**Split justification:** Reading words is separate from reading files and from writing replies, and has its own word tests.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e fn\ answer voice_rs/src/dialog --glob "*.rs"` finds many answer readers for rule steps; none reads a usage question.
**Failure paths:** Words that are not a usage question give None, so other turns are untouched.
**Criterion:** AC-001: a spoken or typed question gives the same reply.

### voice_rs/src/dialog/usage_answers/period_words.rs
**Purpose:** Reads a period from the words, lists its dates and writes times as words or as 6h 10m.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e iso_week core voice_rs/src --glob "*.rs"` finds one hit, usage_eval.rs period_key, which builds a counter key string; it lists no dates and reads no words, so it does not fit.
**Failure paths:** No period word means today; times of 24 hours or more stay in hours.
**Criterion:** AC-001: today, yesterday, this week, the last 7 days and this month.

### voice_rs/src/dialog/usage_answers/day_totals.rs
**Purpose:** Adds day files for a period and tells a missing day from one that cannot be read.
**Split justification:** Reading the day files is one job with its own failure path, apart from words and period dates.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e read_day core/src --glob "*.rs"` finds one hit, DayStore::read_day, which returns None for a missing and an unreadable file alike, so it cannot tell the two apart.
**Failure paths:** A day file that exists but does not parse marks the totals unreadable; apps and sites are never added together.
**Criterion:** AC-010: unreadable usage is not shown as zero.

### voice_rs/src/dialog/usage_answers/spent_top_answers.rs
**Purpose:** Writes the spent and top replies from the totals.
**Split justification:** These two replies read the day files; the left reply reads rule counters and sits in its own file.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e spec::say voice_rs/src/dialog/actions/setup_answers.rs` finds replies written from maeve.toml keys about setup; none speaks usage, so these use new usage keys the same way.
**Failure paths:** A target with no usage says so; browser time and site time are never summed.
**Criterion:** AC-001, AC-002: exact spent and top replies.

### voice_rs/src/dialog/usage_answers/left_answer.rs
**Purpose:** Writes the left reply from the rule counters of Time Limit and Session Limit rules.
**Split justification:** It reads the enforcement counters, not the day files, so it must stay apart from the other answers.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e domain_usage core/src --glob "*.rs"` finds the counter reader (usage_state.rs) and its use in usage_eval.rs; this file reuses that reader and adds only the wording of what is left.
**Failure paths:** No limits gives the plain no limits reply; a counter of an old period counts as unused.
**Criterion:** AC-003: left reads each rule counter.

### voice_rs/src/dialog/usage_answers/card_payload.rs
**Purpose:** Builds the usage_card payload with both views, the limits and the settle text.
**Split justification:** The card payload is data for the pill, a different output from the spoken answers.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e rules_table_gated voice_rs/src --glob "*.rs"` finds the rules table payload builder; it builds rule rows only, so the usage card needs its own builder in the same style.
**Failure paths:** Empty and unreadable states carry their own plain words and no rows.
**Criterion:** AC-004, AC-010: one usage_card payload per turn.

### voice_rs/src/dialog/usage_answers/card_picks.rs
**Purpose:** Switches the held usage card between views and scopes in place.
**Split justification:** A silent pick of a held card is its own turn kind with no files read, apart from building the card.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e in_place voice_rs/src --glob "*.rs"` finds the in place path of the rules table and staged edits; none holds a usage card, so this file adds that pick and reuses the same in_place flag.
**Failure paths:** A pick with no held card or an unknown id changes nothing.
**Criterion:** AC-006: toggles and chips are silent in place switches.

### voice_rs/tests/usage_answers/main.rs
**Purpose:** Evidence tests for the usage answers and the card payload.
**Split justification:** A separate integration test target of the voice crate, as rule_cards is for rule cards.
**Feature:** usage-qa-and-card
**Existing code checked:** `ls voice_rs/tests` shows no usage answer tests; rule_cards/main.rs holds the thread harness shape.
**Failure paths:** Each assert names the broken promise.
**Criterion:** AC-001, AC-002, AC-003, AC-004, AC-010.

### voice_rs/tests/usage_answers/fixtures.rs
**Purpose:** The thread, day file and rule fixtures of the usage answer tests.
**Split justification:** Fixtures keep the test file under the line cap and are reused by every test of the target.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e struct\ Thread voice_rs/tests --glob "*.rs"` shows the per-suite thread harness pattern.
**Failure paths:** A router that fails when called proves 0 Teacher calls.
**Criterion:** AC-001: no Teacher call.

### ui/src/native/inline_rules/usage_card/mod.rs
**Purpose:** The usage card data read from a usage_card payload and what a click sends.
**Split justification:** This is the data and click side of the card; layout and rows are drawn in their own files.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e fn\ parse ui/src/native/inline_rules --glob "*.rs"` shows the viewer parse and click model.
**Failure paths:** A payload with no readable card gives None so the normal reply shows.
**Criterion:** AC-006: clicks send silent picks.

### ui/src/native/inline_rules/usage_card/usage_layout.rs
**Purpose:** The body of the usage card as pieces and hits, with the evidence tests.
**Split justification:** Layout of the whole body is separate from the data and from the row pieces, and holds the named evidence tests.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e fn\ body ui/src/native/inline_rules --glob "*.rs"` shows the viewer body through compose.
**Failure paths:** Long names end in an ellipsis; no limits draws no section; unreadable draws no bars.
**Criterion:** AC-005, AC-006, AC-007, AC-008, AC-009, AC-011.

### ui/src/native/inline_rules/usage_card/usage_rows.rs
**Purpose:** The top rows, the 7 day strip and the limit bars of the usage card.
**Split justification:** Row, strip and bar pieces are reused by both views and kept apart so the layout file stays under the cap.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e toggle ui/src/native/inline_rules/rules_viewer/viewer_layout.rs` shows the piece style.
**Failure paths:** Fewer than 5 targets draw no empty rows; a 0 s day draws a 1 px baseline.
**Criterion:** AC-007, AC-008, AC-009.

### ui/src/native/inline_rules/usage_card/usage_fixtures.rs
**Purpose:** Payload fixtures shared by the usage card tests.
**Split justification:** Test only fixtures, kept out of the layout file so it stays under the line cap.
**Feature:** usage-qa-and-card
**Existing code checked:** `rg -n -e fn\ event ui/src/native/inline_rules --glob "*.rs"` shows per-test payload builders.
**Failure paths:** Test only code; the empty and unreadable payloads cover the plain states.
**Criterion:** AC-005, AC-011.

### voice_rs/src/dialog/quick_add/mod.rs
**Purpose:** Entry of the quick-add phrases: reads one sentence and runs "block this tab" or "add this site to a rule".
**Split justification:** The entry only wires the phrase reader, the active site lookup and the two actions; each is its own file.
**Feature:** quick-add-this-tab
**Existing code checked:** `rg -n -e usage_answers::answer voice_rs/src --glob "*.rs"` shows the one-call entry style hooked in the turn steps.
**Failure paths:** No browser, no daemon answer, a null or non web domain all open the normal site question and save nothing.
**Criterion:** AC-005: every quick-add phrase falls back to the site question.

### voice_rs/src/dialog/quick_add/ask_reader.rs
**Purpose:** Reads the quick-add words: block this tab or site with an optional length, add this tab or site to a named rule.
**Split justification:** Phrase reading is pure text work and is kept apart from the lookups and the saves.
**Feature:** quick-add-this-tab
**Existing code checked:** `rg -n -e fn\ read voice_rs/src/dialog/usage_answers/ask_reader.rs` shows the phrase reader style.
**Failure paths:** Any other sentence gives None so the usual routing runs.
**Criterion:** AC-001, AC-002, AC-003: the phrases are told apart.

### voice_rs/src/dialog/quick_add/active_site.rs
**Purpose:** The domain of the front browser tab from the daemon, with a 300 ms limit.
**Split justification:** The one network read lives alone so a stopped daemon is handled in one place.
**Feature:** quick-add-this-tab
**Existing code checked:** `rg -n -e fetch_domain_from cli/src --glob "*.rs"` shows the plain TcpStream client this mirrors.
**Failure paths:** A refused, slow or garbled answer gives None, never an error.
**Criterion:** AC-005: a daemon that does not answer in 300 ms falls back.

### voice_rs/src/dialog/quick_add/block_tab.rs
**Purpose:** Blocks the active site in one turn or opens the schedule question, and answers a repeat.
**Split justification:** The block path shares nothing with editing an existing rule, which has its own file.
**Feature:** quick-add-this-tab
**Existing code checked:** `rg -n -e pub\ fn\ apply voice_rs/src/dialog/actions/apply_rule.rs` shows the one save used by every new block.
**Failure paths:** An unreadable length asks again and saves nothing; a repeat saves nothing.
**Criterion:** AC-001, AC-002, AC-006, AC-007.

### voice_rs/src/dialog/quick_add/add_to_rule.rs
**Purpose:** Adds the active site to an existing website rule through Edit::Sites and the edit gate.
**Split justification:** Editing a saved rule has its own checks (seal, duplicates, app rules) apart from making a new one.
**Feature:** quick-add-this-tab
**Existing code checked:** `rg -n -e pub\ fn\ commit voice_rs/src/dialog/applied_edit.rs` shows the one edit gate call.
**Failure paths:** A sealed rule keeps its form and gets the seal reply; duplicates, unknown names and app rules save nothing.
**Criterion:** AC-003, AC-004, AC-006.

### voice_rs/tests/quick_add_tab/main.rs
**Purpose:** The evidence tests of quick-add-this-tab with a fake daemon and a forced front app.
**Split justification:** A test target of its own in the folder form every voice test target uses.
**Feature:** quick-add-this-tab
**Existing code checked:** `rg -n -e fn\ site_rule voice_rs/tests --glob "*.rs"` shows the shared scripted thread this reuses.
**Failure paths:** The fake daemon covers an answer, a null domain, a hang and a stopped daemon.
**Criterion:** AC-001, AC-002, AC-003, AC-004, AC-005, AC-006, AC-007.

### voice_rs/tests/quick_add_tab/fake_daemon.rs
**Purpose:** A one-answer fake `/api/active-site` server on a local port for the quick-add tests.
**Split justification:** Test only helper kept out of the test file so it stays under the line cap.
**Feature:** quick-add-this-tab
**Existing code checked:** `rg -n -e LEKO_DAEMON_ADDR cli/tests --glob "*.rs"` shows how tests point at a fake daemon.
**Failure paths:** Test only code; a hang mode accepts and never answers.
**Criterion:** AC-005: a daemon that does not answer in 300 ms falls back.

### daemon/src/site_routes/usage_site/countdown/time_left.rs
**Purpose:** Works out the seconds left today for a site under a time-limit rule, for GET /api/time-left.
**Feature:** page-countdown-circle
**Existing code checked:** `rg -n -e active_time_limit_remaining -e fn\ build_v2_policy_in cli/src daemon/src` shows the cli app-side calculation and the daemon policy build, neither answers per website.
**Failure paths:** A missing rules file, a missing usage file, an empty domain or a site with no time-limit rule gives a limit of null, never an error.
**Criterion:** AC-001: the daemon answers the seconds left today for a limited site using the local day and the usage counter.

### src/blocker-extension/countdown/countdown-circle.js
**Purpose:** Content script that draws the time-left circle in a shadow root and counts it down.
**Feature:** page-countdown-circle
**Existing code checked:** `rg -n -e attachShadow -e __wae_curtain_host__ src/blocker-extension` shows the curtain host in inspection_curtain.js, a different overlay that cannot show a timer.
**Failure paths:** A missing, negative, text or NaN answer hides the circle; a daemon that never answers leaves no circle.
**Criterion:** AC-003: the circle shows m:ss and its ring empties as time runs out.
**Split justification:** This is the browser page script, a different language and runtime from the daemon route that answers the seconds left.

### src/blocker-extension/countdown/pill-drag.js
**Purpose:** Content-script module that drags, key-moves, clamps and saves the countdown pill spot per site.
**Feature:** page-countdown-pill
**Existing code checked:** `rg -n -e pointerdown -e setPointerCapture src/blocker-extension` shows no existing drag code in the extension.
**Failure paths:** A missing, broken or unreadable saved spot or a storage error falls back to the bottom-right corner without throwing.
Criterion: page-countdown-pill AC-002
**Split justification:** Dragging and saved-spot logic is a separate responsibility from drawing the pill and counting time.

### core/src/services/limit_sharing/mod.rs
**Purpose:** Keys, advances and reads one usage counter per site for a website time limit set to separate.
**Feature:** site-limit-sharing
**Existing code checked:** `rg -n -e domain_usage -e advance_rule_usage core/src` shows counters keyed by rule id only.
**Failure paths:** A rule that is not a separate website time limit, or a host that matches no site, changes no counter.
Criterion: site-limit-sharing AC-002

## Contract: wi-gptq-pack (feat/wi-gptq-pack)

- `glide/src/msi/q8_cpu/wi_gptq/mod.rs` — Packed upper-triangle `Wi` Gram capture (`GLIDGR01`), validation, and macOS Accelerate/portable `ssyrk` observer. Criterion: AC-002
- `glide/src/msi/q8_cpu/wi_gptq/solver.rs` — Deterministic batched `Wi` GPTQ solver (`B=128`, `damp=0.01`) with `i2 = min(i1 + B, K)` tail clamping, rank-deficient damping fallback, and `gemm_q8::layout::pack_panel` packing. Criterion: AC-002
- `glide/src/msi/q8_cpu/wi_gptq/tests.rs` — Unit tests for tail clamping, zero/rank-deficient Gram fallback, invalid Gram rejection, and `colsums` / RTN default parity. Criterion: AC-006

### ui/src/pill_probes/png_writer.rs
**Purpose:** Writes the render probe's picture as a PNG with no compression and no new package, through a part file that is renamed when complete.
**Split justification:** The picture writer and its tests are a separate job from the scene drawing, and render_check.rs needs room for new scene keys.
**Feature:** pill-probes-png
**Existing code checked:** `rg -n -e "fn write_png" -e "fn encode" ui/src` shows the writer inside ui/src/pill_probes/render_check.rs only.
**Failure paths:** A missing folder, a width or height of 0, or a pixel list of the wrong length returns an error text and writes nothing.
**Criterion:** AC-001

### ui/src/native/model_strip/strip_layout_tests.rs
**Purpose:** The unit tests of the footer geometry, moved out of footer/layout.rs so that file has room for the strip's top height.
**Split justification:** layout.rs is 343 lines, 6 under the cap; the tests are a separate job from the geometry, and sit in the strip folder, which the plan gate matches to the feature.
**Feature:** model-strip
**Existing code checked:** `rg -n "mod tests" ui/src/native/footer/layout.rs` shows the one test module that moves here unchanged.
**Failure paths:** A test that no longer compiles fails the leko-pill lib run; no test is dropped.
**Criterion:** AC-018: footer/layout.rs stays under 350 lines.

### ui/src/native/model_strip/strip_mode_tests.rs
**Purpose:** The unit tests of the footer state, moved out of footer/mode.rs so that file has room for the strip's top height.
**Split justification:** mode.rs is 345 lines, 4 under the cap; the tests are a separate job from the state, and sit in the strip folder, which the plan gate matches to the feature.
**Feature:** model-strip
**Existing code checked:** `rg -n "mod tests" ui/src/native/footer/mode.rs` shows the one test module that moves here unchanged.
**Failure paths:** A test that no longer compiles fails the leko-pill lib run; no test is dropped.
**Criterion:** AC-018: footer/mode.rs stays under 350 lines.

### ui/src/native/model_strip/mod.rs
**Purpose:** Declares the model strip's parts: sizes, lists and layers.
**Split justification:** A new folder is needed because native/ and footer/ are full.
**Feature:** model-strip
**Existing code checked:** `rg -n "pub mod" ui/src/native/mod.rs` shows how a part folder is declared.
**Failure paths:** None: it holds only module lines.
**Criterion:** AC-018: the new folder keeps at most 8 code files.

### ui/src/native/model_strip/strip_sizes.rs
**Purpose:** The strip's sizes and click areas as plain numbers, with no drawing: the 68 pt bar, the open list heights and where each button is.
**Split justification:** Sizes with no drawing test in milliseconds, apart from the state and the layers.
**Feature:** model-strip
**Existing code checked:** `rg -n -e COMPOSER_H -e CAP_W -e STRIP_H ui/src/native` shows the 40 pt bar and the old capsule sizes this replaces.
**Failure paths:** A point outside every area returns no hit; a list with no rows adds no height.
**Criterion:** AC-001, AC-002, AC-004, AC-005, AC-013

### ui/src/native/model_strip/strip_lists.rs
**Purpose:** Which list is open (models, the menu or none), the three model rows with their hints, and what a tap on each does.
**Split justification:** State and rows with no drawing and no sizes, so they test in milliseconds.
**Feature:** model-strip
**Existing code checked:** `rg -n -e menu_toggle -e menu_row -e escape ui/src/native/controller` shows the capsule menu state this replaces.
**Failure paths:** A tap on a row that is not set up returns nothing and changes nothing; an unknown name means Instant.
**Criterion:** AC-006, AC-007, AC-008, AC-009, AC-010, AC-011

### ui/src/native/model_strip/strip_layers.rs
**Purpose:** Core Animation layers of the strip and its open lists, drawn in neutral grays on solid backings.
**Split justification:** Drawing apart from the sizes and the list state; it replaces corner_capsule.rs, renamed here.
**Feature:** model-strip
**Existing code checked:** `rg -n -e "fn shape" -e "fn text_layer" ui/src/native/pill_layers.rs` shows the helpers reused; no window shadow is added.
**Failure paths:** A hidden strip draws nothing; an unset icon path draws no icon.
**Criterion:** AC-003, AC-014

### voice_rs/tests/model_bar_guard/main.rs
**Purpose:** Guard test for the model strip: line caps, folder caps, dashes, no deleted file and the protected paths.
**Split justification:** voice_rs/tests/ already holds 8 loose files, so the guard goes in its own folder.
**Feature:** model-strip
**Existing code checked:** `rg -n "the_corner_column_keeps" voice_rs/tests/guardrails.rs` shows the test this one is modelled on.
**Failure paths:** A missing git or main branch fails the test with a plain message.
**Criterion:** AC-018

### voice_rs/src/model_choice/chosen_model.rs
**Purpose:** Read the saved model choice from pill-config.json (Instant when unsure) and save a pick with a temp file and a rename that keeps every other key.
**Split justification:** The choice file work is apart from the tool lookup and from the turn step, and tests alone against temp folders.
**Feature:** model-choice
**Existing code checked:** `rg -n "muteVoice" voice_rs/src/conversation/mute_setting.rs` shows the read-keep-rename save this follows.
**Failure paths:** A missing, empty or corrupt config reads as Instant and is never overwritten; a failed write leaves the old file whole.
**Criterion:** AC-010, AC-011

### voice_rs/src/model_choice/model_tools.rs
**Purpose:** Find which of the three tools are set up with the Teacher's finder, save them as modelTools, and refuse a pick of a missing tool.
**Split justification:** Tool lookup and the pick rule are apart from the saved choice and from the turn step.
**Feature:** model-choice
**Existing code checked:** `rg -n "pub fn find" voice_rs/src/teacher/cli_finder.rs` shows the finder reused; `rg -n "pub fn resolve" voice_rs/src/teacher/settings.rs` shows the backend settings reused.
**Failure paths:** A tool not found is left out of the list; a pick of it changes nothing; a saved choice of a missing tool goes back to Instant.
**Criterion:** AC-013, AC-014

### voice_rs/src/model_choice/model_turn.rs
**Purpose:** Ask the picked tool first for a message, take only a confident pick of one of the 6 labels, and hand every other case to Instant with a short line for a slow or failed tool.
**Split justification:** The who-decides step moves out of replies.rs (348 of 349 lines) and owns the Instant route, so replies.rs does not grow.
**Feature:** model-choice
**Existing code checked:** `rg -n "pub fn invoke" voice_rs/src/teacher/cli_call.rs` and `rg -n "pub fn read" voice_rs/src/teacher/reply_json.rs` show the call and reader reused; `voice_rs/src/teacher/turn_step.rs` shows the Teacher flow this mirrors.
**Failure paths:** Timeout, no tool, error exit or unreadable reply gives Instant the turn with a line; a cancel stops the tool and returns an error with no reply.
**Criterion:** AC-001, AC-002, AC-003, AC-004, AC-005, AC-006, AC-007, AC-008, AC-009, AC-015

### voice_rs/src/model_choice/mod.rs
**Purpose:** Module list and the one call the main loop makes for mute words and model words.
**Split justification:** The entry point of the new folder; main.rs is at its limit.
**Feature:** model-choice
**Existing code checked:** `rg -n "mute_on" voice_rs/src/main.rs` shows the branch this replaces.
**Failure paths:** A model word that is not one of the four is ignored.
**Criterion:** AC-010, AC-014

### voice_rs/tests/model_choice/main.rs
**Purpose:** Entry of the model-choice test folder.
**Split justification:** Each test folder has its own entry file; the tests sit in model_turn_tests.rs.
**Feature:** model-choice
**Existing code checked:** `voice_rs/tests/live_teacher/main.rs` shows the fake tool lab and the serial lock reused.
**Failure paths:** None; it only lists modules.
**Criterion:** AC-001

### voice_rs/tests/model_choice/model_turn_tests.rs
**Purpose:** The ten turn tests of the picked model, run through the real turn path with the fake tool.
**Split justification:** Tests apart from the entry file so each stays small.
**Feature:** model-choice
**Existing code checked:** `voice_rs/tests/live_teacher/harness.rs` and `route_tests.rs` show the lab and the sealed-rule check.
**Failure paths:** Slow, failing, cancelled and unreadable tool cases are each a test.
**Criterion:** AC-001, AC-002, AC-003, AC-004, AC-005, AC-006, AC-007, AC-008, AC-009, AC-015

## Canvas window shell: shared core and the blocker

### core/src/seal_gate/rule_replace.rs
**Purpose:** Replace, add or delete one whole rule from the canvas, field by field, through the same seal check as every other change.
**Split justification:** gated_change.rs applies one worded change; comparing two whole rules is a separate job.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn gated" core/src/seal_gate/gated_change.rs` shows the one-change path whose seal check and wording this reuses.
**Failure paths:** A refused field leaves the whole rule as it was and returns the reason; a file changed by another program is refused by save_over.
**Criterion:** AC-011

### cli/src/browser_guard/closing_notice.rs
**Purpose:** Post one native Mac notification when the countdown to close an unprotected browser starts.
**Split justification:** The guard decides when to close; talking to the Notification Center is a separate job with a replaceable sender.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn event_line" core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs` shows the shared wording this reuses.
**Failure paths:** A notification that cannot be sent is logged and never delays or stops the guard; a second tick of one countdown sends nothing.
**Criterion:** AC-004

## Canvas window shell: the window program

### canvas/src/main.rs
**Purpose:** Read the start options (--dev, --check) and open the canvas window with the right folder.
**Split justification:** The program entry; everything testable lives in the library beside it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn rules_path_in" core/src/store/mod.rs` shows how every Leko program finds the shared rules file.
**Failure paths:** An unknown option prints the short help and ends with an error; a window that cannot open prints why.
**Criterion:** AC-007, AC-008

### canvas/src/lib.rs
**Purpose:** Module list of the canvas window, so its tests can reach each part without a window.
**Split justification:** Tests need a library; the program file only reads options.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "members" Cargo.toml` shows no canvas member yet, so the crate is new.
**Failure paths:** It holds no logic of its own; a missing module stops the build.
**Criterion:** AC-007

### canvas/build.rs
**Purpose:** List every page file at build time so the finished program carries the page inside it.
**Split justification:** Runs at build time only, so it cannot live in the library.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "include_dir" Cargo.lock core/Cargo.toml` shows no folder-embedding package in use, so a small build step does it.
**Failure paths:** An unreadable page folder stops the build with the folder named.
**Criterion:** AC-007

### canvas/src/window/mod.rs
**Purpose:** Module list of the window folder: opening, page files, live reload, requests and the self check.
**Split justification:** The entry of the folder; each part below has one job.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "wry" Cargo.lock ui/Cargo.toml` shows no web view in the project yet.
**Failure paths:** It holds no logic of its own; a missing module stops the build.
**Criterion:** AC-007

### canvas/src/window/open_window.rs
**Purpose:** Create the native Mac window and its web view, and pass messages between the page and Rust.
**Split justification:** The only file that touches the screen; the rest runs in tests without a window.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "wry" Cargo.lock ui/Cargo.toml` shows no web view in the project yet.
**Failure paths:** A web view that cannot start returns an error; a link to another site is refused and stays closed.
**Criterion:** AC-007, AC-009

### canvas/src/window/page_files.rs
**Purpose:** Answer page requests from the page folder or the built-in copy, with the right file type and a strict content policy.
**Split justification:** Serving files is apart from the window so path tricks can be tested alone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only the block page of the extension, which has no local server.
**Failure paths:** A path outside the page folder, a link out of it or a missing file gives a not-found answer.
**Criterion:** AC-007, AC-009

### canvas/src/window/live_reload.rs
**Purpose:** Notice a saved HTML, CSS or JS file within two seconds and say that the page must reload.
**Split justification:** Watching file times is its own loop, used only with --dev.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "^name = .notify" Cargo.lock` shows whether a file watcher is in use; a short poll of file times needs no package.
**Failure paths:** A file missing in the middle of a save is skipped until the next look; other file kinds are ignored.
**Criterion:** AC-008

### canvas/src/window/window_requests.rs
**Purpose:** Hold the fixed list of requests the page may send, read them strictly and answer each one.
**Split justification:** The safety border between page and Rust stands alone so it can be read and tested in one place.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn load_rules" core/src/seal_gate/gated_change.rs` shows the shared loading this calls.
**Failure paths:** An unknown name, an extra field, a file path, broken text or an oversized message is refused with a plain reason.
**Criterion:** AC-009

### canvas/src/window/mac_menu.rs
**Purpose:** Build the Mac menu bar, so copy, paste, hide, close and quit work with their usual keys.
**Split justification:** It talks to the Mac menu system only; the window file holds the web view and its messages.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "setMainMenu" ui/src voice_rs/src platform/macos/src` finds only install_edit_menu in ui/src/native/panel.rs: a hidden Edit menu without Quit or Hide, inside the pill program that the window replaces, so the window must not depend on it.
**Failure paths:** Off the main thread no menu is made; quitting with no window in front still asks the page to save first.
**Criterion:** AC-007

### canvas/src/window/self_check.rs
**Purpose:** Run --check: press each top button, collect page errors, print the result and end.
**Split justification:** Only used for checking, apart from the normal window.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files tests/ui/native` shows pill-only screen tests that cannot drive a web page.
**Failure paths:** A page that never reports ready ends with an error after a fixed wait instead of hanging.
**Criterion:** AC-007

### canvas/src/workspace_file.rs
**Purpose:** Load and save the canvas workspace, preferences and rule links in their own file, whole or not at all.
**Split justification:** The canvas file is apart from the rules file and has its own format.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn write_temp" core/src/store/atomic.rs` shows the atomic save this reuses.
**Failure paths:** A missing file starts fresh; a broken one is kept beside it and reported; a failed save keeps the old file.
**Criterion:** AC-010

### canvas/src/rule_publishing.rs
**Purpose:** Hand a finished canvas rule to the blocker, change it, turn it on or off, or remove it, always through the seal check.
**Split justification:** Joins the translator, the seal check and the links; each of those has its own file.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn save_over" core/src/store/atomic.rs` shows the compare-then-save step this uses.
**Failure paths:** A refusal, a busy lock or a changed file leaves the rules file as it was and returns the reason for the screen.
**Criterion:** AC-011, AC-012

### canvas/src/rule_status.rs
**Purpose:** Report whether each handed-over rule is blocking now and how much time or how many sessions are left.
**Split justification:** Read-only and polled often, so it stays apart from saving.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn compute_countdowns" core/src/domain/usage_eval.rs` shows the shared calculation this calls.
**Failure paths:** A missing usage file counts as nothing used; an unreadable rules file is reported, never shown as fully free.
**Criterion:** AC-014

### canvas/src/rule_translation/mod.rs
**Purpose:** Turn one canvas rule into a Leko rule, or list every part the blocker cannot carry out.
**Split justification:** The one entry point; the three part readers sit beside it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn validate" core/src/models` shows the shared rule check the result must pass.
**Failure paths:** Any unsupported part stops the hand-over of the whole rule and is named; nothing is dropped in silence.
**Criterion:** AC-012, AC-013

### canvas/src/rule_translation/target_parts.rs
**Purpose:** Read the app, website, topic and device parts, and turn app names into installed app ids.
**Split justification:** What a rule covers is apart from when it runs and how it is locked.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn" core/src/app_catalog/mod.rs` shows the installed-app lookup this reuses.
**Failure paths:** An app that is not installed or matches two apps is named; an empty field asks for a value.
**Criterion:** AC-012, AC-013

### canvas/src/rule_translation/timing_parts.rs
**Purpose:** Read the schedule, Pomodoro, time limit and session limit parts.
**Split justification:** Times and limits have their own number checks.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "enum TimeBasedSchedule" core/src/models` shows the schedule forms this fills in.
**Failure paths:** A time, day list or number outside the allowed range is named instead of being rounded.
**Criterion:** AC-012

### canvas/src/rule_translation/pass_seal_parts.rs
**Purpose:** Read the pass, seal and penalty parts, and hash a password before it leaves this step.
**Split justification:** Passes and seals carry the secrets and have the most unsupported forms.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "with_hashed_password" core/src` shows the shared hashing this calls.
**Failure paths:** A partner seal, a second pass or another preview-only form is named; an empty password is refused.
**Criterion:** AC-012

## Canvas window shell: the page

### canvas/ui/index.html
**Purpose:** The page markup of the canvas: top bar, side menu, board and Rule Details, with links to each style and script.
**Split justification:** Markup only; styles, scripts, pictures and fonts are separate files.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.html" src docs` shows only the block page and one mockup, neither is the canvas.
**Failure paths:** A missing script shows a page error that --check reports; an empty canvas shows the start page.
**Criterion:** AC-005, AC-006, AC-007

### canvas/ui/assets/icon-shapes.js
**Purpose:** Hold the icon outlines and brand marks that the page draws, with no model logos.
**Split justification:** Picture data is apart from the code that uses it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows the block page pictures only, no icon map.
**Failure paths:** An unknown icon name falls back to the page's plain default shape, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/styles/base-page.css
**Purpose:** Colors, fonts and the page frame of the canvas, in the original order.
**Split justification:** The first cut of the original style sheet at its own comment line.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** A font or picture that does not load falls back to the system font and the plain background color.
**Criterion:** AC-006

### canvas/ui/styles/rule-parts.css
**Purpose:** The look of the draggable rule parts and their joints.
**Split justification:** The parts section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** An unknown part kind keeps the neutral part color, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/glass-theme.css
**Purpose:** The glass panels, blur and background picture of the canvas.
**Split justification:** The glass section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** With reduced transparency the panels stay readable on their solid color.
**Criterion:** AC-006

### canvas/ui/styles/floating-controls.css
**Purpose:** The zoom controls, menus and toasts, without the removed chat dock.
**Split justification:** The floating-controls section of the original style sheet after the dock rules are gone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** A menu near an edge stays inside the window, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/styles/board-fields.css
**Purpose:** The look of the board, value chips and input fields.
**Split justification:** The board section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** A long value is cut with dots inside its chip, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/rule-details.css
**Purpose:** The look of the right-hand Rule Details panel.
**Split justification:** The details section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** On a narrow window the panel folds over the board, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/pass-cards.css
**Purpose:** The look of the pass cards, community catalog and page footer.
**Split justification:** The last section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** An empty catalog keeps its message readable, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/enforcement-note.css
**Purpose:** The look of the not-wired-yet badge, the hand-over buttons and the greyed-out Undo and Redo.
**Split justification:** New looks only, so the original style files stay an exact copy.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** The note uses an icon and words, so it reads without its color.
**Criterion:** AC-007, AC-012

### canvas/ui/scripts/parts/part-specs.js
**Purpose:** The list of rule parts with their fields and default values.
**Split justification:** One cut of the original script; data apart from drawing.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An unknown part in an old file is kept as a legacy part, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/community-packs.js
**Purpose:** The ready-made packs shown in the community catalog.
**Split justification:** Catalog data is apart from the catalog page that shows it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A pack with an unknown part is shown with that part as legacy, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/rule-names.js
**Purpose:** Work out a readable default name for a rule from its parts.
**Split justification:** Naming is its own small job in the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A rule with no values gets the plain default name, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/mod-specs.js
**Purpose:** The list of mods and the parts each one fits on.
**Split justification:** Mod data is apart from the part list so each stays small.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A mod dropped on a part it does not fit is refused, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/pass-and-seal-specs.js
**Purpose:** The list of passes and seals with their fields.
**Split justification:** Pass and seal data is apart from the part list so each stays small.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A field with no value shows its default, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/workspace/page-basics.js
**Purpose:** The small page tools every other script uses: finding elements, icons, toasts and saved values.
**Split justification:** It must load before the rest, so it stands alone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A saved value that cannot be read falls back to the default and the page still opens.
**Criterion:** AC-006, AC-010

### canvas/ui/scripts/workspace/spaces-store.js
**Purpose:** Hold the spaces and rules in memory, with undo, redo and saving.
**Split justification:** The page's state is apart from what draws it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A failed save shows a message and keeps the state on screen; undo with no history does nothing.
**Criterion:** AC-007, AC-010

### canvas/ui/scripts/workspace/rule-list.js
**Purpose:** Draw the list of rules and the menus of the workspace.
**Split justification:** The list view is apart from the state it shows.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An empty space shows the start hint, as in the original.
**Criterion:** AC-006, AC-007

### canvas/ui/scripts/drawing/piece-shapes.js
**Purpose:** Draw the outline and body of each rule part.
**Split justification:** Shape drawing is one section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An unknown part draws as a neutral piece, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/drawing/value-chips.js
**Purpose:** Draw and edit the values inside a part, such as times, days, apps and sites.
**Split justification:** Value editing is one section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A wrong value is refused and the old one stays, as in the original.
**Criterion:** AC-006, AC-013

### canvas/ui/scripts/drawing/rule-links.js
**Purpose:** Draw the lines between connected rules.
**Split justification:** Link drawing is one section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A link to a deleted rule is not drawn, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/details/story-reader.js
**Purpose:** Read a rule into the plain steps that Rule Details explains.
**Split justification:** Reading a rule is apart from the wording and the drawing.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A half-made rule lists what is missing, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/details/story-words.js
**Purpose:** The sentences that Rule Details uses for each step.
**Split justification:** Wording is apart from the reader so it is easy to change.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A missing value shows its placeholder word, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/details/rule-story.js
**Purpose:** Draw the Rule Details panel from the read steps and sentences.
**Split justification:** Drawing the panel is apart from reading the rule.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** With no rule picked the panel shows its empty message, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/canvas/pass-parts.js
**Purpose:** Draw the passes and seals that hang on a rule.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An unknown pass is drawn as a legacy part, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/canvas/rule-drawing.js
**Purpose:** Draw every rule on the board and bring a picked one into view.
**Split justification:** One section of the original script, without the dock's reserved space.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A rule outside the board is moved back into reach, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/scripts/canvas/community-catalog.js
**Purpose:** Show the community catalog and add a picked pack to the canvas.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A search with no match shows the empty message, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/canvas/part-drops.js
**Purpose:** Decide where a dragged part may land and join it there.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A drop on a place that does not fit puts the part back, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/controls/space-menu.js
**Purpose:** The spaces menu: add, rename, switch, copy and delete a space or rule.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** Deleting a rule the blocker enforces asks the seal check first and keeps the rule on a refusal.
**Criterion:** AC-006, AC-011

### canvas/ui/scripts/controls/part-dragging.js
**Purpose:** Follow the pointer and keyboard while parts and rules are moved.
**Split justification:** One section of the original script, without the dock's clicks.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A cancelled drag puts everything back, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/scripts/controls/workspace-file.js
**Purpose:** Import and export the workspace as a JSON file the user picks.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A file that is not a Leko workspace is refused and the canvas stays as it was.
**Criterion:** AC-007, AC-010

### canvas/ui/scripts/controls/page-actions.js
**Purpose:** Connect each button and shortcut of the page to its action.
**Split justification:** One section of the original script, without the message box.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A button with no action does nothing and raises no page error.
**Criterion:** AC-005, AC-007

### voice_rs/tests/lock_reach/mod.rs
**Purpose:** Say which packages in the lock file the programs other than the canvas window can reach, so the old checks still catch a package added to them.
**Split justification:** Four existing test programs ask the same question; one copy keeps them agreeing.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n lock_packages voice_rs/tests` shows two copies that compare the whole lock file and cannot tell whose package is new.
**Failure paths:** An empty or unreadable lock file fails the test instead of passing it.
**Criterion:** AC-015

### canvas/ui/scripts/controls/start-page.js
**Purpose:** Draw the page once everything has loaded.
**Split justification:** It must load last, so it stands alone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A broken saved canvas opens a fresh board with a message, and the broken file is kept.
**Criterion:** AC-007, AC-010

### canvas/ui/scripts/window/rust-bridge.js
**Purpose:** Send the named requests to Rust and hand back the answers, with a browser copy when Rust is not there.
**Split justification:** New code; the only script that talks to Rust.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A request with no answer fails after a fixed wait with a message; page errors are passed to Rust.
**Criterion:** AC-007, AC-009

### canvas/ui/scripts/window/app-suggestions.js
**Purpose:** Suggest installed Mac apps while the user types in an app field.
**Split justification:** New code; apart from the copied value fields.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** With no app list the field works as plain text, as before.
**Criterion:** AC-013

### canvas/ui/scripts/window/enforcement-note.js
**Purpose:** Show the hand-over buttons, the not-wired-yet note and the live time left in Rule Details.
**Split justification:** New code; apart from the copied details panel.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A refusal shows its reason beside the button; with no status the note says the state is unknown.
**Criterion:** AC-011, AC-012, AC-014

### canvas/ui/scripts/window/top-buttons.js
**Purpose:** The icon buttons for Undo, Redo, New rule and templates, Import and export, and Settings.
**Split justification:** New code; it gives a home to the controls of the removed dock menu.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** Undo and Redo are greyed out with no history; each button has a name for screen readers.
**Criterion:** AC-007
