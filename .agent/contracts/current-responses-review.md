# Maeve current responses review

- Date: 2026-12-12
- Commit: `4369dbe` (repo `~/Projects/leko-enforcer`)
- Read-only audit. This is the only file written.
- Sources read: `voice_rs/dialogue/maeve.toml` (1268 lines), `voice_rs/src/**` (replies, turn_context, dialog/*, seal_gate/*, custom_rules/*, term_help/*, browser_guard_voice/*), `core/src/**` user-facing text (`guard_speech.rs`, `schedule_eval.rs`, `typing_challenge.rs`), `docs/vocab/leko-terms.json`, and the footer pipeline (`dialog/spec/footer.rs`, `ui_bridge.rs:112`, `ui/src/native/footer/*`).
- User copy `~/Library/Application Support/Leko/maeve-dialogue.toml` is byte-identical to the repo copy (checked with `cmp`).
- Line numbers below are from this commit. Lines marked "~" were not re-verified.

## How replies are made

- `spec::say(key, slots)` fills `{name}`; `{Name}` capitalizes the first letter. A missing slot falls back to a sibling key, otherwise it is dropped. An unknown key gives an empty string.
- `maeve.toml` is compiled in (`spec/mod.rs:25`); a live copy can override it.
- A reply that asks a question opens a node. The Flush Footer (button row under the reply) shows that node's options. A reply that opens no node shows no chips. Every card still has the composer (node `_composer`), the mic, and thumbs up/down with a note (saved to `reply_ratings.jsonl`).
- Footer builder: `spec::footer_for` (`dialog/spec/footer.rs:20`). Generated lists: `apps` (top 5, running first), `packs` (block-kind policy packs), tabs (`active_tab`, `most_used_tab`). Max 12 options, 80 chars per label. Modes: select, type, upload. Sent by `ui_bridge.rs:112`.
- Yes/No nodes use `option_set = "yes_no"`: chips **Yes**, **No**.
- Open question lasts 50 seconds (`turn_context.rs:14`), then `general.timed_out` (`turn_steps.rs:118`).
- Routing order: greeting/ack exact phrases, UI words (`replies.rs:19`), browser guard, `before_route` (`turn_steps.rs:111`), `term_help::answer`, router label. Fallbacks: `general.done` (`replies.rs:225`), `general.all_clear` (`:228`), `general.unsupported` (`:229`), `general.cancel` (`:233`), `general.gibberish` (`:235`).

## Counts

How counted: one response = one toml text key (or node `say`) or one hardcoded sentence template. Approximate (+/- 3); counted by section from the file.

| Item | Count |
|---|---|
| Text keys in `maeve.toml` (all sections) | about 236 |
| Question nodes in `maeve.toml` (28 with speech, plus routing node `ask_seal`) | 28 |
| Toml keys never read by Rust (dead copies) | about 55 (incl. 2 used only as sibling fallbacks) |
| Hardcoded replies in Rust/core that reach the user | 14 (guard_speech 11, pomodoro 2, unknown-term 1) |
| Hardcoded but not reached by voice (typing-challenge) | 5 |
| Hardcoded word lists in Rust (site names 13, seal kinds 10, durations, joiners " and ") | 5 places |
| Unused node | 1 (`node.confirm_rule`, no `ask()` caller) |

Quality flags: High 4, Medium 8, Low 5 (17 total, see end).

---

## 1. Rule creation

Flow: user names a target, then Maeve asks kind, schedule, length, then applies. Each question is a node; chips are the footer.

| ID | Exact text | Placeholders (filled at) | Trigger | Footer chips |
|---|---|---|---|---|
| `node.offer_first_rule` | "You have no rules yet. Want me to make one?" | none | `setup_answers.rs:72`, user lists/checks with zero rules | Yes / No (yes goes to ask_target_kind) |
| `node.offer_rule_none_on` | "You have no rules on right now. Want me to make one?" | none | `setup_answers.rs:72` | Yes / No |
| `node.offer_rule` | "You have no {sites} rule on. Did you want to block {sites}?" | `{sites}` = said sites, `turn_off.rs:93` | turn off a site that has no rule | Yes / No |
| `node.confirm_rule` | "Block {sites} for {minutes}? Say yes to confirm." | `{sites}`, `{minutes}` | none found (unused) | Yes / No |
| `node.clash` | "The {app} app, the {site} website, or both?" | `{app}`, `{site}` at `turn_steps.rs:90` | name matches an app and a site | Apps / Websites / Apps and Websites |
| `node.ask_target_kind` | "What target should I use?" | none | `turn_steps.rs:75`, `:238`, `:272`; `seal_gate/mod.rs:133`; `kind_answer.rs` | Apps / Websites / Whole Device |
| `node.ask_app_kind` | "What kind of app rule should I use?" | none | after Apps | Specific Apps / Allow-Only Apps |
| `node.ask_website_kind` | "What kind of website rule should I use?" | none | after Websites | Specific Websites / Topic-Detected Websites / Allow-Only Websites / Custom Website Rule |
| `node.ask_device_action` | "What should the device do?" | none | after Whole Device | Lock Screen / Log Off / Restart / Shut Down |
| `node.pick_site` | "Which websites should I use?" | none | `apply_rule.rs:66`, `schedule_answer.rs:123` | "Active tab: {domain}", "Most-used tab: {domain}", Type websites... (type), Upload site list... (upload) |
| `node.pick_app` | "Which apps should I use?" | none | after Specific Apps | top 5 apps (running first), Type app name... |
| `node.pick_topic` | "Which topic should I use?" | none | after Topic-Detected | generated pack names, Type topic... |
| `node.speak_custom` | "What topic should the custom rule use?" | none | after Custom Website Rule | Type custom rule... (type), Upload topic list... (upload) |
| `node.ask_schedule` | "What schedule should I use for {target}?" | `{target}` = `draft_targets`, `apply_rule.rs:45` (called at `:64`, `target_answer.rs:153`, `upload_turn.rs:76`) | target chosen | Time-Based / Usage-Based |
| `node.ask_time_kind` | "What kind of time-based schedule should I use?" | none | after Time-Based | One-Time Schedule / Always On Schedule / Routine Schedule / Pomodoro Schedule |
| `node.ask_one_time_length` | "How long should it last?" | none | after One-Time | 30 minutes / 1 hour / 2 hours / Type length... |
| `node.ask_routine_hours` | "Which days and hours should it follow?" | none | after Routine | Weekdays 9 AM to 5 PM / Every Day 9 AM to 5 PM / Type days and hours... |
| `node.ask_usage_kind` | "What kind of usage limit should I use?" | none | after Usage-Based | Time Limit / Session Limit |
| `node.ask_time_limit` | "How many minutes a day?" | none | after Time Limit | 30 minutes a day / 1 hour a day / Type minutes... |
| `node.ask_session_limit` | "How many sessions a day?" | none | after Session Limit | 3 a day / 5 a day / Type sessions... |
| `node.rule_applied` | "{result}" | `{result}` built at `apply_rule.rs:204-215` from the result keys below | rule saved | Add Seal / Add Pass |
| `rules.result_blocked` | "Blocked {targets} {span}." | `{targets}` `apply_rule.rs:171/:187`; `{span}` `length_slot.rs:75` (used `apply_rule.rs:152`) | Specific/Topic/Custom rules | via rule_applied |
| `rules.result_allow` | "Allowing only {targets} {span}." | same (`apply_rule.rs:151`) | Allow-Only rules | via rule_applied |
| `rules.result_device` | "Set {targets} to run {span}." | same (`apply_rule.rs:150`) | Whole Device | via rule_applied |
| `rules.result_usage_time` | "Limited {targets} to {minutes} a day." | `{minutes}` `spoken_length.rs:112` (`apply_rule.rs:145`) | Time Limit | via rule_applied |
| `rules.result_usage_sessions` | "Limited {targets} to {sessions} sessions a day." | `{sessions}` (`apply_rule.rs:148`) | Session Limit | via rule_applied |
| `rules.created_site` | "Created a rule blocking {site}." | `{site}` `seal_gate/mod.rs:157` | voice "block X" with a known site | none |
| `rules.not_made` | "I couldn't make that block, so nothing was saved." | none (`apply_rule.rs:199`, `add_pass.rs:46`, `:57`) | save failed | none |
| `rules.name_sites` | "{sites}" | `say_sites` `block_sites.rs:75` (`apply_rule.rs:171`) | target phrase | n/a |
| `rules.name_apps` | "{apps}" | `joined` `actions/mod.rs:106` (`apply_rule.rs:187`) | target phrase | n/a |
| `rules.phrase_app` | "the {app} app" | `{app}`; `apply_rule.rs:50`, `actions/mod.rs:124` | target phrase | n/a |
| `rules.phrase_custom` | "anything about {topic}" | `{topic}`; `apply_rule.rs:55`, `actions/mod.rs:130` | target phrase | n/a |
| `packs.phrase_pack` | "the {pack} pack" | `{pack}`; `pack_change.rs:28` (falls back to "unknown"), `apply_rule.rs:53` | target phrase | n/a |
| `rules.span.for_until` | "for {minutes}, until {time}" | `{minutes}` `spoken_length.rs:112`; `{time}` `rule_view.rs:145` (`length_slot.rs:79`) | timed length | n/a |
| `rules.span.until` | "until {time}" | `length_slot.rs:82` | timed length | n/a |
| `rules.span.always` | "until you turn it off" | `length_slot.rs:84` | always-on | n/a |
| `rules.span.pomodoro` | "on a Pomodoro schedule" | `apply_rule.rs:206` | Pomodoro | n/a |
| `rules.span.routine` | "on a routine" | `apply_rule.rs:207` | Routine | n/a |
| `custom.ask_topic` | "What topic should I block? Nothing was saved." | none (`rule_create.rs:45`, `custom_rules/mod.rs:45`) | custom rule with no topic | none |
| `custom.already_exists` | "A rule for {topic} already exists, so nothing changed." | `{topic}` = `short_topic(.., 8)` `rule_create.rs:47/:53` | duplicate custom rule | none |
| `custom.saved` | "Saved a rule blocking sites about {topic}." | same (`rule_create.rs:72`) | custom rule created | none |
| `custom.not_made` | "I couldn't make that rule, so nothing was saved." | none (`rule_create.rs:69`) | save failed | none |
| `errors.unknown_app` | "I don't know {name}. Which app did you mean?" | `{name}` (`turn_steps.rs:230`, `target_answer.rs:118`) | unknown app typed | none shown (apps chips come from pick_app only) |
| `errors.ask_length_again` | "I couldn't read that length. Say two hours or 90 minutes." | none (`applied_edit.rs:111`, `turn_steps.rs:145/:202/:224`, `schedule_answer.rs:108`) | bad length | none |
| `errors.ask_routine_again` | "I couldn't read that routine. Say weekdays 9 AM to 5 PM." | none (`schedule_answer.rs:72`) | bad routine | none |
| `errors.ask_amount_again` | "I couldn't read that amount. Say a number such as 45 minutes or 4." | none (`schedule_answer.rs:69`) | bad amount | none |
| `errors.ask_anything` | "I didn't catch a site or a length. Try YouTube for two hours." | none | unused | n/a |
| `errors.list_added` | "Added {count} sites from {file}." | `upload_turn.rs:39` | site list uploaded | none |
| `errors.list_added_skipped` | "Added {count} sites from {file}. I skipped {skipped} lines I couldn't read." | `upload_turn.rs:39` | same, bad lines | none |
| `errors.list_truncated` | "I kept the first 200 sites from {file}." | `upload_turn.rs:42`; cap `MAX_SITES = 200` `site_list.rs:10` | over 200 sites | none |
| `errors.list_empty` | "I couldn't find any sites in {file}." | `upload_turn.rs:29` | empty list | none |
| `errors.list_too_big` | "{file} is too big. Please use a list under 256 KB." | `list_file.rs:24` | big file | none |
| `errors.list_unreadable` | "I couldn't read {file}." | `list_file.rs:25` | read error | none |
| `errors.list_wrong_type` | "I can only read .txt or .csv lists." | none (`list_file.rs:23`) | wrong file | none |
| `errors.topics_empty` | "I couldn't find any topics in {file}." | `upload_turn.rs:50` | empty topic list | none |
| `errors.list_short` | "{shown} and {more} more" | `short_list` `site_list.rs:99` (`:105`) | more than 3 sites | n/a |

## 2. Ladder prompts (see section 1 nodes)

The ladder (target, then kind, then schedule, then length) is the node list `ask_target_kind` through `ask_session_limit` above. Order comes from `docs/vocab/leko-ladder.json`. Each question reads the same every time; there is no "you chose X, now Y" bridge sentence.

## 3. Rule applied / edited / undone

| ID | Exact text | Placeholders | Trigger | Footer |
|---|---|---|---|---|
| `rules.removed` | "Removed {name}." | `{name}`; `pack_change.rs:73/:178`, `gated_change.rs:70` | delete done | none |
| `rules.is_now_on` | "{name} is now on." | `pack_change.rs:71/:154`, `gated_change.rs:77` | turn on | none |
| `rules.is_now_off` | "{name} is now off." | `pack_change.rs:72/:184`, `gated_change.rs:76` | turn off | none |
| `rules.is_already_on` | "{name} is already on." | `pack_change.rs:75/:148`, `gated_change.rs:33`, `focus_offer.rs:81` | already on | none |
| `rules.is_already_off` | "{name} is already off." | `pack_change.rs:76/:149`, `gated_change.rs:32` | already off | none |
| `rules.delete_blocked` | "No matching unsealed rule was deleted: the seal blocks deleting {name}." | `gated_change.rs:88` | delete a sealed rule | none |
| `rules.seal_blocks` | "The seal blocks {verb} {name}." | `{verb}` from `rules.verbs.*`; `pack_change.rs:79/:163/:174`, `gated_change.rs:90`, `applied_edit.rs:135` | change on sealed rule | none (code later appends `unlock_step`, `turn_steps.rs:176-179`) |
| `rules.queued` | "Queued {verb} {name}. It waits for the seal's delay." | `pack_change.rs:74/:172`, `gated_change.rs:64`, `applied_edit.rs:143`, `add_pass.rs:83` | delay seal | none |
| `rules.verbs.*` | turning off / turning on / sealing / deleting / removing / shortening / removing sites from / changing / adding a pass to | `pack_change.rs:40-42,:156-157`, `gated_change.rs:37-47`, `applied_edit.rs:71-77`, `add_pass.rs:61` | verb slot | n/a |
| `packs.seal_on_other` | "The seal on {other} blocks {verb} {name}." | `pack_change.rs:82` | another rule's seal blocks | none |
| `edit.rule_gone` | "That block is gone, so nothing changed." | `applied_edit.rs:120` | edit target missing | none |
| `edit.only_timed` | "I can only change timed site blocks, so I left {name} as it is." | `applied_edit.rs:124` | edit non-timed rule | none |
| `edit.nothing_changed` | "Nothing changed. {summary} stays as it is." | `{summary}` `applied_edit.rs:85` (`:127`) | edit equals current | none |
| `edit.summary` | "{sites} for {minutes}" | `applied_edit.rs:85` | n/a | n/a |
| `edit.done_blocking` | "Done. Blocking {summary}." | `applied_edit.rs:158` | edit applied | none |
| `edit.done_off` | "Done. {name} is now off." | `applied_edit.rs:160` | edit turns off | none |
| `undo.nothing` | "There's nothing to undo in this thread." | `undo_step.rs:75` | undo, empty history | none |
| `undo.changed_since` | "That rule changed since, so I left it as it is." | `undo_step.rs:87` | rule moved on | none |
| `undo.refused` | "{name} has {seal}, so I can't undo that yet. {step}" | `{seal}` `rule_view.rs:58`, `{step}` `rule_view.rs:155`; `undo_step.rs:69` | sealed | none |
| `undo.done_removed` | "Undone. I removed {names}." | `undo_step.rs:124` | undo create | none |
| `undo.done_restored` | "Undone. {names} is back as it was." | `undo_step.rs:125` | undo change | none |
| `undo.done_both` | "Undone. I removed {removed} and put back {restored}." | `undo_step.rs:126` | both | none |
| `node.confirm_delete` | "Delete the {target} rule? {Target} will be open again right away." | `{target}`; `confirm_steps.rs:79` | delete asked | Yes / No |
| `rules.nothing_to_delete` | "There's no rule to delete right now." | `confirm_steps.rs:72` | no rules | none |
| `rules.delete_opened` | "{Target} will be open again right away." | unused (duplicate of text inside `confirm_delete`) | none | n/a |
| `general.cancel` | "Got it. No changes made." | `replies.rs:233`, `turn_steps.rs:125/:134`, `dialogue_flow/mod.rs:76` | "cancel", No answer | none |
| `general.done` | "Done." | `replies.rs:225` | change turn with no other reply | none |
| `general.timed_out` | "That offer timed out. Tell me again what you want." | `turn_steps.rs:118` | answer after 50 s | none |
| `errors.which_rule` | "Which rule? Nothing changed, so say its site or its name." | none; `seal_gate/mod.rs:96/:123`, `pomodoro_start.rs:20` | rule unclear | none |
| `errors.no_rule_matches` | "No rule matches {site}, so nothing changed." | `seal_gate/mod.rs:95` | no match | none |
| `errors.gone` | "That rule is gone, so nothing changed." | `confirm_steps.rs:90/:122`, `focus_offer.rs:79/:83` | rule vanished | none |
| `errors.by_voice_limits` | "By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the leko app." | none; `seal_gate/mod.rs:87` | unsupported change | none |
| `errors.unreadable` | "I couldn't read your rules file, so I left it unchanged." | `seal_gate/mod.rs:35`, `turn_off.rs:82`, `confirm_steps.rs:43/:69`, `setup_answers.rs:31/:66` | file error | none |
| `errors.unsaved` | "I couldn't save your rules file, so nothing changed." | `seal_gate/mod.rs:40` | write error | none |
| `errors.clock` | "I couldn't read the clock, so nothing changed." | `seal_gate/mod.rs:52` | clock error | none |
| `pill.theme_light` / `theme_dark` | "Switched the pill to light theme." / "Switched the pill to dark theme." | `turn_context.rs:122/:125` | "light mode / dark mode" | none |
| `pill.quiet_timer_on` / `off` | "Quiet timer is now on." / "Quiet timer is now off." | `turn_context.rs:129` | "quiet timer" | none |
| `pill.anchor_moved` | "Moved the pill anchor to {corner}." | `{corner}` is one of top-left, top-right, top-center, bottom-left, bottom-right, bottom-center (`turn_context.rs:137`) | "top left", etc. | none |

## 4. List / check status

| ID | Exact text | Placeholders | Trigger | Footer |
|---|---|---|---|---|
| `status.list_header` | "You have {count} on. {items}." | `{count}` = count_one/many; `{items}` see `rule_list` `setup_answers.rs:64-91` (`:90`) and the older path `turn_context.rs:195` (all names joined with ", ", not clipped) | "list my rules" | none |
| `status.list_none_plain` | "You have no rules on right now." | `turn_context.rs:188` | list, none on | none |
| `status.count_one` | "1 rule" | `setup_answers.rs:75`, `turn_context.rs:191` | n/a | n/a |
| `status.count_many` | "{n} rules" | `setup_answers.rs:77`, `turn_context.rs:193` | n/a | n/a |
| `status.list_item` | "{name} blocks {target}, {state}" | `setup_answers.rs:84`; state from `sealed_words` `:58` | per rule | n/a |
| `status.state_sealed` / `state_unsealed` | "sealed" / "not sealed" | `setup_answers.rs:59` | n/a | n/a |
| `status.list_more` | "plus {more} more" | `setup_answers.rs:88`; first 3 shown, items joined with "; " | more than 3 rules | n/a |
| `status.pass_open` | "{site} is open for {left} more {unit} on a pass from {rule}." | `setup_answers.rs:40`; unit `:38` | "is X blocked" with pass | none |
| `status.unit_minute` / `unit_minutes` | "minute" / "minutes" | `setup_answers.rs:38` | n/a | n/a |
| `status.blocked_all` | "All of {site} is blocked by {rule}." | `setup_answers.rs:43` | blocked | none |
| `status.blocked_section` | "Only {sections} is blocked, by {rule}. The rest of {site} is open." | `setup_answers.rs:47` | partial block | none |
| `status.schedule_inactive` | "{rule} covers {site}, but its schedule is not active right now." | `setup_answers.rs:50` | outside schedule | none |
| `status.rule_off` | "{rule} covers {site}, but it is off." | `setup_answers.rs:53` | rule off | none |
| `status.nothing_blocks` | "Nothing blocks {site} right now." | `setup_answers.rs:55` | not blocked | none |
| `pass.count` | "You have {count} recorded passes." | `{count}` `turn_context.rs:185` | "how many passes" | none |
| `custom.list_none` | "Nothing is on. You have no custom rules turned on." | `list_reply.rs:59` | list custom rules | none |
| `custom.list_on` | "Custom Website Rules on: {rules}." | `joined` `list_reply.rs:39` (`:61`); clip 5 (`SHOWN`, `:18`), topic clipped to 3 words (`TOPIC_WORDS`, `:19`) | list custom rules | none |
| `custom.list_and_more` | "{names} and {more} more" | `list_reply.rs:42` | over 5 | n/a |
| `packs.list_none` | "Nothing is on. No policy packs are turned on." | `list_reply.rs:68` | list packs | none |
| `packs.list_on` | "Topics on: {packs}." | `list_reply.rs:70`; joins with a hardcoded " and " (`:47`) | list packs | none |
| `custom.unknown_rule` | "I couldn't find that custom rule, so nothing changed." | `pack_change.rs:128` | n/a | none |
| `custom.many_match` | "{count} custom rules match, so nothing changed. Which one: {first} or {second}?" | `pack_change.rs:135`; names via `phrase_rule`, 4 words (`NAME_WORDS`, `:19`) | ambiguous | none (a question with no node, so the answer is not a chip) |
| `custom.phrase_rule` | "the {topic} rule" | `pack_change.rs:145` | n/a | n/a |
| `packs.unknown` | "I don't know a pack by that name, so nothing changed." | `pack_change.rs:23` | n/a | none |
| `packs.many` | "I heard {packs}. Please name one pack at a time." | `custom_rules/mod.rs:48`, hardcoded " and " | several packs | none |
| `packs.allow_only` | "{name} only lets sites through. Say turn it on or off." | `pack_change.rs:54` | n/a | none |
| `packs.not_saved` | "{name} isn't saved, so nothing changed." | `pack_change.rs:77` | n/a | none |
| `general.all_clear` | "Everything looks clear right now." | `replies.rs:228` | inspect with no other answer | none |

## 5. Turn-off and seal blocks

| ID | Exact text | Placeholders | Trigger | Footer |
|---|---|---|---|---|
| `seal.sealed_reply` | "{name} has {seal}, so {outcome}. {step}" | `{seal}` `with_article` `rule_view.rs:58`; `{outcome}` outcome_kept/outcome_stays_on; `{step}` `unlock_step` `rule_view.rs:155`; `turn_off.rs:35` | turn off a sealed rule | none |
| `seal.outcome_kept` | "I kept it" | `confirm_steps.rs:75/:127` | n/a | n/a |
| `seal.outcome_stays_on` | "it stays on" | `turn_off.rs:61` | n/a | n/a |
| `node.confirm_seal_until` | "Seal the {target} block until {time}? You won't be able to turn it off or delete it before then." | `{time}` `rule_view.rs:145`; `confirm_steps.rs:55` | "seal it" (timed) | Yes / No |
| `node.confirm_seal_countdown` | "Seal the {target} block with a 10 minute countdown seal? Turning it off would then take a 10 minute wait." | `confirm_steps.rs:59` | "seal it" (no end) | Yes / No |
| `seal.sealed_until` | "Sealed {name} until {time}." | `confirm_steps.rs:97` | confirmed | none |
| `seal.sealed_until_end` | "Sealed {name} until its schedule ends." | `confirm_steps.rs:98` | confirmed | none |
| `seal.sealed_countdown` | "Sealed {name} with a 10 minute countdown seal." | `confirm_steps.rs:100`, `gated_change.rs:78` | confirmed | none |
| `seal.already_sealed` | "{name} is already sealed, so I left its seal as it is." | `confirm_steps.rs:49/:93`, `gated_change.rs:34` | n/a | none |
| `seal.nothing_to_seal` | "There's no rule to seal right now." | `confirm_steps.rs:46` | n/a | none |
| `seal.seal_failed` | "I couldn't seal that rule, so nothing changed." | `confirm_steps.rs:105` | n/a | none |
| `unlock.needs_challenge` | "{name} has a seal that needs a typed check, a password or a verifier, so unlock it in the leko app. Nothing changed." | `unlock_start.rs:51` | start unlock, hard seal | none |
| `unlock.no_countdown_changed` | "{name} has no countdown seal, so there is nothing to start. Nothing changed." | `unlock_start.rs:53` | n/a | none |
| `unlock.no_countdown` | "{name} has no countdown seal, so there is nothing to start." | `unlock_start.rs:63` | n/a | none |
| `unlock.proof_unreadable` | "I couldn't read your proof file, so no unlock was started." | `unlock_start.rs:60/:81` | n/a | none |
| `unlock.clock_behind` | "The Mac clock is behind the last time Leko checked it, so no unlock was started." | `unlock_start.rs:64` | n/a | none |
| `unlock.started` | "Unlock started for {name}. It opens in {n} minutes." | `{n}` `rule_view.rs:157` (`div_ceil(60).max(1)`); `unlock_start.rs:65` | start unlock | none |
| `unlock.already_started` | "Unlock already started for {name}. It opens in {n} minutes." | `unlock_start.rs:67` | n/a | none |
| `unlock.ready` | "Unlock for {name} is ready now." | `unlock_start.rs:69/:82` | n/a | none |
| `unlock.restart_started` | "Unlock started for {name}. Restart your Mac to finish it." | `unlock_start.rs:83` | restart seal | none |
| `unlock.restart_already` | "Unlock already started for {name}. Restart your Mac to finish it." | `unlock_start.rs:84` | n/a | none |
| `unlock.step_running` | "Its unlock opens in {n} minutes." | `rule_view.rs:159` | appended to blocks | n/a |
| `unlock.step_countdown` | "Say start unlock for {rule}, then wait {n} minutes." | `rule_view.rs:163` | n/a | n/a |
| `unlock.step_restart` | "Say start unlock for {rule}, then restart your Mac." | `rule_view.rs:165` | n/a | n/a |
| `unlock.step_schedule_time` | "It opens at {time}." | `rule_view.rs:169` | n/a | n/a |
| `unlock.step_schedule_end` | "It opens when its schedule ends." | `rule_view.rs:171` | n/a | n/a |
| `unlock.step_delay` | "Changes to it wait {n} minutes before they apply." | `rule_view.rs:173` | n/a | n/a |
| `unlock.step_fallback` | "Unlock it in the leko app." | `rule_view.rs:174`, `undo_step.rs:67` | n/a | n/a |
| `seal.kinds.*` (unused) | no seal, countdown seal, delay seal, typing seal, task seal, edit window seal, active schedule seal, partner password seal, restart seal, verifier seal | real copy hardcoded `rule_view.rs:44-53` | n/a | n/a |

## 6. Passes

| ID | Exact text | Placeholders | Trigger | Footer |
|---|---|---|---|---|
| `node.ask_pass_kind` | "What should earn the pass?" | `add_pass.rs:17` | "Add Pass" or "add a pass" | Countdown Pass / Typing Pass / Physical Pass / Mental Pass |
| `pass.added` | "Added a {kind} to {name}." | `add_pass.rs:85` | pass picked | none |
| `pass.recorded` | "Recorded a pass for {name}." | `pass_grant.rs:55` | "I earned a pass" and requirement met | none |
| `pass.no_pass` | "{name} has no pass, so none was recorded." | `pass_grant.rs:20` | rule has no pass | none |
| `pass.usage_unreadable` | "I couldn't read your usage file, so no pass was recorded." | `pass_grant.rs:26` | n/a | none |
| `pass.needs_focus` | "No pass for {name} yet: it needs {required} focus seconds and {done} are done." | `pass_grant.rs:31`, both numbers are seconds | not enough focus | none |
| `pass.not_yet` | "No pass for {name} yet: {reason}" | `{reason}` = reason_countdown / reason_other (`pass_grant.rs:35`, `:66`, `:71`) | n/a | none |
| `pass.reason_countdown` | "its {seconds} second countdown has to run in the leko app." | `pass_grant.rs:66` | n/a | n/a |
| `pass.reason_other` | "its requirement has to be done in the leko app." | `pass_grant.rs:71` | n/a | n/a |
| `pass.file_unreadable` | "I couldn't read your pass file, so I left it unchanged." | `pass_grant.rs:40` | n/a | none |
| `pass.refused` | "No pass for {name}: {error}." | `{error}` is a raw core error string (`pass_grant.rs:44`) | core refuses | none |
| `pass.save_failed` | "I couldn't save your pass file, so no pass was recorded." | `pass_grant.rs:47` | n/a | none |

## 7. Term explanations

Reply = the term's `spoken` text from `docs/vocab/leko-terms.json` (23 terms; the pill tooltips reuse it), then, if the user has a matching rule, one example sentence (`explain.rs:78-83`). The `spoken` texts are not in maeve.toml.

| ID | Exact text | Placeholders | Trigger | Footer |
|---|---|---|---|---|
| `terms.menu` | "I can explain target, schedule, penalty, pass and seal. Which one?" | none; `term_help/mod.rs:51` | "explain a term" with no known term, or "what is a rule" | none (a question, but not a node) |
| `rust:explain.rs:74` | "{Word} is not a Leko word. I can explain {term_list}." | `{Word}` `capitalized`, `{term_list}` `terms::term_list()`; `explain.rs:73-75` | 1-3 word unknown term (`explain.rs:63-66`) | none |
| `terms.example_uses` | "Your {rule} rule uses this." | `explain.rs:97` | n/a | n/a |
| `terms.example_target` | "Your {rule} rule's target is {target}." | `explain.rs:111` | n/a | n/a |
| `terms.example_schedule` | "Your {rule} rule's schedule {when}." | `{when}` from the four below (`explain.rs:121`) | n/a | n/a |
| `terms.when_ends` / `when_routine` / `when_pomodoro` / `when_always` | "ends at {time}" / "is a weekly routine" / "is a Pomodoro" / "is always on" | `explain.rs:116-119` | n/a | n/a |
| `terms.example_seal` | "Your {rule} rule has {seal}." | `explain.rs:126` | n/a | n/a |
| `terms.example_pass_active` | "Your {rule} rule is on a pass until {time}." | `explain.rs:131` | n/a | n/a |
| `terms.example_pass_earn` | "Your {rule} rule lets you earn a pass." | `explain.rs:134` | n/a | n/a |
| `terms.example_pack` | "Your {pack} Topic-Detected Websites rule is {state}." | `{state}` on/off (`explain.rs:151`, `:153`) | n/a | n/a |
| `terms.example_custom` | "Your {rule} Custom Website Rule blocks anything about {topic}." | `explain.rs:158` | n/a | n/a |
| `terms.example_pomodoro` | "Your {rule} rule runs on a Pomodoro schedule." | `explain.rs:162` | n/a | n/a |
| `terms.term_list`, `terms.unknown_word` | unused | real copy is `explain.rs:74` | n/a | n/a |
| `general.capability` | "{capability_actions} Try saying block YouTube for an hour." | `capability.rs:23/:31`; actions = "I can block a site, an app or a policy pack for a set time, seal a block, and check or list your rules." | "what can you do" | none |
| `general.capability_with_site` | "{capability_actions} Your {rule} rule is on, so try asking me if {site} is blocked." | `{rule}`, `{site}` `capability.rs:27` | n/a | none |
| `general.capability_with_rule` | "{capability_actions} For example, ask me to list your rules, such as {rule}." | `capability.rs:30` | n/a | none |

## 8. Focus help / cravings

| ID | Exact text | Placeholders | Trigger | Footer |
|---|---|---|---|---|
| `general.coaching` | "Take a breath. Your current rules are still holding, and we can adjust them when you're ready." | none; `term_help/mod.rs:55` | venting / coaching label | none |
| `node.focus_turn_on` | "{name} is off. Want me to turn it on for an hour so you can focus?" | `focus_offer.rs:41` | "help me focus" | Yes / No |
| `node.focus_rule` | "Want me to block {sites} for an hour so you can focus?" | `focus_offer.rs:53` | focus, no rule | Yes / No |
| `focus.covered` | "Your rules already block the usual distractions. Pick one small task and give it 25 minutes." | `focus_offer.rs:51` | focus, rules cover it | none |
| `focus.turned_on` | "{name} is on for 1 hour, until {time}." | `focus_offer.rs:93` | after Yes | none |
| `urge.wait_ten` | "{calm} Give it ten minutes before you decide." | `{calm}` = urge.calm "That pull is real, and it fades if you ride it out."; `urge_reply.rs:33` | craving, nothing known | none |
| `urge.still_blocked_until` | "{calm} {site} stays blocked by {rule} for {left} more minutes, until {time}." | `{left}` `urge_reply.rs:44`; `urge_reply.rs:48` | craving, block with end | none |
| `urge.still_blocked` | "{calm} {site} stays blocked by {rule}." | `urge_reply.rs:50` | craving, open-ended block | none |
| `node.urge_offer_site` | "Nothing blocks {site} right now. Want me to block it for an hour?" | `focus_offer.rs:61` | craving about an unblocked site | Yes / No |
| `status.nothing_blocks` | see section 4 | | | |

## 9. Out-of-scope / unclear fallbacks and small talk

| ID | Exact text | Trigger | Footer |
|---|---|---|---|
| `general.greeting` | "I'm here. What do you need?" (`replies.rs:150`) | exact "hi", "hello", "hey", "hey maeve", "hi maeve" (`replies.rs:28`) | none |
| `general.ack` | "Anytime. Let me know if you need anything else." (`replies.rs:152`) | exact "thanks", "thank you", "got it", "okay", "ok", "cool" (`replies.rs:35`) | none |
| `general.unsupported` | "I can't do that yet. I can help with blocking rules, schedules, timers, and passes." (`replies.rs:229`) | router label `unsupported_feature_request` (time of day, presence checks, anything else) | none |
| `general.gibberish` | "I didn't quite catch that. Try again whenever you're ready." (`replies.rs:235`) | router label `gibberish_or_aborted` | none |
| `general.cancel` | "Got it. No changes made." | cancel path | none |
| `general.done` / `general.all_clear` | see sections 3 and 4 | no other reply | none |

## 10. Pomodoro and browser alerts

All of this text is hardcoded in core, not in `maeve.toml`. The toml has unused duplicates (`pomodoro.started`, `pomodoro.phase_*`, `browser.*` except `repair_failed`).

| ID | Exact text | Placeholders | Trigger | Footer |
|---|---|---|---|---|
| `pomodoro.not_pomodoro` | "{name} doesn't have a Pomodoro schedule. Nothing changed." | `pomodoro_start.rs:28` | start Pomodoro on a non-Pomodoro rule | none |
| `pomodoro.already_running` | "A Pomodoro session is already running for {name}: {phase}. Nothing changed." | `{phase}` = `pomodoro_phase_text` `core/src/domain/schedule_eval.rs:212`; `pomodoro_start.rs:30` | start twice | none |
| `rust:schedule_eval.rs:225` | "Pomodoro started for {name}: {work} of work, then a {break_minutes} minute break, {cycles}." | `pomodoro_started_text` (`core/src/domain/schedule_eval.rs:226-231`); called from `pomodoro_start.rs:36` | start Pomodoro | none |
| `rust:schedule_eval.rs:214-215` | phase texts: "not started", "finished", "work, {left} left, cycle {c} of {n}", "break, {left} left, cycle {c} of {n}" | `schedule_eval.rs:212-220~` | inside already_running | n/a |
| `rust:guard_speech.rs:36-45` (warning) | "{name} is not protected by Leko. It will close in {seconds} seconds unless the Leko extension is on." | `speakable_name` `guard_speech.rs:8` (bundle id or empty becomes "a browser"); `seconds_left.max(1)`; spoken by `event_poller.rs:34`, replay window 60 s (`:10`) | browser opened without extension | none |
| `rust:guard_speech.rs:36-45` (closed) | "{name} was closed because the Leko extension was not on." | same | browser closed | none |
| `rust:guard_speech.rs:57-81` status | "I cannot check browser protection right now. The Leko enforcer is not running." / "No browsers are running right now." / "{names} is|are protected." / "{names} is|are not protected." / "{names} is|are starting up." | `join_names` `guard_speech.rs:27`; `verb` `:47`; `status_reply.rs:39` | "is my browser protected" (`status_reply.rs:18-19`) | none |
| `rust:guard_speech.rs:84-95` repair | "No supported browsers are installed, so there was nothing to fix." / "Browser protection was already set up for {names}." / "Fixed browser protection for {names}." / "Fixed browser protection for {w}. It was already set up for {u}." | `host_manifests.rs:119` | "fix browser protection" | none |
| `browser.repair_failed` | "I could not fix browser protection. Please try again." | `status_reply.rs:43` | repair error | none |

Not reached by voice (no caller found): `core/src/domain/seal_eval/typing_challenge.rs:33-37`: "No answer was typed, so the challenge failed." / "The answer did not match the challenge." / "This challenge was already used. Ask for a new one." / "The challenge is older than 10 minutes. Ask for a new one." / "The answer came faster than a person can type. Type it by hand."

## 11. Other

| ID | Exact text | Where | Notes |
|---|---|---|---|
| `pill.speaking_label` | "Maeve Speaking..." | `ui_bridge.rs:90` | UI label, not a reply |
| `rust:seal_gate/mod.rs:142` | "Block {site}" | `seal_gate/mod.rs:142` | default name for a voice-created rule; it is later spoken back inside other replies |
| Footer chip labels | see sections 1 and 6 | `maeve.toml` nodes | all labels are toml text; generated labels come from apps, packs and tabs |

---

## Placeholder builders

| Builder | `file:line` | Output example | Edge cases |
|---|---|---|---|
| `say_minutes` | `dialog/spoken_length.rs:112` (words hardcoded `:114-119`) | "1 hour", "45 minutes", "1 hour and 30 minutes" | 90 minutes becomes "1 hour and 30 minutes"; plural words are hardcoded English; toml `rules.duration.*` is unused |
| `say_span` | `dialog/slots/length_slot.rs:75-86` | "for 1 hour, until 3:42 PM" | no "for the next 40 minutes" form; an open-ended block says "until you turn it off" |
| `clock_time` | `dialog/setup/rule_view.rs:145` | "3:42 PM" (`%-I:%M %p`, turn's time zone) | past midnight shows "12:05 AM" with no "tomorrow" or day name; a block ending the next day is read the same as one ending today |
| `with_article` | `rule_view.rs:58` | "a countdown seal", "an edit window seal" | vowel check on first letter only; "a" with "verifier seal" fine; "no seal" gets an article too |
| `unlock_step` | `rule_view.rs:155-176` | "Its unlock opens in 8 minutes." | `div_ceil(60).max(1)` then plural-only "minutes": "1 minutes" |
| `say_sites` | `dialog/block_sites.rs:75` | "YouTube and Reddit" | " and " hardcoded; subreddit hardcoded `:69` ("the {name} subreddit"); site-name table `KNOWN` `:6-18` (13 entries) |
| `short_list` | `dialog/candidates/site_list.rs:99` (`SHOWN = 3`, `:13`) | "youtube.com, reddit.com and 4 more" | clips to 2 names + count when more than 3; domains, not friendly names |
| `joined` (apps) | `dialog/actions/mod.rs:106` | "Safari and Chrome" | " and " hardcoded; no Oxford comma; many apps all listed |
| `joined` (lists) | `custom_rules/list_reply.rs:39` (`SHOWN = 5`) | "a, b, c and 3 more" | clips at 5; topics clipped to 3 words (`:19`), rule names to 4 (`pack_change.rs:19`), created-rule echo to 8 (`rule_create.rs:13`) |
| `short_topic` | `custom_rules/pack_change.rs:98` | "gambling and betting" | cuts mid-phrase |
| `draft_targets` | `dialog/actions/apply_rule.rs:45` | "YouTube and the Chrome app" | mixes phrases |
| `rule_targets` | `dialog/actions/mod.rs:115` | target phrase for a saved rule | n/a |
| `rule_list` | `dialog/setup/setup_answers.rs:64-91` | "You have 5 rules on. Block YouTube blocks YouTube, not sealed; ...; plus 2 more." | shows 3 rules; items capitalized, joined with "; "; rule name often repeats its target ("Block YouTube blocks YouTube") |
| status list fallback | `turn_context.rs:183-195` | "You have 2 rules on. A, B." | no clipping; all names |
| `pomodoro_phase_text` | `core/.../schedule_eval.rs:212` | "work, 18 minutes left, cycle 2 of 4" | plural-only |
| `join_names` | `core/.../guard_speech.rs:27` | "Safari, Chrome and Arc" | n/a |
| warning seconds | `guard_speech.rs:36-45` | "It will close in 1 seconds" | `.max(1)`, plural-only |
| pass seconds | `pass_grant.rs:30` | "needs 1500 focus seconds and 300 are done" | raw seconds, not minutes |

---

## Quality flags

Severity counts: High 4, Medium 8, Low 5.

### High
1. **`general.unsupported`** for presence checks and small talk ("Hello, is anyone there?", "What time is it?"). `is_greeting` matches exact phrases only (`replies.rs:28`). The reply says "I can't do that yet", which reads as a refusal to a friendly question. Six thumbs-down rows (see map).
2. **`terms.menu`** for "What is a rule?". "rule" is not one of the 23 terms, so Maeve lists five terms and asks "Which one?" and never answers. Two thumbs-down rows.
3. **Hardcoded English in core** for all browser alerts and Pomodoro replies (`guard_speech.rs`, `schedule_eval.rs`), with unused duplicates in `maeve.toml`. Editing the toml changes nothing for these 14 replies.
4. **`pass.refused`** speaks a raw core error string ("No pass for {name}: {error}."), so wording is unknown and unreviewed.

### Medium
5. **No time awareness.** Replies say "until 3:42 PM" but never "for the next 40 minutes"; `rules.span.for_until` states the full length, not the time left. `urge.still_blocked_until` gives minutes left but the other replies do not. Midnight crossings have no day word.
6. **Plural bugs**: "1 minutes" (`unlock.started`, `unlock.step_*`, `urge.still_blocked_until`), "1 seconds" (browser warning), "You have 1 recorded passes" (`pass.count`), "1 focus seconds".
7. **`general.ack`** is one fixed line and repeats for every thanks. Three thumbs-down toggles on it.
8. **`general.gibberish`** is the same line for every unclear input, with no hint of what to say.
9. **Stale toml.** About 55 unused keys, the "was:" line refs in the toml comments are stale, and the comment on `rules.seal_blocks` says code checks it starts with "The seal blocks" (`turn_steps.rs:169`), but `follow_up` uses `result.sealed` (`:176`).
10. **Robotic rule names**: "Block YouTube blocks YouTube, not sealed" (`status.list_item` with the hardcoded name `seal_gate/mod.rs:142`).
11. **Clipped context**: `short_topic` cuts topics mid-phrase (3, 4 and 8 word limits); `status.list_more` shows only 3 rules; `custom.many_match` asks "Which one: X or Y?" but opens no node, so the answer has no chips.
12. **Questions without a node** (`terms.menu`, `custom.many_match`, `errors.which_rule`, `errors.unknown_app`, the three `ask_*_again` replies): they end in a question but show no chips, so the user must type.

### Low
13. **Jargon**: "pill", "theme", "anchor" (`pill.*`). Two toggled thumbs-down rows on the theme replies.
14. **Repetition**: "so nothing changed" / "Nothing changed" appears in about 30 replies; "in the leko app" lowercase `leko` in 6 replies.
15. **Unused node `node.confirm_rule`** and duplicate `rules.delete_opened`.
16. **`pass.needs_focus`** speaks seconds ("1500 focus seconds") instead of minutes.
17. **Hardcoded joiners**: " and " at `actions/mod.rs:106`, `block_sites.rs:80`, `list_reply.rs:47`, `custom_rules/mod.rs:48`; no Oxford comma.

---

## Thumbs-down map (`reply_ratings.jsonl`)

31 rows: 15 down, 4 up, 12 cleared. Many rows toggle the same reply.

| Rows (down) | User said | Reply ID | Note |
|---|---|---|---|
| 1, 3, 16, 18, 20, 21 (6) | "Hello, is anyone there?" / "Hey, is anyone there currently?" | `general.unsupported` | Row 21: "Um, it was a simple check to see if anyone was there, and the reply was that it couldn't do that yet, that's something that needs to be fixed, maybe with some sort of decision of, is the user wondering if anyone is there? I don't know. But currently, that's just something to fix." |
| 4, 8, 12 (3) | "Switch to light mode." / "Switch to dark mode." | `pill.theme_light`, `pill.theme_dark` | no note; toggled back and forth; intent unclear |
| 14 (1) | "kjnin" | `general.gibberish` | no note; cleared on row 15 |
| 22, 24, 28 (3) | "Thank you." | `general.ack` | no note; toggled |
| 30, 31 (2) | "What is a rule?" | `terms.menu` | Row 31: "I asked, what is a rule? And it wasn't, it didn't answer that, or wasn't able to answer that." |

An earlier "What time is it?" also got `general.unsupported` (no rating).

## Not resolved

- Typing-challenge messages (`typing_challenge.rs:33-37`): no voice caller found, so they are listed as not reached by voice.
- `node.confirm_rule`: grep found no `ask()` caller; treated as unused.
- Footer UI strings (button labels outside the nodes, thumbs and composer text in `ui/src/native/footer/*`) were not enumerated.
- `schedule_eval.rs` phase-text line numbers (`~`) were not re-verified beyond `:212-231`.
- Key counts are approximate (+/- 3).
