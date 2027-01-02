use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub main: String,
    pub description: String,
    pub authors: Vec<String>,
    pub depend: Vec<String>,
    pub paper: bool,
}

pub fn read_jar(path: &Path) -> Option<Manifest> {
    let file = std::fs::File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    for (entry, paper) in [("paper-plugin.yml", true), ("plugin.yml", false)] {
        if let Ok(mut f) = archive.by_name(entry) {
            let mut text = String::new();
            f.read_to_string(&mut text).ok()?;
            let mut m = parse(&text);
            m.paper = paper;
            if m.name.is_empty() {
                return None;
            }
            return Some(m);
        }
    }
    None
}

fn unquote(value: &str) -> String {
    let v = value.trim();
    let v = v.split(" #").next().unwrap_or(v).trim();
    let bytes = v.as_bytes();
    if bytes.len() >= 2 && (bytes[0] == b'"' || bytes[0] == b'\'') && bytes[bytes.len() - 1] == bytes[0] {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

fn inline_list(value: &str) -> Vec<String> {
    let v = value.trim();
    let inner = v.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(v);
    inner.split(',').map(unquote).filter(|s| !s.is_empty()).collect()
}

pub fn parse(text: &str) -> Manifest {
    let mut m = Manifest::default();
    let mut list_key: Option<String> = None;
    for raw in text.lines() {
        let line = raw.trim_end();
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        let trimmed = line.trim_start();
        if indented || trimmed.starts_with("- ") {
            if let (Some(key), Some(item)) = (&list_key, trimmed.strip_prefix("- ")) {
                let item = unquote(item);
                match key.as_str() {
                    "authors" => m.authors.push(item),
                    "depend" => m.depend.push(item),
                    _ => {}
                }
            }
            continue;
        }
        list_key = None;
        let Some((key, value)) = line.split_once(':') else { continue };
        let key = key.trim();
        let value = value.trim();
        match key {
            "name" => m.name = unquote(value),
            "version" => m.version = unquote(value),
            "main" => m.main = unquote(value),
            "description" => m.description = unquote(value),
            "author" => m.authors.push(unquote(value)),
            "authors" | "depend" => {
                if value.is_empty() {
                    list_key = Some(key.to_string());
                } else {
                    let items = inline_list(value);
                    if key == "authors" {
                        m.authors.extend(items);
                    } else {
                        m.depend.extend(items);
                    }
                }
            }
            _ => {}
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_plugin_yml() {
        let m = parse("name: Demo\nversion: '1.2'\nmain: a.B\nauthor: Me\ndepend: [X, Y]\nauthors:\n  - A\n  - B\ncommands:\n  hello:\n    usage: /hello\n");
        assert_eq!(m.name, "Demo");
        assert_eq!(m.version, "1.2");
        assert_eq!(m.main, "a.B");
        assert_eq!(m.authors, vec!["Me", "A", "B"]);
        assert_eq!(m.depend, vec!["X", "Y"]);
    }
}
