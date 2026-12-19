//! Lua 5.4 host: a sandbox with no file, OS or package access, a memory cap and a time
//! budget per hook call.

use crate::value::Value;
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, VmState};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const PRELUDE: &str = include_str!("prelude.lua");
const MEMORY: usize = 64 << 20;
const MAX_DEPTH: usize = 16;

pub struct LuaHost {
    lua: Lua,
    run: Function,
    deadline: Rc<Cell<Instant>>,
}

impl LuaHost {
    pub fn new(source: &str, name: &str) -> Result<Self, String> {
        let libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8;
        let lua = Lua::new_with(libs, LuaOptions::default()).map_err(|e| e.to_string())?;
        lua.set_memory_limit(MEMORY).map_err(|e| e.to_string())?;
        let globals = lua.globals();
        // Base-library loaders could read files or load bytecode.
        for name in ["dofile", "loadfile", "load", "collectgarbage"] {
            globals.set(name, mlua::Nil).map_err(|e| e.to_string())?;
        }
        let deadline = Rc::new(Cell::new(Instant::now() + Duration::from_secs(1)));
        let d = deadline.clone();
        lua.set_hook(HookTriggers::new().every_nth_instruction(10_000), move |_, _| {
            if Instant::now() > d.get() {
                return Err(mlua::Error::runtime("script took too long (time limit)"));
            }
            Ok(VmState::Continue)
        });
        lua.load(PRELUDE).set_name("=wall").exec().map_err(|e| e.to_string())?;
        lua.load(source).set_name(format!("={name}")).exec().map_err(|e| e.to_string())?;
        let run: Function = globals.get("__wall_run").map_err(|e| e.to_string())?;
        Ok(Self { lua, run, deadline })
    }

    pub fn call(&mut self, hook: &str, arg: &Value, budget: Duration) -> Result<(Value, Value), String> {
        self.deadline.set(Instant::now() + budget);
        let arg = to_lua(&self.lua, arg, 0).map_err(|e| e.to_string())?;
        let (ret, cmds): (mlua::Value, mlua::Value) = self.run.call((hook, arg)).map_err(|e| e.to_string())?;
        Ok((from_lua(&ret, 0), from_lua(&cmds, 0)))
    }
}

fn to_lua(lua: &Lua, v: &Value, depth: usize) -> mlua::Result<mlua::Value> {
    if depth > MAX_DEPTH {
        return Ok(mlua::Nil);
    }
    Ok(match v {
        Value::Nil => mlua::Nil,
        Value::Bool(b) => mlua::Value::Boolean(*b),
        Value::Num(n) => mlua::Value::Number(*n),
        Value::Str(s) => mlua::Value::String(lua.create_string(s)?),
        Value::Bytes(b) => mlua::Value::String(lua.create_string(b)?),
        Value::List(l) => {
            let t = lua.create_table()?;
            for (i, x) in l.iter().enumerate() {
                t.raw_set(i + 1, to_lua(lua, x, depth + 1)?)?;
            }
            mlua::Value::Table(t)
        }
        Value::Map(m) => {
            let t = lua.create_table()?;
            for (k, x) in m {
                t.raw_set(k.as_str(), to_lua(lua, x, depth + 1)?)?;
            }
            mlua::Value::Table(t)
        }
    })
}

fn from_lua(v: &mlua::Value, depth: usize) -> Value {
    if depth > MAX_DEPTH {
        return Value::Nil;
    }
    match v {
        mlua::Value::Boolean(b) => Value::Bool(*b),
        mlua::Value::Integer(i) => Value::Num(*i as f64),
        mlua::Value::Number(n) => Value::Num(*n),
        mlua::Value::String(s) => {
            let bytes = s.as_bytes().to_vec();
            match String::from_utf8(bytes) {
                Ok(s) => Value::Str(s),
                Err(e) => Value::Bytes(e.into_bytes()),
            }
        }
        mlua::Value::Table(t) => {
            let len = t.raw_len();
            if len > 0 {
                Value::List(
                    (1..=len)
                        .map(|i| t.raw_get::<mlua::Value>(i).map_or(Value::Nil, |x| from_lua(&x, depth + 1)))
                        .collect(),
                )
            } else {
                let mut m = std::collections::BTreeMap::new();
                for (k, x) in t.clone().pairs::<mlua::Value, mlua::Value>().flatten() {
                    if let mlua::Value::String(k) = k {
                        m.insert(k.to_string_lossy(), from_lua(&x, depth + 1));
                    }
                }
                Value::Map(m)
            }
        }
        _ => Value::Nil,
    }
}
