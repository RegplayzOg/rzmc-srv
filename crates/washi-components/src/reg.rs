use washi_data::latest::{registries, synced, tags};

pub fn full_name(registry: &str) -> String {
    if registry.contains(':') {
        registry.to_owned()
    } else {
        format!("minecraft:{registry}")
    }
}

pub trait Remap: Sync {
    fn id_of(&self, registry: &str, name: &str) -> Option<u32>;
    fn name_of(&self, registry: &str, id: u32) -> Option<&'static str>;
}

thread_local! {
    static SRC: std::cell::Cell<Option<&'static dyn Remap>> = const { std::cell::Cell::new(None) };
    static DST: std::cell::Cell<Option<&'static dyn Remap>> = const { std::cell::Cell::new(None) };
}

pub fn with_source<T>(view: &'static dyn Remap, f: impl FnOnce() -> T) -> T {
    let prev = SRC.with(|c| c.replace(Some(view)));
    let out = f();
    SRC.with(|c| c.set(prev));
    out
}

pub fn with_target<T>(view: &'static dyn Remap, f: impl FnOnce() -> T) -> T {
    let prev = DST.with(|c| c.replace(Some(view)));
    let out = f();
    DST.with(|c| c.set(prev));
    out
}

static EXTRA: std::sync::RwLock<Vec<(String, Vec<&'static str>)>> = std::sync::RwLock::new(Vec::new());
static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());

fn intern(name: &str) -> &'static str {
    let mut all = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = all.iter().find(|n| **n == name) {
        return n;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    all.push(leaked);
    leaked
}

pub fn set_extra(registry: &str, names: &[String]) {
    let r = full_name(registry);
    let list: Vec<&'static str> = names.iter().map(|n| intern(n)).collect();
    let mut w = EXTRA.write().unwrap_or_else(|e| e.into_inner());
    w.retain(|(k, _)| *k != r);
    if !list.is_empty() {
        w.push((r, list));
    }
}

fn static_len(r: &str) -> usize {
    synced::registry(r).map(|s| s.entries.len()).or_else(|| registries::registry(r).map(|x| x.len())).unwrap_or(0)
}

pub fn extra_id_of(registry: &str, name: &str) -> Option<u32> {
    let r = full_name(registry);
    let w = EXTRA.read().unwrap_or_else(|e| e.into_inner());
    let list = &w.iter().find(|(k, _)| *k == r)?.1;
    let at = list.iter().position(|n| *n == name)?;
    Some((static_len(&r) + at) as u32)
}

pub fn extra_name_of(registry: &str, id: u32) -> Option<&'static str> {
    let r = full_name(registry);
    let base = static_len(&r);
    let w = EXTRA.read().unwrap_or_else(|e| e.into_inner());
    let list = &w.iter().find(|(k, _)| *k == r)?.1;
    list.get((id as usize).checked_sub(base)?).copied()
}

pub fn extra_len(registry: &str) -> usize {
    let r = full_name(registry);
    let w = EXTRA.read().unwrap_or_else(|e| e.into_inner());
    w.iter().find(|(k, _)| *k == r).map_or(0, |(_, l)| l.len())
}

pub fn id_of(registry: &str, name: &str) -> Option<u32> {
    if let Some(v) = DST.with(|c| c.get()) {
        return v.id_of(&full_name(registry), name);
    }
    let r = full_name(registry);
    synced::id_of(&r, name).or_else(|| registries::id_of(&r, name)).or_else(|| extra_id_of(&r, name))
}

pub fn name_of(registry: &str, id: u32) -> Option<&'static str> {
    if let Some(v) = SRC.with(|c| c.get()) {
        return v.name_of(&full_name(registry), id);
    }
    let r = full_name(registry);
    if synced::registry(&r).is_some() {
        return synced::name_of(&r, id).or_else(|| extra_name_of(&r, id));
    }
    registries::name_of(&r, id)
}

pub fn len_of(registry: &str) -> usize {
    let r = full_name(registry);
    if let Some(s) = synced::registry(&r) {
        return s.entries.len() + extra_len(&r);
    }
    registries::registry(&r).map(|x| x.len()).unwrap_or(0)
}

pub fn tag_exists(registry: &str, tag: &str) -> bool {
    let r = full_name(registry);
    tags::get(&r, tag).is_some()
}

pub fn parse_identifier(s: &str) -> Option<String> {
    let (ns, path) = match s.find(':') {
        Some(0) => ("minecraft", &s[1..]),
        Some(i) => (&s[..i], &s[i + 1..]),
        None => ("minecraft", s),
    };
    let ns_ok = !ns.is_empty() && ns.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'));
    let path_ok = path.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'/'));
    if !ns_ok || !path_ok {
        return None;
    }
    Some(format!("{ns}:{path}"))
}
