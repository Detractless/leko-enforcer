# Contract: canvas-page-folders

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
The page files of the approved design get their folders in the app. This is the folder part of the opened contract canvas-glass-window, worded so that the plan check accepts it; it adds no feature of its own.

## Domains
Domains: none

## Acceptance criteria
- AC-001: Every page, style, script, font and picture file that the page names is served by the window and built into the program.
  - evidence: `canvas/tests/page_files.rs "every_file_the_page_names_is_served_and_built_in"`
  - breaker: a file sits in a folder the window does not serve, so a page stays empty.
- AC-002: No page folder holds more than 8 files, no page file is longer than 349 lines, and none holds embedded data.
  - evidence: `canvas/tests/page_files.rs "page_files_are_small_and_hold_no_embedded_data"`
  - breaker: all the new files land in one crowded folder.
- AC-003: Home, Canvas, Community and Help all open in the real window with no page error.
  - evidence: `canvas/tests/window_opens.rs "all_four_pages_open_and_every_button_works"`
  - breaker: the scripts load in the wrong order from their new folders.

## Derived checklist
- D-1: every new script and style has a tag in the page, in load order -> criterion:AC-001
- D-2: fonts and pictures are found from the new style folders -> criterion:AC-001
- D-3: each folder holds at most 8 files -> criterion:AC-002
- D-4: no file holds embedded pictures or fonts -> criterion:AC-002
- D-5: each of the four pages opens with no error -> criterion:AC-003

## Edge cases
- A page names a file that is missing -> AC-001
- A folder would get a ninth file -> AC-002
- A script uses something that a later script defines -> AC-003

## Out of scope
- Anything the contract canvas-glass-window does not already describe.

## Decisions
- New code goes in `canvas/ui/scripts/home/`, `canvas/ui/scripts/community/`, `canvas/ui/scripts/help/`, `canvas/ui/scripts/controls/`, `canvas/ui/scripts/parts/`, `canvas/ui/scripts/canvas/` and `canvas/ui/scripts/window/` | each folder holds the scripts of one page or one job | REVERSIBLE
- New code goes in `canvas/ui/styles/panels/`, `canvas/ui/styles/pages/`, `canvas/ui/styles/sizing/` and `canvas/ui/assets/` | the styles folder itself is full at 8 files | REVERSIBLE
