use super::*;
use ascii_core::ParticleKind;

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir(tag: &str) -> Dir {
    let d = std::env::temp_dir().join(format!("ascii-script-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}
fn write(d: &Dir, name: &str, src: &str) -> PathBuf {
    let p = d.0.join(name);
    std::fs::write(&p, src).unwrap();
    p
}
fn frame() -> Frame {
    Frame { t: 1.0, dt: 0.033, cols: 80, rows: 30, mouse: Some((10.0, 5.0)) }
}

const LUA: &str = r##"
function setup(e) return { style = "gold", particles = { kind = "snow", count = 10 }, source = "none" } end
function frame(e)
  wall.circle(e.cols / 2, e.rows / 2, 5, { color = "#ff0000" })
  wall.text(0, 0, "fps")
  if e.mouse then wall.push(e.mouse.x, e.mouse.y, 4) end
  wall.shade(4, 2, function(u, v) return u end)
end
function click(e) wall.burst(e.x, e.y, 12) end
"##;

const JS: &str = r##"
const wall = require("./wall");
module.exports = {
  setup(e) { return { style: "gold", particles: { kind: "snow", count: 10 }, source: "none" }; },
  frame(e) {
    wall.circle(e.cols / 2, e.rows / 2, 5, { color: "#ff0000" });
    wall.text(0, 0, "fps");
    if (e.mouse) wall.push(e.mouse.x, e.mouse.y, 4);
    wall.shade(4, 2, (u, v) => u);
  },
  click(e) { wall.burst(e.x, e.y, 12); },
};
"##;

fn same_behavior(path: &Path) {
    let (mut m, config) = Mod::load(path, 80, 30).unwrap();
    assert_eq!(config.source, SourceRef::None);
    assert_eq!(config.ink, ascii_core::Ink::preset("gold").unwrap());
    let p = config.particles.unwrap();
    assert_eq!((p.kind, p.count), (ParticleKind::Snow, 10));
    let cmds = m.frame(frame());
    assert_eq!(cmds.len(), 4, "{cmds:?} / {:?}", m.error());
    assert!(matches!(cmds[0], Cmd::Circle { x, color: Some(ascii_core::Rgb(255, 0, 0)), .. } if x == 40.0));
    assert!(matches!(&cmds[1], Cmd::Text { text, .. } if text == "fps"));
    assert!(matches!(cmds[2], Cmd::Push { r, .. } if r == 4.0));
    assert!(matches!(&cmds[3], Cmd::Shade { levels, .. } if levels == &vec![0, 85, 170, 255, 0, 85, 170, 255]));
    assert!(matches!(m.pointer(PointerHook::Click, 3.0, 4.0, 0.0)[..], [Cmd::Burst { n: 12, .. }]));
    assert!(m.pointer(PointerHook::Move, 3.0, 4.0, 0.0).is_empty(), "missing hooks do nothing");
    assert!(m.error().is_none(), "{:?}", m.error());
}

#[test]
fn lua_and_js_mods_behave_the_same() {
    let d = dir("same");
    same_behavior(&write(&d, "a.lua", LUA));
    same_behavior(&write(&d, "a.js", JS));
}

#[test]
fn syntax_errors_fail_the_load_with_a_message() {
    let d = dir("syntax");
    for (name, src) in [("bad.lua", "function ("), ("bad.js", "module.exports = {")] {
        let Err(ModError::Script(msg)) = Mod::load(&write(&d, name, src), 10, 10) else { panic!("{name} loaded") };
        assert!(!msg.is_empty());
    }
}

#[test]
fn endless_loops_are_stopped_and_reported() {
    let d = dir("loop");
    let lua = write(&d, "spin.lua", "function frame(e) while true do end end");
    let (mut m, _) = Mod::load(&lua, 10, 10).unwrap();
    let t = Instant::now();
    assert!(m.frame(frame()).is_empty());
    assert!(t.elapsed() < Duration::from_secs(2));
    assert!(m.error().unwrap().contains("time limit"), "{:?}", m.error());

    let js = write(&d, "spin.js", "module.exports = { frame() { for (;;) {} } };");
    let (mut m, _) = Mod::load(&js, 10, 10).unwrap();
    let t = Instant::now();
    assert!(m.frame(frame()).is_empty());
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    assert!(m.error().is_some());
}

#[test]
fn sandbox_has_no_files_or_os() {
    let d = dir("sandbox");
    let lua = write(
        &d,
        "s.lua",
        "function setup() return { style = (io == nil and os == nil and load == nil) and 'snow' or 'gold' } end",
    );
    assert_eq!(Mod::load(&lua, 10, 10).unwrap().1.ink, ascii_core::Ink::preset("snow").unwrap());
    let js = write(
        &d,
        "s.js",
        "let ok = true; try { require('fs'); ok = false; } catch (e) {} module.exports = { setup() { return { style: ok ? 'snow' : 'gold' }; } };",
    );
    assert_eq!(Mod::load(&js, 10, 10).unwrap().1.ink, ascii_core::Ink::preset("snow").unwrap());
}

#[test]
fn hot_reload_takes_good_edits_and_keeps_the_old_mod_on_errors() {
    let d = dir("reload");
    let path = write(&d, "r.lua", "function frame() wall.text(0, 0, 'a') end");
    let (mut m, _) = Mod::load(&path, 10, 10).unwrap();
    let bump = |m: &mut Mod| {
        m.last_check -= Duration::from_secs(1);
        m.modified = None;
    };

    std::fs::write(&path, "function setup() return { style = 'sea' } end function frame() wall.text(0, 0, 'b') end")
        .unwrap();
    bump(&mut m);
    assert_eq!(m.reload_if_changed(10, 10).unwrap().ink, ascii_core::Ink::preset("sea").unwrap());
    assert!(matches!(&m.frame(frame())[0], Cmd::Text { text, .. } if text == "b"));

    std::fs::write(&path, "function (").unwrap();
    bump(&mut m);
    assert!(m.reload_if_changed(10, 10).is_none());
    assert!(m.error().is_some());
    assert!(matches!(&m.frame(frame())[0], Cmd::Text { text, .. } if text == "b"), "old mod still runs");
}

#[test]
fn every_bundled_mod_loads_and_runs_cleanly() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        let path = entry.path();
        if !Mod::is_mod(&path) {
            continue;
        }
        let (mut m, _) = Mod::load(&path, 160, 50).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        m.frame(frame());
        m.pointer(PointerHook::Move, 20.0, 10.0, 1.0);
        m.pointer(PointerHook::Click, 20.0, 10.0, 1.0);
        m.frame(frame());
        assert!(m.error().is_none(), "{}: {:?}", path.display(), m.error());
        seen += 1;
    }
    assert_eq!(seen, 12);
}

#[test]
fn columns_work_from_both_languages() {
    let d = dir("columns");
    let lua =
        write(&d, "c.lua", "function frame(e) wall.columns(2, {1, 3}, {2, 3}, {level = 0.5, color = '#102030'}) end");
    let js = write(
        &d,
        "c.js",
        "const wall = require('./wall'); module.exports = { frame() { wall.columns(2, [1, 3], [2, 3], { level: 0.5, color: '#102030' }); } };",
    );
    for path in [lua, js] {
        let (mut m, _) = Mod::load(&path, 10, 10).unwrap();
        let cmds = m.frame(frame());
        assert!(
            matches!(&cmds[..], [Cmd::Columns { x, tops, bottoms, level, color: Some(ascii_core::Rgb(16, 32, 48)) }]
                if *x == 2.0 && tops == &vec![1.0, 3.0] && bottoms == &vec![2.0, 3.0] && *level == 0.5),
            "{}: {cmds:?} {:?}",
            path.display(),
            m.error()
        );
    }
}
