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

/// What scripts drew this frame. Shapes land on a sub-pixel grid (`sub` per cell, 1x1 for
/// ASCII), so blocks and braille show their edges finer; brighter marks win. Text lands
/// per cell and always wins.
pub struct Overlay {
    size: GridSize,
    sub: (u32, u32),
    /// Shape marks, `size * sub` of them.
    shapes: Vec<Mark>,
    /// Text marks per cell (`ch != 0`).
    text: Vec<Mark>,
    used: bool,
}

impl Overlay {
    pub fn new(size: GridSize) -> Self {
        Self::with_sub(size, (1, 1))
    }

    pub fn with_sub(size: GridSize, sub: (u32, u32)) -> Self {
        let fine = (size.cols * sub.0 * size.rows * sub.1) as usize;
        Self { size, sub, shapes: vec![Mark::default(); fine], text: vec![Mark::default(); size.len()], used: false }
    }

    pub fn is_used(&self) -> bool {
        self.used
    }

    /// The mark for cell `i`: its text if any, else its shape mark (1x1 sub-pixels only;
    /// with more, the first sub-pixel).
    pub fn get(&self, i: usize) -> Mark {
        let t = self.text[i];
        if t.ch != 0 {
            return t;
        }
        let (sx, sy) = self.sub;
        let (col, row) = (i as u32 % self.size.cols, i as u32 / self.size.cols);
        self.shapes[(row * sy * self.size.cols * sx + col * sx) as usize]
    }

    /// Text mark for cell `i` (`ch == 0` when none).
    pub fn text(&self, i: usize) -> Mark {
        self.text[i]
    }

    /// Shape mark for sub-pixel `j` (row-major over the sub-pixel grid).
    pub fn shape(&self, j: usize) -> Mark {
        self.shapes[j]
    }

    pub fn clear(&mut self) {
        if self.used {
            self.shapes.fill(Mark::default());
            self.text.fill(Mark::default());
        }
        self.used = false;
    }

    fn fine_dims(&self) -> (i64, i64) {
        ((self.size.cols * self.sub.0) as i64, (self.size.rows * self.sub.1) as i64)
    }

    /// Puts a shape mark at sub-pixel (fx, fy).
    fn put(&mut self, fx: i64, fy: i64, level: f32, color: Option<Rgb>) {
        let (fw, fh) = self.fine_dims();
        if fx < 0 || fy < 0 || fx >= fw || fy >= fh {
            return;
        }
        let m = &mut self.shapes[(fy * fw + fx) as usize];
        if level >= m.level {
            *m = Mark { level, color, ch: 0 };
            self.used = true;
        }
    }

    fn put_text(&mut self, col: i64, row: i64, ch: u8, color: Option<Rgb>) {
        if col < 0 || row < 0 || col >= self.size.cols as i64 || row >= self.size.rows as i64 {
            return;
        }
        self.text[(row as u32 * self.size.cols + col as u32) as usize] = Mark { level: 1.0, color, ch };
        self.used = true;
    }

    /// Draws the shape commands. Force, ripple and burst commands are left to the caller.
    pub fn apply(&mut self, cmd: &Cmd) {
        let (sx, sy) = (self.sub.0 as f32, self.sub.1 as f32);
        match cmd {
            Cmd::Circle { x, y, r, level, color, fill } => {
                // In sub-pixels: a cell is about twice as tall as wide, so one sub-pixel is
                // `2 * sx / sy` times as tall as wide.
                let aspect = 2.0 * sx / sy;
                let (cx, cy, r) = (x * sx, y * sy, r.max(0.0) * sx);
                let ry = r / aspect;
                let ring = 0.6 * sx;
                for fy in (cy - ry - 1.0).floor() as i64..=(cy + ry + 1.0).ceil() as i64 {
                    for fx in (cx - r - 1.0).floor() as i64..=(cx + r + 1.0).ceil() as i64 {
                        let (dx, dy) = (fx as f32 + 0.5 - cx, (fy as f32 + 0.5 - cy) * aspect);
                        let d = (dx * dx + dy * dy).sqrt();
                        let inside = if *fill { d <= r } else { (d - r).abs() <= ring };
                        if inside {
                            self.put(fx, fy, *level, *color);
                        }
                    }
                }
            }
            Cmd::Line { x0, y0, x1, y1, level, color } => {
                let (ax, ay, bx, by) = (x0 * sx, y0 * sy, x1 * sx, y1 * sy);
                let steps = ((bx - ax).abs().max((by - ay).abs()) * 2.0).ceil().clamp(1.0, 16384.0) as u32;
                for s in 0..=steps {
                    let k = s as f32 / steps as f32;
                    self.put((ax + (bx - ax) * k).floor() as i64, (ay + (by - ay) * k).floor() as i64, *level, *color);
                }
            }
            Cmd::Rect { x, y, w, h, level, color, fill } => {
                let (c0, r0) = ((x * sx).floor() as i64, (y * sy).floor() as i64);
                let (c1, r1) = (((x + w) * sx).ceil() as i64 - 1, ((y + h) * sy).ceil() as i64 - 1);
                let (bw, bh) = (self.sub.0 as i64, self.sub.1 as i64);
                for fy in r0..=r1 {
                    for fx in c0..=c1 {
                        let edge = fy < r0 + bh || fy > r1 - bh || fx < c0 + bw || fx > c1 - bw;
                        if *fill || edge {
                            self.put(fx, fy, *level, *color);
                        }
                    }
                }
            }
            Cmd::Columns { x, tops, bottoms, level, color } => {
                let (_, fh) = self.fine_dims();
                let x0 = x.floor() as i64;
                for (i, (top, bottom)) in tops.iter().zip(bottoms).enumerate() {
                    if !top.is_finite() || !bottom.is_finite() {
                        continue;
                    }
                    // Whole rows, as in cells: row `bottom` is included. Fractions of a row
                    // in `top` start the band part way down the cell.
                    let r0 = (top * sy).floor().max(0.0) as i64;
                    let r1 = (((bottom.floor() + 1.0) * sy) as i64 - 1).min(fh - 1);
                    if top.floor() > bottom.floor() || r0 > r1 {
                        continue;
                    }
                    let c = (x0 + i as i64) * self.sub.0 as i64;
                    for fy in r0..=r1 {
                        for k in 0..self.sub.0 as i64 {
                            self.put(c + k, fy, *level, *color);
                        }
                    }
                }
            }
            Cmd::Text { x, y, text, color } => {
                let (mut col, row) = (x.floor() as i64, y.floor() as i64);
                for b in text.bytes().filter(|b| (0x20..0x7f).contains(b)) {
                    if b != b' ' {
                        self.put_text(col, row, b, *color);
                    }
                    col += 1;
                }
            }
            Cmd::Shade { cols, rows, levels, color } => {
                let (sc, sr) = (*cols as usize, *rows as usize);
                if sc == 0 || sr == 0 || levels.len() != sc * sr {
                    return;
                }
                let (fw, fh) = self.fine_dims();
                for fy in 0..fh {
                    for fx in 0..fw {
                        // Bilinear: the coarse grid is stretched, not blocky.
                        let u = (fx as f32 + 0.5) / fw as f32 * sc as f32 - 0.5;
                        let v = (fy as f32 + 0.5) / fh as f32 * sr as f32 - 0.5;
                        let (u0, v0) = (u.floor().clamp(0.0, (sc - 1) as f32), v.floor().clamp(0.0, (sr - 1) as f32));
                        let (u1, v1) = ((u0 + 1.0).min((sc - 1) as f32), (v0 + 1.0).min((sr - 1) as f32));
                        let (fu, fv) = ((u - u0).clamp(0.0, 1.0), (v - v0).clamp(0.0, 1.0));
                        let at = |uu: f32, vv: f32| levels[vv as usize * sc + uu as usize] as f32 / 255.0;
                        let top = at(u0, v0) * (1.0 - fu) + at(u1, v0) * fu;
                        let bottom = at(u0, v1) * (1.0 - fu) + at(u1, v1) * fu;
                        let level = top * (1.0 - fv) + bottom * fv;
                        if level > 0.0 {
                            self.put(fx, fy, level, *color);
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
