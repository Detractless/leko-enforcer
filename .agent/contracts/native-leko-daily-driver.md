# Contract: native-leko-daily-driver

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every placeholder is replaced with real text. `/contract open native-leko-daily-driver` refuses a contract that is not complete.

## Goal

Leko runs as a macOS daily driver without manual Terminal commands: one canonical install manages the enforcer, local daemon, and pill services. Settings can be changed through the CLI or by voice, and the pill applies them without a restart.

## Domains

Domains: cli, ui, data

## Acceptance criteria

- AC-001: `leko agent install`, `uninstall`, and `status` manage one canonical set of three LaunchAgents: `com.leko.enforcer` running `leko enforce --pill-events`, `com.leko.daemon` running the local daemon on 127.0.0.1:8765, and `com.leko.pill` running the configured Python venv with `voice.session.runtime --ui` and Kroko defaults, with `LimitLoadToSessionType` set to `Aqua` and the venv and Kroko environment variables present at login.
  - evidence: `cli/tests/arguments.rs "agent subcommands manage three launch agents"`
  - breaker: One service is missing, the enforcer plist lacks `--pill-events`, or the pill plist omits the configured venv or Kroko defaults.
- AC-002: `leko agent install` is preview-by-default, applies only with `--write`, is idempotent on repeat, writes plists atomically, and refuses to overwrite unrelated files.
  - evidence: `cli/tests/arguments.rs "agent install is idempotent and preview by default"`
  - breaker: A dry preview mutates LaunchAgents, a second install changes bytes, or a partial write leaves a broken plist.
- AC-003: Deterministic test hooks redirect LaunchAgent writes, binary installation, and daemon port without touching real `~/Library/LaunchAgents`, live services, or port 8765.
  - evidence: `cli/tests/guardrails.rs "agent tests never touch launch agents or live port"`
  - breaker: An automated test writes into the real LaunchAgents folder, launches a service, or binds 8765.
- AC-004: A single clean install entry point places `leko` and `leko-pill` on a configurable `--bin-dir` with symlinks, loads the three services, and an uninstall entry point removes exactly what install created.
  - evidence: `cli/tests/arguments.rs "install entry point places binaries on configured bin dir"`
  - breaker: Binaries are copied and go stale, a custom bin directory is ignored, or uninstall removes unrelated files.
- AC-005: A CLI settings command reads and atomically updates `pill-config.json` for theme, anchor, quiet timer, and timer threshold, with `--json` output and no partial writes.
  - evidence: `cli/tests/output_modes.rs "pill config command reads and writes atomically"`
  - breaker: A bad update truncates the file, `--json` emits prose, or a repeated update is not idempotent.
- AC-006: `leko-pill` hot-reloads theme, quiet timer, and timer threshold from `pill-config.json` without restarting, while preserving custom Move Mode coordinates.
  - evidence: `tests/ui/test-pill-states.mjs "pill config hot reload preserves custom position"`
  - breaker: A theme or quiet-timer change relaunches the pill or discards a custom position.
- AC-007: An explicit anchor change clears any saved Move Mode coordinates so the 250 ms poll snaps cleanly to the requested corner, while theme-only, quiet-timer-only, and threshold-only changes leave the saved coordinates untouched.
  - evidence: `tests/ui/test-pill-move-mode.mjs "anchor change snaps and other settings preserve position"`
  - breaker: Changing theme moves the pill, or an anchor change keeps the old coordinates.
- AC-008: Maeve routes the deterministic phrases for light pill, dark pill, quiet timer on, quiet timer off, and moving the pill to a named corner to the settings command with validated values.
  - evidence: `tests/python/routing/test_voice_native_commands.py "voice phrases route to pill config commands"`
  - breaker: A phrase falls back to a generic reply, reaches the LLM, or writes an invalid enum.
- AC-009: Every touched file is strictly under 350 lines, every touched directory has at most 8 immediate entries, and no touched file contains an em dash.
  - evidence: `tools/contract-runtime/check_structure.py:11`
  - breaker: A new command file lands in a full directory, a file reaches 350 lines, or an em dash enters guarded code.
- AC-010: Protected paths stay byte-identical, including `src/daemon/`, `src/blocker-extension/`, `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, and `voice/normalization/`, and the protected digest is unchanged.
  - evidence: `tests/python/cli/test_native_passes.py "protected paths stay byte identical"`
  - breaker: A protected path changes or the digest test is repinned.
- AC-011: `shadow_mode: false` and the non-overridable `nsfw` safety policy remain unchanged.
  - evidence: `tests/python/cli/test_enforcement_loop.py "safety policy stays unchanged"`
  - breaker: A daily-driver change weakens the local safety configuration.
- AC-012: `voice/session/runtime.py` stays at or below 349 lines and the CLI settings and service changes do not alter the verified block handoff or spoken block copy paths.
  - evidence: `tests/python/cli/test_blocked_page.py "block handoff and spoken copy stay verified"`
  - breaker: A settings edit breaks the handoff, changes approved copy, or pushes runtime.py past 349 lines.

## Checklist coverage

- CLI-1: Agent and settings commands print usage and exit non-zero on wrong or missing arguments -> criterion:AC-001
- CLI-2: Results go to stdout, errors to stderr, and `--json` stays machine readable -> criterion:AC-005
- CLI-3: Repeated install, uninstall, and settings writes are safe and say what happened -> criterion:AC-002
- UI-1: Settings changes show clear applied, pending, and error states in the pill or CLI output -> criterion:AC-006
- UI-2: All settings changes are available through CLI and voice without a mouse -> criterion:AC-008
- UI-3: Theme and anchor changes stay readable at the smallest and largest supported window sizes -> criterion:AC-007
- DATA-1: Plists and pill-config writes use temp file and rename so a crash leaves the old file readable -> criterion:AC-002
- DATA-2: A missing or corrupt pill-config is reported plainly and defaults are used without overwriting user data -> criterion:AC-005
- DATA-3: An older pill-config with a subset of keys still loads using current defaults -> criterion:AC-005

## Edge cases

- `--write` is omitted on install, so no LaunchAgent or binary path changes -> criterion:AC-002
- A LaunchAgent plist already exists with unrelated contents and install refuses to clobber it -> criterion:AC-002
- A settings update provides an invalid theme or anchor value and is rejected before writing -> criterion:AC-005
- The pill is in Move Mode with custom coordinates and only the quiet timer changes -> criterion:AC-006
- A voice phrase names a corner the CLI does not support and is rejected with a spoken error -> criterion:AC-008
- The daemon port 8765 is already in use during a headless test and the test skips instead of binding it -> criterion:AC-003
- A corrupt pill-config is present at pill startup and defaults are applied without overwriting it -> criterion:AC-005

## Out of scope

- No changes to `src/daemon/`, `src/blocker-extension/`, `src/page-regions/`, `enforcers/`, `voice/audio_io/`, or `voice/normalization/`.
- No `.pkg` builder or code signing; this milestone manages files and launchd services only.
- No LLM routing for settings; all five phrases are deterministic.
- No new speech model, no new recognition engine, and no change to approved block wording.
- No live LaunchAgent, live service, or port 8765 mutation during automated tests.
- No Windows or Linux daily-driver support.

## Decisions

- Make the Rust CLI the owner of plist generation and launchd wiring, with thin shell wrappers | One canonical implementation is easier to test than duplicated scripts | REVERSIBLE
- Keep `leko agent install`, `uninstall`, and `status` as the canonical interface and add thin `install.sh` and `uninstall.sh` wrappers | Preserves existing CLI vocabulary and gives a simple user entry point | REVERSIBLE
- Extend the existing 250 ms pill settings poll to reload all four fields instead of adding a file watcher | No new dependency and the poll already exists | REVERSIBLE
- Snap to a corner only when an anchor change is explicitly requested, and preserve coordinates for every other settings change | Matches the current Move Mode contract | REVERSIBLE
- Use deterministic voice intents for all five settings phrases | Settings are closed-choice values and must not reach the LLM | REVERSIBLE
- Add explicit test hooks for LaunchAgent directory, bin directory, and daemon port | HOME-only redirection is too coarse for idempotence tests | REVERSIBLE
- Place new Rust modules in a feature-named folder and add assertions to existing full test files | cli/src/commands, cli/src/services, cli/tests, tests/ui, and tests/python/cli are already at 8 entries | REVERSIBLE
- Install binaries as symlinks into the configured bin directory | Avoids stale copies after a rebuild | REVERSIBLE
- Give all three LaunchAgents KeepAlive with throttled restarts | A daily driver should recover after a crash without a tight loop | REVERSIBLE
