use crate::codec::{read_varint, take, write_varint};
use crate::hash::{hash_component, hash_tag};
use crate::stack::ItemStack;
use bytes::BufMut;
use washi_protocol::{Decode, Encode, ProtocolError};

pub const MAX_ADDED: i32 = 256;
pub const MAX_REMOVED: i32 = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashedStack {
    Empty,
    Item {
        item: u32,
        count: i32,
        added: Vec<(u16, i32)>,
        removed: Vec<u16>,
    },
}

pub fn hash_of_component(id: u16, tag: &washi_nbt::Tag) -> i32 {
    match hash_component(id, tag) {
        Ok(h) => h,
        Err(_) => hash_tag(tag) as i32,
    }
}

impl HashedStack {
    pub fn from_stack(stack: &ItemStack) -> HashedStack {
        if stack.is_empty() {
            return HashedStack::Empty;
        }
        let mut added = Vec::new();
        let mut removed = Vec::new();
        for e in stack.patch().entries() {
            match &e.value {
                Some(v) => {
                    if crate::component::is_persistent(e.component) {
                        added.push((e.component, hash_of_component(e.component, v)));
                    }
                }
                None => removed.push(e.component),
            }
        }
        HashedStack::Item { item: stack.item(), count: stack.count(), added, removed }
    }

    pub fn matches(&self, stack: &ItemStack) -> bool {
        match self {
            HashedStack::Empty => stack.is_empty(),
            HashedStack::Item { .. } => {
                if stack.is_empty() {
                    return false;
                }
                let mine = HashedStack::from_stack(stack);
                match (self, &mine) {
                    (
                        HashedStack::Item { item: i1, count: c1, added: a1, removed: r1 },
                        HashedStack::Item { item: i2, count: c2, added: a2, removed: r2 },
                    ) => {
                        if i1 != i2 || c1 != c2 || a1.len() != a2.len() || r1.len() != r2.len() {
                            return false;
                        }
                        let mut x = a1.clone();
                        let mut y = a2.clone();
                        x.sort();
                        y.sort();
                        let mut p = r1.clone();
                        let mut q = r2.clone();
                        p.sort();
                        q.sort();
                        x == y && p == q
                    }
                    _ => false,
                }
            }
        }
    }
}

impl Encode for HashedStack {
    fn encode<B: BufMut>(&self, buf: &mut B) {
        match self {
            HashedStack::Empty => buf.put_u8(0),
            HashedStack::Item { item, count, added, removed } => {
                buf.put_u8(1);
                let mut out = Vec::new();
                write_varint(&mut out, *item as i32);
                write_varint(&mut out, *count);
                write_varint(&mut out, added.len() as i32);
                for (id, h) in added {
                    write_varint(&mut out, *id as i32);
                    out.extend_from_slice(&h.to_be_bytes());
                }
                write_varint(&mut out, removed.len() as i32);
                for id in removed {
                    write_varint(&mut out, *id as i32);
                }
                buf.put_slice(&out);
            }
        }
    }
}

impl Decode for HashedStack {
    fn decode(buf: &mut &[u8]) -> Result<Self, ProtocolError> {
        let bad = |_| ProtocolError::InvalidData("invalid hashed stack");
        let present = take(buf, 1).map_err(bad)?[0];
        if present == 0 {
            return Ok(HashedStack::Empty);
        }
        let item = read_varint(buf).map_err(bad)?;
        if item < 0 {
            return Err(ProtocolError::InvalidData("negative item id"));
        }
        let count = read_varint(buf).map_err(bad)?;
        let n = read_varint(buf).map_err(bad)?;
        if !(0..=MAX_ADDED).contains(&n) {
            return Err(ProtocolError::InvalidData("too many added components"));
        }
        let mut added = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let id = read_varint(buf).map_err(bad)?;
            if id < 0 || id as usize >= crate::component::COUNT {
                return Err(ProtocolError::InvalidData("unknown component id"));
            }
            let h = i32::from_be_bytes(take(buf, 4).map_err(bad)?.try_into().unwrap());
            added.push((id as u16, h));
        }
        let m = read_varint(buf).map_err(bad)?;
        if !(0..=MAX_REMOVED).contains(&m) {
            return Err(ProtocolError::InvalidData("too many removed components"));
        }
        let mut removed = Vec::with_capacity(m as usize);
        for _ in 0..m {
            let id = read_varint(buf).map_err(bad)?;
            if id < 0 || id as usize >= crate::component::COUNT {
                return Err(ProtocolError::InvalidData("unknown component id"));
            }
            removed.push(id as u16);
        }
        Ok(HashedStack::Item { item: item as u32, count, added, removed })
    }
}
