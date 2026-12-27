# Leko user vocabulary

This is the canonical ubiquitous language for the native Leko rule engine. It replaces the legacy Cold Turkey terms. A `TechnologyManagementRule` is the one object the user creates and edits.

## Naming rules

- Rust types and enums use `PascalCase`.
- Rust fields, JSON keys and filenames use `snake_case`.
- CLI flags use `kebab-case`.
- No legacy or rule-noun names are allowed in tracked source. `core/tests/banned_words.rs` holds the word list and the scan; it is the only place the rule is spelled out.
- Features marked `[PLANNED]` have no variant, field or flag until implemented.

## The five pillars

| Pillar | Name | Answers |
| --- | --- | --- |
| 1 | `Target` | What is watched |
| 2 | `Schedule` | When the rule is active |
| 3 | `Penalty` | What happens when it is breached, for apps and websites |
| 4 | `Pass` | A temporary bypass that never edits the rule |
| 5 | `Seal` | How the rule is protected from weakening, pausing or deletion |

## TechnologyManagementRule

Fields: `id`, `name`, `enabled`, `target`, `schedule`, `penalty`, `pass`, `seal`, `created_at`, `updated_at`.

## Pillar 1: Target

- `SpecificApps { apps }`
- `AllowOnlyApps { allowed_apps }`
- `SpecificWebsites { sites }`
- `TopicDetectedWebsites { topics, policy_packs }`
- `AllowOnlyWebsites { allowed_sites, allowed_topics }`
- `CustomWebsiteRule { text, yes_description, no_description }`: a custom rule that blocks websites about a topic the user describes in their own words
- `WholeDevice { action }` where `DeviceAction` is `LockScreen`, `Logoff`, `Restart` or `Shutdown`

Invariant: a `WholeDevice` rule has no `penalty` and enforces on every unlock, sign-in and boot. Apps and websites rules require `Some(penalty)`.

Policy packs: 17 packs, 11 block packs and 6 allow packs, each saved as a `pack-ID` rule with a `TopicDetectedWebsites` target and one id in `policy_packs`. All start off, including the adult content and streaming packs, and no allow pack ever exempts those two. CLI: `leko list-packs [--json]`, `leko enable-pack --id ID`, `leko disable-pack --id ID`.

## Pillar 2: Schedule

`Schedule { time_based, usage_based }`.

`time_based` is one of:

- `AlwaysOnSchedule` (the default)
- `OneTimeSchedule { start_at, end_at }`
- `RoutineSchedule { days, windows }`, which wraps past midnight and follows a timezone
- `PomodoroSchedule { work_minutes, break_minutes, cycles, started_at }`: `cycles` work blocks with a break between each, active only during work. Work is 5 to 180 minutes, a break 1 to 60, cycles 1 to 12. CLI: `leko start-pomodoro --id ID`.

`usage_based` is `None`, meaning immediate zero-minute enforcement during the active `time_based`, or one of:

- `TimeLimit { minutes, period }`
- `SessionLimit { max_sessions, period }`

## Pillar 3: Penalty

`ForceClosePenalty` is the default for apps and websites. It enforces continuously on every reopen or revisit until the schedule ends, the usage budget resets or an active pass is earned.

## Pillar 4: Pass

- `NoPass` (the default)
- `EarnPass { requirement, length, cap }`

`PassRequirement` is `PhysicalPass`, `MentalPass`, `CountdownPass`, `TypingPass`, `CustomVerifier(spec)` or `EngagementPass { targets, required_seconds }`.

`PassLength` is `TimedPass { minutes }` or `RestOfDayPass`.

`PassCap` is `LimitedPasses { max_per_window }` or `UnlimitedPasses` (the default).

A pass never edits the rule. It only suspends enforcement until it expires or its cap is reached.

## Pillar 5: Seal

- `NoSeal` (the default)
- `CountdownSeal { wait_seconds, unseal_requested_at }`
- `QueuedDelaySeal { delay_seconds, pending_edits }`, which holds one tweak that can be cancelled before it applies
- `TypingSeal { mode, length }`
- `TaskSeal { task_spec }`
- `EditWindowSeal { days, windows }`
- `ActiveScheduleSeal { buffer_minutes }`
- `PartnerPasswordSeal { password_hash }`
- `RestartSeal`, which opens only after a real Mac restart that follows `leko request-unseal --id ID` or Maeve's "start unlock for RULE", and only for 24 hours after that restart
- `CustomVerifier { spec, fallback_seal }`

Invariant: tightening a rule is always allowed immediately. Weakening, pausing or deleting a rule is blocked unless the seal is satisfied or the change is queued under `QueuedDelaySeal`.

## CustomVerifierSpec

Fields: `addon_id`, `sha256`, `config`.

A sealed add-on cannot be disabled, edited or deleted to bypass a rule. The hash is pinned, the runner snapshot is daemon-owned and read-only, and every attempt carries a fresh `nonce`. Evaluation is fail-closed: a missing runner, hash mismatch, invalid nonce or runtime error always means `NotSatisfied`.

## Ladder names

Every question Maeve asks and every label the pill shows walks this ladder one rung at a time. The rungs, their layers and their spoken aliases live in `docs/vocab/leko-ladder.json`; the display names below are the Title Case spelling that core, voice and the pill all use. A layer is the rung's depth: the pillars are layer 1, their kinds layer 2 or 3 and a kind's values layer 4.

| Layer | Display name | Rust name |
| --- | --- | --- |
| 1 | Target | none |
| 1 | Schedule | none |
| 1 | Penalty | none |
| 1 | Pass | none |
| 1 | Seal | none |
| 1 | Rule Name | none |
| 2 | Use Default Name | none |
| 2 | Apps | none |
| 2 | Websites | none |
| 2 | Whole Device | `WholeDevice` |
| 2 | Apps and Websites | none |
| 3 | Specific Apps | `SpecificApps` |
| 3 | Allow-Only Apps | `AllowOnlyApps` |
| 3 | Specific Websites | `SpecificWebsites` |
| 3 | Topic-Detected Websites | `TopicDetectedWebsites` |
| 3 | Allow-Only Websites | `AllowOnlyWebsites` |
| 3 | Custom Website Rule | `CustomWebsiteRule` |
| 3 | Lock Screen | `LockScreen` |
| 3 | Log Off | `Logoff` |
| 3 | Restart | `Restart` |
| 3 | Shut Down | `Shutdown` |
| 2 | Time-Based | none |
| 2 | Usage-Based | none |
| 3 | Always On Schedule | `AlwaysOnSchedule` |
| 3 | One-Time Schedule | `OneTimeSchedule` |
| 3 | Routine Schedule | `RoutineSchedule` |
| 3 | Pomodoro Schedule | `PomodoroSchedule` |
| 3 | Time Limit | `TimeLimit` |
| 3 | Session Limit | `SessionLimit` |
| 2 | Force Close Penalty | `ForceClosePenalty` |
| 2 | Force Minimize Penalty | `ForceMinimize` |
| 2 | No Pass | `NoPass` |
| 2 | Earn Pass | `EarnPass` |
| 3 | Physical Pass | `PhysicalPass` |
| 3 | Mental Pass | `MentalPass` |
| 3 | Countdown Pass | `CountdownPass` |
| 3 | Typing Pass | `TypingPass` |
| 3 | Custom Verifier Pass | `CustomVerifier` |
| 3 | Engagement Pass | `EngagementPass` |
| 3 | Timed Pass | `TimedPass` |
| 3 | Rest-Of-Day Pass | `RestOfDayPass` |
| 3 | Limited Passes | `LimitedPasses` |
| 3 | Unlimited Passes | `UnlimitedPasses` |
| 2 | No Seal | `NoSeal` |
| 2 | Countdown Seal | `CountdownSeal` |
| 2 | Queued Delay Seal | `QueuedDelaySeal` |
| 2 | Typing Seal | `TypingSeal` |
| 2 | Task Seal | `TaskSeal` |
| 2 | Edit Window Seal | `EditWindowSeal` |
| 2 | Active Schedule Seal | `ActiveScheduleSeal` |
| 2 | Partner Password Seal | `PartnerPasswordSeal` |
| 2 | Restart Seal | `RestartSeal` |
| 2 | Custom Verifier Seal | `CustomVerifier` |

Apps and Websites is a pair marker: it only appears when a name is both an installed app and a website, and picking it makes two rules. The two kinds of custom verifier are told apart by their pillar, so their display names are Custom Verifier Pass and Custom Verifier Seal.

## Planned, not built

`CommunityLinkedApps` and `CommunityLinkedWebsites` are `[PLANNED]`. They are not represented in code until implemented. `PomodoroSchedule` and `RestartSeal` are implemented.

## The model strip

The top of the chat column's message bar is the model strip. It holds the model button on the left and the three dots on the right. Holding the bar opens the Settings page: a back arrow and the bold word "Settings" at the top left (a click on the arrow or its word shuts the page; a hold on the empty top row shuts every open page; a click on any other empty spot does nothing), then the rows "Voice" (with the grey word "On" or "Off" at its right end), "Time style" (with its choice at its right end: "Same as my Mac", "12-hour" or "24-hour"), "Models" (with an arrow at its right end), a thin line and a red "Exit" row with an icon. The pill, a small 55 by 55 box with soft corners that carries a closed eye and a short slash across each corner, is what shows at rest. A click on it opens the bar on its own spot, growing upward, and the pill is not drawn while the bar is open. "Exit" shuts the bar back to the pill.

The "Models" row opens the Models page: a back arrow and the bold word "Models" at the top left (the arrow or its word steps back one page), then one row per model with its icon, its name and one mark at the right end. The mark is a download icon when the model's files are not on this Mac, a connect icon when its tool is not found or signed out, or a switch when it is ready. The switch decides which ready models the bar offers; the last shown model cannot be turned off. A thin line separates the on-device models from the tools (Claude, Gemini, Codex). With no model ready the bar's strip shows the download icon and a tap on it opens this page. An empty list shows the dimmed row "No models"; a settings file that cannot be read shows the dimmed row "Can't read settings".

- Models, in fixed order: `Instant`, `Claude`, `Gemini`, `Codex`. Instant and every added model show the hint "Local". A tool that is set up shows the hint "Cloud via CLI", or "not set up" on a dimmed row when it is missing from `modelTools`. One thin line separates the local rows from the tool rows when the list holds both.
- Config keys in `pill-config.json`: `chosenModel` (`instant`, `claude`, `gemini` or `codex`) and `modelTools` (the tools that are set up), plus `modelList` (written by the voice service: each entry has `id`, `name`, `group` of `device` or `tool`, and `state` of `ready`, `missing` or `connect`) and `hiddenModels` (the ids the user switched off).
- Actions posted by a pick: `model_instant`, `model_claude`, `model_gemini`, `model_codex`. A tap on "Voice" posts `mute_on` or `mute_off`. A tap on "Time style" posts `time_style_12h`, `time_style_24h` or `time_style_mac`. On the Models page the bar posts `check_models`, `hide_model_<id>`, `show_model_<id>` and `connect_model_<id>`; the voice service sends the event `models_needed` when a spoken message arrives with no model ready. "Exit" shuts the bar back to the pill and the app keeps running: it posts `stop` first when a reply is still running, then `thread_end`, once.

## The Add model page

The last row of the Models page is "Add model" (a plus icon). It opens the Add model page: a back arrow and the bold word "Add model", then one row for each model that is known to work with the app and is not on the Mac yet, with its name and its size at the right end (for example "1.2 GB"). With none to add, the page shows the dimmed row "No models to add". A tap on a row starts that download and goes back to the Models page.

- A download shows a gray ring with the percent beside it. A tap on the ring stops it. A download that does not finish shows one short hint beside the download mark: "No space" (under 1 GB would be left free), "Offline" (the network failed), "Failed" (the files did not pass the check) or "Unavailable" (the model is not offered any more). The hint goes when the page shuts or on the next tap.
- Remove: `remove_model_<id>` takes a model off the list. A built-in model (`instant`, `claude`, `gemini`, `codex`) is remembered in the key `removedModels` of `pill-config.json`; a downloaded model's folder goes to the Trash and the model is offered in Add model again. `get_model_<id>` of a removed built-in model brings it back with no download.
- Actions posted: `get_model_<id>` and `stop_model_<id>`. The voice service sends `model_progress` events (`id` and `percent`, or `id` and `status`) and writes the key `addModels` (each entry has `id`, `name` and `size`) beside `modelList`. A removed built-in model is listed there with no size and a tap sends `get_model_<id>` with no ring.

## A model's own page

The page of a model from Hugging Face shows its facts side by side, each value above a small grey label: "State", "Size", "Upload date", "License" and, for a model Leko has tried, "Tested with Leko". The date is always labelled "Upload date"; no file name is shown. Browse and this page are 420 pt wide; every other page stays 348 pt.

A right-click on a model row of the Models page or of the bar's own model list (or the Right arrow key on the lit row of the Models page) opens that model's page: a back arrow, the model's icon and the model's name as the title, then the row "Get info" (an info icon and a row arrow), a thin line and the row "Remove" (a remove icon, red like "Exit"). The page is 119 pt tall. "Get info" opens the page "Info" with three quiet lines: the kind ("Local" or "Cloud via CLI"), the state ("Ready", "Not downloaded", "Downloading" or "Not set up") and where a message goes ("Runs on this Mac" or "Your message and your rules are sent to <name>"). "Remove" sends `remove_model_<id>` once and steps back to Models; it is dimmed for the last model that is both ready and shown. The arrow, the title, Esc and the Left arrow step back one page.
