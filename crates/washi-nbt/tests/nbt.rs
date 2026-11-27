use std::path::{Path, PathBuf};

use washi_nbt::{
    Compound, Limits, List, NbtError, Tag, TagType, mutf8, read_file_root, read_file_root_with,
    read_gzip, read_gzip_file, read_network, read_network_root, read_zlib, write_file_root,
    write_gzip, write_network_root, write_zlib,
};

fn sample() -> Compound {
    let mut inner = Compound::new();
    inner.insert("x", 1i32);
    inner.insert("y", -2i32);
    let mut strings = List::new();
    strings.push(Tag::from("a")).unwrap();
    strings.push(Tag::from("b")).unwrap();
    let mut root = Compound::new();
    root.insert("byte", -5i8);
    root.insert("short", 1234i16);
    root.insert("int", -100000i32);
    root.insert("long", i64::MIN);
    root.insert("float", 1.5f32);
    root.insert("double", -2.25f64);
    root.insert("bytes", vec![1i8, -1, 127, -128]);
    root.insert("string", "hello");
    root.insert("list", strings);
    root.insert("compound", inner);
    root.insert("ints", vec![1i32, 2, i32::MAX]);
    root.insert("longs", vec![i64::MAX, 0, -1]);
    root.insert("empty_list", List::new());
    root.insert("empty_ints", List::empty_of(TagType::Int));
    root
}

fn file_round_trip(root: &Compound) -> Compound {
    let mut bytes = Vec::new();
    write_file_root(&mut bytes, "root", root).unwrap();
    let (name, back) = read_file_root(&bytes).unwrap();
    assert_eq!(name, "root");
    back
}

#[test]
fn file_form_round_trip_all_types() {
    let root = sample();
    let back = file_round_trip(&root);
    assert_eq!(back, root);
    assert_eq!(back.get_byte("byte"), Some(-5));
    assert_eq!(back.get_short("short"), Some(1234));
    assert_eq!(back.get_int("int"), Some(-100000));
    assert_eq!(back.get_long("long"), Some(i64::MIN));
    assert_eq!(back.get_float("float"), Some(1.5));
    assert_eq!(back.get_double("double"), Some(-2.25));
    assert_eq!(back.get_byte_array("bytes"), Some(&[1i8, -1, 127, -128][..]));
    assert_eq!(back.get_string("string"), Some("hello"));
    assert_eq!(back.get_list("list").unwrap().len(), 2);
    assert_eq!(back.get_compound("compound").unwrap().get_int("y"), Some(-2));
    assert_eq!(back.get_int_array("ints"), Some(&[1, 2, i32::MAX][..]));
    assert_eq!(back.get_long_array("longs"), Some(&[i64::MAX, 0, -1][..]));
}

#[test]
fn insertion_order_is_preserved() {
    let root = sample();
    let back = file_round_trip(&root);
    let keys: Vec<&str> = back.keys().collect();
    let expected: Vec<&str> = root.keys().collect();
    assert_eq!(keys, expected);
    assert_eq!(keys[0], "byte");
}

#[test]
fn network_form_round_trip_every_type() {
    let tags = vec![
        Tag::Byte(7),
        Tag::Short(-7),
        Tag::Int(70000),
        Tag::Long(1 << 40),
        Tag::Float(0.25),
        Tag::Double(1e300),
        Tag::ByteArray(vec![1, 2, 3]),
        Tag::String("net".into()),
        Tag::List(List::from_vec(vec![Tag::Int(1), Tag::Int(2)]).unwrap()),
        Tag::Compound(sample()),
        Tag::IntArray(vec![4, 5]),
        Tag::LongArray(vec![6, 7]),
    ];
    for tag in tags {
        let bytes = write_network_root(&tag).unwrap();
        assert_eq!(bytes[0], tag.tag_type().id());
        assert_eq!(read_network_root(&bytes).unwrap(), tag);
    }
}

#[test]
fn network_read_advances_the_buffer() {
    let mut bytes = write_network_root(&Tag::Int(5)).unwrap();
    bytes.extend_from_slice(&[9, 9]);
    let mut buf = &bytes[..];
    assert_eq!(read_network(&mut buf).unwrap(), Tag::Int(5));
    assert_eq!(buf, &[9, 9]);
}

#[test]
fn network_root_has_no_name() {
    let mut c = Compound::new();
    c.insert("a", 1i8);
    let bytes = write_network_root(&Tag::Compound(c)).unwrap();
    assert_eq!(bytes, vec![10, 1, 0, 1, b'a', 1, 0]);
}

#[test]
fn mutf8_edge_cases() {
    assert_eq!(mutf8::encode("\0").as_ref(), &[0xC0, 0x80]);
    assert_eq!(mutf8::decode(&[0xC0, 0x80]).unwrap(), "\0");
    let emoji = "\u{1F600}";
    let encoded = mutf8::encode(emoji);
    assert_eq!(encoded.as_ref(), &[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]);
    assert_eq!(mutf8::decode(&encoded).unwrap(), emoji);
    for s in ["", "plain", "caf\u{e9}", "\u{20AC}", "a\0b", "\u{10000}\u{10FFFF}", "x\u{1F9D1}y\0"] {
        let enc = mutf8::encode(s);
        assert_eq!(enc.len(), mutf8::encoded_len(s));
        assert_eq!(mutf8::decode(&enc).unwrap(), s);
    }
}

#[test]
fn mutf8_rejects_malformed() {
    assert!(mutf8::decode(&[0xC0]).is_err());
    assert!(mutf8::decode(&[0xE2, 0x82]).is_err());
    assert!(mutf8::decode(&[0xED, 0xA0, 0xBD]).is_err());
    assert!(mutf8::decode(&[0xC0, 0x41]).is_err());
}

#[test]
fn strings_with_special_characters_round_trip_in_nbt() {
    let mut c = Compound::new();
    c.insert("k\0ey\u{1F600}", "va\0lue\u{1F9D1}\u{20AC}");
    let back = file_round_trip(&c);
    assert_eq!(back, c);
}

#[test]
fn empty_lists_keep_their_element_type() {
    let mut c = Compound::new();
    c.insert("end", List::new());
    c.insert("longs", List::empty_of(TagType::Long));
    let back = file_round_trip(&c);
    assert_eq!(back.get_list("end").unwrap().element_type(), TagType::End);
    assert_eq!(back.get_list("longs").unwrap().element_type(), TagType::Long);
    assert!(back.get_list("longs").unwrap().is_empty());
}

#[test]
fn list_rejects_mixed_types() {
    let mut list = List::new();
    list.push(Tag::Int(1)).unwrap();
    assert!(matches!(
        list.push(Tag::Byte(1)),
        Err(NbtError::ListTypeMismatch { .. })
    ));
}

fn nested_bytes(depth: usize) -> Vec<u8> {
    let mut bytes = vec![10, 0, 0];
    for _ in 1..depth {
        bytes.extend_from_slice(&[10, 0, 1, b'a']);
    }
    bytes.extend(std::iter::repeat_n(0u8, depth));
    bytes
}

#[test]
fn depth_limit_is_enforced() {
    assert!(read_file_root(&nested_bytes(512)).is_ok());
    assert!(matches!(
        read_file_root(&nested_bytes(513)),
        Err(NbtError::DepthExceeded(512))
    ));
    let mut list_bomb = vec![10, 0, 0, 9, 0, 1, b'a'];
    for _ in 0..600 {
        list_bomb.extend_from_slice(&[9, 0, 0, 0, 1]);
    }
    assert!(matches!(
        read_file_root(&list_bomb),
        Err(NbtError::DepthExceeded(_))
    ));
}

#[test]
fn truncated_input_never_panics() {
    let mut bytes = Vec::new();
    write_file_root(&mut bytes, "root", &sample()).unwrap();
    for cut in 0..bytes.len() {
        assert!(read_file_root(&bytes[..cut]).is_err(), "cut at {cut}");
    }
    let net = write_network_root(&Tag::Compound(sample())).unwrap();
    for cut in 0..net.len() {
        assert!(read_network_root(&net[..cut]).is_err(), "cut at {cut}");
    }
}

#[test]
fn hostile_lengths_are_rejected() {
    let huge_array = [10, 0, 0, 7, 0, 1, b'a', 0x7F, 0xFF, 0xFF, 0xFF];
    assert!(matches!(
        read_file_root(&huge_array),
        Err(NbtError::LengthExceedsInput(_))
    ));
    let negative = [10, 0, 0, 11, 0, 1, b'a', 0xFF, 0xFF, 0xFF, 0xFF];
    assert!(matches!(
        read_file_root(&negative),
        Err(NbtError::NegativeLength(-1))
    ));
    let end_list = [10, 0, 0, 9, 0, 1, b'a', 0, 0, 0, 0, 5, 0];
    assert!(matches!(
        read_file_root(&end_list),
        Err(NbtError::NonEmptyEndList)
    ));
    assert!(matches!(
        read_file_root(&[10, 0, 0, 99, 0, 0]),
        Err(NbtError::InvalidTagType(99))
    ));
    assert!(matches!(
        read_file_root(&[3, 0, 0, 0, 0, 0, 0]),
        Err(NbtError::RootNotCompound(TagType::Int))
    ));
}

#[test]
fn size_limit_is_enforced() {
    let mut bytes = Vec::new();
    write_file_root(&mut bytes, "root", &sample()).unwrap();
    let limits = Limits {
        max_depth: 512,
        max_size: 16,
    };
    assert!(matches!(
        read_file_root_with(&bytes, limits),
        Err(NbtError::SizeExceeded(16))
    ));
}

#[test]
fn random_garbage_never_panics() {
    let mut state = 0x1234_5678_9abc_def0u64;
    for _ in 0..2000 {
        let len = (state % 64) as usize;
        let mut buf = Vec::with_capacity(len + 1);
        buf.push(10);
        for _ in 0..len {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            buf.push((state >> 33) as u8);
        }
        let _ = read_file_root(&buf);
        let _ = read_network_root(&buf);
    }
}

#[test]
fn gzip_and_zlib_round_trip() {
    let root = sample();
    let gz = write_gzip("hello", &root).unwrap();
    assert_eq!(&gz[..2], &[0x1F, 0x8B]);
    let (name, back) = read_gzip(&gz).unwrap();
    assert_eq!(name, "hello");
    assert_eq!(back, root);
    let z = write_zlib("", &root).unwrap();
    let (name, back) = read_zlib(&z).unwrap();
    assert_eq!(name, "");
    assert_eq!(back, root);
    assert!(read_gzip(&[1, 2, 3]).is_err());
}

#[test]
fn snbt_matches_vanilla_style() {
    assert_eq!(Tag::Byte(1).to_string(), "1b");
    assert_eq!(Tag::Short(2).to_string(), "2s");
    assert_eq!(Tag::Int(3).to_string(), "3");
    assert_eq!(Tag::Long(4).to_string(), "4L");
    assert_eq!(Tag::Float(1.5).to_string(), "1.5f");
    assert_eq!(Tag::Float(1.0).to_string(), "1.0f");
    assert_eq!(Tag::Double(2.0).to_string(), "2.0d");
    assert_eq!(Tag::ByteArray(vec![1, -2]).to_string(), "[B;1B,-2B]");
    assert_eq!(Tag::IntArray(vec![1, 2]).to_string(), "[I;1,2]");
    assert_eq!(Tag::LongArray(vec![1, 2]).to_string(), "[L;1L,2L]");
    assert_eq!(Tag::String("hi".into()).to_string(), "\"hi\"");
    assert_eq!(Tag::String("a\"b".into()).to_string(), "'a\"b'");
    assert_eq!(Tag::String("a\\b".into()).to_string(), "\"a\\\\b\"");
    assert_eq!(Tag::List(List::new()).to_string(), "[]");
    let mut c = Compound::new();
    c.insert("a", 1i32);
    c.insert("b c", Tag::List(List::from_vec(vec![Tag::Int(1), Tag::Int(2)]).unwrap()));
    assert_eq!(Tag::Compound(c).to_string(), "{a:1,\"b c\":[1,2]}");
}

#[test]
fn compound_helpers_and_indexing() {
    let mut c = Compound::new();
    for i in 0..100 {
        c.insert(format!("k{i}"), i);
    }
    assert_eq!(c.len(), 100);
    assert_eq!(c.get_int("k77"), Some(77));
    assert_eq!(c.insert("k5", 500i32), Some(Tag::Int(5)));
    assert_eq!(c.get_int("k5"), Some(500));
    assert_eq!(c.remove("k0"), Some(Tag::Int(0)));
    assert_eq!(c.get_int("k1"), Some(1));
    assert_eq!(c.get_int("k99"), Some(99));
    assert!(!c.contains_key("k0"));
    assert_eq!(c.keys().next(), Some("k1"));
    assert_eq!(c.get_string("k1"), None);
    c.insert("flag", true);
    assert_eq!(c.get_bool("flag"), Some(true));
}

fn find_structure_nbt(dir: &Path) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_structure_nbt(&path) {
                return Some(found);
            }
        } else if path.extension().is_some_and(|e| e == "nbt") {
            return Some(path);
        }
    }
    None
}

#[test]
fn reads_real_structure_file_when_present() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/data/26.3/generated/data/minecraft/structure");
    let Some(path) = find_structure_nbt(&root) else {
        return;
    };
    let (_, compound) = read_gzip_file(&path).unwrap();
    assert!(compound.contains_key("size") || compound.contains_key("blocks"));
}
