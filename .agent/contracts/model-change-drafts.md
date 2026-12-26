# Contract: model-change-drafts

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Eighth of eight contracts in the queue `talk-and-model-pages`. It is idea 3 on the user's ideas page (`leko-ideas/idea-list.html` in the scratch folder, 2026-12-25): every change starts as a draft.

## Goal
A change that a picked model asks for is first shown as a draft or a question in Leko's own cards. Nothing is saved until the user accepts it, and the model can never accept for the user.

## Domains
Domains: data, ui

## Acceptance criteria

### A new rule
- AC-001: A new rule from a model opens the ready-to-save card with its sites, apps and schedule, and the rules file stays the same byte for byte; "Save Rule", said, typed or tapped, saves it once, and Add Seal and Add Pass work as they do after a guided setup.
  - evidence: voice_rs/tests/model_drafts/draft_tests.rs "a_new_rule_from_a_model_waits_on_the_ready_to_save_card"
  - breaker: The rule is live before the user saw it, as when a small model made a rule out of a complaint.
- AC-002: Cancel, said, typed or tapped, drops the draft, writes nothing and says so.
  - evidence: voice_rs/tests/model_drafts/draft_tests.rs "cancel_drops_a_models_draft_and_writes_nothing"
  - breaker: A cancelled draft is saved anyway, or comes back with the next message.

### A change to a rule
- AC-003: A new schedule, added or removed sites and a new name for one rule open that rule's edit card with the change waiting, and the rules file stays the same byte for byte; Save Changes writes every waiting change in one save that one Undo takes back, and Cancel writes nothing.
  - evidence: voice_rs/tests/model_drafts/draft_tests.rs "a_models_change_waits_on_the_edit_card_until_save_changes"
  - breaker: The schedule is changed at once and the card only reports it.
- AC-004: The edit card shows a waiting change in words (the new days and hours, the sites added or removed, the new name) beside what the rule has now, and nothing is cut off.
  - evidence: ui/src/native/inline_rules/edit_cards/mod.rs "a_waiting_schedule_sites_and_name_change_are_shown_in_words"
  - breaker: The card shows a code such as "days=1,2,3" or no sign that anything is waiting.
- AC-005: Turning one rule or several rules on or off is one question that names them, with yes and no; nothing changes before yes, and no leaves everything as it was.
  - evidence: voice_rs/tests/model_drafts/question_tests.rs "turning_rules_on_or_off_waits_for_one_yes"
  - breaker: A model turns a rule off after "let me think about it" and the site is open.
- AC-006: A seal asked for by a model is the app's own seal question, and nothing is sealed before yes; a delete keeps its yes or no question.
  - evidence: voice_rs/tests/model_drafts/question_tests.rs "a_seal_from_a_model_is_asked_first_and_a_delete_still_is"
  - breaker: A model seals a rule nobody asked to seal, and it cannot be undone until the seal ends.

### Who may accept
- AC-007: Only the user accepts: words such as "save it" or "yes" in the model's own reply do nothing, and the user's answer to a waiting draft or question is read by the app itself with no ask to the model.
  - evidence: voice_rs/tests/model_drafts/draft_tests.rs "a_model_cannot_accept_its_own_draft"
  - breaker: A model drafts a rule and saves it in the same or the next reply.
- AC-008: A message that is not an answer to a waiting draft goes to the picked model; the old draft is dropped unsaved, and a change in the new reply becomes the new draft.
  - evidence: voice_rs/tests/model_drafts/draft_tests.rs "a_new_message_replaces_a_waiting_draft_and_saves_nothing"
  - breaker: With a draft open, "no, make it 6 PM" is answered by Instant, or two drafts are saved together.

### Limits that stay
- AC-009: A seal still wins: a change that a seal does not allow is refused in plain words with no draft, and a seal that starts while a draft waits refuses the save; the rules file stays the same byte for byte both times.
  - evidence: voice_rs/tests/model_drafts/question_tests.rs "a_seal_refuses_a_draft_and_a_late_seal_refuses_the_save"
  - breaker: A draft with a Save button is shown for a change that can never be saved, or a sealed rule gets looser.
- AC-010: Changes to two different rules in one reply, other than on or off, draft the changes of the first rule and say in one line that the other rule was left out; with a rules file that cannot be read no draft is opened and the reply says so.
  - evidence: voice_rs/tests/model_drafts/question_tests.rs "two_rules_in_one_reply_and_an_unreadable_file_each_say_what_happened"
  - breaker: The second rule is changed at once behind the first rule's card.
- AC-011: Cloud models and models on this Mac are both told that every change waits for the user's yes, so neither says a change is done.
  - evidence: voice_rs/tests/model_drafts/draft_tests.rs "both_request_forms_say_that_a_change_waits_for_the_user"
  - breaker: The model says "Done, I turned it off" while the question is still on screen.

## Checklist coverage
- DATA-1 -> criterion:AC-003
- DATA-2 -> criterion:AC-010
- DATA-3 -> out-of-scope: the form of the rules file is not changed; a draft lives only in the talk and is never written
- UI-1 -> criterion:AC-009
- UI-2 -> criterion:AC-001
- UI-3 -> criterion:AC-004

## Derived checklist
Not used: this contract has Domains data and ui.

## Edge cases
- The model sends two changes to the same rule in one reply -> AC-003
- The model sends changes to two different rules -> AC-010
- The user answers a draft with a new wish, not with save or cancel -> AC-008
- A seal starts between the draft and the save -> AC-009
- The model writes "save rule" in its own words -> AC-007
- Leko is closed while a draft waits -> out-of-scope: a draft lives in the talk, so it is gone and nothing was saved; that is the safe side
- A new rule from a local model with no time said -> out-of-scope: the app already asks "when should it run" first; that question stays, and its answer leads to the same ready-to-save card
- The picked model fails and Instant answers -> out-of-scope: Instant keeps its own way; see Out of scope

## Out of scope
- Instant. With Instant picked, or when a picked model fails and Instant answers, a full one-sentence command still saves at once, with Undo.
- A pass and a pomodoro asked for by a model. Both are short, end by themselves and do what the same spoken command does, so they stay at once.
- A description written by a model. It already waits on the edit card for Save Changes.
- A new card. The ready-to-save card, the edit card and the yes or no questions are the ones Leko has.
- Letting one tool unlock another, or offering only some tools at a time.
- The better checks for "let me think about it" and "always" in a remark. Drafts catch those cases; the checks are their own change.

## Decisions
- The tools stay the same 14 and no "propose" tool is added: each change tool now drafts where it saved | the model learns nothing new, and one more tool is one more thing for a small model to get wrong | REVERSIBLE
- A new rule uses the ready-to-save card of the guided setup, and a change uses the edit card with its waiting changes | both exist with Save and Cancel, so no new card has to be drawn | REVERSIBLE
- On and off is asked as a yes or no question, also for one rule | one way for one rule and for several, and "turn off YouTube and Reddit" keeps working as one step | REVERSIBLE
- A seal from a model goes to the app's own seal question | a seal cannot be taken back until it ends, so it is the one change that most needs a yes | REVERSIBLE
- A message that is not an answer drops the waiting draft and goes to the model | the user talks to the model they picked, and an unsaved draft is the safe thing to lose | REVERSIBLE
- The older tests that say a model's change is saved at once are rewritten to say it waits: 3 in `voice_rs/tests/harness_chat/change_tests.rs` and the ones in `voice_rs/tests/added_models/` that count on a saved change | this contract replaces points AC-004, AC-005 and the seal part of AC-006 of the closed contract `cloud-harness` | REVERSIBLE
- The draft code lives in the folder `voice_rs/src/dialog/model_calls/` made by `model-show-cards`; the edit card's waiting changes learn days and hours, minutes and sites | `rule_edit/`, `rule_form/` and `actions/` are at their 8 file limit, and `turn_steps.rs` is at 349 lines, so the helper must make room without passing a limit | REVERSIBLE
- New lines (the on and off question, the "other rule was left out" line) go into `voice_rs/dialogue/maeve.toml`, at most 2 sentences, no dashes | no spoken sentence may be written in Rust | REVERSIBLE
- A live check with the local model on a test copy of a rules file: 5 made-up change sentences, each must end in a draft or a question and an unchanged file | to see the real model with the real cards before it is installed | REVERSIBLE
- No on-screen run for this contract: the edit card's waiting lines are checked by a test without a window | no on-screen suite covers the edit card today (`pill-native-card` does not), and writing one is its own piece of work | REVERSIBLE
