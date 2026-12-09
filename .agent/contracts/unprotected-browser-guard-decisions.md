# F3 unprotected-browser-guard: decisions

Answer each with yes, or give a different choice. Each has a recommended answer.

1. **Protected path update for the extension.** A real heartbeat means editing `src/blocker-extension/background.js` and `manifest.json`. These tests lock that folder today:
   - `cli/tests/guardrails.rs:68` and `core/tests/native_shape.rs:59`: a SHA256 over 25 files. Both get the new approved digest.
   - `glide/tests/guardrails.rs:43`, `voice_rs/tests/guardrails.rs:46`, `daemon/tests/guardrails.rs:44`: `git diff main` must be empty. Each would allow only those 2 extension files.
   - `glide/tests/guardrails.rs:335` (F1 evidence): `git diff 8bcc68b` must not touch the extension. This would be narrowed to `glide/src/msi/` only.
   - `tests/js/website-rules-sync.test.mjs` keeps passing unchanged.
   - **Recommended: yes.** Only those 2 extension files may change.
2. **Safari.** No Leko Safari extension exists, so Safari can never send a heartbeat. **Recommended: Safari counts as unprotected and is closed after the countdown while the guard is armed.**
3. **Always armed.** Hard safety (adult content, video streaming) is always on, so including it means the guard never switches off. **Recommended: yes, always armed.** Together with item 2, Safari would effectively never stay open.
4. **Timings.** **Recommended:** 5 s heartbeat, 15 s freshness window, 20 s startup and wake grace, 30 s spoken countdown, 5 s before force-quit.
5. **Private windows.** **Recommended:** an extension that is not allowed in incognito counts as unprotected, and Maeve tells the user how to turn that on.
6. **Fixed extension id.** **Recommended:** pin it with a `key` in `manifest.json`, so native host manifests always match.
7. **Firefox.** **Recommended:** include it. Write the Mozilla native host manifest for it, using the extension's existing gecko id.
8. **Restart safety.** **Recommended:** save each countdown start, so restarting the enforcer resumes the time left. A corrupt save starts a fresh 30 s instead of closing at once.

Found during the probe (not fixed here; a guess until tested):
- The installed enforcer runs with no `--heartbeats` flag, so browser judging does nothing today (AC-016 fixes this).
- `daemon/src/policy.rs:212,229` reads the keys `websites` and `allow_only`, but rules save `sites` and `allowed_sites`. The extension's block list may always be empty. Worth its own small fix.
- The Python 72-file hash tests likely already fail, because only 25 files are tracked. They were left alone.
