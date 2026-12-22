//! The thumbs row under a finished reply: two outline thumbs at the reply's left edge, in
//! the card's ink, faint until hovered and filled when chosen. The row sits under
//! everything the reply draws (its text and table), so it never covers a word. The math is
//! pure; the layers are macOS only.

use super::reply_ratings::Rating;

/// Space between the reply's bottom and the thumbs.
pub const ROW_GAP: f64 = 4.0;
/// One thumb's click area.
pub const THUMB_W: f64 = 26.0;
pub const THUMB_H: f64 = 22.0;
/// How much a finished reply grows.
pub const ROW_H: f64 = ROW_GAP + THUMB_H;
/// The drawn icon, centered in its click area, so its left edge meets the reply's.
pub const ICON: f64 = 14.0;
const LEFT: f64 = crate::corner_column::SIDE + 8.0 - (THUMB_W - ICON) / 2.0;
/// Opacity of a thumb that is neither chosen nor hovered.
pub const FAINT: f32 = 0.45;

/// A rectangle in content points: x, y (down), width, height.
pub type Area = (f64, f64, f64, f64);

/// A reply shows thumbs only once it is fully written out: not while thinking, not on a
/// status label, and only when there is a reply.
pub fn shows_thumbs(done: bool, thinking: bool, label: bool, has_reply: bool) -> bool {
    done && !thinking && !label && has_reply
}

/// The two click areas under a reply that ends at `bottom`: thumbs up, then thumbs down.
pub fn areas(bottom: f64) -> [Area; 2] {
    let y = bottom + ROW_GAP;
    [(LEFT, y, THUMB_W, THUMB_H), (LEFT + THUMB_W + 2.0, y, THUMB_W, THUMB_H)]
}

/// Width of the note tag beside the thumbs; longer text is cut with "…".
pub const TAG_W: f64 = 220.0;

/// Where the note tag sits beside the thumbs of a reply that ends at `bottom`: past the
/// thumbs down area, inside the row, so it never covers a thumb.
pub fn tag_area(bottom: f64) -> Area {
    let down = areas(bottom)[1];
    (down.0 + down.2 + 6.0, down.1, TAG_W, THUMB_H)
}

/// The thumb at content point (x, sy) among the rows a build placed: (block, is up).
pub fn thumb_at(rows: &[(usize, [Area; 2])], x: f64, sy: f64) -> Option<(usize, bool)> {
    rows.iter().find_map(|(block, pair)| {
        pair.iter().position(|&(ax, ay, w, h)| x >= ax && x < ax + w && sy >= ay && sy < ay + h).map(|k| (*block, k == 0))
    })
}

/// A card point (cx, cy) under a top strip `strip_h` tall, with the thread scrolled by
/// `scroll`, as the thumb it hits. Points on the strip hit no thumb.
pub fn thumb_hit(rows: &[(usize, [Area; 2])], cx: f64, cy: f64, strip_h: f64, scroll: f64) -> Option<(usize, bool)> {
    if cy < strip_h { return None; }
    thumb_at(rows, cx, cy - strip_h + scroll)
}

const CUFF: [(f64, f64); 5] = [(2.0, 10.0), (6.0, 10.0), (6.0, 21.0), (2.0, 21.0), (2.0, 10.0)];
const HAND: [(f64, f64); 11] = [(7.0, 10.0), (11.0, 3.0), (12.5, 2.5), (14.0, 4.0), (13.0, 9.0), (19.5, 9.0),
    (21.0, 11.0), (19.0, 20.0), (17.5, 21.0), (7.0, 21.0), (7.0, 10.0)];

/// The icon outline (cuff, then hand) drawn from a 24-unit box into an `ICON` box at
/// (x, y). Thumbs down is the same hand flipped upside down.
pub fn icon_runs(x: f64, y: f64, up: bool) -> [Vec<(f64, f64)>; 2] {
    let s = ICON / 24.0;
    let at = |&(a, b): &(f64, f64)| {
        let b = if up { b } else { 24.0 - b };
        (x + a * s, y + b * s)
    };
    [CUFF.iter().map(at).collect(), HAND.iter().map(at).collect()]
}

#[cfg(target_os = "macos")]
pub use layers::ThumbRows;

#[cfg(target_os = "macos")]
mod layers {
    use super::*;
    use crate::native::{palette::{Gray, Palette}, thread::column_parts::part_backing::{backing, set_box, solid_shape, Part, THUMBS_RADIUS}};
    use crate::native::pill_layers::{as_path, cg, lines, measure, named, rect, set_text, shape, text_layer};
    use objc2::rc::Retained;
    use objc2_app_kit::NSFont;
    use objc2_quartz_core::{kCALineJoinRound, kCATruncationEnd, CALayer, CAShapeLayer, CATextLayer};

    /// Every thumbs row of one build, with its layers and the hovered thumb.
    #[derive(Default)]
    pub struct ThumbRows {
        pub rows: Vec<(usize, [Area; 2])>,
        layers: Vec<(usize, bool, bool, Retained<CAShapeLayer>)>,
        pub tags: Vec<Retained<CATextLayer>>,
        hot: Option<(usize, bool)>,
    }

    impl ThumbRows {
        pub fn clear(&mut self) {
            for (.., l) in self.layers.drain(..) { l.removeFromSuperlayer(); }
            for t in self.tags.drain(..) { t.removeFromSuperlayer(); }
            self.rows.clear();
            self.hot = None;
        }

        /// The faint note tag beside the thumbs, one line, cut with "…" when too long. Returns its width.
        fn add_tag(&mut self, content: &CALayer, bottom: f64, text: &str, ink: Gray, scale: f64) -> f64 {
            let font = NSFont::systemFontOfSize_weight(11.0, 0.0);
            let (x, y, w, h) = tag_area(bottom);
            let (tw, th) = measure(text, &font, 1.0e4);
            let layer = text_layer(content, &font, scale);
            layer.setWrapped(false);
            layer.setTruncationMode(unsafe { kCATruncationEnd });
            set_text(&layer, text);
            layer.setForegroundColor(Some(&cg(ink)));
            layer.setOpacity(FAINT);
            layer.setFrame(rect(x, y + (h - th) / 2.0, w, th));
            named(&layer, "note-tag");
            self.tags.push(layer);
            tw.min(w)
        }

        /// Draws the row under block `block`, whose reply ends at `bottom`, with its note tag, on
        /// the row's own solid backing (drawn first, widened to hold a tag). Returns the row's bottom.
        #[allow(clippy::too_many_arguments)]
        pub fn add(&mut self, content: &CALayer, block: usize, bottom: f64, rating: Rating, tag: Option<&str>, p: &Palette, scale: f64) -> f64 {
            let (pair, side, ink) = (areas(bottom), crate::corner_column::SIDE, p.ink);
            let bg = solid_shape(content, (side, pair[0].1, 58.0, THUMB_H), [THUMBS_RADIUS; 4], backing(Part::ThumbsRow, p), None, "thumbs-backing");
            if let Some(text) = tag { let tw = self.add_tag(content, bottom, text, ink, scale); set_box(&bg, (side, pair[0].1, tag_area(bottom).0 + tw + 8.0 - side, THUMB_H), [THUMBS_RADIUS; 4], false); }
            self.layers.push((block, true, true, bg));
            for (&(x, y, w, h), up) in pair.iter().zip([true, false]) {
                let chosen = rating == if up { Rating::Up } else { Rating::Down };
                let [cuff, hand] = icon_runs(x + (w - ICON) / 2.0, y + (h - ICON) / 2.0, up);
                let layer = shape(content);
                layer.setPath(Some(as_path(&lines(&[&cuff, &hand]))));
                let color = cg(ink);
                layer.setStrokeColor(Some(&*color));
                layer.setFillColor(if chosen { Some(&*color) } else { None });
                layer.setLineWidth(1.25);
                layer.setLineJoin(unsafe { kCALineJoinRound });
                layer.setOpacity(if chosen { 1.0 } else { FAINT });
                named(&layer, if up { "thumb-up" } else { "thumb-down" });
                self.layers.push((block, up, chosen, layer));
            }
            self.rows.push((block, pair));
            pair[0].1 + THUMB_H
        }

        /// Brightens the hovered thumb; chosen thumbs stay at full strength.
        pub fn set_hot(&mut self, hot: Option<(usize, bool)>) {
            if hot == self.hot { return; }
            self.hot = hot;
            for (block, up, chosen, layer) in &self.layers {
                layer.setOpacity(if *chosen || hot == Some((*block, *up)) { 1.0 } else { FAINT });
            }
        }

        /// Where block `block`'s row ends, if it has one.
        pub fn bottom(&self, block: usize) -> Option<f64> {
            self.rows.iter().find(|r| r.0 == block).map(|(_, pair)| pair[0].1 + pair[0].3)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::thread::corner_menu::TOP_MARGIN as STRIP_H;

    #[cfg(target_os = "macos")]
    mod real {
        pub use crate::native::thread::bubble_layers::{Block, BubbleLayers, Built, PAD_BOTTOM};
        use crate::native::thread::reply_thumbs::{reply_ratings::Rating, thumb_row::Area};
        use objc2_quartz_core::{CALayer, CATransaction};

        /// A real layer build with the dark palette: what it reports and where the thumbs went.
        pub fn build(blocks: &[Block]) -> (Built, Vec<(usize, [Area; 2])>) {
            objc2::rc::autoreleasepool(|_| {
                CATransaction::begin();
                let content = CALayer::new();
                let mut layers = BubbleLayers::new(&content);
                let built = layers.build(blocks, crate::native::palette::palette("dark"), 2.0);
                let rows = layers.thumbs.rows.clone();
                layers.clear();
                CATransaction::commit();
                (built, rows)
            })
        }

        pub fn turn(query: &str, reply: &str, live: bool, thumbs: Option<Rating>) -> Block {
            Block { query: query.into(), reply: reply.into(), live, thumbs, ..Block::default() }
        }
    }

    fn overlaps(a: Area, b: Area) -> bool { a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3 }

    /// AC-001: "only finished replies show thumbs"
    #[test]
    fn only_finished_replies_show_thumbs() {
        assert!(shows_thumbs(true, false, false, true));
        assert!(!shows_thumbs(false, false, false, true), "still being written out");
        assert!(!shows_thumbs(true, true, false, true), "still thinking");
        assert!(!shows_thumbs(true, false, true, true), "a status label is not a reply");
        assert!(!shows_thumbs(true, false, false, false), "no reply yet");
        #[cfg(target_os = "macos")]
        {
            let older = real::turn("first", "first answer", false, Some(Rating::Up));
            let (_, rows) = real::build(&[older.clone(), real::turn("second", "second answer", true, None)]);
            assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), [0], "the streaming reply has no row");
            let (_, rows) = real::build(&[older, real::turn("second", "second answer", true, Some(Rating::None))]);
            assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), [0, 1], "once finished it has one");
        }
        println!("only finished replies show thumbs: ok");
    }

    /// AC-003: "a thumb click finds its reply at any scroll position"
    #[test]
    fn a_thumb_click_finds_its_reply_at_any_scroll_position() {
        let rows: Vec<(usize, [Area; 2])> = [(0, 80.0), (1, 300.5), (2, 900.0)].iter().map(|&(b, end)| (b, areas(end))).collect();
        for scroll in [0.0, 120.5, 333.0, 640.0, 870.0] {
            for (block, pair) in &rows {
                for (k, &(x, y, w, h)) in pair.iter().enumerate() {
                    for (dx, dy) in [(1.0, 1.0), (w / 2.0, h / 2.0), (w - 1.0, h - 1.0)] {
                        let (cx, cy) = (x + dx, y + dy - scroll + STRIP_H);
                        let want = (cy >= STRIP_H).then_some((*block, k == 0));
                        assert_eq!(thumb_hit(&rows, cx, cy, STRIP_H, scroll), want, "block {block} thumb {k} at scroll {scroll}");
                    }
                }
            }
            let (x, y, w, h) = rows[1].1[1];
            assert_eq!(thumb_hit(&rows, x + w + 1.0, y + h / 2.0 - scroll + STRIP_H, STRIP_H, scroll), None, "beside the row");
            assert_eq!(thumb_hit(&rows, x, y - 2.0 - scroll + STRIP_H, STRIP_H, scroll), None, "the reply above the row");
        }
        assert!(overlaps(rows[0].1[0], rows[0].1[0]) && !overlaps(rows[0].1[0], rows[0].1[1]), "the two thumbs never share a point");
        #[cfg(target_os = "macos")]
        {
            use crate::native::card_layers::CardHit;
            assert!(CardHit::Thumb(1, true).points() && CardHit::Thumb(1, false).points(), "a hand over each thumb");
            assert!(!CardHit::Card.points() && !CardHit::Outside.points());
        }
        println!("a thumb click finds its reply at any scroll position: ok");
    }

    /// AC-007: "a finished reply grows by one thumb row"
    #[test]
    fn a_finished_reply_grows_by_one_thumb_row() {
        #[cfg(target_os = "macos")]
        {
            use real::{build, turn, Block, PAD_BOTTOM};
            let long_q = "please tell me more about this ".repeat(12);
            let answer = "A finished answer that wraps over a few lines of the card. ".repeat(8);
            for expanded in [false, true] {
                let q = if expanded { long_q.clone() } else { crate::native::thread::turns::cut(&long_q) };
                let live = |thumbs| Block { expanded, long: true, ..turn(&q, &answer, true, thumbs) };
                let (streaming, none) = build(&[live(None)]);
                let (done, rows) = build(&[live(Some(Rating::Down))]);
                assert!(none.is_empty(), "a streaming reply holds no extra space");
                assert_eq!(done.content_h - streaming.content_h, ROW_H, "exactly one row, expanded {expanded}");
                let tab = done.tab.expect("a long question shows its Show more tab");
                assert_eq!(streaming.tab, done.tab, "the tab stays put");
                for area in rows[0].1 {
                    assert!(!overlaps(area, tab), "thumb {area:?} overlaps the tab {tab:?}, expanded {expanded}");
                    assert!(area.1 >= tab.1 + tab.3, "the row sits below the tab");
                    assert!(area.1 >= streaming.content_h - PAD_BOTTOM, "no reply text under the row");
                }
                assert_eq!(thumb_at(&rows, tab.0 + tab.2 / 2.0, tab.1 + tab.3 / 2.0), None, "a click on the tab rates nothing");
                let saved = super::super::reply_ratings::line(&Default::default(), &long_q, &answer, &[], 1);
                assert!(saved.contains(long_q.as_str()) && saved.contains(answer.as_str()), "the line keeps the full text");
            }
            let older = |thumbs| turn("first", &answer, false, thumbs);
            let next = turn("second", "second answer", true, None);
            let (plain, _) = build(&[older(None), next.clone()]);
            let (rated, rows) = build(&[older(Some(Rating::Up)), next]);
            assert_eq!(rated.content_h - plain.content_h, ROW_H, "the next question moves down by the row, not onto it");
            assert_eq!(rows.len(), 1);
        }
        println!("a finished reply grows by one thumb row: ok");
    }

    /// reply-feedback AC-007: "the thumb row tags a note in progress and a saved note"
    #[test]
    fn the_thumb_row_tags_a_note_in_progress_and_a_saved_note() {
        use super::super::{reply_notes::{tag, NoteAsk}, reply_ratings::Rated};
        let line = r#"{"v":1,"rated_at_ms":5,"rating":"down","reply_id":"2000","query":"q","reply":"r","earlier":[]}"#;
        let note = NoteAsk::after_rating(line, 0, String::new()).unwrap();
        let (card, older) = (Rated { id: "2000".into(), rating: Rating::Down, noted: false, turn_id: 0 }, Rated { id: "1000".into(), rating: Rating::Up, noted: true, turn_id: 0 });
        let writing = "Adding a note \u{b7} Esc to skip";
        assert_eq!(tag(&card, Some(&note)), Some(writing));
        assert_eq!(tag(&older, Some(&note)), Some("Note saved"), "another reply keeps its own tag");
        assert_eq!(tag(&Rated { rating: Rating::None, ..older }, None), None, "a cleared rating shows no tag");
        assert_eq!(tag(&Rated::default(), Some(&NoteAsk::default())), None, "a reply with no id");
        for bottom in [40.0, 333.5] {
            let t = tag_area(bottom);
            for a in areas(bottom) { assert!(!overlaps(a, t), "the tag {t:?} covers a thumb {a:?}"); }
            assert_eq!(thumb_at(&[(0, areas(bottom))], t.0 + 1.0, t.1 + t.3 / 2.0), None, "a click on the tag rates nothing");
            assert!(t.1 + t.3 <= bottom + ROW_H, "the tag stays inside the row");
        }
        #[cfg(target_os = "macos")]
        {
            use objc2_quartz_core::{CALayer, CATransaction};
            use real::{turn, Block, BubbleLayers};
            assert!(tag_area(0.0).0 + TAG_W <= crate::native::thread::bubble_layers::CONTENT_W, "the tag fits the card");
            let tagged = |tag| objc2::rc::autoreleasepool(|_| {
                CATransaction::begin();
                let content = CALayer::new();
                let mut layers = BubbleLayers::new(&content);
                let older = Block { tag: Some("Note saved"), ..turn("first", "first answer", false, Some(Rating::Up)) };
                let built = layers.build(&[older, Block { tag, ..turn("q", "r", true, Some(Rating::Down)) }], crate::native::palette::palette("dark"), 2.0);
                let out = (built.content_h, layers.thumbs.tags.len(), layers.thumbs.rows.len());
                layers.clear();
                CATransaction::commit();
                out
            });
            let ((plain_h, one, rows), (tag_h, two, _)) = (tagged(None), tagged(Some(writing)));
            assert_eq!((one, two, rows, plain_h), (1, 2, 2, tag_h), "one tag per tagged row, and the row does not grow");
        }
        println!("the thumb row tags a note in progress and a saved note: ok");
    }

    /// AC-008: "the thumbs work keeps the layout rules"
    #[test]
    fn the_thumbs_work_keeps_the_layout_rules() {
        use std::path::Path;
        use std::process::Command;
        let ui = Path::new(env!("CARGO_MANIFEST_DIR"));
        let native = ui.join("src/native");
        let touched = ["app.rs", "card_layers.rs", "card_flow.rs", "controller.rs", "controller/thread_actions.rs",
            "thread/mod.rs", "thread/turns.rs", "thread/bubble_layers.rs", "thread/reply_thumbs/mod.rs",
            "thread/reply_thumbs/reply_ratings.rs", "thread/reply_thumbs/thumb_row.rs"];
        for f in touched {
            let n = std::fs::read_to_string(native.join(f)).unwrap().lines().count();
            assert!(n <= 350, "{f} has {n} lines");
        }
        for dir in ["thread", "thread/reply_thumbs"] {
            let code = std::fs::read_dir(native.join(dir)).unwrap().filter_map(Result::ok)
                .filter(|e| e.path().extension().is_some_and(|x| x == "rs") && e.file_name() != "mod.rs").count();
            assert!(code <= 8, "{dir} holds {code} code files");
        }
        let repo = ui.parent().unwrap();
        let git = |args: &[&str]| {
            let out = Command::new("git").args(args).current_dir(repo).output().expect("git runs");
            assert!(out.status.success(), "git {args:?} failed");
            out.stdout
        };
        assert_eq!(std::fs::read(repo.join("Cargo.lock")).unwrap(), git(&["show", "HEAD:Cargo.lock"]), "no new crate");
        let base = "HEAD".to_string();
        let changed = git(&["diff", "--name-only", base.trim(), "--", "voice_rs/src", "daemon"]);
        assert!(changed.is_empty(), "leko-voice or the daemon changed: {}", String::from_utf8_lossy(&changed));
        println!("the thumbs work keeps the layout rules: ok");
    }
}
