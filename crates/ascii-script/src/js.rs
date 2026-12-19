//! JavaScript host on Rune's PsychoScript VM: sandboxed, `require` confined to the mod's
//! own modules, with PsychoScript's own time and memory limits.

use crate::value::Value;
use rune_psychoscript::{Data, Script, Sources};

const PRELUDE: &str = include_str!("prelude.js");
const ENTRY: &str = include_str!("entry.js");

pub struct JsHost {
    script: Script,
}

impl JsHost {
    pub fn new(source: &str, name: &str) -> Result<Self, String> {
        let mut sources = Sources::new();
        sources.insert("init.js", ENTRY);
        sources.insert("wall.js", PRELUDE);
        sources.insert("mod.js", source.to_string());
        let script = Script::new(name, sources);
        if let Some(e) = script.error() {
            return Err(e.message);
        }
        Ok(Self { script })
    }

    pub fn call(&mut self, hook: &str, arg: &Value) -> Result<(Value, Value), String> {
        let out = self.script.query("__run", [Data::String(hook.into()), to_data(arg)]).map_err(|e| e.message)?;
        match from_data(out) {
            Value::List(mut l) if l.len() == 2 => {
                let cmds = l.pop().unwrap_or(Value::Nil);
                let ret = l.pop().unwrap_or(Value::Nil);
                Ok((ret, cmds))
            }
            other => Err(format!("internal: unexpected hook result {other:?}")),
        }
    }
}

fn to_data(v: &Value) -> Data {
    match v {
        Value::Nil => Data::Nil,
        Value::Bool(b) => Data::Bool(*b),
        Value::Num(n) => Data::Number(*n),
        Value::Str(s) => Data::String(s.clone()),
        Value::Bytes(b) => Data::Bytes(b.clone()),
        Value::List(l) => Data::List(l.iter().map(to_data).collect()),
        Value::Map(m) => Data::Map(m.iter().map(|(k, x)| (k.clone(), to_data(x))).collect()),
    }
}

fn from_data(d: Data) -> Value {
    match d {
        Data::Nil => Value::Nil,
        Data::Bool(b) => Value::Bool(b),
        Data::Integer(i) => Value::Num(i as f64),
        Data::Number(n) => Value::Num(n),
        Data::String(s) => Value::Str(s),
        Data::Bytes(b) => Value::Bytes(b),
        Data::List(l) => Value::List(l.into_iter().map(from_data).collect()),
        Data::Map(m) => Value::Map(m.into_iter().map(|(k, x)| (k, from_data(x))).collect()),
    }
}
