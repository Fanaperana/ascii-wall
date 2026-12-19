//! `--render`: draws a source or mod to a PNG with no window, so output can be checked in
//! a test or a script.

use crate::settings::Settings;
use crate::show::{PointerInput, Show};
use anyhow::{Context, Result};
use ascii_core::{Atlas, Canvas, Pointer};
use std::path::Path;
use std::time::{Duration, Instant};

pub fn render(s: &Settings, atlas: &Atlas, out: &Path) -> Result<()> {
    let (w, h) = s.size;
    let size = atlas.grid_for(w, h);
    let mut show = Show::open(&s.input, size, atlas.aspect(), &s.ink, s.particles.as_ref())?;
    if show.has_video() {
        // Wait for the frames that `seconds` needs, with a decode timeout.
        let deadline = Instant::now() + Duration::from_secs(60);
        let need = (s.seconds * 30.0).ceil() as usize + 1;
        let mut have = 0;
        while have < need && Instant::now() < deadline {
            let got = show.pull_video(64);
            if got == 0 {
                std::thread::sleep(Duration::from_millis(20));
            }
            have += got;
        }
        eprintln!("render: {} video frames ready", show.scene.frame_count());
    }
    let dt = 1.0 / 30.0;
    let steps = (s.seconds / dt).round() as u32;
    let (cw, ch) = atlas.cell();
    let t0 = Instant::now();
    for i in 0..=steps {
        let mut input = PointerInput::default();
        if let Some((x, y)) = s.click {
            let p = Pointer { col: x as f32 / cw as f32, row: y as f32 / ch as f32 };
            input.moved = Some(Some(p));
            if i == steps / 2 {
                input.clicks.push(p);
            }
        }
        show.tick(dt, input);
    }
    let sim = t0.elapsed();
    let mut canvas = Canvas::new(w, h);
    let t1 = Instant::now();
    canvas.draw(atlas, size, show.scene.glyphs());
    eprintln!(
        "render: {}x{} grid, {} steps in {:.1} ms ({:.2} ms/step), raster {:.2} ms",
        size.cols,
        size.rows,
        steps + 1,
        sim.as_secs_f64() * 1e3,
        sim.as_secs_f64() * 1e3 / (steps + 1) as f64,
        t1.elapsed().as_secs_f64() * 1e3
    );
    // The wallpaper window has a black fill under the frame; match it in the file.
    for px in canvas.rgba.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    image::save_buffer(out, &canvas.rgba, w, h, image::ExtendedColorType::Rgba8)
        .with_context(|| format!("cannot write {}", out.display()))
}
