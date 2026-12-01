# Decision page: native-leko-daily-driver

These are the choices only you can make. Each has one recommendation so you can approve the page as-is or tell me which line to change. No code has been written.

1. Canonical interface: `leko agent install`, `uninstall`, and `status`, or a new top-level `leko install` and `leko uninstall`? Recommended: keep `leko agent` as canonical and add thin shell wrappers, because the CLI vocabulary already exists and stays testable.

2. Plist ownership: should the Rust CLI generate all three plists, or should shell scripts own them? Recommended: Rust CLI, because one canonical implementation can be dry-run and temp-dir tested.

3. Binary installation: symlinks or copies into the configured `--bin-dir`? Recommended: symlinks, so a rebuild is reflected without reinstalling.

4. Settings reload: extend the existing 250 ms pill poll to all four fields, or add a file watcher? Recommended: extend the poll, because it already exists and adds no dependency.

5. Anchor behavior: preserve custom Move Mode coordinates on every config change, or snap on explicit anchor change? Recommended: preserve coordinates for theme, quiet timer, and threshold, but snap to the new corner when an anchor change is explicitly requested.

6. Voice routing: deterministic intents or LLM routing for the five settings phrases? Recommended: deterministic intents, because these are closed-choice values that must never reach the model.

7. Test hooks: rely on `HOME` override only, or add explicit `--launch-agents-dir`, `--bin-dir`, and daemon-port hooks? Recommended: explicit hooks, because idempotence and port-safety tests cannot be expressed with `HOME` alone.

8. New file placement: `cli/src/commands`, `cli/src/services`, `cli/tests`, `tests/ui`, and `tests/python/cli` are all at 8 entries. Recommended: put new Rust modules in a feature-named folder under `cli/src/` and add assertions to existing full test files rather than creating new files there.

9. LaunchAgent recovery: KeepAlive for all three services with throttled restarts, or only the enforcer as today? Recommended: all three with throttled restarts, because a daily driver should recover from crashes without a tight loop.

10. Uninstall scope: remove exactly the plists, symlinks, and native-messaging manifests install created, or remove all Leko files? Recommended: remove exactly what install created, so unrelated user state is preserved.
