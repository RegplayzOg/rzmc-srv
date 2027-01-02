use pumpkin_nbt::compound::NbtCompound;
use pumpkin_nbt::tag::NbtTag;

struct Parser<'a> {
    s: &'a [u8],
    p: usize,
}

pub fn parse(text: &str) -> Option<NbtTag> {
    let mut p = Parser { s: text.as_bytes(), p: 0 };
    p.ws();
    p.value()
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.p < self.s.len() && self.s[self.p].is_ascii_whitespace() {
            self.p += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.p).copied()
    }

    fn value(&mut self) -> Option<NbtTag> {
        self.ws();
        match self.peek()? {
            b'{' => self.compound(),
            b'[' => self.list(),
            b'"' | b'\'' => Some(NbtTag::String(self.quoted()?.into_boxed_str())),
            _ => {
                let start = self.p;
                while self.p < self.s.len() && !b",]}: \t\r\n".contains(&self.s[self.p]) {
                    self.p += 1;
                }
                Some(scalar(std::str::from_utf8(&self.s[start..self.p]).ok()?))
            }
        }
    }

    fn quoted(&mut self) -> Option<String> {
        let q = self.peek()?;
        self.p += 1;
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            self.p += 1;
            if c == b'\\' {
                let escaped = self.peek()?;
                self.p += 1;
                match escaped {
                    b'n' => out.push(b'\n'),
                    b't' => out.push(b'\t'),
                    b'r' => out.push(b'\r'),
                    b'u' => {
                        let hex = std::str::from_utf8(self.s.get(self.p..self.p + 4)?).ok()?;
                        let c = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
                        out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                        self.p += 4;
                    }
                    other => out.push(other),
                }
            } else if c == q {
                return String::from_utf8(out).ok();
            } else {
                out.push(c);
            }
        }
        None
    }

    fn key(&mut self) -> Option<String> {
        self.ws();
        match self.peek()? {
            b'"' | b'\'' => self.quoted(),
            _ => {
                let start = self.p;
                while self.p < self.s.len() && !b": \t\r\n,}".contains(&self.s[self.p]) {
                    self.p += 1;
                }
                Some(std::str::from_utf8(&self.s[start..self.p]).ok()?.to_string())
            }
        }
    }

    fn compound(&mut self) -> Option<NbtTag> {
        self.p += 1;
        let mut c = NbtCompound::new();
        loop {
            self.ws();
            if self.peek()? == b'}' {
                self.p += 1;
                return Some(NbtTag::Compound(c));
            }
            let k = self.key()?;
            self.ws();
            if self.peek()? != b':' {
                return None;
            }
            self.p += 1;
            let v = self.value()?;
            c.put(&k, v);
            self.ws();
            if self.peek()? == b',' {
                self.p += 1;
            }
        }
    }

    fn list(&mut self) -> Option<NbtTag> {
        self.p += 1;
        self.ws();
        let mut kind = None;
        if self.s.get(self.p + 1) == Some(&b';') && matches!(self.peek()?, b'B' | b'I' | b'L') {
            kind = Some(self.peek()?);
            self.p += 2;
        }
        let mut items = Vec::new();
        loop {
            self.ws();
            if self.peek()? == b']' {
                self.p += 1;
                break;
            }
            items.push(self.value()?);
            self.ws();
            if self.peek()? == b',' {
                self.p += 1;
            }
        }
        Some(match kind {
            Some(b'B') => NbtTag::ByteArray(items.iter().map(|t| as_i64(t) as i8).collect()),
            Some(b'I') => NbtTag::IntArray(items.iter().map(|t| as_i64(t) as i32).collect()),
            Some(_) => NbtTag::LongArray(items.iter().map(as_i64).collect()),
            None => NbtTag::List(items),
        })
    }
}

fn as_i64(t: &NbtTag) -> i64 {
    match t {
        NbtTag::Byte(v) => i64::from(*v),
        NbtTag::Short(v) => i64::from(*v),
        NbtTag::Int(v) => i64::from(*v),
        NbtTag::Long(v) => *v,
        _ => 0,
    }
}

fn scalar(t: &str) -> NbtTag {
    match t {
        "true" => return NbtTag::Byte(1),
        "false" => return NbtTag::Byte(0),
        _ => {}
    }
    let (num, suffix) = match t.char_indices().last() {
        Some((i, c)) if c.is_ascii_alphabetic() => (&t[..i], Some(c.to_ascii_lowercase())),
        _ => (t, None),
    };
    let parsed = match suffix {
        Some('b') => num.parse::<i8>().ok().map(NbtTag::Byte),
        Some('s') => num.parse::<i16>().ok().map(NbtTag::Short),
        Some('l') => num.parse::<i64>().ok().map(NbtTag::Long),
        Some('f') => num.parse::<f32>().ok().map(NbtTag::Float),
        Some('d') => num.parse::<f64>().ok().map(NbtTag::Double),
        Some(_) => None,
        None => t.parse::<i32>().ok().map(NbtTag::Int).or_else(|| t.parse::<f64>().ok().filter(|_| t.contains('.')).map(NbtTag::Double)),
    };
    parsed.unwrap_or_else(|| NbtTag::String(t.to_string().into_boxed_str()))
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn key(k: &str) -> String {
    if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+')) {
        k.to_string()
    } else {
        quote(k)
    }
}

pub fn write(tag: &NbtTag) -> String {
    match tag {
        NbtTag::End => String::new(),
        NbtTag::Byte(v) => format!("{v}b"),
        NbtTag::Short(v) => format!("{v}s"),
        NbtTag::Int(v) => v.to_string(),
        NbtTag::Long(v) => format!("{v}L"),
        NbtTag::Float(v) => format!("{v:?}f"),
        NbtTag::Double(v) => format!("{v:?}d"),
        NbtTag::ByteArray(a) => format!("[B;{}]", a.iter().map(|v| format!("{v}b")).collect::<Vec<_>>().join(",")),
        NbtTag::IntArray(a) => format!("[I;{}]", a.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")),
        NbtTag::LongArray(a) => format!("[L;{}]", a.iter().map(|v| format!("{v}L")).collect::<Vec<_>>().join(",")),
        NbtTag::String(s) => quote(s),
        NbtTag::List(l) => format!("[{}]", l.iter().map(write).collect::<Vec<_>>().join(",")),
        NbtTag::Compound(c) => {
            let mut keys: Vec<&Box<str>> = c.child_tags.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.into_iter().map(|k| format!("{}:{}", key(k), write(&c.child_tags[k]))).collect::<Vec<_>>().join(","))
        }
    }
}
