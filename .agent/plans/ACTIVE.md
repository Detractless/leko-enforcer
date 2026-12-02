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
