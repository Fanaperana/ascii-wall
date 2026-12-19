//! `--render`: draws a source or mod with no window, so output can be checked in a test or
//! a script. A `.png` path gets the last frame. A `.gif` path gets an animated demo: the
//! pointer sweeps across the screen and clicks once halfway, to show the reactions.

use crate::settings::Settings;
use crate::show::{PointerInput, Show};
use anyhow::{Context, Result};
use ascii_core::{Atlas, Canvas, Pointer};
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use std::path::Path;
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 30.0;
/// A GIF frame every second step: 15 frames per second.
const GIF_EVERY: u32 = 2;

fn opaque(canvas: &Canvas) -> Vec<u8> {
    // The wallpaper window has a black fill under the frame; match it in the file.
    let mut rgba = canvas.rgba.clone();
    for px in rgba.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    rgba
}

pub fn render(s: &Settings, atlas: &Atlas, out: &Path) -> Result<()> {
    let (w, h) = s.size;
    let size = atlas.grid_for(w, h);
    let mut show = Show::open(&s.input, size, atlas.aspect(), &s.ink, s.particles.as_ref(), s.look.clone())?;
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
    let gif = out.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif"));
    let steps = (s.seconds / DT).round() as u32;
    let (cw, ch) = atlas.cell();
    let mut canvas = Canvas::new(w, h);
    let mut frames = Vec::new();
    let t0 = Instant::now();
    for i in 0..=steps {
        let mut input = PointerInput::default();
        if let Some((x, y)) = s.click {
            let x = if gif {
                // One slow left-to-right-and-back sweep across the middle of the screen.
                let k = i as f32 / steps.max(1) as f32;
                w as f32 * (0.5 - 0.3 * (k * std::f32::consts::TAU).cos())
            } else {
                x as f32
            };
            let p = Pointer { col: x / cw as f32, row: y as f32 / ch as f32 };
            input.moved = Some(Some(p));
            if i == steps / 2 {
                input.clicks.push(p);
            }
        }
        show.tick(DT, input);
        if gif && i % GIF_EVERY == 0 {
            canvas.draw(atlas, size, show.scene.glyphs());
            let img = RgbaImage::from_raw(w, h, opaque(&canvas)).context("frame size")?;
            frames.push(Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(1000 * GIF_EVERY, 30)));
        }
    }
    let sim = t0.elapsed();
    if gif {
        let file = std::fs::File::create(out).with_context(|| format!("cannot write {}", out.display()))?;
        let mut enc = GifEncoder::new_with_speed(std::io::BufWriter::new(file), 20);
        enc.set_repeat(Repeat::Infinite)?;
        let n = frames.len();
        enc.encode_frames(frames)?;
        eprintln!("render: {n} GIF frames in {:.1} s", t0.elapsed().as_secs_f64());
        return Ok(());
    }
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
    image::save_buffer(out, &opaque(&canvas), w, h, image::ExtendedColorType::Rgba8)
        .with_context(|| format!("cannot write {}", out.display()))
}
