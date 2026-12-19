//! ASCII wallpaper core: image frames to colored glyph grids, procedural effects,
//! particles, pointer physics and script draw commands. No UI and no OS calls, so all of
//! it runs in plain unit tests.

pub mod backdrop;
pub mod convert;
pub mod draw;
pub mod effects;
pub mod field;
pub mod frame;
pub mod grid;
pub mod pacing;
pub mod particles;
pub mod raster;
pub mod render;
pub mod scene;
pub mod style;

pub use convert::{Ramp, convert, stretch};
pub use draw::{Cmd, MAX_CMDS, Overlay};
pub use effects::{Effect, EffectKind};
pub use field::{Field, Pointer};
pub use frame::{FrameError, RgbaFrame};
pub use grid::{Cell, Grid, GridSize, Rgb};
pub use pacing::Pacer;
pub use particles::{ParticleKind, ParticleSpec, Particles};
pub use raster::{Atlas, Canvas, FontError, draw_into};
pub use render::{Dither, Mode, Render};
pub use scene::{Glyph, Scene, Source};
pub use style::{Ink, Look, MAX_BACKDROP, Tint};
