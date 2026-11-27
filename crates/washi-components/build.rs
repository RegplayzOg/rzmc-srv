use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

fn be16(b: &[u8], p: usize) -> usize {
    u16::from_be_bytes([b[p], b[p + 1]]) as usize
}

fn be32(b: &[u8], p: usize) -> usize {
    u32::from_be_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]) as usize
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let src = manifest
        .join("../../.cache/data/26.3/generated/extracted/item_components.nbt");
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed=build.rs");
    let mut blobs: Vec<u8> = Vec::new();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut items: Vec<(usize, usize)> = Vec::new();
    let mut entries: Vec<(u16, usize)> = Vec::new();
    match fs::read(&src) {
        Ok(data) if data.len() >= 8 && be32(&data, 0) == 0x5743_4446 => {
            let mut dedup: HashMap<Vec<u8>, usize> = HashMap::new();
            let count = be32(&data, 4);
            let mut p = 8;
            for _ in 0..count {
                let n = be16(&data, p);
                p += 2;
                let start = entries.len();
                let mut local: Vec<(u16, usize)> = Vec::with_capacity(n);
                for _ in 0..n {
                    let id = be16(&data, p) as u16;
                    let len = be32(&data, p + 2);
                    let bytes = data[p + 6..p + 6 + len].to_vec();
                    p += 6 + len;
                    let idx = *dedup.entry(bytes.clone()).or_insert_with(|| {
                        let off = blobs.len();
                        blobs.extend_from_slice(&bytes);
                        ranges.push((off, bytes.len()));
                        ranges.len() - 1
                    });
                    local.push((id, idx));
                }
                local.sort_by_key(|e| e.0);
                entries.extend(local);
                items.push((start, entries.len()));
            }
        }
        _ => {
            println!(
                "cargo:warning=washi-components: default component table missing at {}; run: bash tools/inventory-harness/run.sh dev.washi.harness.comp.DumpDefaults <that path> (default components will be empty)",
                src.display()
            );
        }
    }
    fs::write(out.join("defaults_blob.bin"), &blobs).unwrap();
    let mut s = String::new();
    writeln!(s, "pub static BLOB: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/defaults_blob.bin\"));").unwrap();
    writeln!(s, "pub static BLOB_RANGES: [(u32, u32); {}] = [", ranges.len()).unwrap();
    for (o, l) in &ranges {
        write!(s, "({o},{l}),").unwrap();
    }
    writeln!(s, "];").unwrap();
    writeln!(s, "pub static ITEM_RANGES: [(u32, u32); {}] = [", items.len()).unwrap();
    for (a, b) in &items {
        write!(s, "({a},{b}),").unwrap();
    }
    writeln!(s, "];").unwrap();
    writeln!(s, "pub static ENTRIES: [(u16, u32); {}] = [", entries.len()).unwrap();
    for (c, i) in &entries {
        write!(s, "({c},{i}),").unwrap();
    }
    writeln!(s, "];").unwrap();
    writeln!(
        s,
        "pub static CELLS: [std::sync::OnceLock<washi_nbt::Tag>; {}] = [const {{ std::sync::OnceLock::new() }}; {}];",
        ranges.len(),
        ranges.len()
    )
    .unwrap();
    fs::write(out.join("defaults_gen.rs"), s).unwrap();
}
