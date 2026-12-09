# Decisions: universal-browsers-zero-rules-snail

Contract name shortened from `universal-browsers-zero-defaults-and-snail` (the tool allows 40 characters at most).

## What the read-only probes found

**Live Vivaldi (ps, lsappinfo).** The main process (pid 83006, ppid 1) is `com.vivaldi.Vivaldi`. All 29 helpers have ppid 83006. Chrome-style browsers start the native host from the main process, so leko-nmh's parent resolves to Vivaldi in 1 step. Helper ids (`.helper`, `.helper.renderer`) fold into the main app. Vivaldi is installed twice (`/Applications` and `~/Applications`, the running copy), both with the same bundle id.

**App scan with the 16-name list turned off.**

| Result | Apps |
|---|---|
| Browser | Vivaldi (both copies, Chromium); ChatGPT.app (`com.openai.codex`, Codex Framework + helpers + http/https) |
| Skipped, Electron | Antigravity, Claude, Cursor, LM Studio, T3 Code |
| Skipped, CEF | LockDown Browser, Koharu |
| Skipped, menu bar | Google Drive, Token Monitor, Claude Code URL Handler, helper apps |
| Skipped, system | every com.apple app (Safari is found by the list only) |

0 desktop, CEF or system apps were flagged by mistake. Every real browser was found.

**Data roots (Application Support, depth 1 to 3).**

| Result | Folder |
|---|---|
| Root | Vivaldi (has NativeMessagingHosts), Google/Chrome (leftover, Chrome not installed), Codex (ChatGPT), Respondus LockDown Browser/cefcache |
| Rejected | Token Monitor, Cursor, Claude, t3code-v2, t3code-custom, Antigravity |
| Skipped | Vivaldi-headless/scoped_dir* temp profiles |

No Mozilla folder exists.

**nsfw and streaming today.** They are hard-wired on in 5 places: glide `website_verdict.rs:183-215`, daemon `evaluate.rs:176-188`, CLI `packs.rs:18` (refuses them), voice `resolve.rs:64`, and the guard (`guard_arming.rs:8`).

**policy.rs bug.** It reads `websites` and `allow_only` (`:212`, `:229`), but rules store `sites` and `allowed_sites`, so `blocked` is always empty. It is also a map, while `background.js:206` loops over it like a list.

**Loading screen.** The text is in `inspection_curtain.js:27,98` and `content.js:263`. Both digest tests (`cli/tests/guardrails.rs`, `core/tests/native_shape.rs`) change, and the file count goes from 25 to 26.

## Choices (recommended answer first)

1. **ChatGPT.app counts as a browser?** Yes. It is a full Chromium browser. Whenever a rule is on, it gets the 30 s warning unless the Leko extension is running in it. *Guess:* it may not accept extensions. If not, it closes whenever blocking is on.
2. **Turn nsfw or streaming on for this Mac during the update?** No. Both start off as you asked. You turn them on with `leko enable-pack nsfw` or by telling Maeve.
3. **Can allow-packs override streaming too?** No. Neither nsfw nor streaming can be overridden, the same as today.
4. **Which packs can seals protect?** Only nsfw and streaming. Other packs keep working as they do now.
5. **Count background or headless browsers?** No. Only regular windowed apps count, so test tools are never closed.
6. **Write manifests into leftover roots (old Chrome data, CEF cache)?** Yes. An extra file does no harm; a missing one leaves a way around blocking.
7. **How often to rescan?** Once per newly seen unprotected browser, and at most every 30 s.
8. **Spoofing by a purpose-built fake app?** Out of scope for now. The browser is identified by the OS, not by the message.
9. **Zero rules means no glide call?** Yes. The page check returns at once, and the 110 ms delay keeps the snail from flashing.
10. **Snail file and font?** A new `snail-loader.js` loads before the cover script. The font loads through the FontFace API, because Chrome ignores `@font-face` inside the cover's shadow root.
11. **Status text after "Almost ready..."?** It stays on that line instead of looping.

## Before the reload
Vivaldi is reloaded once, after this contract is merged. At that point the extension id becomes `oaiakfeklaidbelpgifljbahpkchfpfo`, and repair writes the manifests for every root.
