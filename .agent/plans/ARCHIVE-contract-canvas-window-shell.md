# Archived plan entries of the closed contract "canvas-window-shell"

### core/src/seal_gate/rule_replace.rs
**Purpose:** Replace, add or delete one whole rule from the canvas, field by field, through the same seal check as every other change.
**Split justification:** gated_change.rs applies one worded change; comparing two whole rules is a separate job.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn gated" core/src/seal_gate/gated_change.rs` shows the one-change path whose seal check and wording this reuses.
**Failure paths:** A refused field leaves the whole rule as it was and returns the reason; a file changed by another program is refused by save_over.
**Criterion:** AC-011

### cli/src/browser_guard/closing_notice.rs
**Purpose:** Post one native Mac notification when the countdown to close an unprotected browser starts.
**Split justification:** The guard decides when to close; talking to the Notification Center is a separate job with a replaceable sender.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn event_line" core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs` shows the shared wording this reuses.
**Failure paths:** A notification that cannot be sent is logged and never delays or stops the guard; a second tick of one countdown sends nothing.
**Criterion:** AC-004

### canvas/src/main.rs
**Purpose:** Read the start options (--dev, --check) and open the canvas window with the right folder.
**Split justification:** The program entry; everything testable lives in the library beside it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn rules_path_in" core/src/store/mod.rs` shows how every Leko program finds the shared rules file.
**Failure paths:** An unknown option prints the short help and ends with an error; a window that cannot open prints why.
**Criterion:** AC-007, AC-008

### canvas/src/lib.rs
**Purpose:** Module list of the canvas window, so its tests can reach each part without a window.
**Split justification:** Tests need a library; the program file only reads options.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "members" Cargo.toml` shows no canvas member yet, so the crate is new.
**Failure paths:** It holds no logic of its own; a missing module stops the build.
**Criterion:** AC-007

### canvas/build.rs
**Purpose:** List every page file at build time so the finished program carries the page inside it.
**Split justification:** Runs at build time only, so it cannot live in the library.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "include_dir" Cargo.lock core/Cargo.toml` shows no folder-embedding package in use, so a small build step does it.
**Failure paths:** An unreadable page folder stops the build with the folder named.
**Criterion:** AC-007

### canvas/src/window/mod.rs
**Purpose:** Module list of the window folder: opening, page files, live reload, requests and the self check.
**Split justification:** The entry of the folder; each part below has one job.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "wry" Cargo.lock ui/Cargo.toml` shows no web view in the project yet.
**Failure paths:** It holds no logic of its own; a missing module stops the build.
**Criterion:** AC-007

### canvas/src/window/open_window.rs
**Purpose:** Create the native Mac window and its web view, and pass messages between the page and Rust.
**Split justification:** The only file that touches the screen; the rest runs in tests without a window.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "wry" Cargo.lock ui/Cargo.toml` shows no web view in the project yet.
**Failure paths:** A web view that cannot start returns an error; a link to another site is refused and stays closed.
**Criterion:** AC-007, AC-009

### canvas/src/window/page_files.rs
**Purpose:** Answer page requests from the page folder or the built-in copy, with the right file type and a strict content policy.
**Split justification:** Serving files is apart from the window so path tricks can be tested alone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only the block page of the extension, which has no local server.
**Failure paths:** A path outside the page folder, a link out of it or a missing file gives a not-found answer.
**Criterion:** AC-007, AC-009

### canvas/src/window/live_reload.rs
**Purpose:** Notice a saved HTML, CSS or JS file within two seconds and say that the page must reload.
**Split justification:** Watching file times is its own loop, used only with --dev.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "^name = .notify" Cargo.lock` shows whether a file watcher is in use; a short poll of file times needs no package.
**Failure paths:** A file missing in the middle of a save is skipped until the next look; other file kinds are ignored.
**Criterion:** AC-008

### canvas/src/window/window_requests.rs
**Purpose:** Hold the fixed list of requests the page may send, read them strictly and answer each one.
**Split justification:** The safety border between page and Rust stands alone so it can be read and tested in one place.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn load_rules" core/src/seal_gate/gated_change.rs` shows the shared loading this calls.
**Failure paths:** An unknown name, an extra field, a file path, broken text or an oversized message is refused with a plain reason.
**Criterion:** AC-009

### canvas/src/window/mac_menu.rs
**Purpose:** Build the Mac menu bar, so copy, paste, hide, close and quit work with their usual keys.
**Split justification:** It talks to the Mac menu system only; the window file holds the web view and its messages.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "setMainMenu" ui/src voice_rs/src platform/macos/src` finds only install_edit_menu in ui/src/native/panel.rs: a hidden Edit menu without Quit or Hide, inside the pill program that the window replaces, so the window must not depend on it.
**Failure paths:** Off the main thread no menu is made; quitting with no window in front still asks the page to save first.
**Criterion:** AC-007

### canvas/src/window/self_check.rs
**Purpose:** Run --check: press each top button, collect page errors, print the result and end.
**Split justification:** Only used for checking, apart from the normal window.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files tests/ui/native` shows pill-only screen tests that cannot drive a web page.
**Failure paths:** A page that never reports ready ends with an error after a fixed wait instead of hanging.
**Criterion:** AC-007

### canvas/src/workspace_file.rs
**Purpose:** Load and save the canvas workspace, preferences and rule links in their own file, whole or not at all.
**Split justification:** The canvas file is apart from the rules file and has its own format.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn write_temp" core/src/store/atomic.rs` shows the atomic save this reuses.
**Failure paths:** A missing file starts fresh; a broken one is kept beside it and reported; a failed save keeps the old file.
**Criterion:** AC-010

### canvas/src/rule_publishing.rs
**Purpose:** Hand a finished canvas rule to the blocker, change it, turn it on or off, or remove it, always through the seal check.
**Split justification:** Joins the translator, the seal check and the links; each of those has its own file.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn save_over" core/src/store/atomic.rs` shows the compare-then-save step this uses.
**Failure paths:** A refusal, a busy lock or a changed file leaves the rules file as it was and returns the reason for the screen.
**Criterion:** AC-011, AC-012

### canvas/src/rule_status.rs
**Purpose:** Report whether each handed-over rule is blocking now and how much time or how many sessions are left.
**Split justification:** Read-only and polled often, so it stays apart from saving.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn compute_countdowns" core/src/domain/usage_eval.rs` shows the shared calculation this calls.
**Failure paths:** A missing usage file counts as nothing used; an unreadable rules file is reported, never shown as fully free.
**Criterion:** AC-014

### canvas/src/rule_translation/mod.rs
**Purpose:** Turn one canvas rule into a Leko rule, or list every part the blocker cannot carry out.
**Split justification:** The one entry point; the three part readers sit beside it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn validate" core/src/models` shows the shared rule check the result must pass.
**Failure paths:** Any unsupported part stops the hand-over of the whole rule and is named; nothing is dropped in silence.
**Criterion:** AC-012, AC-013

### canvas/src/rule_translation/target_parts.rs
**Purpose:** Read the app, website, topic and device parts, and turn app names into installed app ids.
**Split justification:** What a rule covers is apart from when it runs and how it is locked.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "pub fn" core/src/app_catalog/mod.rs` shows the installed-app lookup this reuses.
**Failure paths:** An app that is not installed or matches two apps is named; an empty field asks for a value.
**Criterion:** AC-012, AC-013

### canvas/src/rule_translation/timing_parts.rs
**Purpose:** Read the schedule, Pomodoro, time limit and session limit parts.
**Split justification:** Times and limits have their own number checks.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "enum TimeBasedSchedule" core/src/models` shows the schedule forms this fills in.
**Failure paths:** A time, day list or number outside the allowed range is named instead of being rounded.
**Criterion:** AC-012

### canvas/src/rule_translation/pass_seal_parts.rs
**Purpose:** Read the pass, seal and penalty parts, and hash a password before it leaves this step.
**Split justification:** Passes and seals carry the secrets and have the most unsupported forms.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n "with_hashed_password" core/src` shows the shared hashing this calls.
**Failure paths:** A partner seal, a second pass or another preview-only form is named; an empty password is refused.
**Criterion:** AC-012

### canvas/ui/index.html
**Purpose:** The page markup of the canvas: top bar, side menu, board and Rule Details, with links to each style and script.
**Split justification:** Markup only; styles, scripts, pictures and fonts are separate files.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.html" src docs` shows only the block page and one mockup, neither is the canvas.
**Failure paths:** A missing script shows a page error that --check reports; an empty canvas shows the start page.
**Criterion:** AC-005, AC-006, AC-007

### canvas/ui/assets/icon-shapes.js
**Purpose:** Hold the icon outlines and brand marks that the page draws, with no model logos.
**Split justification:** Picture data is apart from the code that uses it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows the block page pictures only, no icon map.
**Failure paths:** An unknown icon name falls back to the page's plain default shape, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/styles/base-page.css
**Purpose:** Colors, fonts and the page frame of the canvas, in the original order.
**Split justification:** The first cut of the original style sheet at its own comment line.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** A font or picture that does not load falls back to the system font and the plain background color.
**Criterion:** AC-006

### canvas/ui/styles/rule-parts.css
**Purpose:** The look of the draggable rule parts and their joints.
**Split justification:** The parts section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** An unknown part kind keeps the neutral part color, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/glass-theme.css
**Purpose:** The glass panels, blur and background picture of the canvas.
**Split justification:** The glass section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** With reduced transparency the panels stay readable on their solid color.
**Criterion:** AC-006

### canvas/ui/styles/floating-controls.css
**Purpose:** The zoom controls, menus and toasts, without the removed chat dock.
**Split justification:** The floating-controls section of the original style sheet after the dock rules are gone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** A menu near an edge stays inside the window, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/styles/board-fields.css
**Purpose:** The look of the board, value chips and input fields.
**Split justification:** The board section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** A long value is cut with dots inside its chip, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/rule-details.css
**Purpose:** The look of the right-hand Rule Details panel.
**Split justification:** The details section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** On a narrow window the panel folds over the board, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/pass-cards.css
**Purpose:** The look of the pass cards, community catalog and page footer.
**Split justification:** The last section of the original style sheet, kept in order.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** An empty catalog keeps its message readable, as in the original.
**Criterion:** AC-006

### canvas/ui/styles/enforcement-note.css
**Purpose:** The look of the not-wired-yet badge, the hand-over buttons and the greyed-out Undo and Redo.
**Split justification:** New looks only, so the original style files stay an exact copy.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files -g "*.css" src docs` shows only the block page style.
**Failure paths:** The note uses an icon and words, so it reads without its color.
**Criterion:** AC-007, AC-012

### canvas/ui/scripts/parts/part-specs.js
**Purpose:** The list of rule parts with their fields and default values.
**Split justification:** One cut of the original script; data apart from drawing.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An unknown part in an old file is kept as a legacy part, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/community-packs.js
**Purpose:** The ready-made packs shown in the community catalog.
**Split justification:** Catalog data is apart from the catalog page that shows it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A pack with an unknown part is shown with that part as legacy, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/rule-names.js
**Purpose:** Work out a readable default name for a rule from its parts.
**Split justification:** Naming is its own small job in the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A rule with no values gets the plain default name, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/mod-specs.js
**Purpose:** The list of mods and the parts each one fits on.
**Split justification:** Mod data is apart from the part list so each stays small.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A mod dropped on a part it does not fit is refused, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/parts/pass-and-seal-specs.js
**Purpose:** The list of passes and seals with their fields.
**Split justification:** Pass and seal data is apart from the part list so each stays small.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A field with no value shows its default, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/workspace/page-basics.js
**Purpose:** The small page tools every other script uses: finding elements, icons, toasts and saved values.
**Split justification:** It must load before the rest, so it stands alone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A saved value that cannot be read falls back to the default and the page still opens.
**Criterion:** AC-006, AC-010

### canvas/ui/scripts/workspace/spaces-store.js
**Purpose:** Hold the spaces and rules in memory, with undo, redo and saving.
**Split justification:** The page's state is apart from what draws it.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A failed save shows a message and keeps the state on screen; undo with no history does nothing.
**Criterion:** AC-007, AC-010

### canvas/ui/scripts/workspace/rule-list.js
**Purpose:** Draw the list of rules and the menus of the workspace.
**Split justification:** The list view is apart from the state it shows.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An empty space shows the start hint, as in the original.
**Criterion:** AC-006, AC-007

### canvas/ui/scripts/drawing/piece-shapes.js
**Purpose:** Draw the outline and body of each rule part.
**Split justification:** Shape drawing is one section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An unknown part draws as a neutral piece, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/drawing/value-chips.js
**Purpose:** Draw and edit the values inside a part, such as times, days, apps and sites.
**Split justification:** Value editing is one section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A wrong value is refused and the old one stays, as in the original.
**Criterion:** AC-006, AC-013

### canvas/ui/scripts/drawing/rule-links.js
**Purpose:** Draw the lines between connected rules.
**Split justification:** Link drawing is one section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A link to a deleted rule is not drawn, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/details/story-reader.js
**Purpose:** Read a rule into the plain steps that Rule Details explains.
**Split justification:** Reading a rule is apart from the wording and the drawing.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A half-made rule lists what is missing, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/details/story-words.js
**Purpose:** The sentences that Rule Details uses for each step.
**Split justification:** Wording is apart from the reader so it is easy to change.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A missing value shows its placeholder word, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/details/rule-story.js
**Purpose:** Draw the Rule Details panel from the read steps and sentences.
**Split justification:** Drawing the panel is apart from reading the rule.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** With no rule picked the panel shows its empty message, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/canvas/pass-parts.js
**Purpose:** Draw the passes and seals that hang on a rule.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** An unknown pass is drawn as a legacy part, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/canvas/rule-drawing.js
**Purpose:** Draw every rule on the board and bring a picked one into view.
**Split justification:** One section of the original script, without the dock's reserved space.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A rule outside the board is moved back into reach, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/scripts/canvas/community-catalog.js
**Purpose:** Show the community catalog and add a picked pack to the canvas.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A search with no match shows the empty message, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/canvas/part-drops.js
**Purpose:** Decide where a dragged part may land and join it there.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A drop on a place that does not fit puts the part back, as in the original.
**Criterion:** AC-006

### canvas/ui/scripts/controls/space-menu.js
**Purpose:** The spaces menu: add, rename, switch, copy and delete a space or rule.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** Deleting a rule the blocker enforces asks the seal check first and keeps the rule on a refusal.
**Criterion:** AC-006, AC-011

### canvas/ui/scripts/controls/part-dragging.js
**Purpose:** Follow the pointer and keyboard while parts and rules are moved.
**Split justification:** One section of the original script, without the dock's clicks.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A cancelled drag puts everything back, as in the original.
**Criterion:** AC-005, AC-006

### canvas/ui/scripts/controls/workspace-file.js
**Purpose:** Import and export the workspace as a JSON file the user picks.
**Split justification:** One section of the original script.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A file that is not a Leko workspace is refused and the canvas stays as it was.
**Criterion:** AC-007, AC-010

### canvas/ui/scripts/controls/page-actions.js
**Purpose:** Connect each button and shortcut of the page to its action.
**Split justification:** One section of the original script, without the message box.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A button with no action does nothing and raises no page error.
**Criterion:** AC-005, AC-007

### voice_rs/tests/lock_reach/mod.rs
**Purpose:** Say which packages in the lock file the programs other than the canvas window can reach, so the old checks still catch a package added to them.
**Split justification:** Four existing test programs ask the same question; one copy keeps them agreeing.
**Feature:** canvas-window-shell
**Existing code checked:** `rg -n lock_packages voice_rs/tests` shows two copies that compare the whole lock file and cannot tell whose package is new.
**Failure paths:** An empty or unreadable lock file fails the test instead of passing it.
**Criterion:** AC-015

### canvas/ui/scripts/controls/start-page.js
**Purpose:** Draw the page once everything has loaded.
**Split justification:** It must load last, so it stands alone.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A broken saved canvas opens a fresh board with a message, and the broken file is kept.
**Criterion:** AC-007, AC-010

### canvas/ui/scripts/window/rust-bridge.js
**Purpose:** Send the named requests to Rust and hand back the answers, with a browser copy when Rust is not there.
**Split justification:** New code; the only script that talks to Rust.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A request with no answer fails after a fixed wait with a message; page errors are passed to Rust.
**Criterion:** AC-007, AC-009

### canvas/ui/scripts/window/app-suggestions.js
**Purpose:** Suggest installed Mac apps while the user types in an app field.
**Split justification:** New code; apart from the copied value fields.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** With no app list the field works as plain text, as before.
**Criterion:** AC-013

### canvas/ui/scripts/window/enforcement-note.js
**Purpose:** Show the hand-over buttons, the not-wired-yet note and the live time left in Rule Details.
**Split justification:** New code; apart from the copied details panel.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** A refusal shows its reason beside the button; with no status the note says the state is unknown.
**Criterion:** AC-011, AC-012, AC-014

### canvas/ui/scripts/window/top-buttons.js
**Purpose:** The icon buttons for Undo, Redo, New rule and templates, Import and export, and Settings.
**Split justification:** New code; it gives a home to the controls of the removed dock menu.
**Feature:** canvas-window-shell
**Existing code checked:** `rg --files src/blocker-extension/ui` shows only block page scripts.
**Failure paths:** Undo and Redo are greyed out with no history; each button has a name for screen readers.
**Criterion:** AC-007
