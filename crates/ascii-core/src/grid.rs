//! A grid of colored glyphs: what the renderer draws.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Rec. 709 luma in 0..=1.
    pub fn luma(self) -> f32 {
        (0.2126 * self.0 as f32 + 0.7152 * self.1 as f32 + 0.0722 * self.2 as f32) / 255.0
    }

    pub fn scale(self, k: f32) -> Rgb {
        let f = |c: u8| (c as f32 * k).clamp(0.0, 255.0) as u8;
        Rgb(f(self.0), f(self.1), f(self.2))
    }

    pub fn lerp(self, to: Rgb, t: f32) -> Rgb {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
        Rgb(f(self.0, to.0), f(self.1, to.1), f(self.2, to.2))
    }

    pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
        let h = h.rem_euclid(1.0) * 6.0;
        let c = v * s;
        let x = c * (1.0 - (h % 2.0 - 1.0).abs());
        let (r, g, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = v - c;
        let f = |u: f32| ((u + m) * 255.0).clamp(0.0, 255.0) as u8;
        Rgb(f(r), f(g), f(b))
    }
}

/// One cell: a brightness level in 0..=1 (picks the glyph) and its color.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub level: f32,
    pub color: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSize {
    pub cols: u32,
    pub rows: u32,
}

impl GridSize {
    pub fn len(self) -> usize {
        self.cols as usize * self.rows as usize
    }
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    size: GridSize,
    cells: Vec<Cell>,
}

impl Grid {
    pub fn new(size: GridSize) -> Self {
        Self { size, cells: vec![Cell::default(); size.len()] }
    }

    pub fn size(&self) -> GridSize {
        self.size
    }
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
    pub fn cells_mut(&mut self) -> &mut [Cell] {
        &mut self.cells
    }

    pub fn get(&self, col: u32, row: u32) -> Option<&Cell> {
        if col >= self.size.cols || row >= self.size.rows {
            return None;
        }
        self.cells.get((row * self.size.cols + col) as usize)
    }

    pub fn set(&mut self, col: u32, row: u32, cell: Cell) {
        if col < self.size.cols && row < self.size.rows {
            self.cells[(row * self.size.cols + col) as usize] = cell;
        }
    }
}
