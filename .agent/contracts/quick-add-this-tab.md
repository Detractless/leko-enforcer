# Contract: quick-add-this-tab

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
From the pill, by voice or typing, the user can block the site in the front browser tab in one turn ("Block this tab for an hour") or add it to an existing rule ("Add this site to Social"). The domain comes from the daemon's `/api/active-site`, and if there's no domain Leko falls back to the normal site question. The browser extension is not changed.

## Domains
Domains: web

## Acceptance criteria
- AC-001: With a browser in front and youtube.com as the active site, "Block this tab for an hour" saves one website rule for youtube.com in one turn. The same works with "Block this site for 2 hours", "block this tab for 90 minutes" and the same words typed.
  - It uses the same schedule the `ask_schedule` step builds for that length today.
  - The rule gets the suggested name and the default penalty from rule setup.
  - The reply names the domain and the length, with the chips `Undo` and `Show Rules`.
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "block_this_tab_for_an_hour_saves_one_rule_in_one_turn"`
  - breaker: the one-shot phrase starts the full setup flow, or saves the rule for the browser app instead of the site.
- AC-002: "Block this tab" or "Block this site" with no length starts a website rule draft with the active domain already filled in and opens `ask_schedule` ("What schedule should I use for youtube.com?").
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "block_this_tab_without_a_length_asks_for_the_schedule"`
  - breaker: the draft opens at `pick_site` even though the domain is known.
- AC-003: "Add this site to Social" or "Add this tab to Social" adds the active domain to the existing website rule Social through `Edit::Sites`, only when `core::allow_edit` allows it. The reply confirms, with the chips `Undo` and `Show Rules`. When `allow_edit` refuses, the seal reply is given and the rule is unchanged.
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "add_this_site_to_a_rule_goes_through_allow_edit"`
  - breaker: the site is written into a sealed rule without asking `allow_edit`.
- AC-004: The add command handles three special cases:
  - If the domain is already in the rule, the reply is "youtube.com is already in Social." and nothing changes.
  - If no rule matches the name, Maeve asks which rule and shows the rules picker.
  - If the named rule is an app rule, Maeve says it holds apps, not websites, and nothing changes.
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "add_this_site_handles_duplicates_unknown_rules_and_app_rules"`
  - breaker: a site is added twice, or added into an app rule.
- AC-005: In these cases every quick-add phrase falls back to the normal site question (`pick_site` with the `picker_a2` card), with no error and nothing saved:
  - no browser is in front;
  - the daemon doesn't answer within 300 ms;
  - `/api/active-site` has `domain: null`;
  - the domain is not a web address.
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "no_active_domain_falls_back_to_the_site_question"`
  - breaker: a stopped daemon turns "Block this tab" into an error reply.
- AC-006: `Undo` after a quick-add removes exactly what it added (the new rule, or the one added site) and nothing else.
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "undo_removes_exactly_what_quick_add_added"`
  - breaker: Undo after "Add this site to Social" deletes the whole rule.
- AC-007: Saying "Block this tab for an hour" again while a quick rule for the same domain is still active replies "youtube.com is already blocked until 3:40 PM." and saves no second rule.
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "saying_it_twice_saves_one_rule"`
  - breaker: each repeat saves another rule for the same site.
- AC-008: `src/blocker-extension/**` stays byte-for-byte the same, so `PROTECTED_DIGEST` in `cli/tests/guardrails.rs` is unchanged and its guard test still passes.
  - evidence: `voice_rs/tests/quick_add_tab/main.rs "the_extension_and_protected_digest_stay_unchanged"`
  - breaker: a popup or a new message is added to the extension in this wave.

## Checklist coverage
- WEB-1 -> criterion:AC-005
- WEB-2 -> criterion:AC-005
- WEB-3 -> criterion:AC-007

## Edge cases
- The active site is `www.YouTube.com/watch?v=1`: it is saved as `youtube.com` -> AC-001
- "Block this tab for until 25:99": the existing "I couldn't read that length" reply, and nothing is saved -> AC-001
- The pill is the front app right after the browser: the browser counts as in front because it was the last front app before the pill -> AC-005
- "Add this site to Social" while Social has a seal on and adding is allowed: the site is added (adding a site is tightening) -> AC-003
- "Remove this site from Social" -> out-of-scope: removing loosens a rule and belongs to the Wave 2B seal work

## Out of scope
- A toolbar popup or any change in `src/blocker-extension/**` (Wave 3).
- Picking a site from a tab that isn't the front one.
- Removing sites by voice.

## Decisions
- Add one-shot voice/pill start phrases for blocking or adding the active tab, and leave the extension popup for Wave 3 (approved D11) | it closes the gap today without touching the protected digest | REVERSIBLE
- Read the domain from `/api/active-site` through the shared `TcpStream` client with a 300 ms timeout | one source of truth with the usage store, and no new crate | REVERSIBLE
- Count the browser as in front when it is the front app, or was the last front app before the pill | speaking to the pill can bring the pill forward | REVERSIBLE
- Use exactly the schedule `ask_schedule` builds for the spoken length | "for an hour" then means the same everywhere | REVERSIBLE
- A repeat while the quick rule is still active saves nothing and says when it ends | a second tap or a repeated phrase can't make a duplicate | REVERSIBLE
