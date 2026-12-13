//! Core Animation layers of the inline Rules Table: a header line, one line per rule with the
//! selected one highlighted, and 1 px dividers. The STATE column is monospaced and right
//! aligned; every cell truncates with an ellipsis. No window shadow.

use super::form_layers::{g255, line_text, InlineLayers};
use super::rule_colors::row_fill;
use super::table_layout::{cell_rect, headers, row_rect, row_y, rule_cell, state_word, table_h, CELL_PT, HEAD_H, HEAD_PT, HEAD_WEIGHT, ROW_H, TABLE_W};
use super::{Hit, RuleViews, View};
use crate::native::palette::Palette;
use crate::native::pill_layers::{cg, named, rect};
use crate::native::thread::bubble_layers::PAD_LEFT;
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_quartz_core::CALayer;
use serde_json::json;

const LINE_H: f64 = 14.0;

fn divider(parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, p: &Palette, y: f64) {
    let line = CALayer::new();
    line.setFrame(rect(PAD_LEFT, y, TABLE_W, 1.0));
    line.setBackgroundColor(Some(&cg(p.border)));
    named(&line, "rule-divider");
    parent.addSublayer(&line);
    keep.push(line);
}

impl InlineLayers {
    /// Draws the table with its top at `top` and returns the bottom, in content coordinates.
    pub(super) fn draw_table(&mut self, parent: &CALayer, keep: &mut Vec<Retained<CALayer>>, views: &RuleViews, p: &Palette, top: f64, scale: f64) -> f64 {
        let View::Table(rows) = &views.view else { return top };
        let (head_font, cell_font) = (NSFont::systemFontOfSize_weight(HEAD_PT, HEAD_WEIGHT), NSFont::systemFontOfSize_weight(CELL_PT, 0.0));
        let mono_font = NSFont::monospacedSystemFontOfSize_weight(CELL_PT, 0.0);
        let head_y = top + (HEAD_H - LINE_H) / 2.0;
        for (c, word) in headers().iter().enumerate() {
            let mut r = cell_rect(c, head_y, LINE_H);
            r.0 += PAD_LEFT;
            line_text(parent, keep, &head_font, word, r, p.muted, 1.0, c == 4, scale);
        }
        self.facts.push(((PAD_LEFT, top, TABLE_W, HEAD_H), json!({ "kind": "table_head", "cells": headers(), "pt": HEAD_PT, "weight": HEAD_WEIGHT, "ink": g255(p.muted), "state_right": true })));
        divider(parent, keep, p, top + HEAD_H - 1.0);
        for (i, row) in rows.iter().enumerate() {
            let (rx, ry, rw, rh) = row_rect(i);
            let area = (rx + PAD_LEFT, ry + top, rw, rh);
            let selected = views.selected == Some(i);
            if selected {
                let hl = CALayer::new();
                hl.setFrame(rect(area.0, area.1, area.2, area.3 - 1.0));
                hl.setBackgroundColor(Some(&cg(row_fill(p))));
                named(&hl, "rule-row-selected");
                parent.addSublayer(&hl);
                keep.push(hl);
            }
            let state = state_word(row.enabled, row.sealed);
            let cells = [rule_cell(&row.id, &row.name), row.target.clone(), row.schedule.clone(), row.modifier.clone(), state.to_string()];
            for (c, text) in cells.iter().enumerate() {
                let mut r = cell_rect(c, area.1 + (ROW_H - LINE_H) / 2.0, LINE_H);
                r.0 += PAD_LEFT;
                line_text(parent, keep, if c == 4 { &mono_font } else { &cell_font }, text, r, p.ink, 1.0, c == 4, scale);
            }
            if i + 1 < rows.len() { divider(parent, keep, p, row_y(i + 1) + top - 1.0); }
            self.hits.push((area, Hit::Row(i)));
            self.facts.push((area, json!({ "kind": "row", "index": i, "id": row.id, "cells": cells, "state": state, "selected": selected,
                "pt": CELL_PT, "state_mono": true, "state_right": true, "divider": g255(p.border), "actions": row.actions })));
        }
        self.bottom = top + table_h(rows.len());
        self.bottom
    }
}
