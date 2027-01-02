# Contract: canvas-glass-window

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
The real Leko window, written in Rust, shows the approved design from preview 72: Home, Canvas, Community and Help. The window itself is smoked glass, so the desktop behind it shows through softly blurred while every word stays easy to read.

## Domains
Domains: ui, data
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: The Leko window opens on Home, and the four buttons at the bottom left open Home, Canvas, Community and Help, with no page error and every button working.
  - evidence: `canvas/tests/window_opens.rs "all_four_pages_open_and_every_button_works"`
  - breaker: a page that worked in the preview file stays empty in the real window because a script or picture is not served.
- AC-002: Every page keeps the approved look: the same thin line below the top row, one outline around each toggle with one shaded side, and the same light glass for toggles and search boxes.
  - evidence: `canvas/tests/window_opens.rs "the_approved_look_is_kept_on_every_page"`
  - breaker: an old style file wins over the new one and brings back two lit sides or a missing line.
- AC-003: The desktop behind the window shows through it, blurred and tinted brown. The painted background picture is gone, and one number in one place sets how much shows through.
  - evidence: `canvas/tests/glass_window.rs "the_desktop_shows_softly_through_the_window"`
  - breaker: the web view or the page still paints a solid color, so the window only looks see-through in the code.
- AC-004: Text has a contrast of at least 4.5 to 1 on every glass surface, with a pure white and with a pure black desktop behind the window.
  - evidence: `canvas/tests/glass_window.rs "text_stays_readable_over_a_white_and_a_black_desktop"`
  - breaker: the soft grey words on Help fade away over a white document.
- AC-005: When the Mac setting "Reduce transparency" is on, the window is solid brown. Changing the setting changes the open window without a restart.
  - evidence: `canvas/tests/glass_window.rs "reduce_transparency_makes_the_window_solid"`
  - breaker: the setting is read only once at start, or the window turns clear with no blur.
- AC-006: The Mac close, minimize and zoom buttons sit in a slim glass strip at the top, cover nothing on the page, and the strip drags the window.
  - evidence: `canvas/tests/glass_window.rs "the_window_buttons_cover_nothing_on_the_page"`
  - breaker: the Mac buttons land on top of the search box on the Canvas page.
- AC-007: Nothing moves or redraws by itself while the window rests, on any of the four pages, and Home stops completely when another page is open.
  - evidence: `canvas/tests/window_opens.rs "nothing_moves_while_the_window_rests"`
  - breaker: an endless animation keeps the graphics chip busy behind the glass.
- AC-008: Only a full 3.5-second hold, by mouse, Space or Enter, hands a rule to the blocker. Letting go early changes nothing.
  - evidence: `canvas/tests/window_opens.rs "only_a_full_hold_hands_a_rule_to_leko"`
  - breaker: a short click or a key repeat activates a rule.
- AC-009: A Whole device rule takes its action from its penalty part. Lock screen, Log off and Shut down reach the blocker, Restart is named as not possible yet, and a rule with no end is still refused.
  - evidence: `canvas/tests/rule_translation.rs "a_whole_device_rule_takes_its_action_from_its_penalty_part"`
  - breaker: Rust still looks for the action inside the target part, so every whole-device rule is refused, or one without an end is accepted.
- AC-010: Every part the page offers is either carried out by the blocker or named in Rule Details as not possible yet.
  - evidence: `canvas/tests/rule_translation.rs "every_part_on_the_page_is_enforced_or_named"`
  - breaker: a new part is dropped in silence and the user believes it works.
- AC-011: A canvas saved by the earlier page opens in the new one with every rule in place, and rules that are already enforced stay enforced and unchanged.
  - evidence: `canvas/tests/window_opens.rs "a_canvas_saved_by_the_earlier_page_still_opens"`
  - breaker: an old whole-device rule or a part that was since removed makes the page refuse the whole file.
- AC-012: The canvas is still saved whole or not at all, and a broken file is kept, reported and never overwritten.
  - evidence: `canvas/tests/workspace_file.rs "a_broken_canvas_file_is_kept_and_reported"`
  - breaker: the new page saves its first empty canvas over a file it could not read.
- AC-013: An empty canvas, a search with no match and a failed save each say so in plain words, and the window appears only when its page is ready.
  - evidence: `canvas/tests/window_opens.rs "empty_and_failed_states_say_so"`
  - breaker: a clear or empty window flashes up, or a search ends in a blank page with no words.
- AC-014: At 720 by 520 and at full screen no text is cut off and no button is out of reach on any page, and every button works from the keyboard.
  - evidence: `canvas/tests/window_opens.rs "every_page_fits_the_smallest_and_the_largest_window"`
  - breaker: the toggle and the search box overlap in the smallest window.
- AC-015: The page calls nothing on the web, holds no stand-in code from the preview, and the feedback and question forms say plainly that nothing is sent.
  - evidence: `canvas/tests/page_files.rs "the_page_holds_no_preview_stand_in_and_sends_nothing"`
  - breaker: the preview's pretend blocker ships in the app, so a rule looks active while nothing is blocked.
- AC-016: The page files keep the size and folder limits and hold no embedded data, and the whole workspace builds with 0 warnings and passes its tests.
  - evidence: `canvas/tests/page_files.rs "page_files_are_small_and_hold_no_embedded_data"`
  - breaker: the single preview file with fonts and pictures baked in is copied into the app.

## Checklist coverage
- UI-1 -> criterion:AC-013
- UI-2 -> criterion:AC-014
- UI-3 -> criterion:AC-014
- DATA-1 -> criterion:AC-012
- DATA-2 -> criterion:AC-012
- DATA-3 -> criterion:AC-011

## Edge cases
- A bright white page or a playing video is right behind the window -> AC-004
- "Reduce transparency" is switched while the window is open -> AC-005
- The window loses focus: the glass keeps the same shade and does not turn grey -> AC-003
- The window goes full screen, where no desktop is behind it -> AC-014
- The canvas file is broken or empty at the first start of the new page -> AC-012
- An old rule uses a part the new page no longer offers -> AC-011
- The hold is let go at the last moment, or the window loses focus during it -> AC-008
- A Whole device rule has no schedule end -> AC-009

## Out of scope
- Drawing the page with native Rust drawing code in place of the approved page.
- Installing the window on the live rules, restarting the background programs, or changing saved rules.
- Joining the work to the main version or saving it online.
- A real online Community, real reviews, or sending feedback anywhere.
- Making the blocker carry out parts it cannot carry out today.
- Removing the old voice and pill programs.
- Windows, Linux and phones.

## Decisions
- The Rust window shows the approved page | it is the exact design already approved, and the window, saving and rule checks around it are already Rust | REVERSIBLE
- The page files come from preview 72, without its stand-in script | the look was approved there piece by piece | REVERSIBLE
- The Mac draws the blur behind the window and the page paints only a brown tint on it | the system blur costs no work in the page while nothing changes | REVERSIBLE
- About 25 percent of the desktop shows through | a first estimate that leaves room for the contrast limit in AC-004, and one number changes it | REVERSIBLE
- The painted background picture is removed from the app | a picture behind the glass would hide the real desktop | REVERSIBLE
- The Mac buttons get their own slim strip | nothing in the approved top rows has to move | REVERSIBLE
- The see-through web view uses a private Mac switch inside `wry` | there is no public one; it only matters if Leko ever goes to the Mac App Store | REVERSIBLE
- Community keeps its sample packs with the "Example packs" note | nothing is online yet, and the note says so | REVERSIBLE
- New Rust code goes in `canvas/src/window/` | the glass belongs to the window, and the folder has room for one more file | REVERSIBLE
- New page folders are `canvas/ui/scripts/home/`, `canvas/ui/scripts/community/`, `canvas/ui/scripts/help/`, `canvas/ui/styles/panels/`, `canvas/ui/styles/pages/` and `canvas/ui/styles/sizing/` | the 8 files per folder limit | REVERSIBLE
- All building and testing uses practice data in the side build folder | the live rules and programs are never touched | REVERSIBLE
