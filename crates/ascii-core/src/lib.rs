//! ASCII wallpaper core: image frames to colored glyph grids, procedural effects and
//! pointer physics. No UI and no OS calls, so all of it runs in plain unit tests.

pub mod convert;
pub mod effects;
pub mod field;
pub mod frame;
pub mod grid;
pub mod raster;
pub mod scene;

pub use convert::{Ramp, convert, stretch};
pub use effects::{Effect, EffectKind};
pub use field::{Field, Pointer};
pub use frame::{FrameError, RgbaFrame};
pub use grid::{Cell, Grid, GridSize, Rgb};
pub use raster::{Atlas, Canvas, FontError, draw_into};
pub use scene::{ColorMode, Glyph, Scene, Source};
