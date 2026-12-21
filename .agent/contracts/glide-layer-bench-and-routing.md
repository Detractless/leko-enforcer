# Contract: glide-layer-bench-and-routing

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The repo gets a tracked router benchmark of 120 or more spoken phrases that runs on the real GLiDE q8 model and fails instead of skipping, and the voice router is fixed against it: the Tier 2 sub-label is returned, raw chat history no longer goes into the router's `Context:`, a small Stage 0 gate sorts a follow-up from a new topic, and the SCOPE, Tier 2A and Tier 2C descriptions route Leko term questions, "turn off ..." phrases and focus help correctly.

## Domains
Domains: none
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: The tracked case files under `glide/tests/router_bench/cases/` hold at least 120 cases with unique ids, each with a slice, the spoken phrase, an optional open frame, the expected final label, the expected sub-label where one applies, the expected Stage 0 label where a frame is open, and a `tune` or `holdout` mark. The slices have at least: 30 single-turn commands, 14 Leko term questions (two phrasings for each of target, schedule, seal, pass, policy pack, custom rule, Pomodoro), 16 focus help or urge phrases, 12 "turn off ..." phrases, 14 follow-ups, 8 pronoun phrases, 10 topic switches and 16 false-positive guards. At least 30 cases are marked `holdout`.
  - evidence: glide/tests/router_bench/case_file.rs "the case files hold at least 120 well formed cases in eight slices"
  - breaker: The benchmark ships with a handful of easy cases, duplicate ids, or a slice with nothing in it, so a passing run proves little.
- AC-002: The benchmark looks for a v3 q8 model in this order: the folder named by `LEKO_GLIDE_Q8_GATES_DIR`, then `target/glide-lab-model/self-contained`, then the live model folder read through links placed in a temporary folder. When a model is found every case runs on the real q8 model and any missed limit fails the test. When `LEKO_GLIDE_Q8_GATES_DIR` is set and no usable model is there the test fails. Only when no model exists anywhere does it print one `ROUTER BENCH NOT RUN: no GLiDE model found` line, and nothing is ever written into the live folder.
  - evidence: glide/tests/router_bench/model_run.rs "the bench runs on the real q8 model whenever one is found"
  - breaker: The test returns early and passes when a data or model folder is missing, as `glide/tests/pass_k_parity.rs:94-99` does today, or it opens the live folder directly and writes a shader archive into it.
- AC-003: A tracked `glide/tests/router_bench/baseline.json` holds the per-slice results of the router as it is on `main` at `30292d7`, measured by this benchmark before any prompt text changed, with follow-up cases fed the raw chat log in `Context:` exactly as `voice_rs/src/dialog/history.rs` builds it today. The file records the commit it was measured at, and that commit's `glide/src/pass_k/prompts.rs` is the same as at `30292d7`.
  - evidence: glide/tests/router_bench/case_file.rs "the baseline was measured on the unchanged router"
  - breaker: The "before" numbers are guessed or measured after the prompts were already tuned, so nobody can tell what the work changed.
- AC-004: On the real q8 model the final router gets at least 90 percent of all cases fully right (final label, sub-label where expected, Stage 0 label where expected), at least 80 percent in every slice, at least 80 percent of the `holdout` cases, and no slice scores lower than its baseline.
  - evidence: glide/tests/router_bench/model_run.rs "the router meets the overall slice and holdout limits on real q8"
  - breaker: A prompt change fixes the traced phrases and quietly breaks another slice, or the descriptions are fitted to the tuning cases and fail on phrases they were not tuned on.
- AC-005: In the false-positive guard slice (hyperbole, venting, talk about someone else, quoted speech, half sentences) no case ends as `change_state`.
  - evidence: glide/tests/router_bench/model_run.rs "no false positive guard case ends as a change"
  - breaker: A wider SCOPE or Tier 2A description makes "my boss blocked my promotion" or "I could kill for YouTube right now" start a rule change.
- AC-006: All 12 anchor phrases route to the given result on real q8, with the final deciding stage leading the runner-up by at least 0.15 and every stage on the winning path leading its runner-up by at least 0.10 (so zero coin flips): "What does target mean?" and "What is a seal?" and "What's a policy pack?" give `conversation_or_help` with `explain_term`; "What can you do?" gives `ask_capability`; "Can you help me focus?" and "I keep getting distracted." give `practical_focus_help`; "I really want to watch YouTube right now." gives `coaching_or_venting`; "Turn off YouTube." gives `change_state` with `edit_rule`; "Block YouTube for an hour." gives `change_state` with `create_rule`; "Is YouTube blocked?" gives `inspect_state` with `check_blocked_status`; "What rules do I have?" gives `inspect_state` with `list_rules`; and "Can you help me focus?" said right after a block was applied gives Stage 0 `new_topic` and then the same result as when said first.
  - evidence: glide/tests/router_bench/model_run.rs "the twelve anchor phrases route with healthy margins"
  - breaker: "What does target mean?" stays a coin flip at SCOPE (0.491 against 0.488 today), or "Turn off YouTube." still falls to `none_of_these` and ends as an unsupported request.
- AC-007: `TurnRouteOutcome` has a `sub_label` that holds the winning Tier 2 label (for example `create_rule`, `list_rules`, `explain_term`) when a Tier 2 probe picked one and is empty otherwise; `predicted` keeps its meaning. `glide-eval-cli` prints `sub_label` in its route output and the voice decision log records it.
  - evidence: glide/tests/router_bench/outcome_shape.rs "the tier 2 sub label is kept in the route outcome"
  - breaker: `glide/src/pass_k/stages.rs:208-215` keeps throwing the Tier 2 result away, so every caller sees only the Tier 1 label.
- AC-008: The voice reply step reads `sub_label`: with a mock router, `explain_term`, `ask_capability` and `practical_focus_help` each reach their own distinct reply branch and no longer get the "Take a breath" reply. Full reply text is the job of a later contract.
  - evidence: voice_rs/tests/multi_turn/topic_switch.rs "help sub labels reach their own reply branch"
  - breaker: The field exists but `voice_rs/src/replies.rs:267-269` still matches only on `predicted`, so the branches stay unreachable.
- AC-009: No prompt sent to the router ever holds the raw chat log: the texts "Earlier in this conversation", "User:" and "Maeve:" appear in no router prompt, for any history length from 0 to 12 turns.
  - evidence: voice_rs/tests/multi_turn/topic_switch.rs "the raw chat log never reaches a router prompt"
  - breaker: `voice_rs/src/dialog/history.rs:49-64` still feeds the log in as state, which is what dragged "Can you help me focus?" down to out of scope.
- AC-010: Stage 0 runs only when a frame is open (a pending question, a draft, or a change made earlier in the thread). It gets a summary of that frame of at most 160 characters and returns `answers_question`, `changes_current` or `new_topic`. With no open frame the router makes the same number of model calls with byte for byte the same prompts as on `main` at `30292d7`.
  - evidence: voice_rs/tests/multi_turn/topic_switch.rs "stage 0 runs only with an open frame and a first turn is unchanged"
  - breaker: Stage 0 adds a model call to every turn, or changes the first-turn prompt and moves every existing result.
- AC-011: When Stage 0 says `new_topic`, or its winning label leads by less than 0.20, the phrase goes through the router with prompts byte for byte equal to the same phrase said as a first turn, and no draft or earlier rule is changed by that phrase.
  - evidence: voice_rs/tests/multi_turn/topic_switch.rs "a topic switch routes with first turn prompts and changes nothing pending"
  - breaker: An unsure Stage 0 is treated as a follow-up, so a new request is applied to the old draft.
- AC-012: The spoken Yes, No and length parsers that exist today still run before Stage 0, so "yes", "no", "cancel" and "for two hours" on a pending block never need a model call.
  - evidence: voice_rs/tests/multi_turn/topic_switch.rs "plain yes no and length answers skip stage 0"
  - breaker: Stage 0 replaces the exact parsers and a plain "yes" now depends on a model score.
- AC-013: No test in `glide/tests/` reads case data from outside the repo or returns early as passed when its data is missing: `glide/tests/pass_k_parity.rs` and its hard-coded `/Users/calibro/.t3/scratch/glide-eval` path are gone, replaced by the tracked benchmark.
  - evidence: glide/tests/router_bench/case_file.rs "no router test reads case data from outside the repo"
  - breaker: The dead test stays and keeps reporting a pass for 328 rows that no longer exist.
- AC-014: The benchmark prints the total time and the median time per case as plain information, and no test in this contract fails because of model speed. Every code file added or changed has at most 349 lines, a snake_case name for new Rust files, at most 8 code files in its folder and no em or en dash; `daemon/src/page_facts.rs` and `src/blocker-extension/` have no change on the branch.
  - evidence: glide/tests/router_bench/case_file.rs "no speed limit is set and the layout rules hold"
  - breaker: A hidden time limit turns a slow machine into a red contract, or `stages.rs` (305 lines today) grows past the cap.

## Checklist coverage
Not used: Domains is none; the derived checklist below stands in for it.

## Derived checklist
- D-1: Every benchmark case can be traced by id in the failure output, with the stage, the labels and the probabilities -> criterion:AC-004
- D-2: A missing model or data folder can never look like a pass -> criterion:AC-002
- D-3: Results before and after are both measured by the same benchmark -> criterion:AC-003
- D-4: Cases the descriptions were not tuned on are scored on their own -> criterion:AC-004
- D-5: A phrase that is not a command never starts a change -> criterion:AC-005
- D-6: A first turn costs the same model calls as before -> criterion:AC-010
- D-7: An unsure follow-up decision does the safe thing -> criterion:AC-011
- D-8: Callers that only read `predicted` keep working -> criterion:AC-007
- D-9: No model speed gate is added -> criterion:AC-014

## Edge cases
- The model folder named by `LEKO_GLIDE_Q8_GATES_DIR` exists but holds no v3 file -> AC-002
- A case file line is not valid JSON or lacks its expected label -> AC-001
- Stage 0 is nearly tied between `changes_current` and `new_topic` -> AC-011
- The frame summary would be longer than 160 characters (a draft with many sites) -> AC-010
- An empty phrase or one-word noise with a frame open -> AC-011
- "Turn off YouTube." when no rule exists, or when the rule is sealed -> out-of-scope: this contract only routes the phrase; what Maeve does with it is the job of `setup-aware-dialogue-and-actions`
- The old 328-row sets (`eval_set.jsonl` and four more) -> out-of-scope: they are not on this Mac and were never tracked, so their old scores cannot be rerun

## Out of scope
- Acting on the new routes: slot filling, confirmations, setup-aware replies and term definitions belong to the next two contracts.
- Any model speed or memory gate, and any change to the q8 kernels, the model file or `glide/src/msi/`.
- Changing the pivot check, the capability gate, the literal guard or the SPLIT labels, beyond what a description edit needs.
- Any change to `daemon/src/page_facts.rs`, `src/blocker-extension/`, live binaries, the live model folder or `main`.

## Decisions
- Replace `glide/tests/pass_k_parity.rs` with the tracked benchmark in `glide/tests/router_bench/` | its data folder is gone, so it passes without running; removing it also keeps `glide/tests/` at 8 files | REVERSIBLE
- Limits are 90 percent overall, 80 percent per slice and holdout, zero false-positive changes, and never below baseline | high enough to mean something on a small model and measured, not hoped | REVERSIBLE
- "Healthy margin" means the final deciding stage leads its runner-up by at least 0.15 and every stage on the winning path leads by at least 0.10, with no floor on the winning probability itself | a 5-way Tier 2C softmax can win by 0.35 with a probability under 0.60, so a probability floor would fail clear wins while the lead limits still ban coin flips | REVERSIBLE
- "Turn off X" routes to `change_state` with `edit_rule`, and no new Tier 2A label is added | turning a rule off is an edit; the description is widened to say so | REVERSIBLE
- Tier 2C gets one new label, `practical_focus_help`, and `coaching_or_venting` is kept for urges and venting | the two need different replies, and one label cannot carry both | REVERSIBLE
- Stage 0 is one extra model call, made only when a frame is open, fed a short summary and never the chat log | first turns stay exactly as fast and as accurate as today | REVERSIBLE
- An unsure Stage 0 counts as a new topic | the safe mistake is to ask again, not to change the wrong rule | REVERSIBLE
- Exact Yes, No and length parsers stay in front of Stage 0 | they are instant and cannot be wrong about "yes" | REVERSIBLE
- History is still kept for 12 turns for the pill and for the frame summary; the closed test "an empty history routes exactly like today" keeps passing, and closed tests that assert the raw log in the prompt are rewritten and named in the report | the earlier contract's promise about a first turn still holds; only the raw log is withdrawn | REVERSIBLE
