# Maeve key map

Paths are relative to voice_rs/src/ unless they start with core/. "new" means no old code yet.

| old location (file:line or CONSTANT) | new key | text |
|---|---|---|
| replies.rs:18 REPLY_GREETING | general.greeting | I'm here. What do you need? |
| replies.rs:19 REPLY_ACK | general.ack | Anytime. Let me know if you need anything else. |
| replies.rs:20 REPLY_UNSUPPORTED | general.unsupported | I can't do that yet. I can help with blocking rules, schedules, timers, and passes. |
| replies.rs:22 REPLY_GIBBERISH | general.gibberish | I didn't quite catch that. Try again whenever you're ready. |
| replies.rs:23 REPLY_CANCEL | general.cancel | Got it. No changes made. |
| replies.rs:220 | general.done | Done. |
| replies.rs:223 | general.all_clear | Everything looks clear right now. |
| dialog/actions/mod.rs:22 TIMED_OUT | general.timed_out | That offer timed out. Tell me again what you want. |
| replies.rs:25 CAPABILITY_ACTIONS | general.capability_actions | I can block a site, an app or a policy pack for a set time, seal a block, and check or list your rules. |
| replies.rs:27 REPLY_CAPABILITY | general.capability | {capability_actions} Try saying block YouTube for an hour. |
| dialog/term_help/capability.rs:27 | general.capability_with_site | {capability_actions} Your {rule} rule is on, so try asking me if {site} is blocked. |
| dialog/term_help/capability.rs:30 | general.capability_with_rule | {capability_actions} For example, ask me to list your rules, such as {rule}. |
| replies.rs:28 REPLY_COACHING | general.coaching | Take a breath. Your current rules are still holding, and we can adjust them when you're ready. |
| dialog/actions/mod.rs:100 and others | general.and_word | and |
| turn_context.rs:121 | pill.theme_light | Switched the pill to light theme. |
| turn_context.rs:124 | pill.theme_dark | Switched the pill to dark theme. |
| turn_context.rs:128 | pill.quiet_timer_on | Quiet timer is now on. |
| turn_context.rs:128 | pill.quiet_timer_off | Quiet timer is now off. |
| turn_context.rs:136 | pill.anchor_moved | Moved the pill anchor to {corner}. |
| dialog/actions/apply_block.rs:20 NOT_MADE | rules.not_made | I couldn't make that block, so nothing was saved. |
| seal_gate/mod.rs:153 | rules.created_site | Created a rule blocking {site}. |
| dialog/actions/confirm_steps.rs:20 NOTHING_TO_DELETE | rules.nothing_to_delete | There's no rule to delete right now. |
| dialog/actions/confirm_steps.rs:81 | rules.delete_opened | {Target} will be open again right away. |
| seal_gate/gated_change.rs:69 | rules.removed | Removed {name}. |
| seal_gate/gated_change.rs:29 | rules.is_already_off | {name} is already off. |
| seal_gate/gated_change.rs:30 | rules.is_already_on | {name} is already on. |
| seal_gate/gated_change.rs:75 | rules.is_now_off | {name} is now off. |
| seal_gate/gated_change.rs:76 | rules.is_now_on | {name} is now on. |
| seal_gate/gated_change.rs:88 | rules.seal_blocks | The seal blocks {verb} {name}. |
| seal_gate/gated_change.rs:86 | rules.delete_blocked | No matching unsealed rule was deleted: the seal blocks deleting {name}. |
| seal_gate/gated_change.rs:63 | rules.queued | Queued {verb} {name}. It waits for the seal's delay. |
| dialog/actions/apply_block.rs:82 | rules.name_sites | Block {sites} |
| dialog/actions/apply_block.rs:91 | rules.name_apps | Block the {apps} app |
| dialog/actions/mod.rs:114 | rules.phrase_app | the {app} app |
| dialog/actions/mod.rs:120 | rules.phrase_custom | anything about {topic} |
| dialog/block_sites.rs:69 | rules.phrase_subreddit | the {name} subreddit |
| seal_gate/gated_change.rs:36 | rules.verbs.turning_off | turning off |
| seal_gate/gated_change.rs:40 | rules.verbs.turning_on | turning on |
| seal_gate/gated_change.rs:44 | rules.verbs.sealing | sealing |
| seal_gate/gated_change.rs:46 | rules.verbs.deleting | deleting |
| custom_rules/pack_change.rs:37 | rules.verbs.removing | removing |
| dialog/applied_edit.rs:70 | rules.verbs.shortening | shortening |
| dialog/applied_edit.rs:71 | rules.verbs.removing_sites_from | removing sites from |
| dialog/applied_edit.rs:76 | rules.verbs.changing | changing |
| dialog/spoken_length.rs:114 | rules.duration.hour | {n} hour |
| dialog/spoken_length.rs:114 | rules.duration.hours | {n} hours |
| dialog/spoken_length.rs:115 | rules.duration.minute | {n} minute |
| dialog/spoken_length.rs:115 | rules.duration.minutes | {n} minutes |
| dialog/spoken_length.rs:119 | rules.duration.hours_and_minutes | {hours} and {minutes} |
| dialog/slots/length_slot.rs:78 | rules.span.for_until | for {minutes}, until {time} |
| dialog/slots/length_slot.rs:80 | rules.span.until | until {time} |
| dialog/slots/length_slot.rs:81 | rules.span.always | until you turn it off |
| dialog/block_sites.rs:6 | rules.site_names."x.com/explore" | the Explore page on X |
| dialog/block_sites.rs:7 | rules.site_names."youtube.com/shorts" | YouTube Shorts |
| dialog/block_sites.rs:8 | rules.site_names."instagram.com/reels" | Instagram Reels |
| dialog/block_sites.rs:9 | rules.site_names."news.ycombinator.com" | Hacker News |
| dialog/block_sites.rs:10 | rules.site_names."youtube.com" | YouTube |
| dialog/block_sites.rs:11 | rules.site_names."reddit.com" | Reddit |
| dialog/block_sites.rs:12 | rules.site_names."x.com" | X |
| dialog/block_sites.rs:13 | rules.site_names."instagram.com" | Instagram |
| dialog/block_sites.rs:14 | rules.site_names."tiktok.com" | TikTok |
| dialog/block_sites.rs:15 | rules.site_names."facebook.com" | Facebook |
| dialog/block_sites.rs:16 | rules.site_names."netflix.com" | Netflix |
| dialog/block_sites.rs:17 | rules.site_names."twitch.tv" | Twitch |
| dialog/block_sites.rs:18 | rules.site_names."discord.com" | Discord |
| dialog/actions/setup_answers.rs:84 and turn_context.rs:189 | status.list_header | You have {count} on. {items}. |
| turn_context.rs:187 | status.list_none_plain | You have no rules on right now. |
| dialog/actions/setup_answers.rs:78 | status.count_one | 1 rule |
| dialog/actions/setup_answers.rs:78 | status.count_many | {n} rules |
| dialog/actions/setup_answers.rs:80 | status.list_item | {name} blocks {target}, {state} |
| dialog/actions/setup_answers.rs:61 | status.state_sealed | sealed |
| dialog/actions/setup_answers.rs:63 | status.state_unsealed | not sealed |
| dialog/actions/setup_answers.rs:82 | status.list_more | plus {more} more |
| dialog/actions/setup_answers.rs:41 | status.pass_open | {site} is open for {left} more {unit} on a pass from {rule}. |
| dialog/actions/setup_answers.rs:40 | status.unit_minute | minute |
| dialog/actions/setup_answers.rs:40 | status.unit_minutes | minutes |
| dialog/actions/setup_answers.rs:44 | status.blocked_all | All of {site} is blocked by {rule}. |
| dialog/actions/setup_answers.rs:48 | status.blocked_section | Only {sections} is blocked, by {rule}. The rest of {site} is open. |
| dialog/actions/setup_answers.rs:51 | status.schedule_inactive | {rule} covers {site}, but its schedule is not active right now. |
| dialog/actions/setup_answers.rs:54 | status.rule_off | {rule} covers {site}, but it is off. |
| dialog/actions/setup_answers.rs:56 | status.nothing_blocks | Nothing blocks {site} right now. |
| dialog/actions/confirm_steps.rs:19 NOTHING_TO_SEAL | seal.nothing_to_seal | There's no rule to seal right now. |
| dialog/actions/confirm_steps.rs:51, 95 | seal.already_sealed | {name} is already sealed, so I left its seal as it is. |
| dialog/actions/confirm_steps.rs:99 | seal.sealed_until | Sealed {name} until {time}. |
| dialog/actions/confirm_steps.rs:100 | seal.sealed_until_end | Sealed {name} until its schedule ends. |
| dialog/actions/confirm_steps.rs:102 | seal.sealed_countdown | Sealed {name} with a 10 minute countdown seal. |
| seal_gate/gated_change.rs:77 | seal.sealed_countdown | Sealed {name} with a 10 minute countdown seal. (was "with a 5-minute countdown", 300 s; now 600 s) |
| dialog/actions/confirm_steps.rs:107 | seal.seal_failed | I couldn't seal that rule, so nothing changed. |
| dialog/actions/turn_off.rs:31 | seal.sealed_reply | {name} has {seal}, so {outcome}. {step} |
| dialog/actions/confirm_steps.rs:77, 129 | seal.outcome_kept | I kept it |
| dialog/actions/turn_off.rs:57 | seal.outcome_stays_on | it stays on |
| dialog/setup/rule_view.rs:42 | seal.kinds.no_seal | no seal |
| dialog/setup/rule_view.rs:43 | seal.kinds.countdown | countdown seal |
| dialog/setup/rule_view.rs:44 | seal.kinds.queued_delay | delay seal |
| dialog/setup/rule_view.rs:45 | seal.kinds.typing | typing seal |
| dialog/setup/rule_view.rs:46 | seal.kinds.task | task seal |
| dialog/setup/rule_view.rs:47 | seal.kinds.edit_window | edit window seal |
| dialog/setup/rule_view.rs:48 | seal.kinds.active_schedule | active schedule seal |
| dialog/setup/rule_view.rs:49 | seal.kinds.partner_password | partner password seal |
| dialog/setup/rule_view.rs:50 | seal.kinds.restart | restart seal |
| dialog/setup/rule_view.rs:51 | seal.kinds.verifier | verifier seal |
| dialog/actions/undo_step.rs:17 NOTHING | undo.nothing | There's nothing to undo in this thread. |
| dialog/actions/undo_step.rs:18 CHANGED_SINCE | undo.changed_since | That rule changed since, so I left it as it is. |
| dialog/actions/undo_step.rs:71 | undo.refused | {name} has {seal}, so I can't undo that yet. {step} |
| dialog/actions/undo_step.rs:126 | undo.done_removed | Undone. I removed {names}. |
| dialog/actions/undo_step.rs:127 | undo.done_restored | Undone. {names} is back as it was. |
| dialog/actions/undo_step.rs:128 | undo.done_both | Undone. I removed {removed} and put back {restored}. |
| dialog/applied_edit.rs:105 | edit.block_gone | That block is gone, so nothing changed. |
| dialog/applied_edit.rs:109 | edit.only_timed | I can only change timed site blocks, so I left {name} as it is. |
| dialog/applied_edit.rs:112 | edit.nothing_changed | Nothing changed. {summary} stays as it is. |
| dialog/applied_edit.rs:83 | edit.summary | {sites} for {minutes} |
| dialog/applied_edit.rs:138 | edit.done_blocking | Done. Blocking {summary}. |
| dialog/applied_edit.rs:140 | edit.done_off | Done. {name} is now off. |
| turn_context.rs:184 | pass.count | You have {count} recorded passes. |
| seal_gate/pass_grant.rs:18 | pass.no_pass | {name} has no pass, so none was recorded. |
| seal_gate/pass_grant.rs:24 | pass.usage_unreadable | I couldn't read your usage file, so no pass was recorded. |
| seal_gate/pass_grant.rs:28 | pass.needs_focus | No pass for {name} yet: it needs {required} focus seconds and {done} are done. |
| seal_gate/pass_grant.rs:32 | pass.not_yet | No pass for {name} yet: {reason} |
| seal_gate/pass_grant.rs:37 | pass.file_unreadable | I couldn't read your pass file, so I left it unchanged. |
| seal_gate/pass_grant.rs:41 | pass.refused | No pass for {name}: {error}. |
| seal_gate/pass_grant.rs:44 | pass.save_failed | I couldn't save your pass file, so no pass was recorded. |
| seal_gate/pass_grant.rs:52 | pass.recorded | Recorded a pass for {name}. |
| seal_gate/pass_grant.rs:63 | pass.reason_countdown | its {seconds} second countdown has to run in the leko app. |
| seal_gate/pass_grant.rs:68 | pass.reason_other | its requirement has to be done in the leko app. |
| seal_gate/unlock_start.rs:49 | unlock.needs_challenge | {name} has a seal that needs a typed check, a password or a verifier, so unlock it in the leko app. Nothing changed. |
| seal_gate/unlock_start.rs:51 | unlock.no_countdown_changed | {name} has no countdown seal, so there is nothing to start. Nothing changed. |
| seal_gate/unlock_start.rs:61 | unlock.no_countdown | {name} has no countdown seal, so there is nothing to start. |
| seal_gate/unlock_start.rs:58, 81 | unlock.proof_unreadable | I couldn't read your proof file, so no unlock was started. |
| seal_gate/unlock_start.rs:63 | unlock.clock_behind | The Mac clock is behind the last time Leko checked it, so no unlock was started. |
| seal_gate/unlock_start.rs:65 | unlock.started | Unlock started for {name}. It opens in {n} minutes. |
| seal_gate/unlock_start.rs:67 | unlock.already_started | Unlock already started for {name}. It opens in {n} minutes. |
| seal_gate/unlock_start.rs:69, 82 | unlock.ready | Unlock for {name} is ready now. |
| seal_gate/unlock_start.rs:83 | unlock.restart_started | Unlock started for {name}. Restart your Mac to finish it. |
| seal_gate/unlock_start.rs:84 | unlock.restart_already | Unlock already started for {name}. Restart your Mac to finish it. |
| dialog/setup/rule_view.rs:156 | unlock.step_running | Its unlock opens in {n} minutes. |
| dialog/setup/rule_view.rs:160 | unlock.step_countdown | Say start unlock for {rule}, then wait {n} minutes. |
| dialog/setup/rule_view.rs:162 | unlock.step_restart | Say start unlock for {rule}, then restart your Mac. |
| dialog/setup/rule_view.rs:164 | unlock.step_schedule_time | It opens at {time}. |
| dialog/setup/rule_view.rs:165 | unlock.step_schedule_end | It opens when its schedule ends. |
| dialog/setup/rule_view.rs:168 | unlock.step_delay | Changes to it wait {n} minutes before they apply. |
| dialog/setup/rule_view.rs:170, dialog/actions/undo_step.rs:69 | unlock.step_fallback | Unlock it in the leko app. |
| seal_gate/pomodoro_start.rs:27 | pomodoro.not_pomodoro | {name} doesn't have a Pomodoro schedule. Nothing changed. |
| seal_gate/pomodoro_start.rs:29 | pomodoro.already_running | A Pomodoro session is already running for {name}: {phase}. Nothing changed. |
| core/src/domain/schedule_eval.rs:231 | pomodoro.started | Pomodoro started for {name}: {work} of work, then a {break_minutes} minute break, {cycles}. |
| core/src/domain/schedule_eval.rs:215 | pomodoro.phase_not_started | not started |
| core/src/domain/schedule_eval.rs:216 | pomodoro.phase_finished | finished |
| core/src/domain/schedule_eval.rs:217 | pomodoro.phase_work | work, {left} left, cycle {cycle} of {cycles} |
| core/src/domain/schedule_eval.rs:220 | pomodoro.phase_break | break, {left} left, cycle {cycle} of {cycles} |
| custom_rules/rule_create.rs:11 ASK_TOPIC | custom.ask_topic | What topic should I block? Nothing was saved. |
| custom_rules/rule_create.rs:54 | custom.already_exists | A rule for {topic} already exists, so nothing changed. |
| custom_rules/rule_create.rs:70 | custom.not_made | I couldn't make that rule, so nothing was saved. |
| custom_rules/rule_create.rs:73 | custom.saved | Saved a rule blocking sites about {topic}. |
| custom_rules/pack_change.rs:20 UNKNOWN_RULE | custom.unknown_rule | I couldn't find that custom rule, so nothing changed. |
| custom_rules/pack_change.rs:125 | custom.many_match | {count} custom rules match, so nothing changed. Which one: {first} or {second}? |
| custom_rules/pack_change.rs:138 | custom.phrase_rule | the {topic} rule |
| custom_rules/list_reply.rs:9 | custom.list_none | Nothing is on. You have no custom rules turned on. |
| custom_rules/list_reply.rs:11 | custom.list_on | Custom rules on: {rules}. |
| custom_rules/list_reply.rs:40 | custom.list_and_more | {names} and {more} more |
| custom_rules/pack_change.rs:19 UNKNOWN_PACK | packs.unknown | I don't know a pack by that name, so nothing changed. |
| custom_rules/mod.rs:47 | packs.many | I heard {packs}. Please name one pack at a time. |
| custom_rules/pack_change.rs:47 | packs.allow_only | {name} only lets sites through. Say turn it on or off. |
| custom_rules/pack_change.rs:71 | packs.not_saved | {name} isn't saved, so nothing changed. |
| custom_rules/pack_change.rs:73 | packs.seal_on_other | The seal on {other} blocks {verb} {name}. |
| custom_rules/pack_change.rs:25 | packs.phrase_pack | the {pack} pack |
| custom_rules/list_reply.rs:18 | packs.list_none | Nothing is on. No policy packs are turned on. |
| custom_rules/list_reply.rs:20 | packs.list_on | Policy packs on: {packs}. |
| replies.rs:30 REPLY_TERM | terms.menu | I can explain target, schedule, seal, pass, policy pack, custom rule and Pomodoro. Which one? |
| dialog/term_help/terms.rs:12 TERM_LIST | terms.term_list | target, schedule, seal, pass, policy pack, custom rule and Pomodoro |
| dialog/term_help/explain.rs:71 | terms.unknown_word | {Word} is not a Leko word. I can explain {term_list}. |
| dialog/term_help/explain.rs:102 | terms.example_target | Your {rule} rule's target is {target}. |
| dialog/term_help/explain.rs:112 | terms.example_schedule | Your {rule} rule's schedule {when}. |
| dialog/term_help/explain.rs:107 | terms.when_ends | ends at {time} |
| dialog/term_help/explain.rs:108 | terms.when_routine | is a weekly routine |
| dialog/term_help/explain.rs:109 | terms.when_pomodoro | is a Pomodoro |
| dialog/term_help/explain.rs:110 | terms.when_always | is always on |
| dialog/term_help/explain.rs:116 | terms.example_seal | Your {rule} rule has {seal}. |
| dialog/term_help/explain.rs:121 | terms.example_pass_active | Your {rule} rule is on a pass until {time}. |
| dialog/term_help/explain.rs:124 | terms.example_pass_earn | Your {rule} rule lets you earn a pass. |
| dialog/term_help/explain.rs:129 | terms.example_pack | Your {pack} policy pack is {state}. |
| dialog/term_help/explain.rs:128 | terms.state_on | on |
| dialog/term_help/explain.rs:128 | terms.state_off | off |
| dialog/term_help/explain.rs:133 | terms.example_custom | Your {rule} custom rule blocks anything about {topic}. |
| dialog/term_help/explain.rs:137 | terms.example_pomodoro | Your {rule} rule runs on a Pomodoro schedule. |
| dialog/term_help/focus_offer.rs:28 COVERED | focus.covered | Your rules already block the usual distractions. Pick one small task and give it 25 minutes. |
| dialog/term_help/focus_offer.rs:99 | focus.turned_on | {name} is on for 1 hour, until {time}. |
| dialog/term_help/urge_reply.rs:20 CALM | urge.calm | That pull is real, and it fades if you ride it out. |
| dialog/term_help/urge_reply.rs:33 | urge.wait_ten | {calm} Give it ten minutes before you decide. |
| dialog/term_help/urge_reply.rs:45 | urge.still_blocked_until | {calm} {site} stays blocked by {rule} for {left} more minutes, until {time}. |
| dialog/term_help/urge_reply.rs:47 | urge.still_blocked | {calm} {site} stays blocked by {rule}. |
| seal_gate/mod.rs:22 UNREADABLE | errors.unreadable | I couldn't read your rules file, so I left it unchanged. |
| seal_gate/mod.rs:23 UNSAVED | errors.unsaved | I couldn't save your rules file, so nothing changed. |
| seal_gate/mod.rs:48 | errors.clock | I couldn't read the clock, so nothing changed. |
| seal_gate/mod.rs:92, 119, seal_gate/pomodoro_start.rs:19 | errors.which_rule | Which rule? Say its site or its name. Nothing changed. |
| seal_gate/mod.rs:91 | errors.no_rule_matches | No rule matches {site}, so nothing changed. |
| seal_gate/mod.rs:83 | errors.by_voice_limits | By voice I can turn a rule on or off, seal it, delete it, ask for its pass or start its countdown unlock. Other changes go through the leko app. |
| dialog/actions/confirm_steps.rs:21 GONE | errors.gone | That rule is gone, so nothing changed. |
| dialog/block_draft.rs:15 ASK_LENGTH_AGAIN | errors.ask_length_again | I couldn't read that length. Say two hours or 90 minutes. |
| dialog/block_draft.rs:17 ASK_ANYTHING | errors.ask_anything | I didn't catch a site or a length. Try YouTube for two hours. |
| dialog/actions/turn_steps.rs:223 (reworded) | errors.unknown_app | I don't know {name}. Which app did you mean? |
| new | errors.list_added_skipped | Added {count} sites from {file}. I skipped {skipped} lines I couldn't read. |
| new | errors.list_added | Added {count} sites from {file}. |
| new | errors.list_empty | I couldn't find any sites in {file}. |
| new | errors.list_too_big | {file} is too big. Please use a list under 256 KB. |
| new | errors.list_truncated | I kept the first 200 sites from {file}. |
| new | errors.list_unreadable | I couldn't read {file}. |
| new | errors.list_wrong_type | I can only read .txt or .csv lists. |
| browser_guard_voice/status_reply.rs:20 REPAIR_FAILED | browser.repair_failed | I could not fix browser protection. Please try again. |
| core/.../guard_speech.rs:39 | browser.warning | {browser} is not protected by Leko. It will close in {seconds} seconds unless the Leko extension is on. |
| core/.../guard_speech.rs:43 | browser.closed | {browser} was closed because the Leko extension was not on. |
| core/.../guard_speech.rs:17-21 | browser.browser_fallback | a browser |
| core/.../guard_speech.rs:59 | browser.cannot_check | I cannot check browser protection right now. The Leko enforcer is not running. |
| core/.../guard_speech.rs:62 | browser.none_running | No browsers are running right now. |
| core/.../guard_speech.rs:72 | browser.protected_one | {browsers} is protected. |
| core/.../guard_speech.rs:72 | browser.protected_many | {browsers} are protected. |
| core/.../guard_speech.rs:75 | browser.unprotected_one | {browsers} is not protected. |
| core/.../guard_speech.rs:75 | browser.unprotected_many | {browsers} are not protected. |
| core/.../guard_speech.rs:78 | browser.starting_one | {browsers} is starting up. |
| core/.../guard_speech.rs:78 | browser.starting_many | {browsers} are starting up. |
| core/.../guard_speech.rs:86 | browser.repair_none | No supported browsers are installed, so there was nothing to fix. |
| core/.../guard_speech.rs:87 | browser.repair_already | Browser protection was already set up for {browsers}. |
| core/.../guard_speech.rs:88 | browser.repair_fixed | Fixed browser protection for {browsers}. |
| core/.../guard_speech.rs:90 | browser.repair_fixed_and_already | Fixed browser protection for {written}. It was already set up for {unchanged}. |
| dialog/block_step.rs:6 YES | option_sets.yes_no (yes) | Yes (hears: yes, yes please, yep, yeah, confirm, go ahead, do it, sounds good, yes confirm) |
| dialog/block_step.rs:7 NO | option_sets.yes_no (no) | No (hears: no, nope, no thanks, cancel, cancel that, never mind, forget it, scratch that) |
| dialog/actions/setup_answers.rs:15 NO_RULES | node.offer_first_rule | You have no rules yet. Want me to make one? |
| dialog/actions/setup_answers.rs:16 NONE_ON | node.offer_rule_none_on | You have no rules on right now. Want me to make one? |
| dialog/block_draft.rs:133 | node.confirm_block | Block {sites} for {minutes}? Say yes to confirm. |
| dialog/actions/turn_off.rs:89 | node.offer_block | You have no {sites} rule on. Did you want to block {sites}? |
| dialog/actions/turn_steps.rs:87 | node.clash | The {app} app, the {site} website, or both? |
| dialog/actions/confirm_steps.rs:57 | node.confirm_seal_until | Seal the {target} block until {time}? You won't be able to turn it off or delete it before then. |
| dialog/actions/confirm_steps.rs:61 | node.confirm_seal_countdown | Seal the {target} block with a 10 minute countdown seal? Turning it off would then take a 10 minute wait. |
| dialog/actions/confirm_steps.rs:81 | node.confirm_delete | Delete the {target} rule? {Target} will be open again right away. |
| dialog/term_help/focus_offer.rs:43 | node.focus_turn_on | {name} is off. Want me to turn it on for an hour so you can focus? |
| replies.rs:32 REPLY_FOCUS_HELP, dialog/term_help/focus_offer.rs:59 | node.focus_block | Want me to block {sites} for an hour so you can focus? |
| dialog/term_help/focus_offer.rs:67 | node.urge_offer_site | Nothing blocks {site} right now. Want me to block it for an hour? |
| ASK_START, ASK_TARGET (retired), new | node.ask_target_kind | What target should I use? |
| ASK_SITE (retired), new | node.pick_site | Which website should I block? |
| new | node.pick_app | Which app should I block? |
| new | node.pick_pack | Which policy pack should I use? |
| new | node.speak_custom | What should the custom rule block? Say a topic or type it. |
| ASK_LENGTH, ASK_HOW_LONG (retired), new | node.ask_schedule | What schedule should I use for {target}? |
| dialog/actions/apply_block.rs:107 | node.rule_applied | Blocked {targets} {span}. |
| dialog/block_draft.rs:12 ASK_START | (retired) | Sure. Which site should I block, and for how long? |
| dialog/block_draft.rs:13 ASK_SITE | (retired) | Which site should I block? |
| dialog/block_draft.rs:14 ASK_LENGTH | (retired) | How long should I block it? Say two hours or 90 minutes. |
| dialog/block_draft.rs:16 ASK_HOW_LONG | (retired) | For how long, or until you turn it off? |
| dialog/actions/mod.rs:23 ASK_TARGET | (retired) | What target should I block? |
