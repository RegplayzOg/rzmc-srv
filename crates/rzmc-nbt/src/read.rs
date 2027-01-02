use crate::Result;
use crate::compound::Compound;
use crate::error::NbtError;
use crate::list::List;
use crate::mutf8;
use crate::tag::{Tag, TagType};

pub const MAX_DEPTH: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_depth: usize,
    pub max_size: usize,
}

impl Limits {
    pub const NETWORK: Limits = Limits {
        max_depth: MAX_DEPTH,
        max_size: 2 * 1024 * 1024,
    };
    pub const FILE: Limits = Limits {
        max_depth: MAX_DEPTH,
        max_size: 128 * 1024 * 1024,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Limits::FILE
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    limits: Limits,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(NbtError::UnexpectedEof)?;
        if end > self.limits.max_size {
            return Err(NbtError::SizeExceeded(self.limits.max_size));
        }
        if end > self.data.len() {
            return Err(NbtError::UnexpectedEof);
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn i32(&mut self) -> Result<i32> {
        let b = self.take(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i64(&mut self) -> Result<i64> {
        let b = self.take(8)?;
        Ok(i64::from_be_bytes(b.try_into().unwrap_or([0; 8])))
    }

    fn tag_type(&mut self) -> Result<TagType> {
        let id = self.u8()?;
        TagType::from_id(id).ok_or(NbtError::InvalidTagType(id))
    }

    fn string(&mut self) -> Result<String> {
        let len = self.u16()? as usize;
        let bytes = self.take(len)?;
        Ok(mutf8::decode(bytes)?.into_owned())
    }

    fn length(&mut self, elem_size: usize) -> Result<usize> {
        let len = self.i32()?;
        if len < 0 {
            return Err(NbtError::NegativeLength(len));
        }
        let len = len as usize;
        let needed = len
            .checked_mul(elem_size)
            .ok_or(NbtError::LengthExceedsInput(len))?;
        if needed > self.remaining() {
            return Err(NbtError::LengthExceedsInput(len));
        }
        Ok(len)
    }

    fn payload(&mut self, ty: TagType, depth: usize) -> Result<Tag> {
        Ok(match ty {
            TagType::End => return Err(NbtError::InvalidTagType(0)),
            TagType::Byte => Tag::Byte(self.u8()? as i8),
            TagType::Short => Tag::Short(self.u16()? as i16),
            TagType::Int => Tag::Int(self.i32()?),
            TagType::Long => Tag::Long(self.i64()?),
            TagType::Float => Tag::Float(f32::from_bits(self.i32()? as u32)),
            TagType::Double => Tag::Double(f64::from_bits(self.i64()? as u64)),
            TagType::ByteArray => {
                let len = self.length(1)?;
                let bytes = self.take(len)?;
                Tag::ByteArray(bytes.iter().map(|&b| b as i8).collect())
            }
            TagType::String => Tag::String(self.string()?),
            TagType::List => Tag::List(self.list(depth)?),
            TagType::Compound => Tag::Compound(self.compound(depth)?),
            TagType::IntArray => {
                let len = self.length(4)?;
                let bytes = self.take(len * 4)?;
                Tag::IntArray(
                    bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| i32::from_be_bytes(*c))
                        .collect(),
                )
            }
            TagType::LongArray => {
                let len = self.length(8)?;
                let bytes = self.take(len * 8)?;
                Tag::LongArray(
                    bytes
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .map(|c| i64::from_be_bytes(*c))
                        .collect(),
                )
            }
        })
    }

    fn enter(&self, depth: usize) -> Result<usize> {
        let next = depth + 1;
        if next > self.limits.max_depth {
            return Err(NbtError::DepthExceeded(self.limits.max_depth));
        }
        Ok(next)
    }

    fn list(&mut self, depth: usize) -> Result<List> {
        let depth = self.enter(depth)?;
        let elem = self.tag_type()?;
        let len = self.length(elem.min_payload_size())?;
        if elem == TagType::End {
            if len != 0 {
                return Err(NbtError::NonEmptyEndList);
            }
            return Ok(List::new());
        }
        let mut items = Vec::with_capacity(len);
        for _ in 0..len {
            items.push(self.payload(elem, depth)?);
        }
        Ok(List::from_parts_unchecked(elem, items))
    }

    fn compound(&mut self, depth: usize) -> Result<Compound> {
        let depth = self.enter(depth)?;
        let mut compound = Compound::new();
        loop {
            let ty = self.tag_type()?;
            if ty == TagType::End {
                return Ok(compound);
            }
            let name = self.string()?;
            let value = self.payload(ty, depth)?;
            compound.insert(name, value);
        }
    }
}

pub fn read_file_root_with(data: &[u8], limits: Limits) -> Result<(String, Compound)> {
    let mut reader = Reader {
        data,
        pos: 0,
        limits,
    };
    let ty = reader.tag_type()?;
    if ty != TagType::Compound {
        return Err(NbtError::RootNotCompound(ty));
    }
    let name = reader.string()?;
    let compound = reader.compound(0)?;
    Ok((name, compound))
}

pub fn read_file_root(data: &[u8]) -> Result<(String, Compound)> {
    read_file_root_with(data, Limits::FILE)
}

pub fn read_network_with(buf: &mut &[u8], limits: Limits) -> Result<Tag> {
    let mut reader = Reader {
        data: buf,
        pos: 0,
        limits,
    };
    let ty = reader.tag_type()?;
    let tag = reader.payload(ty, 0)?;
    *buf = &buf[reader.pos..];
    Ok(tag)
}

pub fn read_network(buf: &mut &[u8]) -> Result<Tag> {
    read_network_with(buf, Limits::NETWORK)
}

pub fn read_network_root(data: &[u8]) -> Result<Tag> {
    let mut buf = data;
    read_network(&mut buf)
}
