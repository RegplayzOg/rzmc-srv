use washi_nbt::{Compound, List, Tag};

struct P<'a> {
    b: &'a [u8],
    i: usize,
}

pub fn parse(s: &str) -> Option<Tag> {
    let mut p = P { b: s.as_bytes(), i: 0 };
    p.ws();
    let t = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return None;
    }
    Some(t)
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && (self.b[self.i] as char).is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn quoted(&mut self) -> Option<String> {
        let q = self.peek()?;
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = self.peek()?;
            self.i += 1;
            if c == b'\\' {
                let e = self.peek()?;
                self.i += 1;
                match e {
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b's' => out.push(b' '),
                    b't' => out.push(b'\t'),
                    b'\\' | b'\'' | b'"' => out.push(e),
                    b'x' | b'u' | b'U' => {
                        let n = match e {
                            b'x' => 2,
                            b'u' => 4,
                            _ => 8,
                        };
                        let h = std::str::from_utf8(self.b.get(self.i..self.i + n)?).ok()?;
                        let cp = u32::from_str_radix(h, 16).ok()?;
                        self.i += n;
                        let ch = char::from_u32(cp)?;
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    }
                    _ => return None,
                }
            } else if c == q {
                break;
            } else {
                out.push(c);
            }
        }
        String::from_utf8(out).ok()
    }

    fn unquoted(&mut self) -> Option<String> {
        let st = self.i;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'+') {
                self.i += 1;
            } else {
                break;
            }
        }
        if self.i == st {
            return None;
        }
        Some(String::from_utf8_lossy(&self.b[st..self.i]).into_owned())
    }

    fn key(&mut self) -> Option<String> {
        self.ws();
        match self.peek()? {
            b'"' | b'\'' => self.quoted(),
            _ => self.unquoted(),
        }
    }

    fn value(&mut self, depth: u32) -> Option<Tag> {
        if depth > 512 {
            return None;
        }
        self.ws();
        match self.peek()? {
            b'{' => {
                self.i += 1;
                let mut c = Compound::new();
                if self.eat(b'}') {
                    return Some(Tag::Compound(c));
                }
                loop {
                    let k = self.key()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    let v = self.value(depth + 1)?;
                    c.insert(k, v);
                    if self.eat(b',') {
                        if self.eat(b'}') {
                            return Some(Tag::Compound(c));
                        }
                        continue;
                    }
                    if self.eat(b'}') {
                        return Some(Tag::Compound(c));
                    }
                    return None;
                }
            }
            b'[' => {
                self.i += 1;
                self.ws();
                let arr = match (self.b.get(self.i), self.b.get(self.i + 1)) {
                    (Some(t @ (b'B' | b'I' | b'L')), Some(b';')) => Some(*t),
                    _ => None,
                };
                if arr.is_some() {
                    self.i += 2;
                }
                let mut items: Vec<Tag> = Vec::new();
                if !self.eat(b']') {
                    loop {
                        items.push(self.value(depth + 1)?);
                        if self.eat(b',') {
                            if self.eat(b']') {
                                break;
                            }
                            continue;
                        }
                        if self.eat(b']') {
                            break;
                        }
                        return None;
                    }
                }
                match arr {
                    Some(b'B') => items
                        .iter()
                        .map(|t| if let Tag::Byte(v) = t { Some(*v) } else { None })
                        .collect::<Option<Vec<_>>>()
                        .map(Tag::ByteArray),
                    Some(b'I') => items
                        .iter()
                        .map(|t| if let Tag::Int(v) = t { Some(*v) } else { None })
                        .collect::<Option<Vec<_>>>()
                        .map(Tag::IntArray),
                    Some(_) => items
                        .iter()
                        .map(|t| if let Tag::Long(v) = t { Some(*v) } else { None })
                        .collect::<Option<Vec<_>>>()
                        .map(Tag::LongArray),
                    None => List::from_vec(items).ok().map(Tag::List),
                }
            }
            b'"' | b'\'' => self.quoted().map(Tag::String),
            _ => {
                let w = self.unquoted()?;
                Some(scalar(&w))
            }
        }
    }
}

fn scalar(w: &str) -> Tag {
    match w {
        "true" => return Tag::Byte(1),
        "false" => return Tag::Byte(0),
        _ => {}
    }
    let (body, suffix) = match w.as_bytes().last() {
        Some(c) if c.is_ascii_alphabetic() => (&w[..w.len() - 1], Some(c.to_ascii_lowercase())),
        _ => (w, None),
    };
    let is_int = {
        let t = body.strip_prefix(['-', '+']).unwrap_or(body);
        !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit() || c == b'_')
    };
    let clean: String = body.chars().filter(|c| *c != '_').collect();
    let clean = clean.strip_prefix('+').unwrap_or(&clean).to_owned();
    let parsed = match suffix {
        Some(b'b') if is_int => clean.parse::<i64>().ok().filter(|v| (-128..=255).contains(v)).map(|v| Tag::Byte(v as i8)),
        Some(b's') if is_int => clean.parse::<i64>().ok().filter(|v| (-32768..=65535).contains(v)).map(|v| Tag::Short(v as i16)),
        Some(b'l') if is_int => clean.parse::<i64>().ok().map(Tag::Long),
        Some(b'f') => clean.parse::<f32>().ok().filter(|_| !body.is_empty()).map(Tag::Float),
        Some(b'd') => clean.parse::<f64>().ok().filter(|_| !body.is_empty()).map(Tag::Double),
        None if is_int => clean.parse::<i32>().ok().map(Tag::Int),
        None => {
            let looks = body.bytes().any(|c| c.is_ascii_digit()) && body.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'-' | b'+'));
            if looks { clean.parse::<f64>().ok().map(Tag::Double) } else { None }
        }
        _ => None,
    };
    parsed.unwrap_or_else(|| Tag::String(w.to_owned()))
}
