# F1 decision page: policy-packs-and-voice-custom-rules

Contract draft: `.agent/contracts/policy-packs-and-voice-custom-rules.md` (19 criteria, cli and data checklists covered).
Reply "yes to all" or name the numbers you want changed, then type `/contract open policy-packs-and-voice-custom-rules`.

| # | Choice | Recommended answer |
|---|---|---|
| 1 | Where packs are saved | As ordinary rules in rules.json (`pack-social_media`, TopicDetectedWebsites target). Seals, schedules and hot reload work for free, and the file format does not change. |
| 2 | Starting state | All 15 packs off until you turn one on, like the original config. |
| 3 | Allow pack vs a sealed block pack | Turning on an allow pack that would exempt a sealed block pack is blocked or queued by the seal. Turning an allow pack off is instant. |
| 4 | Allow packs vs custom rules | Allow packs never undo a custom website rule, and never undo nsfw or streaming. |
| 5 | Streaming | Stays always on as hard safety next to nsfw, and is not one of the 15. |
| 6 | Accuracy bar (AC-006) | On 40 saved pages (31 old cases plus 9 near-misses), each block pack catches at least 90% of its real pages and blocks 0 near-misses. |
| 7 | Speed bar (AC-018) | 15 packs plus 2 custom rules in one batch: median 1.5 s or less on this Mac with Metal. |
| 8 | Voice routing | No new router intents. Pack and rule phrases are caught inside today's change and inspect turns. Common words (work, email, news, math) need "sites", "pack" or "category". |
| 9 | Spoken name | "AI chatbot" (your spec) replaces today's "AI chatbots". |

## Notes
- The old packs (commit 94bf1e8) were 3-step trees with no spoken names. Each one becomes a single contrastive yes or no question, and its boundary text moves into the No option.
- `kroko-background-dictation` is still open with 12 of 12 criteria showing evidence. It can be closed separately with `/contract done kroko-background-dictation`.
- One test file moves (`cli/tests/custom_rules_cli.rs` into `cli/tests/website_rules/`), because that folder is at the 8 entry limit.
