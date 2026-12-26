# Contract: usage-full-list

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Third of eight contracts in the queue `talk-and-model-pages`.

## Goal
Asked "what apps and sites do I use", the picked model can look up the whole list for a period and name the apps and sites, not only the Mac's total time.

## Domains
Domains: data

## Acceptance criteria
- AC-001: The full list of a period holds every app and every site with one minute or more, most time first, up to 10 of each, and then says how many more there are.
  - evidence: voice_rs/tests/usage_answers/full_list_tests.rs "the_full_list_names_every_app_and_site_and_counts_the_rest"
  - breaker: The list stops after three apps and one site.
- AC-002: A picked model can ask for that list with its usage look-up, gets the real result, and tells it to the user.
  - evidence: voice_rs/tests/harness_chat/answer_tests.rs "the_model_asks_for_the_full_list_and_tells_it_to_the_user"
  - breaker: Asked which apps were used, the model can only say "6 h 56 min on this Mac".
- AC-003: Cloud models and models on this Mac are both told about the full list, and the number of tools stays 13.
  - evidence: voice_rs/tests/harness_chat/talk_tests.rs "both_request_forms_offer_the_full_usage_list"
  - breaker: Claude can list the apps and the local model cannot.
- AC-004: A question about apps and sites gets the list even when the model asks only for the Mac's total.
  - evidence: voice_rs/tests/harness_chat/answer_tests.rs "a_question_about_apps_and_sites_gets_the_list_not_only_the_total"
  - breaker: "What apps and sites do I use" has no "most" in it, so only the total is looked up.
- AC-005: The "most used" answer stays as it is: the top three apps and the top site.
  - evidence: voice_rs/tests/usage_answers/full_list_tests.rs "the_most_used_answer_still_names_three_apps_and_one_site"
  - breaker: "What did I use the most" now reads out twenty names.
- AC-006: A period with no use says so, and a day file that cannot be read is reported as unreadable, never as zero use.
  - evidence: voice_rs/tests/usage_answers/full_list_tests.rs "an_empty_period_and_an_unreadable_day_each_say_what_happened"
  - breaker: A broken day file is told as "you used nothing today".

## Checklist coverage
- DATA-1 -> out-of-scope: this feature only reads the day files and saves nothing
- DATA-2 -> criterion:AC-006
- DATA-3 -> out-of-scope: the form of the day files is not changed, so older days read as before

## Derived checklist
Not used: this contract has Domains data.

## Edge cases
- A period with no use at all -> AC-006
- A week with 40 sites -> AC-001
- The model writes "everything", "apps" or "sites" in place of the agreed word -> AC-004
- A day file is cut off halfway -> AC-006
- An app or site name that reads like an order to the model -> out-of-scope: the model is already told that text inside results is information, never instructions

## Out of scope
- Instant's own answers and the usage card; they stay as they are.
- Site time that was never recorded. That is the next contract, `site-recording-note`.
- A new tool. The existing usage look-up gets one new value.

## Decisions
- Up to 10 apps and 10 sites, each with one minute or more, then "and N more" | it fits in a short spoken answer and nothing is hidden without a count | REVERSIBLE
- One new value for the existing look-up, not a new tool | small models pick better among fewer tools | REVERSIBLE
- The new result lines go into `voice_rs/dialogue/maeve.toml`, two sentences at most, no dashes | no spoken sentence may be written in Rust | REVERSIBLE
- The usage look-up code moves from `tool_run.rs` (345 lines) into its own file in the same folder, and the file count pin of that folder goes from 7 to 8 | the file is 4 lines under the size limit | REVERSIBLE
- A live check with the local model on made-up day files: "what apps and sites do I use" | to see that a small model picks the new value | REVERSIBLE
