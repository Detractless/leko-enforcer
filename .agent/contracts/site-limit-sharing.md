# Contract: site-limit-sharing

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
A website time-limit rule with two or more sites can either share one limit across all its sites or give each site its own full limit, for example 5 minutes each for chatgpt.com, gemini.google.com and claude.ai.

## Domains
Domains: ui, data

## Acceptance criteria
- AC-001: A time-limit rule has a sharing setting, "shared" or "separate"; a rule saved before this change loads as "shared" and works exactly as it does today.
  - evidence: core/tests/limit_sharing.rs "old_rules_load_as_shared"
  - breaker: the new field is required, so an old rules.json fails to load or its rules come back as separate.
- AC-002: With "separate", each site has its own full limit: 5 minutes on chatgpt.com leaves gemini.google.com with all 5 of its minutes.
  - evidence: core/tests/limit_sharing.rs "separate_limits_count_each_site_alone"
  - breaker: time is still added to the rule's single counter, so one site uses up the others.
- AC-003: With "shared", every site of the rule still draws from one counter.
  - evidence: core/tests/limit_sharing.rs "shared_limit_counts_all_sites_together"
  - breaker: shared rules are switched to per-site counting by mistake.
- AC-004: With "separate", when one site runs out only that site is blocked; the rule's other sites stay open.
  - evidence: daemon/tests/limit_sharing.rs "only_the_spent_site_is_blocked"
  - breaker: the daemon still adds every site of the rule to the block list when one runs out.
- AC-005: With "separate", the countdown on each site shows that site's own time left.
  - evidence: daemon/tests/limit_sharing.rs "time_left_is_per_site_when_separate"
  - breaker: /api/time-left still answers with the rule's shared count.
- AC-006: The usage file written before this change still loads with today's counts, and per-site counts are saved with the same write-then-rename save, so a crash leaves the last good file.
  - evidence: core/tests/limit_sharing.rs "old_usage_file_still_loads_and_saves_safely"
  - breaker: the file version or shape changes so the old file is dropped and today's used minutes reset to zero.
- AC-007: During voice setup, the question "Should these sites share one limit, or each get their own?" comes right after the limit amount, only when the rule has two or more websites, and the answer is saved on the rule.
  - evidence: voice_rs/tests/setup_dialogue/limit_sharing.rs "sharing_question_only_for_two_or_more_sites"
  - breaker: the question is asked for a one-site rule, or the answer is not written to the saved rule.
- AC-008: The Rule Form shows "Limit: Shared" or "Limit: Separate" for such a rule, and the user can change it by editing the rule.
  - evidence: voice_rs/tests/rule_cards/limit_sharing_form.rs "rule_form_shows_and_edits_sharing"
  - breaker: the form has no field for it, or an edit leaves the old setting in place.

## Checklist coverage
- UI-1 -> criterion:AC-008
- UI-2 -> criterion:AC-007
- UI-3 -> criterion:AC-008
- DATA-1 -> criterion:AC-006
- DATA-2 -> out-of-scope: a corrupt usage file is handled as it is today (version check in usage_state.rs); this feature only adds keys inside the same file.
- DATA-3 -> criterion:AC-001

## Derived checklist
Not used: Domains is ui, data.

## Edge cases
- a rule saved before this change has no sharing field -> AC-001
- the usage file from yesterday's version is on disk at upgrade -> AC-006
- a separate rule is switched back to shared mid-day -> AC-003
- a rule with one website -> AC-007
- the same site appears in two rules, one shared and one separate -> AC-004
- the app crashes half-way through saving usage -> AC-006
- visit limits and app rules with several apps -> out-of-scope: this round covers website time limits only.

## Out of scope
- Visit (session) limits per site.
- Per-app limits for app rules.
- Changing rule-011 or any existing rule by itself; the user picks the setting.

## Decisions
- Field `sharing` on the time limit, values `shared` and `separate`, default `shared` | old rules keep today's behavior | REVERSIBLE
- Website time limits only this round | the request was about websites; visit and app limits can follow | REVERSIBLE
- Counter key is the rule id for shared and `rule_id::site` for separate, in the same usage file and version | old files load as they are | REVERSIBLE
- Switching from separate to shared mid-day starts the shared count from the rule's existing counter | no time is wiped or added by a switch | REVERSIBLE
- The question comes right after the limit amount | it is about that amount, so it reads naturally there | REVERSIBLE
