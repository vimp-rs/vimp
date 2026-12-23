use mlua::{Lua, MultiValue, Result, Table, Value};

const EXT_FUNCREF: i8 = 10;
const EXT_VEC2: i8 = 20;

fn format_g(value: f64, precision: usize) -> String {
    if !value.is_finite() {
        return "null".to_string();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0".to_string() } else { "0".to_string() };
    }
    let exp = value.abs().log10().floor() as i32;
    if exp < -4 || exp >= precision as i32 {
        let mut s = format!("{:.*e}", precision - 1, value);
        if let Some(e) = s.find('e') {
            let mut mant = s[..e].to_string();
            let exp_part: i32 = s[e + 1..].parse().unwrap_or(0);
            if mant.contains('.') {
                while mant.ends_with('0') {
                    mant.pop();
                }
                if mant.ends_with('.') {
                    mant.pop();
                }
            }
            let sign = if exp_part < 0 { '-' } else { '+' };
            s = format!("{mant}e{sign}{:02}", exp_part.abs());
        }
        s
    } else {
        let decimals = (precision as i32 - 1 - exp).max(0) as usize;
        let mut s = format!("{:.*}", decimals, value);
        if s.contains('.') {
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
        }
        s
    }
}

fn seq_len(t: &Table) -> Option<usize> {
    let n = t.raw_len();
    let mut count = 0usize;
    for pair in t.clone().pairs::<Value, Value>() {
        let (k, _) = pair.ok()?;
        match k {
            Value::Integer(i) if i >= 1 && (i as usize) <= n => count += 1,
            _ => return None,
        }
    }
    (count == n).then_some(n)
}

fn native_vec(lua: &Lua, v: &Value) -> Option<(usize, [f64; 4])> {
    let f: mlua::Function = lua.globals().get("__vimp_vecparts").ok()?;
    let (n, x, y, z, w): (usize, Option<f64>, Option<f64>, Option<f64>, Option<f64>) = f.call(v.clone()).ok()?;
    (2..=5).contains(&n).then(|| (n, [x.unwrap_or(0.0), y.unwrap_or(0.0), z.unwrap_or(0.0), w.unwrap_or(0.0)]))
}

fn vec_size(t: &Table) -> Option<i64> {
    t.metatable()?.raw_get::<Option<i64>>("__vimp_vec").ok().flatten()
}

fn put_len(out: &mut Vec<u8>, n: usize, fix: u8, fix_max: usize, b16: u8, b32: u8) {
    if n <= fix_max {
        out.push(fix | n as u8);
    } else if n <= 0xFFFF {
        out.push(b16);
        out.extend_from_slice(&(n as u16).to_be_bytes());
    } else {
        out.push(b32);
        out.extend_from_slice(&(n as u32).to_be_bytes());
    }
}

fn put_str(out: &mut Vec<u8>, b: &[u8]) {
    let n = b.len();
    if n < 32 {
        out.push(0xa0 | n as u8);
    } else if n <= 0xFF {
        out.extend_from_slice(&[0xd9, n as u8]);
    } else if n <= 0xFFFF {
        out.push(0xda);
        out.extend_from_slice(&(n as u16).to_be_bytes());
    } else {
        out.push(0xdb);
        out.extend_from_slice(&(n as u32).to_be_bytes());
    }
    out.extend_from_slice(b);
}

fn put_ext(out: &mut Vec<u8>, ty: i8, data: &[u8]) {
    let n = data.len();
    match n {
        1 => out.push(0xd4),
        2 => out.push(0xd5),
        4 => out.push(0xd6),
        8 => out.push(0xd7),
        16 => out.push(0xd8),
        _ if n <= 0xFF => out.extend_from_slice(&[0xc7, n as u8]),
        _ if n <= 0xFFFF => {
            out.push(0xc8);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        _ => {
            out.push(0xc9);
            out.extend_from_slice(&(n as u32).to_be_bytes());
        }
    }
    out.push(ty as u8);
    out.extend_from_slice(data);
}

fn put_int(out: &mut Vec<u8>, i: i64) {
    if (0..128).contains(&i) {
        out.push(i as u8);
    } else if (-32..0).contains(&i) {
        out.push(i as i8 as u8);
    } else if i >= 0 && i <= u32::MAX as i64 {
        out.push(0xce);
        out.extend_from_slice(&(i as u32).to_be_bytes());
    } else if i < 0 && i >= i32::MIN as i64 {
        out.push(0xd2);
        out.extend_from_slice(&(i as i32).to_be_bytes());
    } else {
        out.push(0xd3);
        out.extend_from_slice(&i.to_be_bytes());
    }
}

pub fn pack_value(lua: &Lua, v: &Value, out: &mut Vec<u8>, depth: u32) -> Result<()> {
    if depth > 64 {
        return Err(mlua::Error::runtime("msgpack: table nested too deep (a cycle?)"));
    }
    match v {
        Value::Nil => out.push(0xc0),
        Value::Boolean(b) => out.push(if *b { 0xc3 } else { 0xc2 }),
        Value::Integer(i) => put_int(out, *i),
        Value::Number(n) => {
            out.push(0xcb);
            out.extend_from_slice(&n.to_be_bytes());
        }
        Value::String(s) => put_str(out, &s.as_bytes()),
        Value::Function(f) => {
            let reffunc: mlua::Function = lua.globals().get("__vimp_reffunc")?;
            let id: String = reffunc.call(f.clone())?;
            put_ext(out, EXT_FUNCREF, id.as_bytes());
        }
        Value::Table(t) => {
            if let Some(n) = vec_size(t) {
                let mut data = Vec::new();
                for i in 1..=n {
                    let x: f64 = t.raw_get(i).unwrap_or(0.0);
                    data.extend_from_slice(&(x as f32).to_le_bytes());
                }
                put_ext(out, EXT_VEC2 + (n as i8 - 2), &data);
            } else if let Ok(Some(r)) = t.raw_get::<Option<String>>("__cfx_functionReference") {
                put_ext(out, EXT_FUNCREF, r.as_bytes());
            } else if let Some(n) = seq_len(t) {
                put_len(out, n, 0x90, 15, 0xdc, 0xdd);
                for i in 1..=n {
                    let x: Value = t.raw_get(i)?;
                    pack_value(lua, &x, out, depth + 1)?;
                }
            } else {
                let pairs: Vec<(Value, Value)> = t.clone().pairs::<Value, Value>().collect::<Result<_>>()?;
                put_len(out, pairs.len(), 0x80, 15, 0xde, 0xdf);
                for (k, x) in pairs {
                    pack_value(lua, &k, out, depth + 1)?;
                    pack_value(lua, &x, out, depth + 1)?;
                }
            }
        }
        Value::Other(_) => match native_vec(lua, v) {
            Some((n, c)) => {
                let mut data = Vec::new();
                for x in &c[..n.min(4)] {
                    data.extend_from_slice(&(*x as f32).to_le_bytes());
                }
                put_ext(out, EXT_VEC2 + (n as i8 - 2), &data);
            }
            None => out.push(0xc0),
        },
        _ => out.push(0xc0),
    }
    Ok(())
}

pub fn pack_args(lua: &Lua, args: &MultiValue) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    put_len(&mut out, args.len(), 0x90, 15, 0xdc, 0xdd);
    for v in args.iter() {
        pack_value(lua, v, &mut out, 0)?;
    }
    Ok(out)
}

struct Rd<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.i.checked_add(n).is_none_or(|end| end > self.b.len()) {
            return Err(mlua::Error::runtime("msgpack: truncated"));
        }
        let s = &self.b[self.i..self.i + n];
        self.i += n;
        Ok(s)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn be(&mut self, n: usize) -> Result<u64> {
        Ok(self.take(n)?.iter().fold(0u64, |a, &b| (a << 8) | b as u64))
    }
}

fn read_value(lua: &Lua, r: &mut Rd, depth: u32) -> Result<Value> {
    if depth > 64 {
        return Err(mlua::Error::runtime("msgpack: nested too deep"));
    }
    let t = r.byte()?;
    let arr = |lua: &Lua, r: &mut Rd, n: usize| -> Result<Value> {
        let tb = lua.create_table_with_capacity(n.min(1024), 0)?;
        for i in 1..=n {
            tb.raw_set(i, read_value(lua, r, depth + 1)?)?;
        }
        Ok(Value::Table(tb))
    };
    let map = |lua: &Lua, r: &mut Rd, n: usize| -> Result<Value> {
        let tb = lua.create_table_with_capacity(0, n.min(1024))?;
        for _ in 0..n {
            let k = read_value(lua, r, depth + 1)?;
            let v = read_value(lua, r, depth + 1)?;
            if !matches!(k, Value::Nil) {
                tb.raw_set(k, v)?;
            }
        }
        Ok(Value::Table(tb))
    };
    let ext = |lua: &Lua, r: &mut Rd, n: usize| -> Result<Value> {
        let ty = r.byte()? as i8;
        let data = r.take(n)?;
        if ty == EXT_FUNCREF {
            let make: mlua::Function = lua.globals().get("__vimp_makeref")?;
            return make.call(lua.create_string(data)?);
        }
        if ty == EXT_VEC2 + 3 {
            let f = |i: usize| data.get(i * 4..i * 4 + 4).map(|b| f32::from_le_bytes(b.try_into().unwrap()) as f64).unwrap_or(0.0);
            let ctor: mlua::Function = lua.globals().get("quat")?;
            return ctor.call((f(3), f(0), f(1), f(2)));
        }
        if (EXT_VEC2..=EXT_VEC2 + 2).contains(&ty) {
            let n = (ty - EXT_VEC2 + 2) as usize;
            let f = |i: usize| data.get(i * 4..i * 4 + 4).map(|b| f32::from_le_bytes(b.try_into().unwrap()) as f64).unwrap_or(0.0);
            let ctor: mlua::Function = lua.globals().get(format!("vector{n}"))?;
            let args: Vec<f64> = (0..n).map(f).collect();
            return ctor.call(MultiValue::from_iter(args.into_iter().map(Value::Number)));
        }
        Ok(Value::Nil)
    };
    Ok(match t {
        0x00..=0x7f => Value::Integer(t as i64),
        0xe0..=0xff => Value::Integer(t as i8 as i64),
        0x80..=0x8f => return map(lua, r, (t & 0x0f) as usize),
        0x90..=0x9f => return arr(lua, r, (t & 0x0f) as usize),
        0xa0..=0xbf => Value::String(lua.create_string(r.take((t & 0x1f) as usize)?)?),
        0xc0 => Value::Nil,
        0xc2 => Value::Boolean(false),
        0xc3 => Value::Boolean(true),
        0xc4 | 0xd9 => {
            let n = r.be(1)? as usize;
            Value::String(lua.create_string(r.take(n)?)?)
        }
        0xc5 | 0xda => {
            let n = r.be(2)? as usize;
            Value::String(lua.create_string(r.take(n)?)?)
        }
        0xc6 | 0xdb => {
            let n = r.be(4)? as usize;
            Value::String(lua.create_string(r.take(n)?)?)
        }
        0xc7 => {
            let n = r.be(1)? as usize;
            return ext(lua, r, n);
        }
        0xc8 => {
            let n = r.be(2)? as usize;
            return ext(lua, r, n);
        }
        0xc9 => {
            let n = r.be(4)? as usize;
            return ext(lua, r, n);
        }
        0xca => Value::Number(f32::from_bits(r.be(4)? as u32) as f64),
        0xcb => Value::Number(f64::from_bits(r.be(8)?)),
        0xcc => Value::Integer(r.be(1)? as i64),
        0xcd => Value::Integer(r.be(2)? as i64),
        0xce => Value::Integer(r.be(4)? as i64),
        0xcf => Value::Integer(r.be(8)? as i64),
        0xd0 => Value::Integer(r.be(1)? as u8 as i8 as i64),
        0xd1 => Value::Integer(r.be(2)? as u16 as i16 as i64),
        0xd2 => Value::Integer(r.be(4)? as u32 as i32 as i64),
        0xd3 => Value::Integer(r.be(8)? as i64),
        0xd4 => return ext(lua, r, 1),
        0xd5 => return ext(lua, r, 2),
        0xd6 => return ext(lua, r, 4),
        0xd7 => return ext(lua, r, 8),
        0xd8 => return ext(lua, r, 16),
        0xdc => {
            let n = r.be(2)? as usize;
            return arr(lua, r, n);
        }
        0xdd => {
            let n = r.be(4)? as usize;
            return arr(lua, r, n);
        }
        0xde => {
            let n = r.be(2)? as usize;
            return map(lua, r, n);
        }
        0xdf => {
            let n = r.be(4)? as usize;
            return map(lua, r, n);
        }
        _ => return Err(mlua::Error::runtime(format!("msgpack: bad byte 0x{t:02x}"))),
    })
}

pub fn unpack(lua: &Lua, b: &[u8]) -> Result<Value> {
    if b.is_empty() {
        return Ok(Value::Nil);
    }
    read_value(lua, &mut Rd { b, i: 0 }, 0)
}

pub fn unpack_args(lua: &Lua, b: &[u8]) -> Result<MultiValue> {
    if b.is_empty() {
        return Ok(MultiValue::new());
    }
    let mut r = Rd { b, i: 0 };
    let t = r.byte()?;
    let n = match t {
        0x90..=0x9f => (t & 0x0f) as usize,
        0xdc => r.be(2)? as usize,
        0xdd => r.be(4)? as usize,
        _ => {
            r.i = 0;
            return Ok(MultiValue::from_iter([read_value(lua, &mut r, 0)?]));
        }
    };
    let mut v = Vec::with_capacity(n.min(256));
    for _ in 0..n {
        v.push(read_value(lua, &mut r, 0)?);
    }
    Ok(MultiValue::from_iter(v))
}

pub fn json_str(out: &mut Vec<u8>, s: &[u8]) {
    out.push(b'"');
    for &c in s {
        match c {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            c if c < 0x20 => out.extend_from_slice(format!("\\u{:04x}", c).as_bytes()),
            c => out.push(c),
        }
    }
    out.push(b'"');
}

pub fn json_encode(lua: &Lua, v: &Value, out: &mut Vec<u8>, depth: u32) -> Result<()> {
    if depth > 64 {
        return Err(mlua::Error::runtime("json: nested too deep"));
    }
    match v {
        Value::Nil => out.extend_from_slice(b"null"),
        Value::Boolean(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::Integer(i) => out.extend_from_slice(i.to_string().as_bytes()),
        Value::Number(n) => {
            if !n.is_finite() {
                out.extend_from_slice(b"null");
            } else if n.fract() == 0.0 && n.abs() < 1e15 {
                out.extend_from_slice(&(*n as i64).to_string().into_bytes());
            } else {
                out.extend_from_slice(format_g(*n, 14).as_bytes());
            }
        }
        Value::String(s) => json_str(out, &s.as_bytes()),
        Value::Other(_) => match native_vec(lua, v) {
            Some((n, c)) => {
                out.push(b'{');
                for (i, k) in ["x", "y", "z", "w"].iter().enumerate().take(n.min(4)) {
                    if i > 0 {
                        out.push(b',');
                    }
                    out.extend_from_slice(format!("\"{k}\":").as_bytes());
                    json_encode(lua, &Value::Number(c[i]), out, depth + 1)?;
                }
                out.push(b'}');
            }
            None => out.extend_from_slice(b"null"),
        },
        Value::Table(t) => {
            let vn = vec_size(t);
            let n = vn.unwrap_or_else(|| seq_len(t).map(|n| n as i64).unwrap_or(-1));
            if n > 0 {
                out.push(b'[');
                for i in 1..=n {
                    if i > 1 {
                        out.push(b',');
                    }
                    let x: Value = t.raw_get(i)?;
                    json_encode(lua, &x, out, depth + 1)?;
                }
                out.push(b']');
                return Ok(());
            }
            if n == 0 {
                out.extend_from_slice(b"[]");
                return Ok(());
            }
            out.push(b'{');
            let mut first = true;
            for pair in t.clone().pairs::<Value, Value>() {
                let (k, x) = pair?;
                if matches!(x, Value::Function(_)) {
                    continue;
                }
                let key: Vec<u8> = match &k {
                    Value::String(s) => s.as_bytes().to_vec(),
                    Value::Integer(i) => i.to_string().into_bytes(),
                    Value::Number(f) => format_g(*f, 14).into_bytes(),
                    _ => continue,
                };
                if !first {
                    out.push(b',');
                }
                first = false;
                json_str(out, &key);
                out.push(b':');
                json_encode(lua, &x, out, depth + 1)?;
            }
            out.push(b'}');
        }
        _ => out.extend_from_slice(b"null"),
    }
    Ok(())
}

struct Jd<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Jd<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
}

fn parse_hex4(b: &[u8]) -> u32 {
    let mut v: u32 = 0;
    for &c in b.iter().take(4) {
        let d = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            b'A'..=b'F' => c - b'A' + 10,
            _ => break,
        };
        v = v * 16 + u32::from(d);
    }
    v
}

fn json_dec(lua: &Lua, d: &mut Jd, depth: u32) -> Result<Option<Value>> {
    if depth > 128 {
        return Ok(None);
    }
    d.ws();
    if d.i >= d.s.len() {
        return Ok(None);
    }
    let c = d.s[d.i];
    if c == b'{' {
        d.i += 1;
        let t = lua.create_table()?;
        d.ws();
        if d.i < d.s.len() && d.s[d.i] == b'}' {
            d.i += 1;
            return Ok(Some(Value::Table(t)));
        }
        loop {
            d.ws();
            let Some(key) = json_dec(lua, d, depth + 1)? else { return Ok(None) };
            if !matches!(key, Value::String(_) | Value::Integer(_) | Value::Number(_)) {
                return Ok(None);
            }
            d.ws();
            if d.i >= d.s.len() || d.s[d.i] != b':' {
                return Ok(None);
            }
            d.i += 1;
            let Some(v) = json_dec(lua, d, depth + 1)? else { return Ok(None) };
            t.raw_set(key, v)?;
            d.ws();
            if d.i < d.s.len() && d.s[d.i] == b',' {
                d.i += 1;
                continue;
            }
            if d.i < d.s.len() && d.s[d.i] == b'}' {
                d.i += 1;
                return Ok(Some(Value::Table(t)));
            }
            return Ok(None);
        }
    }
    if c == b'[' {
        d.i += 1;
        let t = lua.create_table()?;
        d.ws();
        if d.i < d.s.len() && d.s[d.i] == b']' {
            d.i += 1;
            return Ok(Some(Value::Table(t)));
        }
        let mut k = 1i64;
        loop {
            let Some(v) = json_dec(lua, d, depth + 1)? else { return Ok(None) };
            t.raw_set(k, v)?;
            k += 1;
            d.ws();
            if d.i < d.s.len() && d.s[d.i] == b',' {
                d.i += 1;
                continue;
            }
            if d.i < d.s.len() && d.s[d.i] == b']' {
                d.i += 1;
                return Ok(Some(Value::Table(t)));
            }
            return Ok(None);
        }
    }
    if c == b'"' {
        d.i += 1;
        let mut out: Vec<u8> = Vec::new();
        while d.i < d.s.len() {
            let ch = d.s[d.i];
            d.i += 1;
            if ch == b'"' {
                return Ok(Some(Value::String(lua.create_string(&out)?)));
            }
            if ch != b'\\' {
                out.push(ch);
                continue;
            }
            if d.i >= d.s.len() {
                return Ok(None);
            }
            let e = d.s[d.i];
            d.i += 1;
            match e {
                b'n' => out.push(b'\n'),
                b't' => out.push(b'\t'),
                b'r' => out.push(b'\r'),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0c),
                b'u' => {
                    if d.i + 4 > d.s.len() {
                        return Ok(None);
                    }
                    let cp = parse_hex4(&d.s[d.i..d.i + 4]);
                    d.i += 4;
                    if cp < 0x80 {
                        out.push(cp as u8);
                    } else if cp < 0x800 {
                        out.push((0xC0 | (cp >> 6)) as u8);
                        out.push((0x80 | (cp & 0x3F)) as u8);
                    } else {
                        out.push((0xE0 | (cp >> 12)) as u8);
                        out.push((0x80 | ((cp >> 6) & 0x3F)) as u8);
                        out.push((0x80 | (cp & 0x3F)) as u8);
                    }
                }
                other => out.push(other),
            }
        }
        return Ok(None);
    }
    let rest = &d.s[d.i..];
    if rest.starts_with(b"true") {
        d.i += 4;
        return Ok(Some(Value::Boolean(true)));
    }
    if rest.starts_with(b"false") {
        d.i += 5;
        return Ok(Some(Value::Boolean(false)));
    }
    if rest.starts_with(b"null") {
        d.i += 4;
        return Ok(Some(Value::Nil));
    }
    let st = d.i;
    let mut is_float = false;
    while d.i < d.s.len() {
        let b = d.s[d.i];
        if b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E') {
            if matches!(b, b'.' | b'e' | b'E') {
                is_float = true;
            }
            d.i += 1;
        } else {
            break;
        }
    }
    if st == d.i {
        return Ok(None);
    }
    let num = std::str::from_utf8(&d.s[st..d.i]).unwrap_or("");
    if is_float {
        let v: f64 = num.parse().unwrap_or(0.0);
        Ok(Some(Value::Number(v)))
    } else {
        let v: i64 = num.parse().unwrap_or_else(|_| if num.starts_with('-') { i64::MIN } else { i64::MAX });
        Ok(Some(Value::Integer(v)))
    }
}

pub fn json_decode(lua: &Lua, s: &[u8]) -> Value {
    let mut d = Jd { s, i: 0 };
    match json_dec(lua, &mut d, 0) {
        Ok(Some(v)) => v,
        _ => Value::Nil,
    }
}

pub fn install(lua: &Lua) -> Result<()> {
    let mp = lua.create_table()?;
    mp.set(
        "pack",
        lua.create_function(|lua, v: Value| {
            let mut out = Vec::new();
            pack_value(lua, &v, &mut out, 0)?;
            lua.create_string(&out)
        })?,
    )?;
    mp.set("unpack", lua.create_function(|lua, s: mlua::LuaString| unpack(lua, &s.as_bytes()))?)?;
    mp.set(
        "pack_args",
        lua.create_function(|lua, args: MultiValue| lua.create_string(&pack_args(lua, &args)?))?,
    )?;
    mp.set("unpack_args", lua.create_function(|lua, s: mlua::LuaString| unpack_args(lua, &s.as_bytes()))?)?;
    lua.globals().set("msgpack", mp)?;
    let js = lua.create_table()?;
    js.set(
        "encode",
        lua.create_function(|lua, v: Value| {
            let mut out = Vec::new();
            json_encode(lua, &v, &mut out, 0)?;
            Ok(lua.create_string(&out)?)
        })?,
    )?;
    js.set(
        "decode",
        lua.create_function(|lua, s: mlua::LuaString| Ok(json_decode(lua, &s.as_bytes())))?,
    )?;
    lua.globals().set("json", js)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Lua;

    fn lua() -> Lua {
        let l = Lua::new();
        l.globals()
            .set("vector3", l.create_function(|_, (x, y, z): (f64, f64, f64)| Ok(format!("{x},{y},{z}"))).unwrap())
            .unwrap();
        l.globals()
            .set("__vimp_makeref", l.create_function(|_, id: String| Ok(format!("ref:{id}"))).unwrap())
            .unwrap();
        l.globals()
            .set("__vimp_reffunc", l.create_function(|_, _f: mlua::Function| Ok("res:1".to_string())).unwrap())
            .unwrap();
        l
    }

    #[test]
    fn msgpack_round_trips_scalars_arrays_maps_and_strings() {
        let l = lua();
        let v: Value = l.load("return {1, 2.5, 'hi', {a = true, b = false}, nil}").eval().unwrap();
        let mut out = Vec::new();
        pack_value(&l, &v, &mut out, 0).unwrap();
        install(&l).unwrap();
        let t = l.load("return function(b) return msgpack.unpack(b) end").eval::<mlua::Function>().unwrap();
        let back: Table = t.call(l.create_string(&out).unwrap()).unwrap();
        assert_eq!(back.raw_get::<i64>(1).unwrap(), 1);
        assert_eq!(back.raw_get::<f64>(2).unwrap(), 2.5);
        assert_eq!(back.raw_get::<String>(3).unwrap(), "hi");
        let inner: Table = back.raw_get(4).unwrap();
        assert!(inner.raw_get::<bool>("a").unwrap());
        assert!(!inner.raw_get::<bool>("b").unwrap());
        assert_eq!(back.raw_len(), 4);
    }

    #[test]
    fn msgpack_pack_args_matches_array_header_and_unpack_args_spreads() {
        let l = lua();
        install(&l).unwrap();
        let vals: MultiValue = l
            .load("local b = msgpack.pack_args(7, 'x', true); return b, msgpack.unpack_args(b)")
            .eval()
            .unwrap();
        let bytes = match &vals[0] {
            Value::String(s) => s.as_bytes().to_vec(),
            other => panic!("{other:?}"),
        };
        assert_eq!(bytes[0], 0x93);
        let got: Vec<String> = vals.iter().skip(1).map(|v| format!("{v:?}")).collect();
        assert_eq!(got, vec!["Integer(7)", "String(\"x\")", "Boolean(true)"]);
        let none: MultiValue = l.load("return msgpack.unpack_args('')").eval().unwrap();
        assert_eq!(none.len(), 0);
        let single: MultiValue = l.load("return msgpack.unpack_args('\\x01')").eval().unwrap();
        assert_eq!(single.len(), 1);
        assert_eq!(single[0], Value::Integer(1));
        let nil_one: Value = l.load("return msgpack.unpack('')").eval().unwrap();
        assert!(matches!(nil_one, Value::Nil));
    }

    #[test]
    fn msgpack_handles_integer_widths_and_bad_input() {
        let l = lua();
        install(&l).unwrap();
        for n in [0i64, 1, 127, 128, 65535, 65536, 4294967295, -1, -32, -33, -2147483648, -2147483649, i64::MAX, i64::MIN] {
            let out: mlua::LuaString = l.load("return function(n) return msgpack.pack(n) end").eval::<mlua::Function>().unwrap().call(n).unwrap();
            let back: i64 = l.load("return function(b) return msgpack.unpack(b) end").eval::<mlua::Function>().unwrap().call(out).unwrap();
            assert_eq!(back, n);
        }
        let err = l.load("return msgpack.unpack('\\xc1')").eval::<Value>();
        assert!(err.is_err());
        let trunc = l.load("return msgpack.unpack('\\x92\\x01')").eval::<Value>();
        assert!(trunc.is_err());
    }

    #[test]
    fn json_encode_matches_client_formatting_rules() {
        let l = lua();
        install(&l).unwrap();
        let enc = |code: &str| -> String {
            let s: mlua::LuaString = l.load(code).eval().unwrap();
            String::from_utf8(s.as_bytes().to_vec()).unwrap()
        };
        assert_eq!(enc("return json.encode(1)"), "1");
        assert_eq!(enc("return json.encode(1.5)"), "1.5");
        assert_eq!(enc("return json.encode(2.0)"), "2");
        assert_eq!(enc("return json.encode(1.0/0.0)"), "null");
        assert_eq!(enc("return json.encode({})"), "[]");
        assert_eq!(enc("return json.encode({1,2,3})"), "[1,2,3]");
        let ab = enc("return json.encode({a = 1, b = 'x'})");
        assert!(ab == "{\"a\":1,\"b\":\"x\"}" || ab == "{\"b\":\"x\",\"a\":1}", "{ab}");
        assert_eq!(enc("return json.encode({a = print})"), "{}");
        assert_eq!(enc("return json.encode({[1] = 'x'})"), "[\"x\"]");
        assert_eq!(enc("return json.encode({[2] = 'x'})"), "{\"2\":\"x\"}");
        assert_eq!(enc("return json.encode('a\\nb\\\"c')"), "\"a\\nb\\\"c\"");
        assert_eq!(enc("return json.encode(1/3)"), "0.33333333333333");
        assert_eq!(enc("return json.encode(1e20)"), "1e+20");
        assert_eq!(enc("return json.encode(1e-5)"), "1e-05");
        assert_eq!(enc("return json.encode({true, false})"), "[true,false]");
        assert_eq!(enc("return json.encode({a = {b = {c = 1}}})"), "{\"a\":{\"b\":{\"c\":1}}}");
        assert_eq!(enc("return json.encode(0/0)"), "null");
    }

    #[test]
    fn json_decode_accepts_trailing_junk_and_returns_nil_on_failure() {
        let l = lua();
        install(&l).unwrap();
        let dec = |s: &str| -> Value { l.load("return function(s) return json.decode(s) end").eval::<mlua::Function>().unwrap().call(s).unwrap() };
        assert!(matches!(dec("null"), Value::Nil));
        assert!(matches!(dec("bad"), Value::Nil));
        assert!(matches!(dec("{\"a\":}"), Value::Nil));
        assert!(matches!(dec("[1,2,]"), Value::Nil));
        assert!(matches!(dec("\"unterminated"), Value::Nil));
        let t: Table = match dec("{\"a\":1,\"b\":[true,null,\"x\"]} trailing") {
            Value::Table(t) => t,
            other => panic!("{other:?}"),
        };
        assert_eq!(t.raw_get::<i64>("a").unwrap(), 1);
        let b: Table = t.raw_get("b").unwrap();
        assert!(b.raw_get::<bool>(1).unwrap());
        assert!(matches!(b.raw_get::<Value>(2).unwrap(), Value::Nil));
        assert_eq!(b.raw_get::<String>(3).unwrap(), "x");
        assert_eq!(b.raw_get::<Value>(2).unwrap(), Value::Nil);
        let num: Table = match dec("{\"1\":2.5,\"\\u00e9\":\"\\u0041\"}") {
            Value::Table(t) => t,
            other => panic!("{other:?}"),
        };
        assert_eq!(num.raw_get::<f64>("1").unwrap(), 2.5);
        let s: mlua::LuaString = num.raw_get("\u{e9}").unwrap();
        assert_eq!(s.as_bytes().as_ref(), b"A");
        let big: Value = dec("99999999999999999999");
        assert!(matches!(big, Value::Integer(i64::MAX)));
        let arr: Table = match dec("[1,2]") { Value::Table(t) => t, _ => panic!() };
        assert_eq!(arr.raw_len(), 2);
        let nested: Table = match dec("{\"a\":{\"b\":1}}") { Value::Table(t) => t, _ => panic!() };
        let inner: Table = nested.raw_get("a").unwrap();
        assert_eq!(inner.raw_get::<i64>("b").unwrap(), 1);
        assert!(matches!(dec("[1 2]"), Value::Nil));
        assert!(matches!(dec("{\"a\" 1}"), Value::Nil));
        assert!(matches!(dec("tru"), Value::Nil));
    }
}
