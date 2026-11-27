use washi_nbt::Tag;

fn digits_exp(s: &str) -> (String, i32) {
    let (mant, exp) = s.split_once('e').unwrap_or((s, "0"));
    let neg = mant.starts_with('-');
    let m = mant.trim_start_matches('-');
    let digits: String = m.chars().filter(|c| *c != '.').collect();
    let _ = neg;
    (digits, exp.parse().unwrap_or(0))
}

fn java_float_string(neg: bool, digits: &str, exp: i32) -> String {
    let sign = if neg { "-" } else { "" };
    let d = digits.trim_end_matches('0');
    let d = if d.is_empty() { "0" } else { d };
    if (-3..7).contains(&exp) {
        if exp >= 0 {
            let int_len = exp as usize + 1;
            let mut ip = String::new();
            let mut fp = String::new();
            for (i, c) in d.chars().enumerate() {
                if i < int_len {
                    ip.push(c);
                } else {
                    fp.push(c);
                }
            }
            while ip.len() < int_len {
                ip.push('0');
            }
            if fp.is_empty() {
                fp.push('0');
            }
            format!("{sign}{ip}.{fp}")
        } else {
            let zeros = (-exp - 1) as usize;
            format!("{sign}0.{}{}", "0".repeat(zeros), d)
        }
    } else {
        let first = &d[..1];
        let rest = if d.len() > 1 { &d[1..] } else { "0" };
        format!("{sign}{first}.{rest}E{exp}")
    }
}

pub fn java_f64(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let (digits, exp) = digits_exp(&format!("{:e}", v.abs()));
    java_float_string(v < 0.0, &digits, exp)
}

pub fn java_f32(v: f32) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let (digits, exp) = digits_exp(&format!("{:e}", v.abs()));
    java_float_string(v < 0.0, &digits, exp)
}

pub fn quote_and_escape(input: &str) -> String {
    let mut out = String::new();
    let mut quote = '\0';
    for c in input.chars() {
        if c == '\\' {
            out.push_str("\\\\");
        } else if c == '"' || c == '\'' {
            if quote == '\0' {
                quote = if c == '"' { '\'' } else { '"' };
            }
            if quote == c {
                out.push('\\');
            }
            out.push(c);
        } else {
            out.push(c);
        }
    }
    if quote == '\0' {
        quote = '"';
    }
    format!("{quote}{out}{quote}")
}

fn simple_key(k: &str) -> bool {
    !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
}

pub fn to_snbt(t: &Tag) -> String {
    let mut out = String::new();
    write(t, &mut out);
    out
}

fn write(t: &Tag, out: &mut String) {
    match t {
        Tag::Byte(v) => out.push_str(&format!("{v}b")),
        Tag::Short(v) => out.push_str(&format!("{v}s")),
        Tag::Int(v) => out.push_str(&v.to_string()),
        Tag::Long(v) => out.push_str(&format!("{v}L")),
        Tag::Float(v) => {
            out.push_str(&java_f32(*v));
            out.push('f');
        }
        Tag::Double(v) => {
            out.push_str(&java_f64(*v));
            out.push('d');
        }
        Tag::String(s) => out.push_str(&quote_and_escape(s)),
        Tag::ByteArray(a) => {
            out.push_str("[B;");
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{v}B"));
            }
            out.push(']');
        }
        Tag::IntArray(a) => {
            out.push_str("[I;");
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&v.to_string());
            }
            out.push(']');
        }
        Tag::LongArray(a) => {
            out.push_str("[L;");
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{v}L"));
            }
            out.push(']');
        }
        Tag::List(l) => {
            out.push('[');
            for (i, v) in l.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(v, out);
            }
            out.push(']');
        }
        Tag::Compound(c) => {
            let mut keys: Vec<&str> = c.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if simple_key(k) {
                    out.push_str(k);
                } else {
                    out.push_str(&quote_and_escape(k));
                }
                out.push(':');
                if let Some(v) = c.get(k) {
                    write(v, out);
                }
            }
            out.push('}');
        }
    }
}
