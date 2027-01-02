use crate::Result;
use crate::compound::Compound;
use crate::error::NbtError;
use crate::list::List;
use crate::mutf8;
use crate::tag::{Tag, TagType};

fn write_string(out: &mut Vec<u8>, s: &str) -> Result<()> {
    let bytes = mutf8::encode(s);
    let len = u16::try_from(bytes.len()).map_err(|_| NbtError::StringTooLong(bytes.len()))?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&bytes);
    Ok(())
}

fn write_len(out: &mut Vec<u8>, len: usize) -> Result<()> {
    let len = i32::try_from(len).map_err(|_| NbtError::LengthOverflow(len))?;
    out.extend_from_slice(&len.to_be_bytes());
    Ok(())
}

fn write_payload(out: &mut Vec<u8>, tag: &Tag) -> Result<()> {
    match tag {
        Tag::Byte(v) => out.push(*v as u8),
        Tag::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
        Tag::Float(v) => out.extend_from_slice(&v.to_bits().to_be_bytes()),
        Tag::Double(v) => out.extend_from_slice(&v.to_bits().to_be_bytes()),
        Tag::ByteArray(v) => {
            write_len(out, v.len())?;
            out.extend(v.iter().map(|&b| b as u8));
        }
        Tag::String(v) => write_string(out, v)?,
        Tag::List(v) => write_list(out, v)?,
        Tag::Compound(v) => write_compound(out, v)?,
        Tag::IntArray(v) => {
            write_len(out, v.len())?;
            out.reserve(v.len() * 4);
            for x in v {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
        Tag::LongArray(v) => {
            write_len(out, v.len())?;
            out.reserve(v.len() * 8);
            for x in v {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
    }
    Ok(())
}

fn write_list(out: &mut Vec<u8>, list: &List) -> Result<()> {
    out.push(list.element_type().id());
    write_len(out, list.len())?;
    for item in list {
        write_payload(out, item)?;
    }
    Ok(())
}

fn write_compound(out: &mut Vec<u8>, compound: &Compound) -> Result<()> {
    for (name, value) in compound.iter() {
        out.push(value.tag_type().id());
        write_string(out, name)?;
        write_payload(out, value)?;
    }
    out.push(TagType::End.id());
    Ok(())
}

pub fn write_file_root(out: &mut Vec<u8>, name: &str, compound: &Compound) -> Result<()> {
    out.push(TagType::Compound.id());
    write_string(out, name)?;
    write_compound(out, compound)
}

pub fn write_network(out: &mut Vec<u8>, tag: &Tag) -> Result<()> {
    out.push(tag.tag_type().id());
    write_payload(out, tag)
}

pub fn write_network_root(tag: &Tag) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    write_network(&mut out, tag)?;
    Ok(out)
}
