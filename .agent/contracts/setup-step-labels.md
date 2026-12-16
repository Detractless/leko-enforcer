# Contract: setup-step-labels

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
While a new rule is being set up, each step's bubble says which part of the rule was settled ("Picked the rule type.", "Set the limit.", "Named the rule.") instead of repeating "Setting up a new rule." every time.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: Every guided setup step shows the label of its group: what to limit -> "Chose what to limit.", rule type and period -> "Picked the rule type.", amount -> "Set the limit.", hours or block length -> "Set the hours.", penalty -> "Chose what happens next.", passes -> "Chose the passes.", name -> "Named the rule.", shared or separate -> "Chose shared or separate limits."
  - evidence: voice_rs/tests/rule_cards/setup_labels.rs "each_setup_step_has_its_group_label"
  - breaker: one node (for example ask_time_limit_weekly or ask_session_period) is left out of the table and still shows the old "Setting up a new rule." text.
- AC-002: In the daily-limit flow (rule type, then limit, then name) the three bubbles show three different labels, and no setup label contains the word "Asked".
  - evidence: voice_rs/tests/rule_cards/setup_labels.rs "daily_limit_flow_shows_three_different_labels"
  - breaker: the label is still attached once in draft_card, so every step repeats the same text.
- AC-003: The website and app pickers still show their own count label, an edit still shows "Opened No_TV for editing." (with the rule's name), and a saved rule still shows "Showed No_TV." (with the rule's name).
  - evidence: voice_rs/tests/rule_cards/setup_labels.rs "picker_edit_and_saved_labels_are_unchanged"
  - breaker: the new step label overwrites the picker's count label or the saved rule's label.
- AC-004: Every setup label comes from maeve.toml, is at most 34 characters, ends in a period and uses the pencil icon.
  - evidence: voice_rs/tests/rule_cards/setup_labels.rs "setup_labels_are_short_worded_and_use_the_pencil"
  - breaker: a label is typed straight into the Rust code, or is too long and gets cut off in the pill.
- AC-005: A step with no group (a node added later, or the review step) falls back to "Setting up a new rule." instead of showing an empty bubble.
  - evidence: voice_rs/tests/rule_cards/setup_labels.rs "unknown_step_falls_back_to_the_general_label"
  - breaker: an unknown node gives an empty or missing settle text and the pill shows a blank bubble.

## Checklist coverage
- UI-1 -> criterion:AC-005
- UI-2 -> out-of-scope: the labels are text only; they add no action to click, tap or type.
- UI-3 -> criterion:AC-004

## Derived checklist
Not used: Domains is ui.

## Edge cases
- the user jumps back to an earlier field from the Rule Form, so the same step opens twice -> AC-001
- a picker step (pick_site, pick_app) that already sets its own count label -> AC-003
- a node with no group, such as review_rule or a node added later -> AC-005
- the shared-or-separate step does not exist until site-limit-sharing is built -> AC-001
- the label is shown in another language -> out-of-scope: Leko speaks English only today.

## Out of scope
- Changing the labels for showing usage, rules lists, deletes or edits.
- Changing the pill's settle bubble look or its icon list.
- Changing what the user's answer bubble says.

## Decisions
- Label by the node being asked, using a new table next to node_field in voice_rs/src/dialog/rule_form/ | node_field already groups nodes, but too coarsely (rule type and limit share "schedule") | REVERSIBLE
- ask_pomodoro (work and break length) gets "Set the hours." | it sets how long the block runs, like a one-time length | REVERSIBLE
- ask_limit_sharing gets its label now, before the node exists | contract site-limit-sharing then needs no label work | REVERSIBLE
- Keep "Setting up a new rule." only as the fallback | a blank bubble is worse than a general one | REVERSIBLE
