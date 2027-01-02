use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::{GzEncoder, ZlibEncoder};

use crate::Result;
use crate::compound::Compound;
use crate::error::NbtError;
use crate::read::{Limits, read_file_root_with};
use crate::write::write_file_root;

fn inflate(mut decoder: impl Read, limits: Limits) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let cap = limits.max_size as u64 + 1;
    (&mut decoder).take(cap).read_to_end(&mut out)?;
    if out.len() > limits.max_size {
        return Err(NbtError::SizeExceeded(limits.max_size));
    }
    Ok(out)
}

pub fn read_gzip(data: &[u8]) -> Result<(String, Compound)> {
    let limits = Limits::FILE;
    let raw = inflate(GzDecoder::new(data), limits)?;
    read_file_root_with(&raw, limits)
}

pub fn read_zlib(data: &[u8]) -> Result<(String, Compound)> {
    let limits = Limits::FILE;
    let raw = inflate(ZlibDecoder::new(data), limits)?;
    read_file_root_with(&raw, limits)
}

pub fn write_gzip(name: &str, compound: &Compound) -> Result<Vec<u8>> {
    let mut raw = Vec::new();
    write_file_root(&mut raw, name, compound)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&raw)?;
    Ok(encoder.finish()?)
}

pub fn write_zlib(name: &str, compound: &Compound) -> Result<Vec<u8>> {
    let mut raw = Vec::new();
    write_file_root(&mut raw, name, compound)?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&raw)?;
    Ok(encoder.finish()?)
}

pub fn read_gzip_file(path: impl AsRef<Path>) -> Result<(String, Compound)> {
    read_gzip(&fs::read(path)?)
}

pub fn read_zlib_file(path: impl AsRef<Path>) -> Result<(String, Compound)> {
    read_zlib(&fs::read(path)?)
}

pub fn write_gzip_file(path: impl AsRef<Path>, name: &str, compound: &Compound) -> Result<()> {
    fs::write(path, write_gzip(name, compound)?)?;
    Ok(())
}

pub fn write_zlib_file(path: impl AsRef<Path>, name: &str, compound: &Compound) -> Result<()> {
    fs::write(path, write_zlib(name, compound)?)?;
    Ok(())
}
