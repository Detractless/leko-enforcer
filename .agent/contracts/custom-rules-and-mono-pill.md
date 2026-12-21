# Contract: custom-rules-and-mono-pill

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
The user can add, list, toggle and remove free-text custom website rules from the `leko` CLI, and the running daemon uses each change on its next page with no restart. The pill keeps its exact layout, sizes and motion, but every colored state (green, amber, blue, red, indigo) becomes a monochrome palette: obsidian surface, faint white hairlines, silver and white bars and dots.

## Domains
Domains: cli, data, ui

## Acceptance criteria
- AC-001: `leko add-custom-rule --text TEXT` with optional `--yes-desc`, `--no-desc`, `--name` and `--id` saves one enabled CustomWebsiteRule (AlwaysOnSchedule, ForceClosePenalty, no seal) and prints its id; a description is stored only when its flag is given, and quotes, newlines and emoji in the text survive save and load exactly.
  - evidence: cli/tests/custom_rules_cli.rs "add_custom_rule_saves_one_enabled_rule_with_optional_descriptions"
  - breaker: the rule is saved disabled, without the penalty core requires, with an empty description string instead of none, or with mangled text.
- AC-002: `leko list-custom-rules` prints only CustomWebsiteRule entries in file order (id, On or Off, text, and descriptions when set), `--json` prints a JSON array with the same fields, and an empty or missing store prints "No custom website rules." with exit 0.
  - evidence: cli/tests/custom_rules_cli.rs "list_custom_rules_shows_only_custom_rules_in_file_order"
  - breaker: app and site blocks show up in the list, or an empty store prints nothing or fails.
- AC-003: `leko toggle-custom-rule --id ID` turns an Off rule On at once, and turns an On rule Off only through core's allow_edit as a Pause, so a sealed rule is blocked or queued exactly as `edit-rule --direction pause` would be; the command has no direction flag.
  - evidence: cli/tests/custom_rules_cli.rs "toggle_custom_rule_turns_on_at_once_and_obeys_the_seal_turning_off"
  - breaker: toggle trusts a direction from the user, or flips `enabled` directly, so a sealed rule can be switched off.
- AC-004: `leko remove-custom-rule --id ID` deletes through core's allow_edit as a Delete (unsealed: removed; sealed: blocked or queued), and refuses with exit 1 an id that belongs to a rule of another kind, leaving the file unchanged.
  - evidence: cli/tests/custom_rules_cli.rs "remove_custom_rule_obeys_the_seal_and_never_deletes_other_rule_kinds"
  - breaker: the command deletes a sealed rule, or can be used to delete an app or site block.
- AC-005: The four commands write the file the daemon reads by default: LEKO_RULES_PATH when set, else core's rules_path_in(default_pill_config_dir()); `--store PATH` overrides both. Checked by running the real `leko` binary with each environment.
  - evidence: cli/tests/custom_rules_cli.rs "custom_rule_commands_default_to_the_daemon_rules_file"
  - breaker: the new commands keep the old CLI default `leko-rules.json` in the current folder, so rules never reach the daemon.
- AC-006: After an add, a toggle and a remove made through leko_cli::run on the daemon's rules file, the very next evaluate on an already running DaemonService sends glide exactly the active custom rule texts and descriptions in one batch, with no restart.
  - evidence: daemon/tests/wave2/cli_pickup.rs "cli_custom_rule_edits_reach_the_next_evaluate_without_restart"
  - breaker: the CLI writes a shape or path the daemon ignores, or the daemon only rereads rules at startup.
- AC-007: Missing or wrong arguments (no `--text`, blank or space-only text, no `--id`, an unknown flag value) print a one-line usage message on stderr and exit 2; an unknown id exits 1 with "No rule has the id ID." on stderr; results go to stdout only; in every failure the file is unchanged.
  - evidence: cli/tests/custom_rules_cli.rs "custom_rule_commands_report_bad_arguments_on_stderr_and_change_nothing"
  - breaker: a typo saves a blank rule, errors print to stdout, or exit codes do not tell success from failure.
- AC-008: Running a command twice is safe and says what happened: adding the same text again exits 1 with "That rule already exists as ID." and saves nothing; removing a removed id exits 1; two different rules with the same name get distinct ids.
  - evidence: cli/tests/custom_rules_cli.rs "repeating_custom_rule_commands_is_safe_and_explained"
  - breaker: a repeat add stores a duplicate rule that the daemon scores twice, or a repeat id overwrites another rule.
- AC-009: Saving uses core's atomic save; if a save fails half-way the old file stays readable and unchanged; an empty or corrupt file is reported in one plain line and never overwritten; every existing rule of other kinds keeps the same JSON value after an add, toggle or remove.
  - evidence: cli/tests/custom_rules_cli.rs "custom_rule_edits_keep_the_store_safe_and_other_rules_untouched"
  - breaker: a crash leaves a half-written rules.json, a corrupt file is replaced by an empty store, or saving drops fields from other rules.
- AC-010: Every color in the runtime pill files (tokens.css, pill.css, card.css, pill.js, pill.html) is neutral (red, green and blue equal; any alpha), in both themes, including state borders, bars, dots, close-button hover and move mode.
  - evidence: tests/ui/test-pill-mono-palette.mjs "runtime_pill_files_use_only_neutral_colors"
  - breaker: one blue, amber, green, red or indigo value is left behind, or a var() falls back to a colored default.
- AC-011: Layout, sizes and motion do not change: with every color value masked out, pill.css, card.css and tokens.css hash the same as on main at 3a4d187, and pill.js, pill.html and every ui/src/*.rs file hash the same as on main at 3a4d187.
  - evidence: tests/ui/test-pill-mono-palette.mjs "only_color_values_change_from_main"
  - breaker: the palette edit also moves a width, radius, padding, transition, keyframe, window frame or state size.
- AC-012: Without hue, the five states still read apart and stay readable in both themes: idle, listening, thinking, speaking and stopped each have a distinct border and mark color pair; every bar and dot color has at least 3:1 contrast on the pill fill; every hairline border sits between 1.2:1 and 3:1 on the fill; card text ink has at least 7:1 on the card fill.
  - evidence: tests/ui/test-pill-mono-palette.mjs "mono_states_stay_distinct_and_readable_in_both_themes"
  - breaker: listening and speaking share one silver so the user cannot tell who is talking, or a hairline disappears into the obsidian surface.
- AC-013: The old color tests assert the new mono palette instead of being deleted: both identical copies (test-pill-states.mjs and test_pill_states.mjs) check the mono hex values, the stopped-state test checks the mono stop tokens, and the whole tests/ui suite passes on the rebuilt leko-pill.
  - evidence: tests/ui/test-pill-states.mjs "semantic_state_colors_and_thinking_dots_are_configured"
  - breaker: the green, amber, blue and red assertions are removed with nothing in their place, or the two copies drift apart.
- AC-014: New CLI code lives in cli/src/commands/custom_rules/, every touched code file stays at or under 350 lines, no folder goes over 8 code files, and src/blocker-extension, src/page-regions/regions.mjs, enforcers and daemon/src stay unchanged.
  - evidence: cli/tests/guardrails.rs "shape_limits_protected_paths_and_fixed_flags_hold"
  - breaker: a ninth file lands in cli/src/commands, or the work edits the daemon or the protected browser paths.

## Checklist coverage
- CLI-1 -> criterion:AC-007
- CLI-2 -> criterion:AC-007
- CLI-3 -> criterion:AC-008
- DATA-1 -> criterion:AC-009
- DATA-2 -> criterion:AC-009
- DATA-3 -> criterion:AC-009
- UI-1 -> criterion:AC-012
- UI-2 -> out-of-scope: no pill action is added or changed; input handling stays byte-identical (AC-011).
- UI-3 -> criterion:AC-012

## Edge cases
- Rule text that is empty or only spaces -> AC-007
- Rule text with quotes, a newline or an emoji -> AC-001
- The same rule text added twice -> AC-008
- rules.json missing (first rule creates it), empty, or holding invalid JSON -> AC-009
- Turning off or removing a rule under a countdown or queued-delay seal -> AC-003
- An id that belongs to an app or site block passed to remove-custom-rule -> AC-004
- The daemon reading while the CLI saves (rename lands between two requests) -> AC-006
- The stopped state, today red, still has to read as stopped without color -> AC-012
- The light theme -> AC-012
- Two CLI writers saving at the same moment -> out-of-scope: core's save is last-writer-wins with a fixed temp name; one user at one keyboard.

## Out of scope
- Voice commands for custom rules (voice cannot add or list rules today).
- The two seal gaps found in the probe: `edit-rule --direction tighten` can switch off a sealed rule, and voice enable or disable skips the seal check. They need their own small contract.
- Changing the default store of the existing create-rule, list-rules and edit-rule commands.
- A per-rule threshold (the target has none; the daemon uses 0.70).
- The dev-only palette tuner (ui/src/web/tuner.html, tuner.js).
- Any pill layout, size, animation, timing, text or new state; any daemon, glide or browser extension change.

## Decisions
- Flat command names add-custom-rule, list-custom-rules, toggle-custom-rule, remove-custom-rule | they match create-rule and list-rules, and the hand-rolled parser has no nested subcommands | REVERSIBLE
- New commands default to the daemon's rules file (LEKO_RULES_PATH, else core's resolver), `--store` overrides | the old CLI default is a file the daemon never reads | REVERSIBLE
- Toggle and remove work out the direction themselves (on is Tighten, off is Pause, remove is Delete) and go through allow_edit | a rule's seal must hold no matter how the command is typed | REVERSIBLE
- New rules are enabled, AlwaysOnSchedule, ForceClosePenalty, no seal; id is the slug of `--name`, else of the first words of the text, with -2, -3 added on a clash | core requires a penalty for website targets; ids stay readable | REVERSIBLE
- Code goes in cli/src/commands/custom_rules/ (mod.rs, add.rs, list.rs, change.rs) | cli/src/commands already holds 8 files | REVERSIBLE
- Strict neutral palette (red = green = blue) with a brightness ladder: listening white, speaking silver, thinking soft-silver dots, stopped dim graphite; motion stays as it is | without hue, brightness and the existing bar and dot motion are what tell states apart | REVERSIBLE
- The light theme stays, as inverted mono (porcelain surface, graphite hairlines, graphite marks) | the existing light or dark setting keeps working | REVERSIBLE
- Close-button hover and the move-mode glow go mono too | leaving red or indigo would break the all-mono look | REVERSIBLE
- Only color values change in tokens.css, pill.css and card.css; token names stay | lets AC-011 prove geometry and timing are untouched by masking colors | REVERSIBLE
- Rename the two tests named "red" to "stopped" while updating their checks; no contract cites them | names should say what they check | REVERSIBLE
- UI tests run target/release/leko-pill, which ~/bin points at, so every dev release build backs up and restores the live binaries until merge | the running pill and LaunchAgents stay untouched | REVERSIBLE
