//! Draw commands from mod scripts, and the overlay grid they draw into. Coordinates are in
//! cells (x = column, y = row, fractions allowed); levels are 0..=1.

use crate::grid::{GridSize, Rgb};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Circle {
        x: f32,
        y: f32,
        r: f32,
        level: f32,
        color: Option<Rgb>,
        fill: bool,
    },
    Line {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        level: f32,
        color: Option<Rgb>,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        level: f32,
        color: Option<Rgb>,
        fill: bool,
    },
    /// Fills column `x + i` from row `tops[i]` to row `bottoms[i]` (inclusive) for each i:
    /// one command for a whole terrain band, skyline or water area.
    Columns {
        x: f32,
        tops: Vec<f32>,
        bottoms: Vec<f32>,
        level: f32,
        color: Option<Rgb>,
    },
    /// Literal characters, drawn as they are (not through the ramp).
    Text {
        x: f32,
        y: f32,
        text: String,
        color: Option<Rgb>,
    },
    /// A coarse level field (`cols * rows` bytes, 0..=255) stretched over the whole grid.
    Shade {
        cols: u32,
        rows: u32,
        levels: Vec<u8>,
        color: Option<Rgb>,
    },
    /// Pushes glyphs away from a point this frame.
    Push {
        x: f32,
        y: f32,
        r: f32,
        strength: f32,
    },
    Ripple {
        x: f32,
        y: f32,
    },
    Burst {
        x: f32,
        y: f32,
        n: u32,
    },
}

/// Most commands accepted from one script call: keeps a runaway loop from eating memory.
pub const MAX_CMDS: usize = 20_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    pub level: f32,
    pub color: Option<Rgb>,
    /// A literal glyph; 0 means "pick from the ramp by level".
    pub ch: u8,
}

/// What scripts drew this frame, cell by cell. Brighter marks win.
pub struct Overlay {
    size: GridSize,
    marks: Vec<Mark>,
    used: bool,
}

impl Overlay {
    pub fn new(size: GridSize) -> Self {
        Self { size, marks: vec![Mark::default(); size.len()], used: false }
    }

    pub fn is_used(&self) -> bool {
        self.used
    }
    pub fn get(&self, i: usize) -> Mark {
        self.marks[i]
    }

    pub fn clear(&mut self) {
        if self.used {
            self.marks.fill(Mark::default());
        }
        self.used = false;
    }

    fn put(&mut self, col: i64, row: i64, mark: Mark) {
        if col < 0 || row < 0 || col >= self.size.cols as i64 || row >= self.size.rows as i64 {
            return;
        }
        let m = &mut self.marks[(row as u32 * self.size.cols + col as u32) as usize];
        if mark.ch != 0 || mark.level >= m.level {
            *m = mark;
            self.used = true;
        }
    }

    /// Draws the shape commands. Force, ripple and burst commands are left to the caller.
    pub fn apply(&mut self, cmd: &Cmd) {
        match cmd {
            Cmd::Circle { x, y, r, level, color, fill } => {
                let (r, aspect) = (r.max(0.0), 2.0);
                let ry = r / aspect;
                for row in (y - ry).floor() as i64..=(y + ry).ceil() as i64 {
                    for col in (x - r).floor() as i64..=(x + r).ceil() as i64 {
                        let (dx, dy) = (col as f32 + 0.5 - x, (row as f32 + 0.5 - y) * aspect);
                        let d = (dx * dx + dy * dy).sqrt();
                        let inside = if *fill { d <= r } else { (d - r).abs() <= 0.6 };
                        if inside {
                            self.put(col, row, Mark { level: *level, color: *color, ch: 0 });
                        }
                    }
                }
            }
            Cmd::Line { x0, y0, x1, y1, level, color } => {
                let steps = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil().clamp(1.0, 4096.0) as u32;
                for s in 0..=steps {
                    let k = s as f32 / steps as f32;
                    let (x, y) = (x0 + (x1 - x0) * k, y0 + (y1 - y0) * k);
                    self.put(x.floor() as i64, y.floor() as i64, Mark { level: *level, color: *color, ch: 0 });
                }
            }
            Cmd::Rect { x, y, w, h, level, color, fill } => {
                let (c0, r0) = (x.floor() as i64, y.floor() as i64);
                let (c1, r1) = ((x + w).ceil() as i64 - 1, (y + h).ceil() as i64 - 1);
                for row in r0..=r1 {
                    for col in c0..=c1 {
                        if *fill || row == r0 || row == r1 || col == c0 || col == c1 {
                            self.put(col, row, Mark { level: *level, color: *color, ch: 0 });
                        }
                    }
                }
            }
            Cmd::Columns { x, tops, bottoms, level, color } => {
                let x0 = x.floor() as i64;
                for (i, (top, bottom)) in tops.iter().zip(bottoms).enumerate() {
                    if !top.is_finite() || !bottom.is_finite() {
                        continue;
                    }
                    let (r0, r1) = (top.floor().max(0.0), bottom.floor().min(self.size.rows as f32 - 1.0));
                    if r0 > r1 {
                        continue;
                    }
                    for row in r0 as i64..=r1 as i64 {
                        self.put(x0 + i as i64, row, Mark { level: *level, color: *color, ch: 0 });
                    }
                }
            }
            Cmd::Text { x, y, text, color } => {
                let (mut col, row) = (x.floor() as i64, y.floor() as i64);
                for b in text.bytes().filter(|b| (0x20..0x7f).contains(b)) {
                    if b != b' ' {
                        self.put(col, row, Mark { level: 1.0, color: *color, ch: b });
                    }
                    col += 1;
                }
            }
            Cmd::Shade { cols, rows, levels, color } => {
                let (sc, sr) = (*cols as usize, *rows as usize);
                if sc == 0 || sr == 0 || levels.len() != sc * sr {
                    return;
                }
                for row in 0..self.size.rows {
                    for col in 0..self.size.cols {
                        // Bilinear: the coarse grid is stretched, not blocky.
                        let u = (col as f32 + 0.5) / self.size.cols as f32 * sc as f32 - 0.5;
                        let v = (row as f32 + 0.5) / self.size.rows as f32 * sr as f32 - 0.5;
                        let (u0, v0) = (u.floor().clamp(0.0, (sc - 1) as f32), v.floor().clamp(0.0, (sr - 1) as f32));
                        let (u1, v1) = ((u0 + 1.0).min((sc - 1) as f32), (v0 + 1.0).min((sr - 1) as f32));
                        let (fu, fv) = ((u - u0).clamp(0.0, 1.0), (v - v0).clamp(0.0, 1.0));
                        let at = |uu: f32, vv: f32| levels[vv as usize * sc + uu as usize] as f32 / 255.0;
                        let top = at(u0, v0) * (1.0 - fu) + at(u1, v0) * fu;
                        let bottom = at(u0, v1) * (1.0 - fu) + at(u1, v1) * fu;
                        let level = top * (1.0 - fv) + bottom * fv;
                        if level > 0.0 {
                            self.put(col as i64, row as i64, Mark { level, color: *color, ch: 0 });
                        }
                    }
                }
            }
            Cmd::Push { .. } | Cmd::Ripple { .. } | Cmd::Burst { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: GridSize = GridSize { cols: 20, rows: 10 };
    fn lit(o: &Overlay) -> usize {
        (0..SIZE.len()).filter(|&i| o.get(i).level > 0.0 || o.get(i).ch != 0).count()
    }

    #[test]
    fn filled_circle_is_round_on_screen_and_clipped() {
        let mut o = Overlay::new(SIZE);
        o.apply(&Cmd::Circle { x: 10.0, y: 5.0, r: 4.0, level: 1.0, color: None, fill: true });
        let n = lit(&o);
        // Area of an ellipse 4 cells wide, 2 rows tall: pi * 4 * 2 ~ 25.
        assert!((18..=34).contains(&n), "{n} cells");
        o.apply(&Cmd::Circle { x: 0.0, y: 0.0, r: 50.0, level: 1.0, color: None, fill: true });
        assert_eq!(lit(&o), SIZE.len(), "off-grid parts are clipped, no panic");
    }

    #[test]
    fn columns_fill_each_band_and_skip_empty_or_bad_ones() {
        let mut o = Overlay::new(SIZE);
        o.apply(&Cmd::Columns {
            x: 2.0,
            tops: vec![1.0, 3.0, 5.0, f32::NAN, -10.0],
            bottoms: vec![2.0, 3.0, 4.0, 6.0, 1000.0],
            level: 0.5,
            color: None,
        });
        // 2 + 1 + 0 (bottom above top) + 0 (NaN) + every row of the last column.
        assert_eq!(lit(&o), 3 + SIZE.rows as usize);
        assert_eq!(o.get(20 + 2).level, 0.5);
    }

    #[test]
    fn text_writes_literal_glyphs_and_skips_spaces() {
        let mut o = Overlay::new(SIZE);
        o.apply(&Cmd::Text { x: 1.0, y: 2.0, text: "a b".into(), color: None });
        assert_eq!(o.get(2 * 20 + 1).ch, b'a');
        assert_eq!(o.get(2 * 20 + 2).ch, 0);
        assert_eq!(o.get(2 * 20 + 3).ch, b'b');
    }

    #[test]
    fn shade_stretches_a_coarse_field() {
        let mut o = Overlay::new(SIZE);
        o.apply(&Cmd::Shade { cols: 2, rows: 1, levels: vec![0, 255], color: None });
        assert!(o.get(19).level > 0.9 && o.get(0).level < 0.1);
        let before = lit(&o);
        o.apply(&Cmd::Shade { cols: 3, rows: 3, levels: vec![1; 4], color: None });
        assert_eq!(lit(&o), before, "a field with the wrong length is ignored");
    }

    #[test]
    fn clear_resets_marks() {
        let mut o = Overlay::new(SIZE);
        o.apply(&Cmd::Rect { x: 0.0, y: 0.0, w: 3.0, h: 2.0, level: 0.5, color: None, fill: true });
        assert_eq!(lit(&o), 6);
        o.clear();
        assert_eq!(lit(&o), 0);
        assert!(!o.is_used());
    }
}
