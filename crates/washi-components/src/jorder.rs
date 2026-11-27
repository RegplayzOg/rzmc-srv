pub fn java_string_hash(s: &str) -> u32 {
    let mut h: u32 = 0;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as u32);
    }
    h
}

pub fn iteration_order(keys: &[&str]) -> Vec<usize> {
    let mut n: usize = 16;
    while keys.len() * 4 > n * 3 {
        n *= 2;
    }
    let mut idx: Vec<(usize, usize)> = keys
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let h = java_string_hash(k);
            let spread = h ^ (h >> 16);
            ((spread as usize) & (n - 1), i)
        })
        .collect();
    idx.sort();
    idx.into_iter().map(|(_, i)| i).collect()
}
