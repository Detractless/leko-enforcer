# Contract: pill-probes-png

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 1 of 3 in the queue `model-bar`; the queue is opened with `/contract queue open model-bar`.

## Goal
The picture writer of `leko-pill --render-probe` lives in its own small file, `ui/src/pill_probes/png_writer.rs`, with its own tests. The review pictures of the new message bar then come from a tested writer, and `render_check.rs` gets room for the new scene keys.

## Domains
Domains: data
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: The writer is in `ui/src/pill_probes/png_writer.rs`, and a picture it writes opens as a PNG of exactly the drawn size (twice the point size) that holds exactly the pixels that were drawn, with no new package.
  - evidence: ui/src/pill_probes/png_writer.rs "a_written_png_has_the_drawn_size_and_holds_the_same_pixels"
  - breaker: The file does not open as a picture, or its rows are shifted or its colors swapped.
- AC-002: A picture is written under a name ending in `.png.part` first and renamed when it is complete, so the final name never holds half a picture, an older picture of the same name stays whole until the rename, and no `.part` file is left after a good write.
  - evidence: ui/src/pill_probes/png_writer.rs "a_picture_is_written_to_a_part_file_first_and_then_renamed"
  - breaker: The writer writes straight to the final name, or leaves a `.part` file behind after it succeeds.
- AC-003: A path that cannot be written (a folder that does not exist), a picture with no pixels (width or height 0), or a pixel list whose length is not width x height x 4 gives an error text and writes nothing.
  - evidence: ui/src/pill_probes/png_writer.rs "a_path_or_a_picture_that_cannot_be_written_gives_an_error_and_writes_nothing"
  - breaker: A wrong size panics the probe, or an empty file is left under the final name.
- AC-004: A scene line with a `png` key writes the picture through the moved writer and reports the file name back under `png`; when the write fails the scene reports `png_error` and the probe goes on to the next scene.
  - evidence: ui/src/pill_probes/render_check.rs "a_scene_with_a_png_key_writes_the_picture_and_a_failed_write_is_reported"
  - breaker: The probe still carries its own copy of the writer, or one failed picture stops every later scene.

## Checklist coverage
- DATA-1 -> criterion:AC-002
- DATA-2 (the writer reads no file; the case that applies is a place it cannot write to, which is reported with nothing overwritten) -> criterion:AC-003
- DATA-3 -> out-of-scope: the writer never reads stored data back; the pictures are only made for review and are not part of the app's saved data

## Derived checklist
Not used: this contract has Domain data.

## Edge cases
- The folder named in the `png` key does not exist -> AC-003
- A picture with width 0 or height 0, or a pixel list of the wrong length -> AC-003
- A picture of the same name already exists -> AC-002
- The tallest column (340 x 640 pt, so 680 x 1280 pixels, about 3.5 MB with no compression) -> AC-001
- The disk fills up halfway through a write -> out-of-scope: a full disk cannot be forced in a fast test; writing the part file first means the final name never holds half a picture

## Out of scope
- Compressing the pictures. They stay stored with no compression.
- Any change to what the probe draws, and any new scene key. Those come in `model-strip`.
- Running the on-screen suites under `tests/ui/native/`.

## Decisions
- The writer and its test are moved as they are from `ui/src/pill_probes/render_check.rs:175` and `:283`, not rewritten | the code already works and was checked in the earlier build; only its place was wrong | REVERSIBLE
- This piece pays the one unpaid point (AC-025) of the dropped contract `thread-corner-column`, whose evidence line already named `png_writer.rs` | the user chose to carry it here | REVERSIBLE
- `render_check.rs` keeps one call to the writer and nothing else about pictures | it is at 322 of 349 lines and `model-strip` adds scene keys to it | REVERSIBLE
- The scene handling gets one small function that takes one scene line, so AC-004 can be tested with no window and no stdin | today `run()` reads stdin directly, which a fast test cannot drive | REVERSIBLE
- Proof is `CARGO_TARGET_DIR=target/ladder cargo test --locked -p leko-pill --lib pill_probes`, with a limit of 1800 seconds | a first build of the pill crate in the side folder is slow; the tests themselves take under a second | REVERSIBLE
