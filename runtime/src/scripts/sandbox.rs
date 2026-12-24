use mlua::{Function, Lua, MultiValue, Result, StdLib, Value};

const OS_KEEP: [&str; 4] = ["clock", "date", "time", "difftime"];
const DEBUG_KEEP: [&str; 1] = ["traceback"];
const REMOVED: [&str; 7] = ["dofile", "loadfile", "require", "package", "io", "ffi", "loadstring"];

pub fn libs() -> StdLib {
    StdLib::COROUTINE
        | StdLib::TABLE
        | StdLib::STRING
        | StdLib::MATH
        | StdLib::UTF8
        | StdLib::DEBUG
        | StdLib::OS
}

fn keep_only(lua: &Lua, lib: &str, keep: &[&str]) -> Result<()> {
    let globals = lua.globals();
    let old: Value = globals.get(lib)?;
    let fresh = lua.create_table()?;
    if let Value::Table(t) = &old {
        for key in keep {
            let value: Value = t.get(*key)?;
            fresh.set(*key, value)?;
        }
    }
    globals.set(lib, fresh)?;
    Ok(())
}

pub fn open(lua: &Lua) -> Result<()> {
    let globals = lua.globals();
    keep_only(lua, "os", &OS_KEEP)?;
    keep_only(lua, "debug", &DEBUG_KEEP)?;
    let string: Value = globals.get("string")?;
    if let Value::Table(string) = string {
        string.set("dump", Value::Nil)?;
    }
    for key in REMOVED {
        globals.set(key, Value::Nil)?;
    }
    let original: Function = globals.get("load")?;
    let load = lua.create_function(move |lua, args: MultiValue| {
        let items: Vec<Value> = args.into_iter().collect();
        let chunk = items.first().cloned().unwrap_or(Value::Nil);
        let name = items.get(1).cloned().unwrap_or(Value::Nil);
        let mut call = vec![chunk, name, Value::String(lua.create_string("t")?)];
        if let Some(env) = items.get(3) {
            call.push(env.clone());
        }
        original.call::<MultiValue>(MultiValue::from_vec(call))
    })?;
    globals.set("load", load)?;
    crate::luaval::install(lua)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Table;

    fn fresh() -> Lua {
        unsafe { Lua::unsafe_new_with(libs(), mlua::LuaOptions::default()) }
    }

    #[test]
    fn open_keeps_a_small_sandbox() {
        let lua = fresh();
        open(&lua).unwrap();
        let g: Value = lua.load("return { io = io, package = package, require = require, dump = string.dump, loadfile = loadfile, os = os, debug = debug }").eval().unwrap();
        let Value::Table(t) = g else { panic!("table") };
        assert!(t.get::<Value>("io").unwrap().is_nil());
        assert!(t.get::<Value>("package").unwrap().is_nil());
        assert!(t.get::<Value>("require").unwrap().is_nil());
        assert!(t.get::<Value>("loadfile").unwrap().is_nil());
        let dump: Value = t.get("dump").unwrap();
        assert!(dump.is_nil());
        let os: Table = t.get("os").unwrap();
        assert!(os.get::<Value>("execute").unwrap().is_nil());
        assert!(os.get::<Value>("clock").unwrap().is_function());
        let debug: Table = t.get("debug").unwrap();
        assert!(debug.get::<Value>("traceback").unwrap().is_function());
        assert!(debug.get::<Value>("getinfo").unwrap().is_nil());
        let ok: bool = lua.load("local f = load('return 42', 'n', 'b'); return f and f() == 42").eval().unwrap();
        assert!(ok);
        assert!(lua.load("return msgpack and json and true").eval::<bool>().unwrap());
    }
}
