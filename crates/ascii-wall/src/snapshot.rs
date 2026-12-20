//! `--render`: draws a source or mod with no window, so output can be checked in a test or
//! a script. A `.png` path gets the last frame. A `.gif` path gets an animated demo: the
//! pointer sweeps across the screen and clicks once halfway, to show the reactions.

use crate::settings::Settings;
use crate::show::{PointerInput, Show};
use anyhow::{Context, Result};
use ascii_core::{Atlas, Canvas, Pointer, Raster, Redraw, draw_into};
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use std::path::Path;
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 30.0;
/// A GIF frame every second step: 15 frames per second.
const GIF_EVERY: u32 = 2;

fn opaque(rgba: &[u8]) -> Vec<u8> {
    // The wallpaper window has a black fill under the frame; match it in the file.
    let mut rgba = rgba.to_vec();
    for px in rgba.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    rgba
}

#[derive(Default)]
struct Times {
    step: Vec<Duration>,
    raster: Vec<Duration>,
    /// A full `draw_into` of the same glyphs, for comparison.
    full: Vec<Duration>,
    /// Frames the raster drew cell by cell.
    partial: usize,
}

/// Mean, 95th percentile and worst, in ms: the worst frames are what the eye sees as stutter.
fn summary(times: &mut [Duration]) -> String {
    if times.is_empty() {
        return "-".into();
    }
    times.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let mean = times.iter().map(|&d| ms(d)).sum::<f64>() / times.len() as f64;
    let p95 = ms(times[(times.len() * 95 / 100).min(times.len() - 1)]);
    format!("mean {mean:.2} p95 {p95:.2} max {:.2} ms", ms(times[times.len() - 1]))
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
    let mut raster = Raster::new(w, h);
    // Two buffers in turn, like Rune's double buffer in the live engine.
    let mut bufs = [Vec::new(), Vec::new()];
    let mut full = Vec::new();
    let mut frames = Vec::new();
    let mut times = Times::default();
    let mut owed = 0.0f32;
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
        owed += s.clicks_per_sec * DT;
        while owed >= 1.0 {
            owed -= 1.0;
            // Spread-out points from a fixed sequence, so runs compare.
            let k = input.clicks.len() as u32 + i * 7919;
            let at = |salt: u32| ascii_core::hash(k.wrapping_mul(0x9e37_79b9) ^ salt);
            input.clicks.push(Pointer { col: at(1) * size.cols as f32, row: at(2) * size.rows as f32 });
        }
        let step = Instant::now();
        show.tick(DT, input);
        times.step.push(step.elapsed());
        if !gif {
            let t = Instant::now();
            let buf = &mut bufs[i as usize % 2];
            let redraw = raster.draw(buf, atlas, size, show.scene.glyphs());
            times.raster.push(t.elapsed());
            times.partial += usize::from(redraw != Redraw::Full);
            let t = Instant::now();
            draw_into(&mut full, w, h, atlas, size, show.scene.glyphs());
            times.full.push(t.elapsed());
        }
        if gif && i % GIF_EVERY == 0 {
            canvas.draw(atlas, size, show.scene.glyphs());
            let img = RgbaImage::from_raw(w, h, opaque(&canvas.rgba)).context("frame size")?;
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
    let _ = sim;
    eprintln!(
        "render: {}x{} grid, {} frames: step {}, raster {} ({} cell by cell), full raster {}",
        size.cols,
        size.rows,
        steps + 1,
        summary(&mut times.step),
        summary(&mut times.raster),
        times.partial,
        summary(&mut times.full)
    );
    image::save_buffer(out, &opaque(&bufs[steps as usize % 2]), w, h, image::ExtendedColorType::Rgba8)
        .with_context(|| format!("cannot write {}", out.display()))
}
