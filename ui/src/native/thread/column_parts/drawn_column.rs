//! Test-only: the real column the app draws for one thread, with ways to read back what was
//! drawn (layer frames, text layers and pixels). The column tests next door build on it.

use crate::corner_column::COLUMN_W;
use crate::native::card_flow::CardFlow;
use crate::native::card_layers::CardLayers;
use crate::native::footer::mode::FooterState;
use crate::native::palette::palette;
use crate::native::pill_layers::{canvas, rect};
use crate::native::rest_pill::grow_layers::{Grower, Placed};
use crate::native::thread::{corner_menu::CornerMenu, turns::Turn, Thread};
use crate::pill_probes::render_check::draw;
use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_quartz_core::{CALayer, CATextLayer};

pub type Area = (f64, f64, f64, f64);

pub const LONG: &str = "This is a long line of plain words that cannot fit on one row of a narrow column, so it has to wrap onto several more lines and still show every word.";

pub fn area(l: &CALayer) -> Area {
    let f = l.frame();
    (f.origin.x, f.origin.y, f.size.width, f.size.height)
}

/// True when `inner` lies fully inside `outer`.
pub fn holds(outer: Area, inner: Area) -> bool {
    inner.0 >= outer.0 - 0.01 && inner.1 >= outer.1 - 0.01 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.01 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.01
}

fn below(layer: &CALayer, out: &mut Vec<Retained<CALayer>>) {
    let Some(subs) = (unsafe { layer.sublayers() }) else { return };
    for sub in subs.iter() {
        out.push(sub.clone());
        below(&sub, out);
    }
}

/// The drawn column as pixels, two per point. `at` says how solid a point is: 0 is fully
/// clear, so the screen behind shows there, and 255 is fully solid.
pub struct Picture {
    px: Vec<u8>,
    pub w: usize,
    pub rows: usize,
}

impl Picture {
    pub fn pixel(&self, x: usize, y: usize) -> u8 { self.px[(y * self.w + x) * 4 + 3] }
    pub fn at(&self, x: f64, y: f64) -> u8 { self.pixel((x * 2.0) as usize, (y * 2.0) as usize) }
}

/// The real column for one thread in one theme, at the top-left of its canvas.
pub struct Column {
    root: Retained<CALayer>,
    top: Retained<CALayer>,
    pub card: CardLayers,
    pub flow: CardFlow,
    pub thread: Thread,
    theme: &'static str,
}

impl Column {
    pub fn new(theme: &'static str) -> Column {
        let root = CALayer::new();
        let top = canvas(&root, COLUMN_W, 1.0);
        let card = CardLayers::new(&top);
        Column { root, top, card, flow: CardFlow::new(), thread: Thread::default(), theme }
    }

    /// The turn on the column moves up into the thread, so a newer one can take its place.
    pub fn keep(&mut self) {
        if self.flow.active { self.thread.archive(self.flow.take_turn()); }
    }

    /// Adds a finished turn as the newest one.
    pub fn say(&mut self, query: &str, reply: &str, columns: &[&str], rows: &[Vec<&str>]) {
        self.keep();
        let rows = rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect();
        self.flow.restore_turn(Turn { query: query.into(), reply: reply.into(), columns: columns.iter().map(|c| c.to_string()).collect(), rows, ..Turn::default() });
    }

    /// Lays the column out and draws it, as the app does on a redraw.
    pub fn show(&mut self, max_h: f64, now: f64) {
        let p = palette(self.theme);
        self.card.layout(&self.flow, &self.thread, p, max_h);
        let h = self.card.card_h;
        self.root.setFrame(rect(0.0, 0.0, COLUMN_W, h));
        self.top.setFrame(rect(0.0, 0.0, COLUMN_W, h));
        self.card.render(&self.flow, &self.thread, p, 0.0, 0.0, now);
    }

    /// Draws the bar for `state` and `menu` under the thread, sized the way the app sizes it, and
    /// plays a grow to it. Returns where the grow's shape ends, and the bar as drawn.
    pub fn bar(&mut self, state: &mut FooterState, menu: &CornerMenu, max_h: f64) -> (Area, Area) {
        (state.top, state.settings) = (menu.top_h(), menu.lists.settings());
        self.card.footer_h = state.height();
        self.show(max_h, 0.0);
        let p = palette(self.theme);
        self.card.render_footer(state, menu, p, false, 0.0);
        let column = (0.0, 0.0, COLUMN_W, self.card.card_h);
        let pill = (150.0, self.card.card_h - 24.0, 60.0, 24.0);
        let mut grow = Grower::new(&CALayer::new());
        let step = grow.step(true, 0.0, Placed { pill, bar: column, room: column, seen: self.card.bar_box(column, state) });
        grow.paint(&step, (0.0, 0.0), p, self.card.contents_layer());
        (area(grow.layers().layer()), self.named("composer-box")[0])
    }

    /// Every shown layer with this name, as its frame in its parent's points.
    pub fn named(&self, name: &str) -> Vec<Area> {
        let mut all = Vec::new();
        below(&self.root, &mut all);
        all.iter().filter(|l| !l.isHidden() && l.name().is_some_and(|n| n.to_string() == name)).map(|l| area(l)).collect()
    }

    /// The column's own layers: its root, the scrolling view and the content that holds the thread.
    pub fn shell(&self) -> [Retained<CALayer>; 3] {
        let first = |l: &CALayer| unsafe { l.sublayers() }.and_then(|s| s.iter().next()).expect("a layer");
        let card = first(&self.top);
        let view = first(&card);
        let content = first(&view);
        [card, view, content]
    }

    /// The thread's text layers in drawing order: frame in content points, words, layer.
    pub fn texts(&self) -> Vec<(Area, String, Retained<CATextLayer>)> {
        let mut all = Vec::new();
        below(&self.shell()[2], &mut all);
        all.into_iter()
            .filter_map(|l| l.downcast::<CATextLayer>().ok())
            .map(|t| {
                let words = t.string().and_then(|s| s.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default();
                (area(&t), words, t)
            })
            .collect()
    }

    pub fn picture(&self) -> Picture {
        let (px, w, rows) = draw(&self.root, COLUMN_W, self.card.card_h).expect("a bitmap");
        Picture { px, w, rows }
    }

    /// The fade mask drawn on its own: how solid its top row and its bottom row are.
    pub fn mask_ends(&self) -> [u8; 2] {
        let mask = self.shell()[1].mask().expect("the view's fade mask");
        let (px, w, rows) = draw(&mask, COLUMN_W, mask.frame().size.height).expect("a bitmap");
        [px[10 * 4 + 3], px[((rows - 1) * w + 10) * 4 + 3]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The column for one thread under the plain bar: its height, the bar's top in it, how many
    /// rows above the bar draw anything, and the room the thread gets.
    fn shown(fill: &dyn Fn(&mut Column)) -> (f64, f64, usize, f64) {
        let (mut c, mut state) = (Column::new("dark"), FooterState::default());
        fill(&mut c);
        let (_, bar) = c.bar(&mut state, &CornerMenu::default(), 640.0);
        let pic = c.picture();
        let above = (0..(bar.1 * 2.0) as usize).filter(|y| (0..pic.w).any(|x| pic.pixel(x, *y) > 0)).count();
        (c.card.card_h, bar.1, above, c.card.report()["view_h"].as_f64().unwrap())
    }

    #[test]
    fn a_thread_that_draws_nothing_leaves_the_column_as_the_bar_alone() {
        objc2::rc::autoreleasepool(|_| {
            // Nothing to draw: the column is the 76 pt bar, with no empty room held above it.
            assert_eq!(shown(&|_| {}), (76.0, 0.0, 0, 0.0), "the plain bar stands under unseen room");
            // Any one thing to draw brings the thread's room back, and it is drawn in that room.
            // The shortest chat is already taller than the 60 pt the column used to hold back.
            let cases: [(&str, &dyn Fn(&mut Column)); 4] = [
                ("a reply", &|c| c.say("", "Hello.", &[], &[])),
                ("a question", &|c| c.flow.open_query("Why?", None)),
                ("a table", &|c| c.say("", "", &["App", "Time"], &[vec!["Mail", "2 h"]])),
                ("a question and a reply", &|c| c.say("Hi", "Hello.", &[], &[])),
            ];
            for (name, fill) in cases {
                let (h, bar_top, above, view) = shown(fill);
                assert!(h > 60.0 + 76.0 && bar_top == h - 76.0 && above > 0 && view > 0.0, "{name}: column {h}, bar at {bar_top}, {above} rows drawn, room {view}");
            }
        });
        println!("a thread that draws nothing leaves the column as the bar alone: ok");
    }
}
