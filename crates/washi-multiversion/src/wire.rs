#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eof;

pub type R<T> = Result<T, Eof>;

pub struct Reader<'a> {
    pub buf: &'a [u8],
    pub pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    pub fn is_empty(&self) -> bool {
        self.pos >= self.buf.len()
    }

    pub fn rest(&mut self) -> &'a [u8] {
        let s = &self.buf[self.pos..];
        self.pos = self.buf.len();
        s
    }

    pub fn take(&mut self, n: usize) -> R<&'a [u8]> {
        if self.remaining() < n {
            return Err(Eof);
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn u8(&mut self) -> R<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn i8(&mut self) -> R<i8> {
        Ok(self.u8()? as i8)
    }

    pub fn bool(&mut self) -> R<bool> {
        Ok(self.u8()? != 0)
    }

    pub fn i16(&mut self) -> R<i16> {
        Ok(i16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn u16(&mut self) -> R<u16> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn i32(&mut self) -> R<i32> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn i64(&mut self) -> R<i64> {
        Ok(i64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn f32(&mut self) -> R<f32> {
        Ok(f32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn f64(&mut self) -> R<f64> {
        Ok(f64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }

    pub fn varint(&mut self) -> R<i32> {
        let mut v: u32 = 0;
        for i in 0..5 {
            let b = self.u8()?;
            v |= u32::from(b & 0x7F) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v as i32);
            }
        }
        Err(Eof)
    }

    pub fn varlong(&mut self) -> R<i64> {
        let mut v: u64 = 0;
        for i in 0..10 {
            let b = self.u8()?;
            v |= u64::from(b & 0x7F) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v as i64);
            }
        }
        Err(Eof)
    }

    pub fn str(&mut self) -> R<&'a str> {
        let n = self.varint()?;
        if n < 0 {
            return Err(Eof);
        }
        let b = self.take(n as usize)?;
        std::str::from_utf8(b).map_err(|_| Eof)
    }

    pub fn uuid(&mut self) -> R<[u8; 16]> {
        Ok(self.take(16)?.try_into().unwrap())
    }

    pub fn nbt(&mut self) -> R<washi_nbt::Tag> {
        let mut s = &self.buf[self.pos..];
        let before = s.len();
        let tag = washi_nbt::read_network(&mut s).map_err(|_| Eof)?;
        self.pos += before - s.len();
        Ok(tag)
    }

    pub fn nbt_opt(&mut self) -> R<Option<washi_nbt::Tag>> {
        if self.buf.get(self.pos) == Some(&0) {
            self.pos += 1;
            return Ok(None);
        }
        self.nbt().map(Some)
    }

    pub fn nbt_raw(&mut self) -> R<&'a [u8]> {
        let start = self.pos;
        self.nbt()?;
        Ok(&self.buf[start..self.pos])
    }

    pub fn len(&mut self) -> R<usize> {
        let n = self.varint()?;
        if n < 0 || n as usize > self.remaining().max(1) * 8 + 65536 {
            return Err(Eof);
        }
        Ok(n as usize)
    }
}

#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(n: usize) -> Self {
        Self { buf: Vec::with_capacity(n) }
    }

    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn i8(&mut self, v: i8) {
        self.buf.push(v as u8);
    }

    pub fn bool(&mut self, v: bool) {
        self.buf.push(v as u8);
    }

    pub fn i16(&mut self, v: i16) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn varint(&mut self, v: i32) {
        let mut v = v as u32;
        loop {
            if v & !0x7F == 0 {
                self.buf.push(v as u8);
                return;
            }
            self.buf.push((v & 0x7F) as u8 | 0x80);
            v >>= 7;
        }
    }

    pub fn varlong(&mut self, v: i64) {
        let mut v = v as u64;
        loop {
            if v & !0x7F == 0 {
                self.buf.push(v as u8);
                return;
            }
            self.buf.push((v & 0x7F) as u8 | 0x80);
            v >>= 7;
        }
    }

    pub fn str(&mut self, s: &str) {
        self.varint(s.len() as i32);
        self.buf.extend_from_slice(s.as_bytes());
    }

    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    pub fn nbt(&mut self, tag: &washi_nbt::Tag) {
        let _ = washi_nbt::write_network(&mut self.buf, tag);
    }

    pub fn nbt_opt(&mut self, tag: Option<&washi_nbt::Tag>) {
        match tag {
            Some(t) => self.nbt(t),
            None => self.u8(0),
        }
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.buf
    }
}

pub fn varint_len(v: i32) -> usize {
    let mut v = v as u32;
    let mut n = 1;
    while v & !0x7F != 0 {
        v >>= 7;
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_round_trip() {
        for v in [0, 1, 127, 128, 255, 25565, 2097151, i32::MAX, -1, i32::MIN] {
            let mut w = Writer::new();
            w.varint(v);
            assert_eq!(w.buf.len(), varint_len(v));
            assert_eq!(Reader::new(&w.buf).varint(), Ok(v));
        }
    }

    #[test]
    fn string_round_trip() {
        let mut w = Writer::new();
        w.str("minecraft:stone");
        assert_eq!(Reader::new(&w.buf).str(), Ok("minecraft:stone"));
    }

    #[test]
    fn eof_is_reported() {
        assert_eq!(Reader::new(&[0x80]).varint(), Err(Eof));
        assert_eq!(Reader::new(&[1, 2]).i32(), Err(Eof));
    }
}
