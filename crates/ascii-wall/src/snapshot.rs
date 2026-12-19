//! `--render`: draws a scene to a PNG with no window, so output can be checked in a test
//! or a script.

use crate::settings::Settings;
use crate::sources::{self, Input};
use anyhow::{Context, Result};
use ascii_core::{Atlas, Canvas, Pointer, Scene};
use std::path::Path;
use std::time::{Duration, Instant};

pub fn render(s: &Settings, atlas: &Atlas, out: &Path) -> Result<()> {
    let (w, h) = s.size;
    let size = atlas.grid_for(w, h);
    let mut scene = Scene::new(sources::load(&s.input)?, size, atlas.aspect(), s.ramp.clone(), s.colors);
    if let Input::Video(path) = &s.input {
        let (tx, rx) = std::sync::mpsc::channel();
        sources::video::start(path, (size.cols.max(size.rows) * 4).min(1920), tx)?;
        // Wait for the frames that `seconds` needs, with a decode timeout.
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut have = 0.0f32;
        while have <= s.seconds && Instant::now() < deadline {
            let Ok((f, d)) = rx.recv_timeout(Duration::from_secs(5)) else { break };
            scene.push_frame(&f, d);
            have += d;
        }
        eprintln!("render: {} video frames ready", scene.frame_count());
    }
    let dt = 1.0 / 30.0;
    let steps = (s.seconds / dt).round() as u32;
    let (cw, ch) = atlas.cell();
    let t0 = Instant::now();
    for i in 0..=steps {
        if let Some((x, y)) = s.click {
            let p = Pointer { col: x as f32 / cw as f32, row: y as f32 / ch as f32 };
            scene.field_mut().set_pointer(Some(p));
            if i == steps / 2 {
                scene.field_mut().click(p);
            }
        }
        scene.step(dt);
    }
    let sim = t0.elapsed();
    let mut canvas = Canvas::new(w, h);
    let t1 = Instant::now();
    canvas.draw(atlas, size, scene.glyphs());
    eprintln!(
        "render: {}x{} grid, {} steps in {:.1} ms, raster {:.2} ms",
        size.cols,
        size.rows,
        steps + 1,
        sim.as_secs_f64() * 1e3,
        t1.elapsed().as_secs_f64() * 1e3
    );
    // The wallpaper window has a black fill under the frame; match it in the file.
    for px in canvas.rgba.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    image::save_buffer(out, &canvas.rgba, w, h, image::ExtendedColorType::Rgba8)
        .with_context(|| format!("cannot write {}", out.display()))
}
