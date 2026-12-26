//! A mod's settings and memory files, and the text form of the values in them. A value comes back as the kind of its `default`.
use super::*;

/// `key = value` lines, values as written: the settings file is the user's, so C:\new or \\server stay what they are.
fn kv_line(l: &str) -> Option<(&str, &str)> {
    let l = l.trim_start_matches('\u{FEFF}'); // Notepad and PowerShell may save UTF-8 with a BOM
    let (k, v) = l.split_once('=').filter(|_| !l.trim_start().starts_with(['#', ';']))?;
    Some((k.trim(), v.trim()))
}

fn kv_read(f: &std::path::Path) -> Vec<(String, String)> {
    std::fs::read_to_string(f).unwrap_or_default().lines().filter_map(kv_line).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Puts `kv` into the file and leaves every other line (the user's comments) as it is. A new file starts with `head`; one
/// that cannot be read (UTF-16, ANSI, locked for a moment) is not touched.
fn kv_write(f: &std::path::Path, kv: &[(String, String)], head: &str) {
    let old = match std::fs::read_to_string(f) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => head.to_string(),
        Err(_) => return,
    };
    let _ = std::fs::create_dir_all(f.parent().unwrap());
    let line = |k: &str, v: &str| format!("{k} = {}\n", v.replace(['\r', '\n'], " "));
    // a key that does not read back as itself (`#a`, `a=b`) would be added again on every call
    let mut left: Vec<_> = kv.iter().filter(|(k, v)| kv_line(&line(k, v)).is_some_and(|l| l.0 == k)).collect();
    let mut body = String::new();
    for l in old.split_inclusive('\n') {
        let new = kv_line(l).and_then(|(k, v)| {
            let (key, value) = left.remove(left.iter().position(|x| x.0 == k)?);
            (value != v).then(|| line(key, value))
        });
        body += new.as_deref().unwrap_or(l);
    }
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    body.extend(left.into_iter().map(|(k, v)| line(k, v)));
    let _ = std::fs::write(f, body);
}

const MAX_DEPTH: usize = 64;

/// A list or a map as JSON, the rest as printed; `None` if nested past `MAX_DEPTH`.
fn text_of(v: &Dynamic) -> Option<String> {
    if v.is_array() || v.is_map() { json(v, 0) } else { Some(v.to_string()) }
}

/// true / false, numbers, lists and maps are read as such when the default is one. Text that is no such value stays text for
/// a plain default (a mod may keep a date where the default is 0); in place of a list or a map the mod gets the default.
fn value_of(text: String, default: Dynamic) -> Dynamic {
    if default.is_array() || default.is_map() {
        return parse(&text).filter(|v| v.is_array() == default.is_array() && v.is_map() == default.is_map()).unwrap_or(default);
    }
    let float = || text.parse::<f64>().ok().filter(|n| n.is_finite()).map(Dynamic::from);
    let v = if default.is_bool() {
        text.parse::<bool>().ok().map(Dynamic::from)
    } else if default.is_int() {
        text.parse::<i64>().ok().map(Dynamic::from).or_else(float) // 2.5 where the default is 2
    } else if default.is_float() {
        float()
    } else {
        None
    };
    v.unwrap_or_else(|| text.into())
}

/// Not rhai::format_map_as_json: it writes a no-break or zero-width space as \u{a0}, which parse_json cannot read.
fn json(v: &Dynamic, depth: usize) -> Option<String> {
    if let Ok(a) = v.as_array_ref() {
        if depth >= MAX_DEPTH {
            return None;
        }
        let items: Option<Vec<_>> = a.iter().map(|x| json(x, depth + 1)).collect();
        return Some(format!("[{}]", items?.join(", ")));
    }
    if let Ok(m) = v.as_map_ref() {
        if depth >= MAX_DEPTH {
            return None;
        }
        let items: Option<Vec<_>> = m.iter().map(|(k, v)| json(v, depth + 1).map(|v| format!("{}: {v}", quote(k)))).collect();
        return Some(format!("{{{}}}", items?.join(", ")));
    }
    Some(match v.as_float() {
        Ok(n) if n.is_finite() => format!("{n:?}"),
        _ if v.is_bool() || v.is_int() => v.to_string(),
        _ if v.is_unit() => "null".into(),
        _ => quote(&v.to_string()),
    })
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

/// Strict RFC 8259 JSON parser (no Rhai expression evaluation).
fn parse(text: &str) -> Option<Dynamic> {
    super::json::parse(text).ok()
}

/// Per-script in-memory key-value store (`save_mem` / `load_mem`): never written to disk and cleared on exit/reload.
pub(super) type Mem = Arc<Mutex<std::collections::HashMap<String, String>>>;

/// Registers `setting`, `parse_int`, `parse_float`, disk-backed `save`/`load`, and RAM-only `save_mem`/`load_mem`.
pub(super) fn register(e: &mut Engine, ctx: &Ctx, mem: &Mem) {
    let c = ctx.clone();
    e.register_fn("setting", move |key: &str, default: Dynamic| -> Res<Dynamic> {
        let f = c.settings_file();
        let mut kv = kv_read(&f);
        match kv.iter().find(|(k, _)| k == key) {
            Some((_, v)) => Ok(value_of(v.clone(), default)),
            None => {
                let d = text_of(&default).ok_or("setting: value is nested too deep")?;
                kv.push((key.to_string(), d.clone()));
                kv_write(&f, &kv, &format!("# {}: change the values, the mod reads them the next time it uses them\n", c.name));
                Ok(value_of(d, default))
            }
        }
    });
    // setting("n", 5) was text once: a mod may still convert it
    e.register_fn("parse_int", |n: i64| n);
    e.register_fn("parse_float", |n: f64| n);
    e.register_fn("parse_float", |n: i64| n as f64);
    let c = ctx.clone();
    e.register_fn("save", move |key: &str, value: Dynamic| -> Res<()> {
        let text = text_of(&value).ok_or("save: value is nested too deep")?;
        let f = c.file("data", "txt");
        let mut kv = kv_read(&f);
        kv.retain(|(k, _)| k != key);
        kv.push((key.to_string(), escape(&text)));
        kv_write(&f, &kv, "");
        Ok(())
    });
    let c = ctx.clone();
    e.register_fn("load", move |key: &str, default: Dynamic| -> Dynamic {
        match kv_read(&c.file("data", "txt")).into_iter().find(|(k, _)| k == key) {
            Some((_, v)) => value_of(unescape(&v), default),
            None => default,
        }
    });
    let m = mem.clone();
    e.register_fn("save_mem", move |key: &str, value: Dynamic| -> Res<()> {
        let text = text_of(&value).ok_or("save_mem: value is nested too deep")?;
        m.lock().unwrap().insert(key.to_string(), text);
        Ok(())
    });
    let m = mem.clone();
    e.register_fn("load_mem", move |key: &str, default: Dynamic| -> Dynamic {
        let found = m.lock().unwrap().get(key).cloned();
        match found {
            Some(v) => value_of(v, default),
            None => default,
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(name: &str, src: &str) -> Script {
        let dir = crate::script::tests::dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        load(src, Arc::new(NullHost), Ctx { name: name.into(), dir }).unwrap()
    }
    fn write(f: PathBuf, text: impl AsRef<[u8]>) {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    /// What the script's commands return, in order, one per line.
    fn results(s: &Script) -> String {
        s.commands.iter().map(|(n, f)| s.call(f, ()).map_or_else(|e| format!("{n}: {e}\n"), |v| format!("{n}: {v}\n"))).collect()
    }

    #[test]
    fn memory_and_settings_keep_the_kind_of_value() {
        let s = script("kinds", r##"
            let captured = [1];
            command "save" { save("b", true); save("n", 41); save("f", 2.0); save("a", ["x", 2, 0.5, (), [true]]); save("m", #{k: "v", "a b": -7}); save("s", captured); save("t", "7") }
            command "bool" { if load("b", false) { "yes" } else { "no" } }
            command "int" { load("n", 0) + 1 }
            command "float" { load("f", 0.5) / 4 }
            command "list" { let a = load("a", []); `${a.len()} ${a[0]} ${a[1] + 1} ${a[2] * 2} ${a[3] == ()} ${a[4][0]}` }
            command "map" { let m = load("m", #{}); `${m.k} ${m["a b"] + 1}` }
            command "captured" { load("s", []).len() }
            command "text" { load("t", "") + load("n", "") }
            command "missing" { load("none", 5) + 1 }
            command "first" { setting("limit", 85) - 5 }
            command "again" { let l = setting("limit", 85); `${90 >= l} ${parse_int(l)} ${parse_float(l)}` }
            command "list setting" { setting("apps", ["a", "b"]).len() + setting("apps", []).len() }
        "##);
        assert_eq!(results(&s), "save: \nbool: yes\nint: 42\nfloat: 0.5\nlist: 5 x 3 1.0 true true\nmap: v -6\ncaptured: 1\ntext: 741\nmissing: 6\nfirst: 80\nagain: true 85 85.0\nlist setting: 4\n");
    }

    #[test]
    fn text_that_is_not_of_the_kind_stays_text() {
        let s = script("old", r#"
            command "date" { load("date", 0) == "2026-12-24" }
            command "number" { load("half", 1) + 1 }
            command "text" { load("one", "") == "1" && setting("one", "0") == "1" }
            command "list" { load("list", [])[0] }
            command "broken list" { load("broken", ["default"])[0] }
            command "code" { load("code", ["default"])[0] }
            command "expr" { load("expr", ["default"])[0] }
            command "loop" { load("loop", ["default"])[0] }
        "#);
        // as written by earlier versions: a list looked almost like JSON already
        write(s.ctx.file("data", "txt"), "date = 2026-12-24\nhalf = 1.5\none = 1\nlist = [\"a\", \"b\"]\nbroken = [\"a\ncode = [load(\"code\", [])]\nexpr = [1 + 1]\nloop = [loop {}]\n");
        write(s.ctx.settings_file(), "one = 1\n");
        assert_eq!(results(&s), "date: true\nnumber: 2.5\ntext: true\nlist: a\nbroken list: default\ncode: default\nexpr: default\nloop: default\n");
    }

    #[test]
    fn lists_keep_every_text_and_number() {
        let texts = ["", " a ", "\"q\" \\ \\n \\u{a0} ' ` ${x} /", "a\r\nb\tc", "\u{A0}\u{200B}\u{FEFF}\u{0}\u{7F}\u{85}\u{2028}", "日本 😀 e\u{301}", "null", "// x /* y"];
        let numbers = [0.1 + 0.2, 1e300, 5e-324, -0.0, f64::MAX];
        let mut a: Array = texts.iter().map(|t| Dynamic::from(t.to_string())).collect();
        a.extend(numbers.map(Dynamic::from));
        a.extend([i64::MIN, -1, i64::MAX].map(Dynamic::from));
        let mut m = Map::new();
        texts.iter().for_each(|t| _ = m.insert((*t).into(), true.into()));
        let back = value_of(text_of(&a.clone().into()).unwrap(), Array::new().into()).cast::<Array>();
        assert_eq!(format!("{back:?}"), format!("{a:?}"));
        assert_eq!(format!("{:?}", value_of(text_of(&m.clone().into()).unwrap(), Map::new().into())), format!("{:?}", Dynamic::from(m)));
        let long: Dynamic = (0..100_000i64).map(Dynamic::from).collect::<Array>().into();
        assert_eq!(value_of(text_of(&long).unwrap(), Array::new().into()).cast::<Array>().len(), 100_000, "the longest list a mod can make");
    }

    #[test]
    fn deeply_nested_values_are_rejected_without_stack_overflow() {
        let mut ok_arr = Dynamic::from(Array::new());
        for _ in 1..MAX_DEPTH {
            ok_arr = Dynamic::from(vec![ok_arr]);
        }
        assert!(text_of(&ok_arr).is_some(), "depth {MAX_DEPTH} array is allowed");
        assert!(text_of(&Dynamic::from(vec![ok_arr])).is_none(), "depth {} array must be rejected", MAX_DEPTH + 1);

        let mut deep_arr = Dynamic::from(Array::new());
        for _ in 0..MAX_DEPTH + 100 {
            deep_arr = Dynamic::from(vec![deep_arr]);
        }
        assert!(text_of(&deep_arr).is_none(), "deeply nested array must be rejected");

        let mut deep_map = Dynamic::from(Map::new());
        for _ in 0..MAX_DEPTH + 100 {
            let mut m = Map::new();
            m.insert("a".into(), deep_map);
            deep_map = Dynamic::from(m);
        }
        assert!(text_of(&deep_map).is_none(), "deeply nested map must be rejected");

        let mut mixed = Dynamic::from(1i64);
        for i in 0..MAX_DEPTH + 10 {
            mixed = if i % 2 == 0 {
                Dynamic::from(vec![mixed])
            } else {
                let mut m = Map::new();
                m.insert("k".into(), mixed);
                Dynamic::from(m)
            };
        }
        assert!(text_of(&mixed).is_none(), "deeply nested mixed array/map must be rejected");

        let s = script("deep_store", r#"
            command "save_arr" { let a = []; for i in 0..100 { a = [a]; } save("k", a); }
            command "save_map" { let m = #{}; for i in 0..100 { m = #{ a: m }; } save("k", m); }
            command "setting_arr" { let a = []; for i in 0..100 { a = [a]; } setting("k", a); }
        "#);
        for (name, f) in &s.commands {
            let err = s.call(f, ()).unwrap_err();
            assert!(err.contains("nested too deep"), "{name}: {err}");
        }
    }

    /// What a mod that asks for `city` and the new `unit` gets, and its settings file afterwards.
    fn with_settings(name: &str, file: &[u8]) -> (String, Vec<u8>) {
        let s = script(name, r#"command "x" { setting("city", "Moscow") + "|" + setting("unit", "C") }"#);
        write(s.ctx.settings_file(), file);
        (results(&s), std::fs::read(s.ctx.settings_file()).unwrap())
    }

    #[test]
    fn a_new_setting_leaves_the_other_lines_alone() {
        let (got, after) = with_settings("comments", b"# my note\r\ncity  =  London\r\n; unit = F");
        assert_eq!((got.as_str(), String::from_utf8(after).unwrap().as_str()), ("x: London|C\n", "# my note\r\ncity  =  London\r\n; unit = F\nunit = C\n"));
        let (got, after) = with_settings("bom", "\u{FEFF}city = London\r\nunit = F\r\n".as_bytes());
        assert_eq!((got.as_str(), after.as_slice()), ("x: London|F\n", "\u{FEFF}city = London\r\nunit = F\r\n".as_bytes()));
    }

    #[test]
    fn a_key_that_cannot_be_read_back_does_not_pile_up() {
        let s = script("keys", r##"command "x" { for k in ["#a", ";a", "a=b", " a", "a"] { setting(k, 1); save(k, 1); } }"##);
        (0..3).for_each(|_| assert_eq!(results(&s), "x: \n"));
        let read = |f| std::fs::read_to_string(f).unwrap();
        assert_eq!((read(s.ctx.settings_file()).lines().skip(1).collect::<Vec<_>>(), read(s.ctx.file("data", "txt"))), (vec!["a = 1"], "a = 1\n".to_string()));
    }

    #[test]
    fn a_settings_file_that_is_not_utf8_is_not_replaced() {
        let utf16: Vec<u8> = "\u{FEFF}city = London\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
        for (name, file) in [("utf16", utf16.as_slice()), ("ansi", b"city = M\xfcnchen\r\n")] {
            let (_, after) = with_settings(name, file);
            assert_eq!(after, file, "{name}: {}", String::from_utf8_lossy(&after));
        }
    }

    /// Mods of the store folder that keep numbers, true / false and a list: every block runs twice, the second time from what was saved.
    #[test]
    fn repo_scripts_use_their_memory() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let mut errors = vec![];
        for name in ["pomodoro", "clipboard-history"] {
            let Ok(src) = std::fs::read_to_string(d.join(format!("{name}.rhai"))) else { continue }; // no longer in the store
            let s = script(name, &src);
            for _ in 0..2 {
                let plain = s.commands.iter().map(|x| &x.1).chain(s.every.iter().map(|x| &x.1)).chain(s.widgets.iter().map(|x| &x.2));
                errors.extend(plain.filter_map(|f| s.call(f, ()).err()).map(|e| format!("{name}: {e}")));
                let texts = s.on.iter().filter(|x| x.0 == "clipboard").map(|x| &x.1).chain(&s.search);
                errors.extend(texts.filter_map(|f| s.call(f, ("copied".to_string(),)).err()).map(|e| format!("{name}: {e}")));
            }
        }
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn mem_storage_stays_in_ram_and_keeps_types() {
        let s = script("mem_kinds", r##"
            save_mem("init", "ready");
            command "save" { save_mem("b", true); save_mem("n", 41); save_mem("f", 2.0); save_mem("a", ["x", 2, [true]]); save_mem("m", #{k: "v"}); save_mem("t", "7") }
            command "init" { load_mem("init", "") }
            command "bool" { if load_mem("b", false) { "yes" } else { "no" } }
            command "int" { load_mem("n", 0) + 1 }
            command "float" { load_mem("f", 0.5) / 4 }
            command "list" { let a = load_mem("a", []); `${a.len()} ${a[0]} ${a[1] + 1} ${a[2][0]}` }
            command "map" { load_mem("m", #{}).k }
            command "text" { load_mem("t", "") + load_mem("n", "") }
            command "missing" { load_mem("none", 5) + 1 }
            command "deep" { let a = []; for i in 0..100 { a = [a]; } save_mem("bad", a); }
        "##);
        let mut out = String::new();
        for (n, f) in &s.commands {
            let r = s.call(f, ());
            if n == "deep" {
                assert!(r.unwrap_err().contains("nested too deep"));
            } else {
                out += &format!("{n}: {}\n", r.unwrap());
            }
        }
        assert_eq!(out, "save: \ninit: ready\nbool: yes\nint: 42\nfloat: 0.5\nlist: 3 x 3 true\nmap: v\ntext: 741\nmissing: 6\n");
        assert!(!s.ctx.file("data", "txt").exists(), "save_mem must never create a data file on disk");
        let other = script("mem_other", r#"command "check" { load_mem("init", "empty") }"#);
        assert_eq!(results(&other), "check: empty\n", "RAM storage is isolated per script instance");
    }

    #[test]
    fn clipboard_history_mod_stays_in_ram() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods");
        let src = std::fs::read_to_string(d.join("clipboard-history.rhai")).unwrap();
        let s = script("clipboard_history_ram", &src);
        let on_clip = &s.on.iter().find(|x| x.0 == "clipboard").unwrap().1;
        let _ = s.call(on_clip, ("first secret".to_string(),)).unwrap();
        let _ = s.call(on_clip, ("second item".to_string(),)).unwrap();
        let rows = Script::rows(s.call(&s.search[0], ("secret".to_string(),)).unwrap());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "first secret");
        assert!(!s.ctx.file("data", "txt").exists(), "clipboard-history.rhai must never write copied items to disk");
    }
}
