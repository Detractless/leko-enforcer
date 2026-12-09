# Contract: policy-packs-and-voice-custom-rules

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
The user can turn on any of the 15 built-in policy packs (9 block packs, 6 allow packs) from the CLI or by voice, and the running daemon scores every active pack as its own yes or no question in one batched GLiDE pass on the untouched Facts Blob, with nsfw and streaming never overridable and shadow_mode always false. Maeve can also create, list, toggle and remove custom website rules and packs by voice, and every weakening change goes through core's fail-closed allow_edit seal check.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: Core has one catalog of exactly 15 packs: block packs games, gambling, music, shopping, food_delivery, coding, social_media, ai_chatbots, manga_comics, and allow packs education, math, language_arts, email, work, news, each with its kind, a plain spoken name (gaming, gambling, music, shopping, food delivery, coding, social media, AI chatbot, manga and comics, education, math, language arts, email, work, news) and the original exemption map from commit 94bf1e8 (social_media by email; manga_comics by news; ai_chatbots by work; coding by education and work; work and education exempt games, music, shopping, food_delivery; news exempts games, music, shopping; math and language_arts exempt games, music); nsfw, streaming and any short-form video id are not in it.
  - evidence: core/tests/native_vocabulary.rs "policy_pack_catalog_has_the_fifteen_packs_spoken_names_and_exemption_map"
  - breaker: a pack is missing, renamed, given the wrong kind or exemption list, or nsfw, streaming or a short video pack sneaks into the toggleable catalog.
- AC-002: A pack is saved as an ordinary rule in the daemon's rules.json (id `pack-ID`, target TopicDetectedWebsites with policy_packs [ID], AlwaysOnSchedule, ForceClosePenalty, NoSeal), so the file format and NativeStore version do not change and a rules.json written before this feature still loads byte-for-byte the same.
  - evidence: core/tests/native_store.rs "pack_rules_round_trip_and_old_rules_files_still_load"
  - breaker: packs are stored in a new top-level key that `deny_unknown_fields` rejects, or loading an old file changes or drops a rule.
- AC-003: Seal rules for packs are fail-closed in core: turning a block pack on is allowed at once; turning a block pack off or removing it goes through allow_edit as Pause or Delete; turning an allow pack off is allowed at once; turning an allow pack on is checked with allow_edit as a Pause against every enabled block pack it exempts, so a sealed block pack makes it Blocked or Queued.
  - evidence: core/tests/native_seals.rs "pack_edits_obey_seals_and_allow_packs_cannot_weaken_a_sealed_block_pack"
  - breaker: switching on "allow education" quietly unblocks a sealed gaming pack, or a sealed block pack can be turned off without its seal.
- AC-004: Every active pack is sent to GLiDE as its own two-option Choice (violates or does not violate) with contrastive wording: the Yes text says what counts and the No text names what looks similar but does not count (for example news, reviews, guides, wikis, store help pages), no text contains a snake_case id, and every pack threshold is 0.70.
  - evidence: glide/tests/website_speed/policy_packs.rs "each_pack_is_its_own_two_option_question_with_contrastive_wording_at_0_70"
  - breaker: packs are merged into one multi-way softmax, a No option is a bare "No", or a pack uses a different threshold.
- AC-005: All active packs and all active custom website rules for one page are scored in one score_batch call (one forward pass), and each pack's probability is independent: on the 12 regression pages, a pack scored alone and scored with all 15 packs active differs by 0.001 or less.
  - evidence: glide/tests/website_speed/policy_packs.rs "all_active_packs_score_in_one_batch_with_independent_probabilities"
  - breaker: packs are scored one call at a time, or one pack's score moves when other packs are switched on.
- AC-006: On the saved pack fixture (the 31 cases from the old benchmark plus one near-miss page per block pack), the real model on this Mac matches at least 90% of each block pack's Yes cases and blocks zero near-miss pages (news, reviews, guides, wikis about the topic); the run is saved as a JSON report.
  - evidence: glide/tests/website_speed/policy_packs.rs "every_block_pack_keeps_its_yes_cases_and_never_blocks_near_misses"
  - breaker: wording that blocks a news article about gambling or a game review, or misses most real shopping pages, ships unnoticed.
- AC-007: Composition follows the catalog: a matched block pack is set aside only when a matched, enabled allow pack exempts it; allow packs never set aside nsfw, streaming or a custom website rule; with all 6 allow packs on and matching, an nsfw or streaming page is still blocked, and every response has shadow_mode false and nsfw_overridable false.
  - evidence: glide/tests/website_speed/policy_packs.rs "allow_packs_exempt_only_their_listed_block_packs_and_never_hard_safety"
  - breaker: "allow work" unblocks adult content or a custom rule, or an allow pack exempts a block pack that is not on its list.
- AC-008: The daemon sends GLiDE the exact same Facts Blob string for packs as for the website check (byte for byte, no trimming), and a thin page (under 100 characters of facts) still gets its pack batch.
  - evidence: daemon/tests/wave2/policy_packs.rs "packs_get_the_untouched_facts_blob_and_thin_pages_are_still_scored"
  - breaker: pack scoring trims the blob, uses a shorter input, or skips thin pages so they slip through.
- AC-009: rules_hash includes the sorted ids of the active packs and a pack-wording tag, so turning any pack on or off makes the very next evaluate of an already cached page call GLiDE again instead of reusing the old verdict.
  - evidence: daemon/tests/wave2/policy_packs.rs "toggling_a_pack_invalidates_cached_verdicts_at_once"
  - breaker: a cached ALLOW keeps serving a social media page for up to an hour after the user turns on the social media pack.
- AC-010: A page blocked by a pack is spoken and shown with the plain name: "SITE is blocked because it's in the social media category." for each of the 9 block packs (gaming, gambling, music, shopping, food delivery, coding, social media, AI chatbot, manga and comics), never a snake_case id; when both a pack and a custom rule match, the highest-scoring one is named.
  - evidence: daemon/tests/policy_and_speech.rs "pack_blocks_speak_the_plain_category_name"
  - breaker: the blocked page says "manga_comics" or "ai_chatbots", or coding falls through to the bare "SITE is blocked."
- AC-011: `leko list-packs` (with `--json`), `leko enable-pack --id ID` and `leko disable-pack --id ID` work on the daemon's rules file, follow AC-003 for seals, refuse nsfw, streaming and unknown ids with exit 1 and an unchanged file, print usage on stderr with exit 2 for missing arguments, and saying enable twice exits 0 with "That pack is already on."
  - evidence: cli/tests/website_rules/policy_packs_cli.rs "pack_commands_obey_seals_refuse_hard_safety_and_report_errors"
  - breaker: the CLI can disable a sealed pack, turn off nsfw, or writes a file the daemon never reads.
- AC-012: By voice, "Block websites about sports streaming" and "Add a custom website rule to block celebrity gossip" each save one enabled CustomWebsiteRule with the topic text ("sports streaming", "celebrity gossip") and Maeve says a short confirmation; an empty topic saves nothing and Maeve asks what to block; the same text twice saves nothing and says it already exists.
  - evidence: voice_rs/tests/website_rules_voice/custom_rules.rs "voice_creates_custom_website_rules_from_plain_speech"
  - breaker: the voice path saves a SpecificWebsites rule named "websites about sports streaming", saves a blank rule, or stores a duplicate.
- AC-013: By voice, "Block social media", "Enable the gaming pack" and "Allow education sites" turn the matching pack on through AC-003, using whole-word matching on the spoken names and their listed synonyms; "turn off adult content" or "allow streaming" changes nothing and Maeve says that filter always stays on.
  - evidence: voice_rs/tests/website_rules_voice/packs.rs "voice_turns_packs_on_with_whole_word_names_and_never_touches_hard_safety"
  - breaker: "I'm working on my homework" enables the work pack, "socialmedia.example" matches social media, or a voice turn can weaken nsfw.
- AC-014: By voice, "List my custom rules" and "What policy packs are on?" answer from the real rules file in one or two short sentences (at most 5 names, then "and N more"), and "nothing is on" when empty.
  - evidence: voice_rs/tests/website_rules_voice/listing.rs "voice_lists_custom_rules_and_active_packs_briefly"
  - breaker: Maeve reads ids or JSON aloud, lists app rules as custom rules, or says nothing when the list is empty.
- AC-015: By voice, "Turn off the social media pack", "Remove the sports streaming rule" and "Turn off education" go strictly through core's allow_edit (sealed: blocked or queued with the existing seal replies), an unknown name changes nothing and says so, and two matching rules make Maeve ask which one and change nothing.
  - evidence: voice_rs/tests/website_rules_voice/packs.rs "voice_turning_packs_and_custom_rules_off_never_gets_around_a_seal"
  - breaker: a voice "remove" deletes a sealed rule, or a vague name removes the wrong rule.
- AC-016: Voice edits write the daemon's real rules.json with core's atomic save, a corrupt or empty rules.json is never overwritten (Maeve says she can't read the rules file), and after a voice add or pack change the very next daemon evaluate uses it with no restart.
  - evidence: daemon/tests/wave2/policy_packs.rs "voice_rule_and_pack_edits_reach_the_next_evaluate_without_restart"
  - breaker: the voice path writes a different file, replaces a corrupt file with an empty one, or the daemon needs a restart.
- AC-017: Every new Maeve reply in this feature is calm and short (at most 2 sentences, at most 25 words), has no em dash or en dash, and never contains a snake_case id.
  - evidence: voice_rs/tests/maeve_replies.rs "website_rule_and_pack_replies_are_short_plain_and_dash_free"
  - breaker: a reply says "food_delivery pack enabled — done" or reads a long list.
- AC-018: With 15 packs and 2 custom rules active, the one pack batch on the 12 regression pages has a median time of 1.5 s or less on this Mac with Metal, measured and saved in the same JSON report as AC-006.
  - evidence: glide/tests/website_speed/policy_packs.rs "fifteen_packs_and_two_rules_score_within_the_saved_latency_limit"
  - breaker: the batch grows so slow that pages show long before their verdict lands.
- AC-019: Every touched code file stays under 350 lines, no folder goes over 8 code files, and `git diff 8bcc68b` shows no change under glide/src/msi/ or src/blocker-extension/.
  - evidence: glide/tests/guardrails.rs "policy_pack_work_leaves_msi_and_blocker_extension_untouched"
  - breaker: the work edits engine internals, a protected browser path, or pushes evaluate.rs or website_verdict.rs over 350 lines.

## Checklist coverage
- CLI-1 -> criterion:AC-011
- CLI-2 -> criterion:AC-011
- CLI-3 -> criterion:AC-011
- DATA-1 -> criterion:AC-016
- DATA-2 -> criterion:AC-016
- DATA-3 -> criterion:AC-002

## Edge cases
- rules.json holds a pack id that is not in the catalog (hand-edited, or a future short video id) -> AC-002
- rules.json is empty or corrupt when a voice or CLI pack change arrives -> AC-016
- an allow pack is enabled while a block pack it exempts is sealed -> AC-003
- a spoken pack word is part of another word or a domain ("networking", "socialmedia.example") -> AC-013
- the GLiDE worker fails halfway through the pack batch -> AC-008
- every pack is switched off, so the batch has only custom rules or nothing -> AC-005
- one rule hand-edited to list two packs in policy_packs -> out-of-scope: CLI and voice only write one pack per rule; the daemon scores each listed id, but no test pins the two-pack shape

## Out of scope
- A short-form video pack (explicit anti-goal).
- New GLiDE router intents or any change to the Pass K prompts and their parity set.
- Any edit under glide/src/msi/ or src/blocker-extension/.
- Custom user-made packs (the old custom_policy_builder) and the old lexical signal fallback.
- Per-pack schedules or sealing a pack by a new voice phrase (the existing seal commands keep working on pack rules as ordinary rules).
- Turning nsfw or streaming off by any path.

## Decisions
- Packs are stored as ordinary rules with the existing TopicDetectedWebsites target | seals, schedules, passes and hot reload work with no file format change | REVERSIBLE
- All 15 packs start off; nothing changes for the user until a pack is turned on | matches the original config.json, where only nsfw and streaming were live | REVERSIBLE
- The old 3-step gate, intent and boundary tree per pack becomes one contrastive yes or no question per pack | required for one batched pass with independent per-pack probabilities; the boundary text moves into the No option | REVERSIBLE
- Streaming stays an always-on hard-safety check like nsfw and is not one of the 15 | today's Rust website check already runs it and the original config marked it non-overridable | REVERSIBLE
- Allow packs never exempt custom website rules | a rule the user wrote by hand should not be undone by a broad category | REVERSIBLE
- The spoken name for ai_chatbots changes from "AI chatbots" to "AI chatbot" in daemon/src/policy.rs | follows the feature spec; the old test line is updated, not deleted | REVERSIBLE
- No new router intents: pack and custom rule phrases are recognized inside the existing change_state and inspect_state turns, before the old create-site fallthrough | keeps Pass K parity untouched | REVERSIBLE
- Common words (work, email, news, math, music) only match a pack with a pack verb (block, allow, enable, turn on or off) plus "sites", "websites", "pack" or "category", except "block music" | stops everyday speech from toggling packs | REVERSIBLE
- Pack catalog lives in core (core/src/models/target/ with target.rs moved to target/mod.rs); pack wording lives in glide/src/website_speed/policy_packs/; voice code lives in voice_rs/src/custom_rules/; CLI pack commands live in cli/src/commands/custom_rules/packs.rs | core/src/models, cli/src/commands and the voice_rs/src root are each at 8 entries already | REVERSIBLE
- cli/tests/custom_rules_cli.rs moves to cli/tests/website_rules/ next to the new pack test, behind one main.rs | cli/tests already has 8 entries and the guardrail counts entries | REVERSIBLE
- The pack fixture ports the 31 old benchmark cases from commit 94bf1e8 and adds 9 near-miss pages, built as Facts Blob strings by the daemon's own extractor | the old cases had no near-miss coverage per block pack | REVERSIBLE
