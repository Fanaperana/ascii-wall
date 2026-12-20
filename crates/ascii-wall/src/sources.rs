//! Loads what the wallpaper shows: an effect name, an image, a GIF, a video file, or a
//! mod script (a `.lua`/`.js` file, or a mod name from the mods folder).

use anyhow::{Context, Result, bail};
use ascii_core::{EffectKind, RgbaFrame, Source};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Effect(EffectKind),
    Image(PathBuf),
    Gif(PathBuf),
    Video(PathBuf),
    Mod(PathBuf),
}

impl Input {
    pub fn parse(arg: &str) -> Result<Self> {
        if let Some(kind) = EffectKind::parse(arg) {
            return Ok(Self::Effect(kind));
        }
        let path = PathBuf::from(arg);
        if !path.is_file() {
            if let Some(found) = crate::mods::find(arg) {
                return Ok(Self::Mod(found));
            }
            bail!("{arg} is not an effect ({}), a mod in {}, or a file", effect_names(), crate::mods::dir_label());
        }
        if ascii_script::Mod::is_mod(&path) {
            return Ok(Self::Mod(path));
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
        Ok(match ext.as_str() {
            "gif" => Self::Gif(path),
            "mp4" | "m4v" | "mov" | "wmv" | "avi" | "mkv" | "webm" => Self::Video(path),
            _ => Self::Image(path),
        })
    }

    /// The text `parse` turns back into this input.
    pub fn arg(&self) -> String {
        match self {
            Self::Effect(k) => k.name().to_string(),
            Self::Image(p) | Self::Gif(p) | Self::Video(p) | Self::Mod(p) => p.display().to_string(),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Effect(k) => k.name().to_string(),
            Self::Image(p) | Self::Gif(p) | Self::Video(p) | Self::Mod(p) => {
                p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            }
        }
    }
}

pub fn effect_names() -> String {
    EffectKind::ALL.iter().map(|k| k.name()).collect::<Vec<_>>().join(", ")
}

/// Decodes everything except video, which streams in with [`video::start`].
pub fn load(input: &Input) -> Result<Source> {
    match input {
        Input::Effect(kind) => Ok(Source::Effect(*kind)),
        Input::Image(path) => Ok(Source::Still(image(path)?)),
        Input::Gif(path) => gif(path),
        Input::Video(_) => Ok(Source::Clip(Vec::new())),
        Input::Mod(p) => bail!("{} is a mod: open it with show::Show", p.display()),
    }
}

fn image(path: &Path) -> Result<RgbaFrame> {
    let img = image::open(path).with_context(|| format!("cannot read image {}", path.display()))?.to_rgba8();
    let (w, h) = img.dimensions();
    Ok(RgbaFrame::new(w, h, img.into_raw())?)
}

fn gif(path: &Path) -> Result<Source> {
    use image::AnimationDecoder;
    let file =
        std::io::BufReader::new(std::fs::File::open(path).with_context(|| format!("cannot open {}", path.display()))?);
    let frames = image::codecs::gif::GifDecoder::new(file)?.into_frames().collect_frames()?;
    let mut out = Vec::with_capacity(frames.len());
    for f in frames {
        let (num, den) = f.delay().numer_denom_ms();
        // Browsers show 0-10 ms GIF delays as 100 ms; match them.
        let ms = if den == 0 { 100.0 } else { num as f32 / den as f32 };
        let secs = if ms <= 10.0 { 0.1 } else { ms / 1000.0 };
        let buf = f.into_buffer();
        let (w, h) = buf.dimensions();
        out.push((RgbaFrame::new(w, h, buf.into_raw())?, secs));
    }
    if out.is_empty() {
        bail!("{} has no frames", path.display());
    }
    Ok(Source::Clip(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_frame_gif_loads_as_a_clip_with_its_delays() {
        use image::codecs::gif::GifEncoder;
        use image::{Delay, Frame, RgbaImage};
        let dir = std::env::temp_dir().join(format!("ascii-wall-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("two.gif");
        {
            let mut enc = GifEncoder::new(std::fs::File::create(&path).unwrap());
            for (px, ms) in [([255, 0, 0, 255], 200), ([0, 0, 255, 255], 0)] {
                let img = RgbaImage::from_pixel(8, 8, image::Rgba(px));
                enc.encode_frame(Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(ms, 1))).unwrap();
            }
        }
        let input = Input::parse(path.to_str().unwrap()).unwrap();
        assert!(matches!(input, Input::Gif(_)));
        let Source::Clip(frames) = load(&input).unwrap() else { panic!("expected a clip") };
        assert_eq!(frames.len(), 2);
        assert!((frames[0].1 - 0.2).abs() < 1e-3);
        assert!((frames[1].1 - 0.1).abs() < 1e-3, "a zero delay plays as 100 ms");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn effect_names_and_unknown_inputs() {
        assert_eq!(Input::parse("rain").unwrap(), Input::Effect(EffectKind::Rain));
        assert!(Input::parse("definitely-not-here.mp4").is_err());
    }
}

pub mod video {
    //! Decodes a video into small frames once, on Rune's thumbnail workers, then loops them.
    //! ASCII cells are large, so a frame only needs about 4 pixels per cell.

    use anyhow::{Result, anyhow};
    use ascii_core::RgbaFrame;
    use rune::{ThumbnailPrecision, Thumbnails};
    use std::path::Path;
    use std::sync::mpsc::Sender;

    /// Longest clip kept in memory, in seconds.
    pub const MAX_SECONDS: f64 = 30.0;

    pub struct Plan {
        pub times: Vec<f64>,
        pub step: f64,
    }

    /// Frame times for `duration` seconds at `fps`, capped to [`MAX_SECONDS`].
    pub fn plan(duration: f64, fps: f64) -> Plan {
        let fps = fps.clamp(1.0, 30.0);
        let step = 1.0 / fps;
        let length = duration.min(MAX_SECONDS).max(step);
        let n = (length / step).floor().max(1.0) as usize;
        Plan { times: (0..n).map(|i| i as f64 * step).collect(), step }
    }

    /// Sends `(frame, seconds)` in order as each one decodes. Runs on its own thread.
    pub fn start(path: &Path, max_size: u32, tx: Sender<(RgbaFrame, f32)>) -> Result<()> {
        let info =
            rune::probe_media(path.to_path_buf()).map_err(|e| anyhow!("cannot open video {}: {e}", path.display()))?;
        let duration = info.duration.ok_or_else(|| anyhow!("video {} has no duration", path.display()))?;
        let fps = info.frame_duration.map(|d| 1.0 / d).unwrap_or(24.0);
        let plan = plan(duration, fps);
        let path = path.to_path_buf();
        std::thread::Builder::new().name("video-decode".into()).spawn(move || {
            let started = std::time::Instant::now();
            let batch = Thumbnails::request(path)
                .times(plan.times.iter().copied())
                .max_size(max_size)
                .precision(ThumbnailPrecision::Exact)
                .start();
            let mut next = 0;
            while next < batch.len() {
                let Some(thumb) = batch.frame(next) else { break };
                if thumb.error().is_some() {
                    next += 1;
                    continue;
                }
                if !thumb.is_ready() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    continue;
                }
                let frame = thumb.pixels().with_rgba(|w, h, rgba| RgbaFrame::new(w, h, rgba.to_vec()));
                if let Some(Ok(frame)) = frame
                    && tx.send((frame, plan.step as f32)).is_err()
                {
                    return;
                }
                next += 1;
            }
            eprintln!("video: {} frames decoded in {:.1} s", batch.len(), started.elapsed().as_secs_f32());
        })?;
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn plan_caps_length_and_frame_rate() {
            let p = plan(120.0, 60.0);
            assert_eq!(p.times.len(), 900, "30 s at the 30 fps cap");
            assert!((p.step - 1.0 / 30.0).abs() < 1e-9);
            let short = plan(0.01, 24.0);
            assert_eq!(short.times, vec![0.0]);
        }
    }
}
