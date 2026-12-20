//! Command line, and the last shown source kept between runs.

use crate::sources::Input;
use anyhow::{Context, Result, bail};
use ascii_core::{
    Dither, EffectKind, Ink, Look, MAX_BACKDROP, Mode, ParticleKind, ParticleSpec, Ramp, Render, Tint, set,
};
use std::path::PathBuf;

pub struct Settings {
    pub input: Input,
    pub font_size: f32,
    pub fps: u32,
    /// Style for images, video and effects. A mod sets its own.
    pub ink: Ink,
    /// Overrides from the flags; win over styles, `look.toml` and mods.
    pub look: Look,
    /// Where the look comes from: the default `look.toml`, another file, or none.
    pub look_choice: LookChoice,
    /// The `look.toml` in use once resolved (see [`resolve_look`]).
    pub look_file: Option<PathBuf>,
    /// True when `--style`, `--natural` or `--classic` set the ink: then `look.toml` is skipped.
    pub ink_flags: bool,
    pub font_given: bool,
    pub particles: Option<ParticleSpec>,
    pub windowed: bool,
    /// Show the tray icon; the manager app starts the wallpaper with `--no-tray`.
    pub tray: bool,
    /// Headless: write this PNG (last frame) or GIF (animated demo) and exit, with no window.
    pub render: Option<PathBuf>,
    pub seconds: f32,
    /// Headless: click at this screen point halfway through.
    pub click: Option<(i32, i32)>,
    /// Headless: this many clicks per second at spread-out points (a click storm).
    pub clicks_per_sec: f32,
    pub size: (u32, u32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum LookChoice {
    Default,
    File(PathBuf),
    Off,
}

/// Reads the chosen `look.toml` into the ink (unless ink flags were given) and its font
/// size (unless `--font-size` was given). Kept out of `parse` so parsing stays pure.
pub fn resolve_look(s: &mut Settings) {
    let path = match &s.look_choice {
        LookChoice::Default => crate::lookfile::path(),
        LookChoice::File(p) => Some(p.clone()),
        LookChoice::Off => None,
    };
    let Some(path) = path.filter(|p| p.exists()) else { return };
    let entries = crate::lookfile::load(&path);
    if !s.font_given
        && let Some(f) = crate::lookfile::font_size(&entries)
    {
        s.font_size = f;
    }
    if s.ink_flags {
        return;
    }
    let mut ink = Ink::default();
    crate::lookfile::apply(&mut ink, &entries);
    s.ink = ink;
    s.look_file = Some(path);
}

pub const USAGE: &str = "\
usage: ascii-wall [SOURCE] [options]
  SOURCE            plasma | rain | flow | an image, GIF or video file | a .lua/.js mod
                    or a mod name from the mods folder (default: last used)
  --style NAME      classic | snow | gold | river | sea (default classic)
  --particles KIND  snow | sparkle | dust
  --font-size N     glyph size in points (default 14)
  --fps N           frames per second, 1-120 (default 30)
  --natural         draw the source colors as they are
  --classic         use the short ramp \" .:-=+*#%@\"
  --render-mode M   ascii | dotcross | blocks (2x2 per cell) | braille (2x4 per cell); overrides mods
  --set KEY=VALUE   any look.toml setting, e.g. --set noise=0.5 (repeatable; overrides mods)
  --look FILE|none  read the look from FILE, or ignore look.toml
  --backdrop K      smooth block behind each glyph, always dimmer than it: 0 off .. 1 full
  --dither D        none | bayer | diffuse (default bayer for blocks and braille)
  --windowed        do not attach to the desktop (debug); no control socket
  --no-tray         no tray icon (the manager app has its own)
  --render OUT.png  draw headless and exit; with --seconds S, --click X,Y, --size WxH;
                    --clicks N adds N clicks per second; prints step and raster times
  --render OUT.gif  record an animated demo: the pointer sweeps and clicks once";

/// The render override from the flags: none unless one of them was given. Sub-pixel
/// modes dither with Bayer unless told otherwise, because a plain threshold loses tone.
fn look(mode: Option<Mode>, dither: Option<Dither>) -> Option<Render> {
    if mode.is_none() && dither.is_none() {
        return None;
    }
    let mode = mode.unwrap_or_default();
    let fallback = if mode == Mode::Ascii { Dither::None } else { Dither::Bayer };
    Some(Render { mode, dither: dither.unwrap_or(fallback) })
}

fn saved_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ascii-wall").join("last-source.txt"))
}

pub fn save_last(input: &Input) {
    let Some(path) = saved_path() else { return };
    let text = match input {
        Input::Effect(k) => k.name().to_string(),
        Input::Image(p) | Input::Gif(p) | Input::Video(p) | Input::Mod(p) => p.to_string_lossy().into_owned(),
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

fn last() -> Option<Input> {
    let text = std::fs::read_to_string(saved_path()?).ok()?;
    Input::parse(text.trim()).ok()
}

fn pair(v: &str, sep: char) -> Result<(i32, i32)> {
    let (a, b) = v.split_once(sep).with_context(|| format!("expected A{sep}B, got {v}"))?;
    Ok((a.trim().parse()?, b.trim().parse()?))
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Settings> {
    let mut s = Settings {
        input: Input::Effect(EffectKind::Plasma),
        font_size: 14.0,
        fps: 30,
        ink: Ink::default(),
        look: Look::default(),
        look_choice: LookChoice::Default,
        look_file: None,
        ink_flags: false,
        font_given: false,
        particles: None,
        windowed: false,
        tray: true,
        render: None,
        seconds: 1.0,
        click: None,
        clicks_per_sec: 0.0,
        size: (1920, 1080),
    };
    let mut source = None;
    let (mut mode, mut dither) = (None, None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().with_context(|| format!("{a} needs a value"));
        match a.as_str() {
            "-h" | "--help" => bail!("{USAGE}"),
            "--font-size" => {
                s.font_size = val()?.parse::<f32>()?.clamp(4.0, 96.0);
                s.font_given = true;
            }
            "--set" => {
                let kv = val()?;
                let (k, v) = kv.split_once('=').with_context(|| format!("--set takes KEY=VALUE, got {kv}"))?;
                let (k, v) = (k.trim().to_string(), crate::lookfile::value(v.trim()));
                set(&mut Ink::default(), &k, &v).map_err(|e| anyhow::anyhow!("--set {kv}: {e}"))?;
                s.look.sets.push((k, v));
            }
            "--look" => {
                let v = val()?;
                s.look_choice =
                    if v.eq_ignore_ascii_case("none") { LookChoice::Off } else { LookChoice::File(v.into()) };
            }
            "--fps" => s.fps = val()?.parse::<u32>()?.clamp(1, 120),
            "--natural" => {
                s.ink.tint = Tint::Source;
                s.ink_flags = true;
            }
            "--classic" => {
                s.ink.ramp = Ramp::new(Ramp::CLASSIC);
                s.ink_flags = true;
            }
            "--style" => {
                let name = val()?;
                s.ink = Ink::preset(&name).with_context(|| format!("unknown style {name}"))?;
                s.ink_flags = true;
            }
            "--particles" => {
                let name = val()?;
                s.particles = Some(ParticleSpec::new(
                    ParticleKind::parse(&name).with_context(|| format!("unknown particles {name}"))?,
                ));
            }
            "--render-mode" => {
                let name = val()?;
                mode = Some(Mode::parse(&name).with_context(|| format!("unknown render mode {name}"))?);
            }
            "--backdrop" => {
                let k: f32 = val()?.parse().context("--backdrop takes a number from 0 to 1")?;
                s.look.backdrop = Some(k.clamp(0.0, MAX_BACKDROP));
            }
            "--dither" => {
                let name = val()?;
                dither = Some(Dither::parse(&name).with_context(|| format!("unknown dither {name}"))?);
            }
            "--windowed" => s.windowed = true,
            "--no-tray" => s.tray = false,
            "--render" => s.render = Some(PathBuf::from(val()?)),
            "--seconds" => s.seconds = val()?.parse::<f32>()?.max(0.0),
            "--click" => s.click = Some(pair(&val()?, ',')?),
            "--clicks" => s.clicks_per_sec = val()?.parse::<f32>()?.clamp(0.0, 1000.0),
            "--size" => {
                let (w, h) = pair(&val()?, 'x')?;
                s.size = (w.max(16) as u32, h.max(16) as u32);
            }
            flag if flag.starts_with("--") => bail!("unknown option {flag}\n{USAGE}"),
            _ => source = Some(a),
        }
    }
    s.look.render = look(mode, dither);
    s.input = match source {
        Some(src) => Input::parse(&src)?,
        None => last().unwrap_or(Input::Effect(EffectKind::Plasma)),
    };
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_effect_and_options() {
        let s = parse(args(&[
            "rain",
            "--fps",
            "500",
            "--classic",
            "--render",
            "x.png",
            "--click",
            "10,20",
            "--size",
            "800x600",
        ]))
        .unwrap();
        assert_eq!(s.input, Input::Effect(EffectKind::Rain));
        assert_eq!(s.fps, 120, "clamped");
        assert_eq!(s.click, Some((10, 20)));
        assert_eq!(s.size, (800, 600));
        assert_eq!(s.render, Some(PathBuf::from("x.png")));
        assert_eq!(s.ink.ramp, Ramp::new(Ramp::CLASSIC));
        let s = parse(args(&["flow", "--style", "gold", "--particles", "snow"])).unwrap();
        assert_eq!(s.ink.threshold, Ink::preset("gold").unwrap().threshold);
        assert_eq!(s.particles.map(|p| p.kind), Some(ParticleKind::Snow));
        assert!(parse(args(&["flow", "--style", "nope"])).is_err());
    }

    #[test]
    fn render_flags_build_an_override_that_survives_style() {
        let p = |args: &[&str]| parse(args.iter().map(|a| a.to_string()));
        let s = p(&["plasma", "--render-mode", "blocks", "--style", "gold"]).unwrap();
        assert_eq!(s.look.render, Some(Render { mode: Mode::Blocks, dither: Dither::Bayer }));
        let s = p(&["plasma", "--dither", "diffuse"]).unwrap();
        assert_eq!(s.look.render, Some(Render { mode: Mode::Ascii, dither: Dither::Diffuse }));
        assert_eq!(p(&["plasma"]).unwrap().look, Look::default());
        assert_eq!(p(&["plasma", "--backdrop", "0.3"]).unwrap().look.backdrop, Some(0.3));
        assert_eq!(p(&["plasma", "--backdrop", "5"]).unwrap().look.backdrop, Some(1.0));
        assert!(p(&["plasma", "--backdrop", "dim"]).is_err());
        let s = p(&["plasma", "--set", "noise=0.4", "--set", "mode=dotcross", "--look", "none"]).unwrap();
        assert_eq!(s.look.sets.len(), 2);
        assert_eq!(s.look_choice, LookChoice::Off);
        assert!(p(&["plasma", "--set", "noise=lots"]).is_err());
        assert!(p(&["plasma", "--set", "nosie=1"]).is_err());
        assert!(p(&["plasma", "--style", "gold"]).unwrap().ink_flags);
        assert!(p(&["plasma", "--render-mode", "pixels"]).is_err());
    }

    #[test]
    fn rejects_unknown_flags_and_missing_files() {
        assert!(parse(args(&["--nope"])).is_err());
        assert!(parse(args(&["no-such-file.png"])).is_err());
    }
}
