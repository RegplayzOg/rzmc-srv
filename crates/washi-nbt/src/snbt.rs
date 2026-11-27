use std::fmt::{self, Display, Formatter, Write};

use crate::compound::Compound;
use crate::list::List;
use crate::tag::Tag;

fn float_text(text: String) -> String {
    match text.as_str() {
        "NaN" => return text,
        "inf" => return "Infinity".to_owned(),
        "-inf" => return "-Infinity".to_owned(),
        _ => {}
    }
    match text.split_once('e') {
        Some((mantissa, exp)) => {
            let mantissa = if mantissa.contains('.') {
                mantissa.to_owned()
            } else {
                format!("{mantissa}.0")
            };
            format!("{mantissa}E{exp}")
        }
        None => text,
    }
}

fn write_quoted(f: &mut Formatter<'_>, s: &str) -> fmt::Result {
    let quote = if s.contains('"') && !s.contains('\'') {
        '\''
    } else {
        '"'
    };
    f.write_char(quote)?;
    for c in s.chars() {
        if c == '\\' || c == quote {
            f.write_char('\\')?;
        }
        f.write_char(c)?;
    }
    f.write_char(quote)
}

fn is_simple_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
}

fn write_joined<T>(
    f: &mut Formatter<'_>,
    items: &[T],
    mut each: impl FnMut(&mut Formatter<'_>, &T) -> fmt::Result,
) -> fmt::Result {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            f.write_char(',')?;
        }
        each(f, item)?;
    }
    Ok(())
}

impl Display for List {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_char('[')?;
        write_joined(f, self.as_slice(), |f, tag| write!(f, "{tag}"))?;
        f.write_char(']')
    }
}

impl Display for Compound {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_char('{')?;
        for (i, (key, value)) in self.iter().enumerate() {
            if i > 0 {
                f.write_char(',')?;
            }
            if is_simple_key(key) {
                f.write_str(key)?;
            } else {
                write_quoted(f, key)?;
            }
            f.write_char(':')?;
            write!(f, "{value}")?;
        }
        f.write_char('}')
    }
}

impl Display for Tag {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Tag::Byte(v) => write!(f, "{v}b"),
            Tag::Short(v) => write!(f, "{v}s"),
            Tag::Int(v) => write!(f, "{v}"),
            Tag::Long(v) => write!(f, "{v}L"),
            Tag::Float(v) => write!(f, "{}f", float_text(format!("{v:?}"))),
            Tag::Double(v) => write!(f, "{}d", float_text(format!("{v:?}"))),
            Tag::ByteArray(v) => {
                f.write_str("[B;")?;
                write_joined(f, v, |f, x| write!(f, "{x}B"))?;
                f.write_char(']')
            }
            Tag::String(v) => write_quoted(f, v),
            Tag::List(v) => v.fmt(f),
            Tag::Compound(v) => v.fmt(f),
            Tag::IntArray(v) => {
                f.write_str("[I;")?;
                write_joined(f, v, |f, x| write!(f, "{x}"))?;
                f.write_char(']')
            }
            Tag::LongArray(v) => {
                f.write_str("[L;")?;
                write_joined(f, v, |f, x| write!(f, "{x}L"))?;
                f.write_char(']')
            }
        }
    }
}
