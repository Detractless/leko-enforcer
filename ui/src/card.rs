/// The robot slot is 74 x 97 points; the compact window adds `CAPSULE_INSET` above and below.
pub const COMPACT_W: f64 = 74.0;
pub const COMPACT_H: f64 = SLOT_H + 2.0 * CAPSULE_INSET;
pub const EXPANDED_W: f64 = 380.0;
pub const EXPANDED_MIN_H: f64 = 292.0;
#[cfg(test)]
pub const CARD_MAX_W: f64 = 348.0;
#[cfg(test)]
pub const CARD_H_PAD: f64 = 12.0;
pub const EDGE_PAD: f64 = 16.0;
pub const CAPSULE_INSET: f64 = 36.0;
pub const SLOT_H: f64 = 97.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardState {
    pub active: bool,
    pub speaking: bool,
    pub hovered: bool,
    pub text: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub collapse_at: Option<f64>,
}

impl CardState {
    pub fn open(&mut self, text: String, columns: Vec<String>, rows: Vec<Vec<String>>) {
        self.active = true;
        self.hovered = false;
        self.text = text;
        self.columns = columns;
        self.rows = rows;
        self.collapse_at = None;
    }

    pub fn clear(&mut self) {
        self.active = false;
        self.speaking = false;
        self.hovered = false;
        self.text.clear();
        self.columns.clear();
        self.rows.clear();
        self.collapse_at = None;
    }

    pub fn apply_reply(&mut self, value: &serde_json::Value) {
        let (text, columns, rows) = parse_card_payload(value);
        self.open(text, columns, rows);
    }

    pub fn handle_event(
        &mut self,
        value: &serde_json::Value,
        anchor: &str,
        monitor_rect: (f64, f64, f64, f64),
    ) -> Option<(f64, f64, f64, f64)> {
        let kind = value
            .get("state")
            .or_else(|| value.get("type"))
            .or_else(|| value.get("action"))
            .or_else(|| value.get("event"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        match kind {
            "thinking" => {
                let query = value.get("query").and_then(|v| v.as_str()).unwrap_or("");
                if query.is_empty() {
                    None
                } else {
                    self.open(query.to_string(), vec![], vec![]);
                    let (w, h) = self.desired_size();
                    Some(window_frame(anchor, monitor_rect, w as f64, h as f64))
                }
            }
            "reply_card" => {
                self.apply_reply(value);
                let (w, h) = self.desired_size();
                Some(window_frame(anchor, monitor_rect, w as f64, h as f64))
            }
            "blocked" | "enforced" | "error" | "card_dismiss" | "escape" | "outside_click" => {
                if self.active {
                    self.clear();
                    Some(window_frame(anchor, monitor_rect, COMPACT_W, COMPACT_H))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn desired_size(&self) -> (u32, u32) {
        if !self.active {
            return (COMPACT_W as u32, COMPACT_H as u32);
        }
        let text_lines = ((self.text.len() as u32) + 37) / 38;
        let body_h = 44 + text_lines.clamp(1, 6) * 18;
        let table_h = if self.rows.is_empty() {
            0
        } else {
            32 + (self.rows.len().min(6) as u32) * 24
        };
        let total = 96 + body_h + table_h;
        (EXPANDED_W as u32, total.clamp(EXPANDED_MIN_H as u32, 428))
    }
}

pub fn window_frame(
    anchor: &str,
    monitor_rect: (f64, f64, f64, f64),
    width: f64,
    height: f64,
) -> (f64, f64, f64, f64) {
    let (mon_x, mon_y, mon_w, mon_h) = monitor_rect;
    let x = match anchor {
        "bottom-right" | "top-right" => mon_x + mon_w - EDGE_PAD - width,
        "bottom-left" => mon_x + EDGE_PAD,
        _ => mon_x + (mon_w - width) / 2.0,
    };
    let y = match anchor {
        "top-right" => mon_y + EDGE_PAD - (CAPSULE_INSET - 12.0),
        _ => mon_y + mon_h - EDGE_PAD - height + (CAPSULE_INSET - 24.0),
    };
    (x, y, width, height)
}

pub fn pill_slot_rect(anchor: &str, win_rect: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let (wx, wy, ww, wh) = win_rect;
    let sx = match anchor {
        "bottom-right" | "top-right" => wx + ww - COMPACT_W,
        "bottom-left" | "top-left" => wx,
        _ => wx + (ww - COMPACT_W) / 2.0,
    };
    let sy = match anchor {
        "top-right" | "top-left" | "top-center" => wy + CAPSULE_INSET,
        _ => wy + wh - CAPSULE_INSET - SLOT_H,
    };
    (sx, sy, COMPACT_W, SLOT_H)
}

pub fn parse_card_payload(value: &serde_json::Value) -> (String, Vec<String>, Vec<Vec<String>>) {
    let text = value.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let columns = value
        .get("columns")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let rows = value
        .get("rows")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|row| row.as_array())
                .map(|cells| cells.iter().map(|c| c.as_str().unwrap_or("").to_string()).collect())
                .collect()
        })
        .unwrap_or_default();
    (text, columns, rows)
}

fn table_cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| c.trim().trim_matches('*').trim().to_string()).collect()
}

fn is_separator(line: &str) -> bool {
    let cells = table_cells(line);
    !cells.is_empty() && cells.iter().all(|c| !c.is_empty() && c.contains('-') && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
}

/// Pulls the first Markdown table out of a reply: (body without the table, columns, rows).
pub fn split_markdown_table(text: &str) -> (String, Vec<String>, Vec<Vec<String>>) {
    let lines: Vec<&str> = text.lines().collect();
    let piped = |i: usize| lines.get(i).is_some_and(|l| l.trim_start().starts_with('|'));
    let Some(head) = (0..lines.len()).find(|&i| piped(i) && piped(i + 1) && is_separator(lines[i + 1])) else {
        return (text.to_string(), Vec::new(), Vec::new());
    };
    let mut end = head + 2;
    while piped(end) { end += 1; }
    let columns = table_cells(lines[head]);
    let rows = lines[head + 2..end].iter().map(|l| table_cells(l)).collect();
    let body: Vec<&str> = lines[..head].iter().chain(lines[end..].iter()).copied().collect();
    (body.join("\n").trim().to_string(), columns, rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_table_becomes_columns_and_leaves_the_body() {
        let (body, cols, rows) = split_markdown_table("Top sites:\n| Site | Time |\n|---|---:|\n| **x.com** | 12m |\n| news | 3m |\nDone.");
        assert_eq!(body, "Top sites:\nDone.");
        assert_eq!(cols, vec!["Site", "Time"]);
        assert_eq!(rows, vec![vec!["x.com", "12m"], vec!["news", "3m"]]);
        assert_eq!(split_markdown_table("a | b").1.len(), 0);
    }

    #[test]
    fn compact_panel_has_room_for_move_glow() {
        let slot = pill_slot_rect("bottom-center", (0.0, 0.0, COMPACT_W, COMPACT_H));
        assert_eq!((slot.2, slot.3), (74.0, 97.0));
        assert_eq!(slot.1, CAPSULE_INSET);
        assert_eq!(COMPACT_H - (slot.1 + slot.3), CAPSULE_INSET);
    }

    #[test]
    fn compact_and_expanded_keep_exact_pill_anchor_across_all_corners() {
        let monitor = (0.0, 0.0, 1440.0, 900.0);
        let mut card = CardState::default();
        card.open("Reply text".into(), vec!["A".into(), "B".into()], vec![vec!["1".into(), "2".into()]]);
        let (exp_w, exp_h) = card.desired_size();
        assert!(exp_w as f64 >= EXPANDED_W);
        assert!(exp_h as f64 >= EXPANDED_MIN_H);
        assert!((exp_w as f64) > CARD_MAX_W + 2.0 * CARD_H_PAD);

        for anchor in ["bottom-center", "bottom-right", "top-right", "bottom-left"] {
            let compact_win = window_frame(anchor, monitor, COMPACT_W, COMPACT_H);
            let expanded_win = window_frame(anchor, monitor, exp_w as f64, exp_h as f64);
            let compact_slot = pill_slot_rect(anchor, compact_win);
            let expanded_slot = pill_slot_rect(anchor, expanded_win);

            let compact_cx = compact_slot.0 + compact_slot.2 / 2.0;
            let expanded_cx = expanded_slot.0 + expanded_slot.2 / 2.0;
            let compact_by = compact_slot.1 + compact_slot.3;
            let expanded_by = expanded_slot.1 + expanded_slot.3;

            assert!((compact_cx - expanded_cx).abs() < 1e-6, "center X drifted for {}", anchor);
            assert!((compact_by - expanded_by).abs() < 1e-6, "bottom Y drifted for {}", anchor);
        }
    }
}
