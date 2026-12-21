# Contract: term-help-and-pill-tooltips

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Maeve can explain Leko's seven words (target, schedule, seal, pass, policy pack, custom rule, Pomodoro), say what she can do, and give practical focus help that fits the user's real setup, while keeping the calm urge reply for real cravings on a sealed block. In the pill, those seven words get a subtle dotted underline in Maeve's reply bubbles and a small monochrome tooltip with the definition when the pointer rests on one, with no cost to the pill's memory, idle CPU or position.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: One tracked file, `docs/vocab/leko-terms.json`, holds exactly the seven terms, each with its spoken forms (singular and plural), one spoken definition of at most 160 characters and one tooltip definition of at most 110 characters. Voice and the pill both read this one file at build time, the definitions agree with `docs/vocab/USER_VOCABULARY.md`, and no definition holds an em or en dash.
  - evidence: voice_rs/tests/term_help/main.rs "one term file holds seven short dash free definitions"
  - breaker: Voice and the pill each keep their own copy of the definitions and they drift apart, or an eighth near-synonym ("lock", "timer") creeps in.
- AC-002: "What does target mean?" and the same question for each of the other six terms gets that term's spoken definition. When the user's setup has an example, one short second sentence names it (for example "Your YouTube rule's target is youtube.com."); with no example the definition stands alone.
  - evidence: voice_rs/tests/term_help/main.rs "each of the seven terms is explained and a real example is added"
  - breaker: Every term question still gets the one fixed sentence about sealed rules (`voice_rs/src/replies.rs:36`), whatever was asked.
- AC-003: A question about a word that is not one of the seven ("What does flux mean?") gets a plain reply that it is not a Leko word, followed by the seven words she can explain. No definition is made up.
  - evidence: voice_rs/tests/term_help/main.rs "an unknown word is not explained with a made up meaning"
  - breaker: The closest term's definition is given for a word that was never asked about.
- AC-004: "What can you do?" gets at most two sentences that name real actions: block a site, an app or a policy pack for a length of time, seal a block, and check or list rules. When the user has rules, the reply names one of them as an example.
  - evidence: voice_rs/tests/term_help/main.rs "the capability reply names real actions and a real rule"
  - breaker: The reply stays the vague "blocking rules, schedules, timers, and passes" line and gives the user nothing to say next.
- AC-005: "Can you help me focus?" and "I keep getting distracted" get a concrete offer built from the setup: with rules that are off, an offer to turn a named one on for a length of time; with no rules, an offer to block one or two named common sites for an hour or to start a Pomodoro. The offer is a pending Yes or No question in the dialogue frame, "yes" carries it out, and the reply never says "Take a breath".
  - evidence: voice_rs/tests/term_help/focus_and_urge.rs "focus help offers a concrete action from the setup"
  - breaker: Every help request still gets the calming line, so a user who asks for help gets no help.
- AC-006: A craving for something that is blocked ("I really want to watch YouTube right now" while a YouTube rule is on) gets the calm urge reply, which names what is blocked and, when it is known, the time left, and never offers to turn the rule off, give a pass or shorten the block.
  - evidence: voice_rs/tests/term_help/focus_and_urge.rs "a craving on a blocked site gets the calm reply and no way out"
  - breaker: The new focus help path answers a craving with "I can turn that off for you", which defeats the block.
- AC-007: Every reply this contract adds or changes has no em or en dash, has at most two sentences, and uses the seven words only in their defined meaning.
  - evidence: voice_rs/tests/term_help/main.rs "help replies are short plain and dash free"
  - breaker: A long definition with dashes is read out, or "seal" is used where "pass" is meant.
- AC-008: In Maeve's reply bubbles each whole-word, case-blind occurrence of a term or its plural gets a dotted underline one pixel thick in the theme's neutral text colour at reduced opacity. User bubbles, live words still being spoken and words that only contain a term ("passport", "targeted") get none.
  - evidence: ui/src/native/term_hints/term_spans.rs "terms and plurals are found as whole words only"
  - breaker: "pass" is underlined inside "password", or the user's own sentence gets underlined.
- AC-009: Adding underlines changes no layout: a bubble with terms has the same measured width, height and line breaks as the same text without the feature, and each underline lies under its word within 1 pixel on every line, also when a two-word term ("policy pack", "custom rule") wraps across two lines.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "underlines sit under their words and the bubble size does not change"
  - breaker: Switching the text to attributed runs changes the wrapping, so bubbles jump in size, or the underline is drawn under the wrong word after a line break.
- AC-010: When the pointer rests on an underlined term a tooltip with that term's tooltip definition appears next to it, and it goes away when the pointer leaves the term, when the thread scrolls and when the card closes. Only one tooltip shows at a time.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "hovering a term shows its definition and leaving hides it"
  - breaker: The tooltip stays on screen after the card closed, or two tooltips pile up while the pointer moves along a line.
- AC-011: The tooltip is monochrome in both themes (neutral colours from `palette.rs` only), its text is readable at 11 points or larger, it is at most 240 pixels wide and wraps the longest definition with nothing cut off, and it stays fully inside the visible screen when the term is at a screen edge.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "the tooltip is monochrome readable and stays on screen"
  - breaker: The tooltip uses an accent colour, cuts the last line of a long definition, or opens half off the screen when the pill sits in a corner.
- AC-012: A tooltip never takes a click, a key press or focus: the app in front stays in front, a click on a term does what a click on that bubble does today, and the panel stays click-through everywhere it is today.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "a tooltip never takes clicks or focus"
  - breaker: The tooltip window becomes key and steals typing from the user's editor.
- AC-013: The pill and the card stay on their exact spot: the pill's frame and the card's frame are the same, to the pixel, before a tooltip shows, while it shows and after it hides.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "the pill and the card stay on their exact spot while a tooltip shows and hides"
  - breaker: The panel is made larger to fit the tooltip and the pill shifts by a few pixels.
- AC-014: Memory keeps the existing limits, measured the way the existing tests measure them (`footprint` on a fresh test pill after its idle wait): at most 12 MB idle, and at most 14 MB after thirty replies that contain terms with thirty tooltips shown and hidden. No WebView and no WebKit helper process is started.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "memory stays at or under 12 MB idle and 14 MB after thirty tooltips"
  - breaker: Each reply leaves its attributed strings, underline layers or a tooltip window behind, and the pill grows with use.
- AC-015: A resting pill stays quiet: with terms underlined on screen and the pointer still, CPU use stays inside the existing limit (at most 30 ms in 30 s), and no timer, display link or polling loop is added. With no card open, pointer moves run no term lookup at all.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "the resting pill stays quiet with terms on screen and no timer is added"
  - breaker: A hover delay timer or a redraw loop keeps firing while nothing moves, or every mouse move on the desktop runs a text search.
- AC-016: A reply with no term draws no underline layer and creates no tooltip object; a reply card with missing or malformed text is shown as it is today; closing the thread frees every underline and the tooltip.
  - evidence: tests/ui/native/pill-native-term-hints.test.mjs "a reply with no terms adds nothing and closing the thread frees everything"
  - breaker: The feature allocates its window for every reply, or a malformed card now crashes the pill.
- AC-017: Everything a tooltip says can be reached without a mouse: asking Maeve "what does" plus the term gives a reply that starts with the same definition text from the same file.
  - evidence: voice_rs/tests/term_help/main.rs "the spoken definition matches the tooltip source"
  - breaker: The definitions are only on hover, so a keyboard or voice-only user cannot get them.
- AC-018: The monochrome palette check covers the new code: `tests/ui/test-pill-mono-palette.mjs` also scans the subfolders of `ui/src/native/`, and it passes.
  - evidence: tests/ui/test-pill-mono-palette.mjs "runtime_pill_files_use_only_neutral_colors"
  - breaker: The check keeps scanning only the top-level files (`test-pill-mono-palette.mjs:82`), so a colour in the new folder is never seen.
- AC-019: Every code file added or changed has at most 349 lines, a snake_case name for new Rust files, at most 8 code files in its folder and no em or en dash; `ui/src/native/` and `ui/src/native/thread/` hold no more code files than today; the pill gains no new crate; `daemon/src/page_facts.rs` and `src/blocker-extension/` have no change on the branch.
  - evidence: voice_rs/tests/term_help/main.rs "the layout rules hold and protected paths are untouched"
  - breaker: The hover code is squeezed into `app.rs` (341 lines) or `card_flow.rs` (349 lines), or a text or tooltip crate is pulled into the pill.

## Checklist coverage
- UI-1 -> criterion:AC-016
- UI-2 -> criterion:AC-017
- UI-3 -> criterion:AC-011

## Edge cases
- A reply with no term in it -> AC-016
- A reply card whose text is missing or not a string -> AC-016
- A term at the very start or end of a line, or a two-word term split by a line break -> AC-009
- A word that contains a term ("passport", "sealed", "targeted") -> AC-008
- The pill sits in a screen corner and the term is on the outer edge -> AC-011
- The card closes or the thread scrolls while a tooltip shows -> AC-010
- A question about a word that is not a Leko term -> AC-003
- A craving for a site that is not blocked at all ("I want to watch YouTube" with no YouTube rule) -> AC-005
- Tooltips for the user's own bubbles, for the card menus or for the live words -> out-of-scope: only Maeve's finished reply bubbles carry term hints
- A screen reader reading the tooltip -> out-of-scope: the pill has no accessibility tree today; the same text is reachable by voice (AC-017)

## Out of scope
- New vocabulary: no eighth term, and "penalty" from the vocabulary doc stays out of the hint list.
- Router and prompt changes (they belong to `glide-layer-bench-and-routing`) and the dialogue frame itself (it belongs to `setup-aware-dialogue-and-actions`); this contract uses both.
- Any redesign of the bubbles, fonts, palette or card layout, and any WebView.
- Lowering the memory of the long-running live pill, measured at 18 MB on 2026-12-10. The limits here are the existing fresh-pill limits; the live number is a follow-up on the decision page.
- Any model speed gate, and any change to `daemon/src/page_facts.rs`, `src/blocker-extension/`, live binaries or `main`.

## Decisions
- One tracked term file, compiled into both voice and the pill | one source for the spoken and the hover text, with no new crate in the pill | REVERSIBLE
- The pill finds the terms in the reply text itself; the voice to pill message format does not change | older voice and pill builds keep working together | REVERSIBLE
- The tooltip shows at once on hover, with no delay timer | the pill has no timers today and must stay at rest when nothing moves | REVERSIBLE
- The tooltip is its own tiny click-through panel, made on first hover and freed when the thread closes | drawing it inside the card panel would need a bigger panel and risk moving the pill | REVERSIBLE
- "0 ms idle CPU" is checked with the existing gate of at most 30 ms in 30 s plus a ban on new timers | macOS never reports a true zero, and this is the repo's standing test for a quiet pill | REVERSIBLE
- Memory is measured on a fresh test pill as the existing tests do | the limits must be comparable with the tests that already guard the pill | REVERSIBLE
- New pill code goes into `ui/src/native/term_hints/` and new voice code into a subfolder of `voice_rs/src/dialog/` | `ui/src/native/` and `ui/src/native/thread/` are both at 8 files | REVERSIBLE
- The closing run includes the on-screen pill suite once, announced right before it starts | those tests flash real windows for about 5 minutes and must not be repeated | REVERSIBLE
- A craving on a blocked site never gets an offer to loosen the block | Maeve must not talk the user out of their own seal | REVERSIBLE
