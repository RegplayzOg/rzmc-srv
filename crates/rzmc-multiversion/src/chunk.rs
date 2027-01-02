use crate::data;
use crate::rw::{Hop, pass_bytes};
use crate::wire::{Eof, R, Reader, Writer};
use rzmc_nbt::Tag;

pub fn bits_for(count: usize) -> u32 {
    let mut b = 0;
    while (1usize << b) < count {
        b += 1;
    }
    b
}

fn longs_for(bits: u32, size: usize) -> usize {
    let per = (64 / bits.max(1)) as usize;
    size.div_ceil(per)
}

fn unpack(longs: &[u8], bits: u32, size: usize) -> Vec<u32> {
    let per = (64 / bits) as usize;
    let mask = (1u64 << bits) - 1;
    let mut out = Vec::with_capacity(size);
    'outer: for chunk in longs.chunks_exact(8) {
        let v = u64::from_be_bytes(chunk.try_into().unwrap());
        for i in 0..per {
            if out.len() == size {
                break 'outer;
            }
            out.push(((v >> (i as u32 * bits)) & mask) as u32);
        }
    }
    out
}

fn pack(values: &[u32], bits: u32, w: &mut Writer) {
    let per = (64 / bits) as usize;
    for chunk in values.chunks(per) {
        let mut v = 0u64;
        for (i, x) in chunk.iter().enumerate() {
            v |= u64::from(*x) << (i as u32 * bits);
        }
        w.i64(v as i64);
    }
}

pub struct ContainerKind {
    pub size: usize,
    pub max_indirect: u32,
    pub direct_from: u32,
    pub direct_to: u32,
    pub sized_in: bool,
    pub sized_out: bool,
}

fn read_longs<'a>(r: &mut Reader<'a>, sized: bool, computed: usize) -> R<&'a [u8]> {
    let longs = if sized { r.len()? } else { computed };
    r.take(longs.checked_mul(8).ok_or(Eof)?)
}

fn write_length(w: &mut Writer, sized: bool, longs: usize) {
    if sized {
        w.varint(longs as i32);
    }
}

pub fn convert_container(
    r: &mut Reader,
    w: &mut Writer,
    kind: &ContainerKind,
    map: &dyn Fn(u32) -> u32,
    mut visit: Option<&mut dyn FnMut(usize, u32)>,
) -> R<()> {
    let bits = u32::from(r.u8()?);
    if bits == 0 {
        let v = r.varint()?.max(0) as u32;
        w.u8(0);
        w.varint(map(v) as i32);
        if kind.sized_in {
            r.len()?;
        }
        write_length(w, kind.sized_out, 0);
        if let Some(f) = visit.as_mut() {
            for i in 0..kind.size {
                f(i, v);
            }
        }
        return Ok(());
    }
    if bits <= kind.max_indirect {
        w.u8(bits as u8);
        let n = r.len()?;
        w.varint(n as i32);
        let mut palette = Vec::with_capacity(n);
        for _ in 0..n {
            let v = r.varint()?.max(0) as u32;
            palette.push(v);
            w.varint(map(v) as i32);
        }
        let raw = read_longs(r, kind.sized_in, longs_for(bits, kind.size))?;
        write_length(w, kind.sized_out, raw.len() / 8);
        w.bytes(raw);
        if let Some(f) = visit.as_mut() {
            for (i, idx) in unpack(raw, bits, kind.size).into_iter().enumerate() {
                if let Some(v) = palette.get(idx as usize) {
                    f(i, *v);
                }
            }
        }
        return Ok(());
    }
    if bits != kind.direct_from {
        return Err(Eof);
    }
    let raw = read_longs(r, kind.sized_in, longs_for(bits, kind.size))?;
    let values = unpack(raw, bits, kind.size);
    let mapped: Vec<u32> = values.iter().map(|v| map(*v)).collect();
    w.u8(kind.direct_to as u8);
    write_length(w, kind.sized_out, longs_for(kind.direct_to, kind.size));
    pack(&mapped, kind.direct_to, w);
    if let Some(f) = visit.as_mut() {
        for (i, v) in values.iter().enumerate() {
            f(i, *v);
        }
    }
    Ok(())
}

pub struct ChunkCtx {
    pub min_y: i32,
}

pub fn bed_states(protocol: i32) -> Vec<(u32, u32)> {
    const COLORS: [&str; 16] = [
        "white",
        "orange",
        "magenta",
        "light_blue",
        "yellow",
        "lime",
        "pink",
        "gray",
        "light_gray",
        "cyan",
        "purple",
        "blue",
        "brown",
        "green",
        "red",
        "black",
    ];
    COLORS
        .iter()
        .filter_map(|c| data::state_range(protocol, &format!("{c}_bed")))
        .collect()
}

fn is_bed(beds: &[(u32, u32)], id: u32) -> bool {
    beds.iter().any(|(s, e)| id >= *s && id < *e)
}

pub fn convert_chunk_body(
    hop: Hop,
    ctx: &ChunkCtx,
    r: &mut Reader,
    w: &mut Writer,
    add_beds: bool,
) -> R<()> {
    pass_bytes(r, w, 8)?;
    convert_heightmaps(hop, r, w)?;
    let data_len = r.varint()?;
    if data_len < 0 {
        return Err(Eof);
    }
    let section_bytes = r.take(data_len as usize)?;
    let mut sr = Reader::new(section_bytes);
    let mut sw = Writer::with_capacity(section_bytes.len());
    let block_kind = ContainerKind {
        size: 4096,
        max_indirect: 8,
        direct_from: bits_for(data::block_state_count(hop.from)),
        direct_to: bits_for(data::block_state_count(hop.to)),
        sized_in: hop.from <= 769,
        sized_out: hop.to <= 769,
    };
    let biome_from = data::view(hop.from, "worldgen/biome")
        .map(|v| v.len())
        .unwrap_or(64);
    let biome_to = data::view(hop.to, "worldgen/biome")
        .map(|v| v.len())
        .unwrap_or(64);
    let biome_kind = ContainerKind {
        size: 64,
        max_indirect: 3,
        direct_from: bits_for(biome_from),
        direct_to: bits_for(biome_to),
        sized_in: hop.from <= 769,
        sized_out: hop.to <= 769,
    };
    let plains = data::view(hop.to, "worldgen/biome")
        .and_then(|v| v.id("minecraft:plains"))
        .unwrap_or(0);
    let bmap = |v: u32| {
        hop.reg("worldgen/biome", v as i32)
            .map(|x| x as u32)
            .unwrap_or(plains)
    };
    let smap = |v: u32| data::map_block_state(hop.from, hop.to, v);
    let beds = if add_beds {
        bed_states(hop.from)
    } else {
        Vec::new()
    };
    let bed_type = if add_beds {
        data::view(hop.to, "block_entity_type").and_then(|v| v.id("minecraft:bed"))
    } else {
        None
    };
    let mut extra: Vec<(u8, i16)> = Vec::new();
    let mut section = 0i32;
    while !sr.is_empty() {
        let count = sr.i16()?;
        sw.i16(count);
        if hop.from >= 775 {
            let fluids = sr.i16()?;
            if hop.to >= 775 {
                sw.i16(fluids);
            }
        } else if hop.to >= 775 {
            sw.i16(0);
        }
        let want_beds = bed_type.is_some() && count != 0;
        let base_y = ctx.min_y + section * 16;
        let mut cb = |i: usize, v: u32| {
            if is_bed(&beds, v) {
                let x = (i & 15) as u8;
                let z = ((i >> 4) & 15) as u8;
                let y = base_y + (i >> 8) as i32;
                extra.push(((x << 4) | z, y as i16));
            }
        };
        let visit: Option<&mut dyn FnMut(usize, u32)> =
            if want_beds { Some(&mut cb) } else { None };
        convert_container(&mut sr, &mut sw, &block_kind, &smap, visit)?;
        convert_container(&mut sr, &mut sw, &biome_kind, &bmap, None)?;
        section += 1;
    }
    w.varint(sw.buf.len() as i32);
    w.bytes(&sw.buf);
    let bes = r.varint()?;
    if bes < 0 {
        return Err(Eof);
    }
    let mut bw = Writer::new();
    let mut kept = 0;
    for _ in 0..bes {
        let packed = r.u8()?;
        let y = r.i16()?;
        let ty = r.varint()?;
        let nbt = r.nbt_opt()?;
        let Some(mapped) = hop.reg("block_entity_type", ty) else {
            continue;
        };
        bw.u8(packed);
        bw.i16(y);
        bw.varint(mapped);
        bw.nbt_opt(nbt.map(|t| downgrade_block_entity(hop, t)).as_ref());
        kept += 1;
    }
    if let Some(bt) = bed_type {
        for (packed, y) in extra {
            bw.u8(packed);
            bw.i16(y);
            bw.varint(bt as i32);
            bw.nbt(&Tag::Compound(rzmc_nbt::Compound::new()));
            kept += 1;
        }
    }
    w.varint(kept);
    w.bytes(&bw.buf);
    convert_light(hop, r, w)?;
    pass_rest_inner(r, w);
    Ok(())
}

const HEIGHTMAPS: [&str; 6] = [
    "WORLD_SURFACE_WG",
    "WORLD_SURFACE",
    "OCEAN_FLOOR_WG",
    "OCEAN_FLOOR",
    "MOTION_BLOCKING",
    "MOTION_BLOCKING_NO_LEAVES",
];

fn convert_heightmaps(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    let mut maps: Vec<(i32, Vec<i64>)> = Vec::new();
    if hop.from >= 770 {
        for _ in 0..r.len()? {
            let kind = r.varint()?;
            let n = r.len()?;
            let mut longs = Vec::with_capacity(n.min(64));
            for _ in 0..n {
                longs.push(r.i64()?);
            }
            maps.push((kind, longs));
        }
    } else {
        let Tag::Compound(c) = r.nbt()? else {
            return Err(Eof);
        };
        for (name, value) in c.iter() {
            if let (Some(kind), Tag::LongArray(longs)) =
                (HEIGHTMAPS.iter().position(|h| *h == name), value)
            {
                maps.push((kind as i32, longs.clone()));
            }
        }
    }
    if hop.to >= 770 {
        w.varint(maps.len() as i32);
        for (kind, longs) in maps {
            w.varint(kind);
            w.varint(longs.len() as i32);
            for v in longs {
                w.i64(v);
            }
        }
    } else {
        let mut c = rzmc_nbt::Compound::new();
        for (kind, longs) in maps {
            if let Some(name) = HEIGHTMAPS.get(kind.max(0) as usize) {
                c.insert(*name, Tag::LongArray(longs));
            }
        }
        w.nbt(&Tag::Compound(c));
    }
    Ok(())
}

pub fn convert_light(hop: Hop, r: &mut Reader, w: &mut Writer) -> R<()> {
    if hop.from < 777 || hop.to >= 777 {
        return Ok(());
    }
    for _ in 0..4 {
        let n = r.len()?;
        let bytes = r.take(n)?;
        let longs = n.div_ceil(8);
        w.varint(longs as i32);
        for i in 0..longs {
            let mut v = 0u64;
            for j in 0..8 {
                if let Some(b) = bytes.get(i * 8 + j) {
                    v |= u64::from(*b) << (8 * j);
                }
            }
            w.i64(v as i64);
        }
    }
    Ok(())
}

fn pass_rest_inner(r: &mut Reader, w: &mut Writer) {
    w.bytes(r.rest());
}

pub fn downgrade_block_entity(hop: Hop, mut tag: Tag) -> Tag {
    if hop.from > 774
        && hop.to <= 774
        && let Tag::Compound(c) = &mut tag
        && (c.get("normal_config").is_some() || c.get("ominous_config").is_some())
    {
        c.remove("normal_config");
        c.remove("ominous_config");
    }
    if hop.from == 777
        && hop.to == 776
        && let Tag::Compound(c) = &mut tag
        && let Some(Tag::Compound(sherds)) = c.get("sherds").cloned()
    {
        let mut items = Vec::new();
        for side in ["back", "left", "right", "front"] {
            let item = match sherds.get(side) {
                Some(Tag::Compound(s)) => match s.get("id") {
                    Some(Tag::String(id)) => id.clone(),
                    _ => "minecraft:brick".to_owned(),
                },
                _ => "minecraft:brick".to_owned(),
            };
            items.push(Tag::String(item));
        }
        if let Ok(list) = rzmc_nbt::List::from_vec(items) {
            c.insert("sherds", Tag::List(list));
        }
    }
    if hop.from >= 770
        && hop.to <= 769
        && let Tag::Compound(c) = &mut tag
    {
        stringify_texts(c);
    }
    tag
}

fn stringify_texts(c: &mut rzmc_nbt::Compound) {
    if let Some(name) = c.get("CustomName").map(crate::text::tag_to_json) {
        c.insert("CustomName", Tag::String(name));
    }
    for side in ["front_text", "back_text"] {
        let Some(Tag::Compound(text)) = c.get_mut(side) else {
            continue;
        };
        for key in ["messages", "filtered_messages"] {
            let Some(Tag::List(list)) = text.get(key) else {
                continue;
            };
            let lines: Vec<Tag> = list
                .iter()
                .map(|line| Tag::String(crate::text::tag_to_json(line)))
                .collect();
            if let Ok(lines) = rzmc_nbt::List::from_vec(lines) {
                text.insert(key, Tag::List(lines));
            }
        }
    }
}
