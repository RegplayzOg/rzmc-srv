use washi_nbt::{Compound, List, Tag};

pub fn plain(s: &str) -> Tag {
    Tag::String(s.to_owned())
}

pub fn empty() -> Tag {
    Tag::String(String::new())
}

pub fn styled(text: &str, style: &[(&str, Tag)]) -> Tag {
    if style.is_empty() {
        return plain(text);
    }
    let mut c = Compound::new();
    c.insert("text", Tag::String(text.to_owned()));
    for (k, v) in style {
        c.insert(*k, v.clone());
    }
    Tag::Compound(c)
}

pub fn colored(text: &str, color: &str) -> Tag {
    styled(text, &[("color", Tag::String(color.to_owned()))])
}

pub fn italic(text: &str, value: bool) -> Tag {
    styled(text, &[("italic", Tag::Byte(value as i8))])
}

pub fn translate(key: &str, args: &[Tag]) -> Tag {
    let mut c = Compound::new();
    c.insert("translate", Tag::String(key.to_owned()));
    if !args.is_empty() {
        let mut l = List::new();
        for a in args {
            if l.push(a.clone()).is_err() {
                break;
            }
        }
        c.insert("with", Tag::List(l));
    }
    Tag::Compound(c)
}

pub fn with_extra(parent: &Tag, extra: &[Tag]) -> Tag {
    if extra.is_empty() {
        return parent.clone();
    }
    let mut c = match parent {
        Tag::String(s) => {
            let mut c = Compound::new();
            c.insert("text", Tag::String(s.clone()));
            c
        }
        Tag::Compound(c) => c.clone(),
        _ => return parent.clone(),
    };
    let mut l = match c.get("extra") {
        Some(Tag::List(l)) => l.clone(),
        _ => List::new(),
    };
    for e in extra {
        if l.push(e.clone()).is_err() {
            break;
        }
    }
    c.insert("extra", Tag::List(l));
    Tag::Compound(c)
}

pub fn as_plain_string(t: &Tag) -> Option<String> {
    match t {
        Tag::String(s) => Some(s.clone()),
        Tag::Compound(c) => {
            let mut out = c.get_string("text")?.to_owned();
            if let Some(Tag::List(l)) = c.get("extra") {
                for e in l.iter() {
                    out.push_str(&as_plain_string(e)?);
                }
            }
            Some(out)
        }
        _ => None,
    }
}
