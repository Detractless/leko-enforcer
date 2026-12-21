# F4 real-seal-proofs-and-passes: decisions

Contract draft: `real-seal-proofs-and-passes.md` (17 criteria, Domains: cli, data). No code changed on main.
Reply "approve all" to take every recommended answer, or name the number you want changed.

## What the probe found
- Typing, task, password and verifier seals open with self-claimed `--proof-*` flags. No real program uses them; only tests do.
- Countdown, edit-window and active-schedule seals can never open today (start time never saved, `edit_window_ok` hard-coded false, buffer unused). A voice "seal" is a permanent lock.
- Queued edits: `--at` makes them due, any due edit opens every weakening, and due edits are never applied.
- The partner password is stored raw and never compared.
- `request-pass` grants Typing, Physical, Mental and Verifier passes at once; `--pass` and `--elapsed-seconds` let the caller make up a pass or focus time.
- The daemon ignores passes, so an earned pass does nothing in the browser.

## Decisions (recommended answer first)
1. **Self-claimed flags:** remove them (exit 2 with usage). An env-var switch is as easy to set as a flag.
2. **`--at` and `--zone`:** refused on every command that can unlock; kept on read-only ones. Tests use in-process clock seams.
3. **Countdown start:** `leko request-unseal RULE` and Maeve "start unlock for RULE" save the start time. A request expires 24 h after it becomes due; asking twice keeps the first start.
4. **Clock tricks:** measure waits with the uptime clock on the same boot, and refuse unlocks if the wall clock is over 2 min behind the last seen time.
5. **Queued edits:** only the matching due edit lands, and the enforcer applies it by itself.
6. **Typing:** Leko prints a random challenge on stderr, reads stdin, one use, 10 min life, refused faster than 15 characters per second (human typing pace, not AI model speed). Pill entry comes later.
7. **Password hash:** PBKDF2-HMAC-SHA256, 600000 rounds, random salt, constant-time compare, 5 wrong tries lock 15 min. All crates already in Cargo.lock, so it builds offline.
8. **Old raw passwords:** checked once and rehashed. Live rules.json has 0 rules, so little is at stake.
9. **Task seal:** a verifier-spec task runs for real; a free-text task means typing the task text back.
10. **Custom verifier:** run the rule's own pinned addon only; prompt recipes refused; no addon means the fallback seal, never "unlocked".
11. **Physical and Mental passes:** refused with a plain message until a real check exists.
12. **Daemon and passes:** `/api/policy` lifts a rule only while its earned pass is active.

## Risks
- A local user can still script the terminal, or edit files with admin rights. This raises the cost from one flag to real effort; it is not proof against admin.
- 2 Python tests and about 4 Rust test files that pass the removed flags must change in the same work.
- Folders `core/tests` and `cli/tests` are full, so `native_passes.rs` and `pass_request.rs` move into new `proof_checks/` and `proof_flows/` folders.

## To start
`/contract open real-seal-proofs-and-passes`
