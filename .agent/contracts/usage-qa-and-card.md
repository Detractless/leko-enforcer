# Contract: usage-qa-and-card

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The user can ask Maeve about their usage ("How much time did I spend on YouTube today?", "What did I use most this week?", "How much time is left on my limits?") and get exact answers from the local day files, with no Teacher call. "Show my usage" draws an inline monochrome Usage Card in the Wave 1.5 card shell, and the card settles to "Showed today's usage." when archived.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: `spent(target, period)` answers questions like "How much time did I spend on YouTube today?" from the `usage-days/` files, for example "You spent 1 hour 12 minutes on youtube.com today."
  - Targets can be apps (by display name) or sites (by domain or spoken name).
  - The periods are today, yesterday, this week (ISO week), the last 7 days and this month.
  - A spoken or typed question gives the same reply, with 0 Teacher calls.
  - evidence: `voice_rs/tests/usage_answers/main.rs "spent_answers_come_from_the_day_files_with_no_teacher_call"`
  - breaker: the question falls through to the Teacher, or an app's time is answered from the site map.
- AC-002: `top(period)` answers "What did I use most this week?" with the top 3 apps and the top site, plus their times, for example "Most this week: Vivaldi 6h 10m, Xcode 4h 2m, Slack 1h 30m. Top site: youtube.com 3h 5m."
  - evidence: `voice_rs/tests/usage_answers/main.rs "top_names_the_most_used_apps_and_the_top_site"`
  - breaker: browser time and site time are added together, so the browser outranks itself twice.
- AC-003: `left(rule)` answers "How much time is left on my limits?" with one line per Time Limit or Session Limit rule, read from its rule counter (for example "Social has 12 minutes left today. Games has 2 of 5 opens left this week.").
  - With no limits the reply is "You have no time or session limits."
  - A named rule ("How much time is left on Social?") answers only that rule.
  - evidence: `voice_rs/tests/usage_answers/main.rs "left_reads_each_limit_from_its_rule_counter"`
  - breaker: time left is worked out from the day files and disagrees with what enforcement will do.
- AC-004: "Show my usage", "How is my usage today?" and "How is my usage this week?" send one `usage_card` payload. Today is preselected, or 7 Days for "this week". Maeve's 12 pt takeaway line ("You've used your Mac for 3h 40m today.") sits above the 1 px hairline. The same words typed or picked as a chip give the same payload.
  - evidence: `voice_rs/tests/usage_answers/main.rs "show_my_usage_sends_one_usage_card_payload"`
  - breaker: the visual question gets only a spoken answer, or two payloads for one turn.
- AC-005: The live usage turn draws only the card, through `card_shell::compose()`:
  - 540 px wide at x = 20;
  - radii 10.5/10.5/10.5/2.5;
  - `p.bot_bubble` fill and a 1 px `p.bot_border` stroke;
  - no shadows and grey-only paint.
  - evidence: `ui/src/native/inline_rules/usage_card/usage_layout.rs "usage_card_uses_the_unified_shell_and_grey_only"`
  - breaker: the card draws its own frame with a different radius, or a coloured fill.
- AC-006: The card has two silent toggle pills, `[ Today | 7 Days ]` on the left and `[ Websites | Apps ]` on the right.
  - A click switches the view in place (`in_place: true`), with no new turn and no speech.
  - Composer chips "Today", "7 Days", "Websites" and "Apps" do the same, so the card can be used without a mouse.
  - evidence: `ui/src/native/inline_rules/usage_card/usage_layout.rs "toggles_switch_in_place_without_a_new_turn"`
  - breaker: a toggle click sends a new turn or speaks, or a chip and a click show different views.
- AC-007: The Today view shows up to 5 targets for the chosen scope. Each row has a horizontal bar (track `#151515` dark / `#FAFAFA` light, `p.ink` fill, the longest row filling the bar) and a monospaced right column such as `1h 12m · 6 opens`. Names too long for the row end in an ellipsis at both the smallest and the largest pill size.
  - evidence: `ui/src/native/inline_rules/usage_card/usage_layout.rs "today_view_draws_top_five_rows_with_monospaced_times"`
  - breaker: a long domain overlaps the time column, or more than 5 rows are drawn.
- AC-008: The 7 Days view draws a strip of 7 vertical bars for the last 7 local days, each with a day label and its total. Today is in `p.ink` and the other days in grey. A day with 0 s draws a 1 px baseline. The top 5 targets for those 7 days are listed below the strip.
  - evidence: `ui/src/native/inline_rules/usage_card/usage_layout.rs "seven_day_view_draws_seven_bars_with_today_in_ink"`
  - breaker: the strip draws only the days that have data, so the labels shift.
- AC-009: When any Time Limit or Session Limit rule exists, an Active Limits section sits below a 1 px hairline, with one progress bar per rule labelled `18/30m` or `3/5 opens`. With no limits the section is not drawn.
  - evidence: `ui/src/native/inline_rules/usage_card/usage_layout.rs "limits_section_shows_one_bar_per_limit_rule"`
  - breaker: the section draws an empty header when there are no limits.
- AC-010: With no usage yet, the card shows the row "No usage yet today." with no bars. When the day files can't be read, the takeaway is "I couldn't read your usage." and no bars or rows are drawn.
  - evidence: `voice_rs/tests/usage_answers/main.rs "empty_and_unreadable_usage_give_plain_states"`
  - breaker: an unreadable day file draws a card full of zero bars as if nothing was used.
- AC-011: When the usage turn is archived, it settles to one agent bubble that starts with a new 12.5 px `chart` stroke icon (`IconKind::Chart` in `card_icons.rs`). The text is "Showed today's usage." or "Showed 7-day usage.", matching the view on screen at archive time.
  - evidence: `ui/src/native/inline_rules/usage_card/usage_layout.rs "archived_usage_turn_settles_to_chart_icon_and_period_text"`
  - breaker: the archived turn keeps the whole card, or always says today after the user switched to 7 Days.
- AC-012: The card code lives in the new `ui/src/native/inline_rules/usage_card/`, and the answer code in a new `voice_rs/src/dialog/usage_answers/`. `ui/src/native/card_flow.rs` gains 0 lines, every file stays at or under 349 lines, and the new wording lives in a `[usage]` section of `maeve.toml` that passes `banned_words`.
  - evidence: `voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs "usage_card_files_stay_in_caps_and_card_flow_does_not_grow"`
  - breaker: the card arms are added to `card_flow.rs` (349 lines) and push it over the cap.

## Checklist coverage
- UI-1 -> criterion:AC-010
- UI-2 -> criterion:AC-006
- UI-3 -> criterion:AC-007

## Edge cases
- A target with no usage in the period: "I don't have any usage for Steam today." -> AC-001
- Fewer than 5 targets in a scope: only those rows are drawn, with no empty rows -> AC-007
- A Session Limit with no opens yet shows `0/5 opens` -> AC-009
- Times of 24 hours or more show as `26h 5m`, never as days -> AC-007
- Midnight passes while a card is open: the card keeps the numbers it was drawn with until the user asks again -> out-of-scope: the card is a snapshot, not a live view

## Out of scope
- A live-updating card, hour-by-hour charts and a month view on the card (month is Q&A only).
- Changing how limits are counted or enforced.
- Exporting or sharing usage.

## Decisions
- Three fixed answer types, `spent`, `top` and `left`, with 0 Teacher calls (approved D5) | the answers come from exact local numbers, so no model is needed | REVERSIBLE
- A `usage_card` payload modelled on `rules_table`, drawn by `card_shell::compose()` (approved D6) | it reuses the Wave 1.5 shell and payload path with no new frame code | REVERSIBLE
- `left` reads the rule counters, and `spent` and `top` read the day files | time left must match what enforcement will do | REVERSIBLE
- `top` names the 3 top apps and the top site | it keeps the reply to one breath and never counts browser time twice | REVERSIBLE
- The settle text follows the view on screen when the turn is archived | the summary should say what the user last saw | REVERSIBLE
- The toggles redraw in the pill with no voice round trip | silent, instant switching with no new turn | REVERSIBLE
