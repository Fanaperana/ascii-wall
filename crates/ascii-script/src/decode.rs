//! Script values to typed commands and config. Bad input is skipped with a reason, never
//! a panic: a mod is untrusted code.

use crate::value::Value;
use ascii_core::{Cmd, Dither, EffectKind, Ink, MAX_CMDS, Mode, ParticleKind, ParticleSpec, Ramp, Rgb, Tint};
use ascii_core::{Setting, set};
use std::path::{Path, PathBuf};

/// What a mod's `setup` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct ModConfig {
    pub source: SourceRef,
    pub ink: Ink,
    pub particles: Option<ParticleSpec>,
    pub reactions: bool,
    pub fps: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SourceRef {
    None,
    Effect(EffectKind),
    /// An image, GIF or video, resolved against the mod's folder.
    File(PathBuf),
}

impl Default for ModConfig {
    fn default() -> Self {
        Self { source: SourceRef::None, ink: Ink::default(), particles: None, reactions: true, fps: None }
    }
}

pub fn color(v: &Value) -> Option<Rgb> {
    match v {
        Value::Str(s) => {
            let hex = s.strip_prefix('#')?;
            if hex.len() != 6 {
                return None;
            }
            let n = u32::from_str_radix(hex, 16).ok()?;
            Some(Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
        }
        Value::List(l) if l.len() >= 3 => {
            let c = |i: usize| l[i].num().map(|n| n.clamp(0.0, 255.0) as u8);
            Some(Rgb(c(0)?, c(1)?, c(2)?))
        }
        _ => None,
    }
}

/// Style keys decoded above with their own rules (mode picks a default dither, and so on).
const HANDLED: [&str; 7] = ["ramp", "threshold", "gamma", "shimmer", "mode", "backdrop", "dither"];

fn ink(v: &Value) -> Result<Ink, String> {
    if let Some(name) = v.str() {
        return Ink::preset(name).ok_or_else(|| format!("unknown style '{name}'"));
    }
    if v.is_nil() {
        return Ok(Ink::default());
    }
    let mut ink = match v.get("preset").str() {
        Some(name) => Ink::preset(name).ok_or_else(|| format!("unknown style preset '{name}'"))?,
        None => Ink::default(),
    };
    if let Some(r) = v.get("ramp").str() {
        ink.ramp = Ramp::new(r);
    }
    if let Some(t) = v.get("threshold").f32() {
        ink.threshold = t.clamp(0.0, 0.95);
    }
    if let Some(g) = v.get("gamma").f32() {
        ink.gamma = g.clamp(0.1, 5.0);
    }
    if let Some(s) = v.get("shimmer").f32() {
        ink.shimmer = s.clamp(0.0, 1.0);
    }
    if let Some(m) = v.get("mode").str() {
        ink.render.mode =
            Mode::parse(m).ok_or_else(|| format!("unknown mode '{m}': use ascii, dotcross, blocks or braille"))?;
        if !ink.render.mode.is_char() {
            ink.render.dither = Dither::Bayer;
        }
    }
    if let Some(b) = v.get("backdrop").f32() {
        ink.backdrop = b.clamp(0.0, ascii_core::MAX_BACKDROP);
    }
    if let Some(d) = v.get("dither").str() {
        ink.render.dither =
            Dither::parse(d).ok_or_else(|| format!("unknown dither '{d}': use none, bayer or diffuse"))?;
    }
    match v.get("tint") {
        Value::Nil => {}
        Value::Str(s) if s == "source" => ink.tint = Tint::Source,
        Value::Str(s) if s == "vivid" => ink.tint = Tint::Vivid,
        t @ Value::Map(_) if !t.get("muted").is_nil() => {
            ink.tint = Tint::Muted { saturation: t.get("muted").f32().unwrap_or(0.5).clamp(0.0, 1.0) }
        }
        Value::List(l) if l.len() == 2 => {
            let (dark, light) = (color(&l[0]), color(&l[1]));
            ink.tint = Tint::Duo { dark: dark.ok_or("bad tint color")?, light: light.ok_or("bad tint color")? };
        }
        other => return Err(format!("bad tint {other:?}: use \"source\", \"vivid\", {{muted=0.5}} or two colors")),
    }
    // Every other look key goes through the shared setter, so mods, look.toml and --set
    // accept the same names and ranges.
    for key in ascii_core::KEYS.iter().filter(|k| !HANDLED.contains(k)) {
        let setting = match v.get(key) {
            Value::Nil => continue,
            Value::Num(n) => Setting::Num(*n as f32),
            Value::Str(s) => Setting::Text(s.clone()),
            Value::Bool(b) => Setting::Bool(*b),
            other => return Err(format!("bad {key} {other:?}")),
        };
        set(&mut ink, key, &setting)?;
    }
    Ok(ink)
}

fn particles(v: &Value) -> Result<Option<ParticleSpec>, String> {
    let kind_of = |s: &str| ParticleKind::parse(s).ok_or_else(|| format!("unknown particles '{s}'"));
    match v {
        Value::Nil | Value::Bool(false) => Ok(None),
        Value::Str(s) => Ok(Some(ParticleSpec::new(kind_of(s)?))),
        Value::Map(_) => {
            let kind = kind_of(v.get("kind").str().unwrap_or("snow"))?;
            let mut spec = ParticleSpec::new(kind);
            if let Some(n) = v.get("count").num() {
                spec.count = n.clamp(0.0, 5000.0) as usize;
            }
            if let Some(c) = color(v.get("color")) {
                spec.color = c;
            }
            if let Some(g) = v.get("glyphs").str() {
                let g: String = g.chars().filter(|c| c.is_ascii_graphic()).collect();
                if !g.is_empty() {
                    spec.glyphs = g;
                }
            }
            if let Some(s) = v.get("speed").f32() {
                spec.speed = s.clamp(0.0, 10.0);
            }
            Ok(Some(spec))
        }
        other => Err(format!("bad particles {other:?}")),
    }
}

/// Parses `setup`'s return value. `dir` resolves a relative `source` path.
pub fn config(v: &Value, dir: &Path) -> Result<ModConfig, String> {
    if v.is_nil() {
        return Ok(ModConfig::default());
    }
    let source = match v.get("source").str() {
        None | Some("none") | Some("") => SourceRef::None,
        Some(s) => match EffectKind::parse(s) {
            Some(k) => SourceRef::Effect(k),
            None => SourceRef::File(dir.join(s)),
        },
    };
    Ok(ModConfig {
        source,
        ink: ink(v.get("style"))?,
        particles: particles(v.get("particles"))?,
        reactions: !matches!(v.get("reactions"), Value::Bool(false)),
        fps: v.get("fps").num().map(|n| n.clamp(1.0, 120.0) as u32),
    })
}

/// Decodes the command list a hook produced. Returns the commands and the first problem.
pub fn commands(v: &Value) -> (Vec<Cmd>, Option<String>) {
    let Value::List(items) = v else { return (Vec::new(), None) };
    let mut out = Vec::with_capacity(items.len().min(MAX_CMDS));
    let mut problem = None;
    for item in items.iter().take(MAX_CMDS) {
        match command(item) {
            Ok(c) => out.push(c),
            Err(e) => {
                problem.get_or_insert(e);
            }
        }
    }
    if items.len() > MAX_CMDS {
        problem.get_or_insert(format!("more than {MAX_CMDS} draw calls in one frame"));
    }
    (out, problem)
}

fn command(v: &Value) -> Result<Cmd, String> {
    let Value::List(a) = v else { return Err("draw call is not a list".into()) };
    let op = a.first().and_then(Value::str).ok_or("draw call has no name")?;
    let n = |i: usize| a.get(i).and_then(Value::f32).ok_or_else(|| format!("{op}: argument {i} must be a number"));
    let opt_n = |i: usize, d: f32| a.get(i).and_then(Value::f32).unwrap_or(d);
    let col = |i: usize| a.get(i).and_then(color);
    let flag = |i: usize| !matches!(a.get(i), Some(Value::Bool(false)));
    Ok(match op {
        "circle" => Cmd::Circle { x: n(1)?, y: n(2)?, r: n(3)?, level: opt_n(4, 1.0), color: col(5), fill: flag(6) },
        "line" => Cmd::Line { x0: n(1)?, y0: n(2)?, x1: n(3)?, y1: n(4)?, level: opt_n(5, 1.0), color: col(6) },
        "rect" => {
            Cmd::Rect { x: n(1)?, y: n(2)?, w: n(3)?, h: n(4)?, level: opt_n(5, 1.0), color: col(6), fill: flag(7) }
        }
        "text" => {
            let text = a.get(3).and_then(Value::str).ok_or("text: argument 3 must be a string")?;
            Cmd::Text { x: n(1)?, y: n(2)?, text: text.chars().take(4096).collect(), color: col(4) }
        }
        "shade" => {
            let (cols, rows) = (n(1)?.clamp(1.0, 512.0) as u32, n(2)?.clamp(1.0, 512.0) as u32);
            let levels = match a.get(3) {
                Some(Value::Bytes(b)) => b.clone(),
                Some(Value::Str(s)) => s.as_bytes().to_vec(),
                _ => return Err("shade: argument 3 must be bytes".into()),
            };
            if levels.len() != (cols * rows) as usize {
                return Err("shade: size does not match cols * rows".into());
            }
            Cmd::Shade { cols, rows, levels, color: col(4) }
        }
        "columns" => {
            let list = |i: usize| match a.get(i) {
                Some(Value::List(l)) if l.len() <= 4096 => {
                    l.iter().map(|v| v.f32().ok_or_else(|| format!("{op}: list {i} must hold numbers"))).collect()
                }
                _ => Err(format!("{op}: argument {i} must be a list of at most 4096 numbers")),
            };
            let (tops, bottoms): (Vec<f32>, Vec<f32>) = (list(2)?, list(3)?);
            if tops.len() != bottoms.len() {
                return Err(format!("{op}: tops and bottoms must have the same length"));
            }
            Cmd::Columns { x: n(1)?, tops, bottoms, level: opt_n(4, 1.0), color: col(5) }
        }
        "push" => Cmd::Push { x: n(1)?, y: n(2)?, r: n(3)?, strength: opt_n(4, 1.0) },
        "ripple" => Cmd::Ripple { x: n(1)?, y: n(2)? },
        "burst" => Cmd::Burst { x: n(1)?, y: n(2)?, n: opt_n(3, 24.0).clamp(0.0, 500.0) as u32 },
        other => return Err(format!("unknown draw call '{other}'")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> Value {
        Value::Str(x.into())
    }
    fn n(x: f64) -> Value {
        Value::Num(x)
    }

    #[test]
    fn colors_parse_from_hex_and_lists() {
        assert_eq!(color(&s("#ff8000")), Some(Rgb(255, 128, 0)));
        assert_eq!(color(&Value::List(vec![n(1.0), n(2.0), n(300.0)])), Some(Rgb(1, 2, 255)));
        assert_eq!(color(&s("red")), None);
    }

    #[test]
    fn config_reads_style_particles_and_relative_source() {
        let v = Value::map([
            ("source", s("tree.jpg")),
            (
                "style",
                Value::map([
                    ("preset", s("gold")),
                    ("threshold", n(0.3)),
                    ("tint", Value::List(vec![s("#000000"), s("#ffffff")])),
                ]),
            ),
            ("particles", Value::map([("kind", s("sparkle")), ("count", n(99999.0))])),
            ("reactions", Value::Bool(false)),
        ]);
        let c = config(&v, Path::new("C:/mods")).unwrap();
        assert_eq!(c.source, SourceRef::File(PathBuf::from("C:/mods").join("tree.jpg")));
        assert_eq!(c.ink.threshold, 0.3);
        assert_eq!(c.ink.tint, Tint::Duo { dark: Rgb(0, 0, 0), light: Rgb(255, 255, 255) });
        assert_eq!(c.particles.unwrap().count, 5000, "capped");
        assert!(!c.reactions);
        assert!(config(&Value::map([("style", s("nope"))]), Path::new(".")).is_err());
    }

    #[test]
    fn style_mode_defaults_to_bayer_and_dither_overrides_it() {
        let style =
            |pairs: Vec<(&'static str, Value)>| config(&Value::map([("style", Value::map(pairs))]), Path::new("."));
        let c = style(vec![("mode", s("braille"))]).unwrap();
        assert_eq!((c.ink.render.mode, c.ink.render.dither), (Mode::Braille, Dither::Bayer));
        assert_eq!(style(vec![("backdrop", n(0.4))]).unwrap().ink.backdrop, 0.4);
        assert_eq!(style(vec![("backdrop", n(9.0))]).unwrap().ink.backdrop, 1.0, "clamped");
        let c = style(vec![("mode", s("blocks")), ("dither", s("diffuse"))]).unwrap();
        assert_eq!((c.ink.render.mode, c.ink.render.dither), (Mode::Blocks, Dither::Diffuse));
        assert!(style(vec![("mode", s("pixels"))]).is_err());
        let c = style(vec![("noise", n(0.5)), ("noise_direction", s("down")), ("color", s("amber"))]).unwrap();
        assert_eq!(c.ink.noise.strength, 0.5);
        assert!(style(vec![("noise_direction", s("sideways"))]).is_err());
        assert!(style(vec![("dither", s("noise"))]).is_err());
    }

    #[test]
    fn commands_decode_and_bad_ones_are_reported_not_fatal() {
        let v = Value::List(vec![
            Value::List(vec![s("circle"), n(1.0), n(2.0), n(3.0)]),
            Value::List(vec![s("explode")]),
            Value::List(vec![s("shade"), n(2.0), n(1.0), Value::Bytes(vec![0, 255]), s("#ffffff")]),
            Value::List(vec![s("text"), n(0.0), n(0.0), n(5.0)]),
        ]);
        let (cmds, problem) = commands(&v);
        assert_eq!(cmds.len(), 2);
        assert!(matches!(cmds[0], Cmd::Circle { level, fill: true, .. } if level == 1.0));
        assert!(problem.unwrap().contains("explode"));
    }
}
