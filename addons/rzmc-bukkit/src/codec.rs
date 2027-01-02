use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub struct Loc {
    pub world: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

pub fn tag(s: &str) -> char {
    s.chars().next().unwrap_or('n')
}

pub fn body(s: &str) -> &str {
    let mut it = s.chars();
    it.next();
    it.as_str()
}

pub fn is_null(s: &str) -> bool {
    s.is_empty() || s == "n"
}

pub fn boolean(s: &str) -> Option<bool> {
    match tag(s) {
        'z' => Some(body(s) == "1"),
        'i' | 'l' => body(s).parse::<i64>().ok().map(|v| v != 0),
        _ => None,
    }
}

pub fn int(s: &str) -> Option<i32> {
    match tag(s) {
        'i' | 'l' | 's' => body(s).parse::<i64>().ok().map(|v| v as i32),
        'd' | 'f' => body(s).parse::<f64>().ok().map(|v| v as i32),
        _ => None,
    }
}

pub fn long(s: &str) -> Option<i64> {
    match tag(s) {
        'i' | 'l' | 's' => body(s).parse::<i64>().ok(),
        'd' | 'f' => body(s).parse::<f64>().ok().map(|v| v as i64),
        _ => None,
    }
}

pub fn double(s: &str) -> Option<f64> {
    match tag(s) {
        'i' | 'l' | 'd' | 'f' | 's' => body(s).parse::<f64>().ok(),
        _ => None,
    }
}

pub fn float(s: &str) -> Option<f32> {
    double(s).map(|v| v as f32)
}

pub fn string(s: &str) -> Option<&str> {
    match tag(s) {
        's' => Some(body(s)),
        _ => None,
    }
}

pub fn uuid(s: &str) -> Option<Uuid> {
    match tag(s) {
        'E' | 'u' => Uuid::parse_str(body(s)).ok(),
        _ => Uuid::parse_str(s).ok(),
    }
}

pub fn location(s: &str) -> Option<Loc> {
    if tag(s) != 'L' {
        return None;
    }
    let p: Vec<&str> = body(s).split('|').collect();
    if p.len() < 6 {
        return None;
    }
    Some(Loc { world: p[0].to_owned(), x: p[1].parse().ok()?, y: p[2].parse().ok()?, z: p[3].parse().ok()?, yaw: p[4].parse().ok()?, pitch: p[5].parse().ok()? })
}

pub fn vector(s: &str) -> Option<[f64; 3]> {
    if tag(s) != 'V' {
        return None;
    }
    let p: Vec<&str> = body(s).split('|').collect();
    if p.len() < 3 {
        return None;
    }
    Some([p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?])
}

pub fn material(s: &str) -> Option<&str> {
    match tag(s) {
        'M' | 'K' => Some(body(s)),
        _ => None,
    }
}

pub fn key(s: &str) -> Option<&str> {
    match tag(s) {
        'K' | 'M' | 's' => Some(body(s)),
        _ => None,
    }
}

pub fn enum_name(s: &str) -> Option<&str> {
    match tag(s) {
        'e' => {
            let b = body(s);
            Some(b.split_once('.').map(|(_, n)| n).unwrap_or(b))
        }
        's' => Some(body(s)),
        _ => None,
    }
}

pub fn item(s: &str) -> Option<&str> {
    match tag(s) {
        'I' => Some(body(s)),
        _ => None,
    }
}

pub fn list(s: &str) -> Vec<String> {
    if tag(s) != 'A' {
        return Vec::new();
    }
    serde_json::from_str::<Vec<String>>(body(s)).unwrap_or_default()
}

pub fn ret_bool(v: bool) -> Option<String> {
    Some(if v { "z1" } else { "z0" }.to_owned())
}

pub fn ret_int(v: i64) -> Option<String> {
    Some(format!("i{v}"))
}

pub fn ret_long(v: i64) -> Option<String> {
    Some(format!("l{v}"))
}

pub fn ret_double(v: f64) -> Option<String> {
    Some(format!("d{v}"))
}

pub fn ret_float(v: f32) -> Option<String> {
    Some(format!("f{v}"))
}

pub fn ret_str(v: &str) -> Option<String> {
    Some(format!("s{v}"))
}

pub fn ret_entity(v: Uuid) -> Option<String> {
    Some(format!("E{v}"))
}

pub fn ret_world(v: &str) -> Option<String> {
    Some(format!("w{v}"))
}

pub fn ret_loc(l: &Loc) -> Option<String> {
    Some(format!("L{}|{}|{}|{}|{}|{}", l.world, l.x, l.y, l.z, l.yaw, l.pitch))
}

pub fn ret_vec(v: [f64; 3]) -> Option<String> {
    Some(format!("V{}|{}|{}", v[0], v[1], v[2]))
}

pub fn ret_item(json: &str) -> Option<String> {
    Some(format!("I{json}"))
}

pub fn ret_comp(json: &str) -> Option<String> {
    Some(format!("C{json}"))
}

pub fn ret_key(k: &str) -> Option<String> {
    Some(format!("K{k}"))
}

pub fn ret_enum(class: &str, name: &str) -> Option<String> {
    Some(format!("e{class}.{name}"))
}

pub fn ret_list(items: &[String]) -> Option<String> {
    Some(format!("A{}", serde_json::to_string(items).unwrap_or_else(|_| "[]".to_owned())))
}

pub fn ret_unit() -> Option<String> {
    Some(String::new())
}

pub fn ret_null() -> Option<String> {
    Some("n".to_owned())
}
