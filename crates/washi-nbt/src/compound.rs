use std::collections::HashMap;

use crate::list::List;
use crate::tag::Tag;

const INDEX_THRESHOLD: usize = 16;

#[derive(Debug, Clone, Default)]
pub struct Compound {
    entries: Vec<(String, Tag)>,
    index: Option<HashMap<String, usize>>,
}

impl PartialEq for Compound {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Compound {
    pub fn new() -> Compound {
        Compound::default()
    }

    pub fn with_capacity(capacity: usize) -> Compound {
        Compound {
            entries: Vec::with_capacity(capacity),
            index: None,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn position(&self, key: &str) -> Option<usize> {
        match &self.index {
            Some(index) => index.get(key).copied(),
            None => self.entries.iter().position(|(k, _)| k == key),
        }
    }

    fn rebuild_index(&mut self) {
        if self.entries.len() >= INDEX_THRESHOLD {
            let mut map = HashMap::with_capacity(self.entries.len() * 2);
            for (i, (k, _)) in self.entries.iter().enumerate() {
                map.insert(k.clone(), i);
            }
            self.index = Some(map);
        } else {
            self.index = None;
        }
    }

    pub fn get(&self, key: &str) -> Option<&Tag> {
        self.position(key).map(|i| &self.entries[i].1)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Tag> {
        self.position(key).map(|i| &mut self.entries[i].1)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<Tag>) -> Option<Tag> {
        let key = key.into();
        let value = value.into();
        if let Some(i) = self.position(&key) {
            return Some(std::mem::replace(&mut self.entries[i].1, value));
        }
        let slot = self.entries.len();
        if let Some(index) = &mut self.index {
            index.insert(key.clone(), slot);
        }
        self.entries.push((key, value));
        if self.index.is_none() && self.entries.len() >= INDEX_THRESHOLD {
            self.rebuild_index();
        }
        None
    }

    pub fn remove(&mut self, key: &str) -> Option<Tag> {
        let i = self.position(key)?;
        let (_, tag) = self.entries.remove(i);
        self.rebuild_index();
        Some(tag)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.index = None;
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &Tag)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn keys(&self) -> impl ExactSizeIterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }

    pub fn values(&self) -> impl ExactSizeIterator<Item = &Tag> {
        self.entries.iter().map(|(_, v)| v)
    }

    pub fn get_byte(&self, key: &str) -> Option<i8> {
        self.get(key)?.as_byte()
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get_byte(key).map(|v| v != 0)
    }

    pub fn get_short(&self, key: &str) -> Option<i16> {
        self.get(key)?.as_short()
    }

    pub fn get_int(&self, key: &str) -> Option<i32> {
        self.get(key)?.as_int()
    }

    pub fn get_long(&self, key: &str) -> Option<i64> {
        self.get(key)?.as_long()
    }

    pub fn get_float(&self, key: &str) -> Option<f32> {
        self.get(key)?.as_float()
    }

    pub fn get_double(&self, key: &str) -> Option<f64> {
        self.get(key)?.as_double()
    }

    pub fn get_string(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_str()
    }

    pub fn get_list(&self, key: &str) -> Option<&List> {
        self.get(key)?.as_list()
    }

    pub fn get_compound(&self, key: &str) -> Option<&Compound> {
        self.get(key)?.as_compound()
    }

    pub fn get_byte_array(&self, key: &str) -> Option<&[i8]> {
        self.get(key)?.as_byte_array()
    }

    pub fn get_int_array(&self, key: &str) -> Option<&[i32]> {
        self.get(key)?.as_int_array()
    }

    pub fn get_long_array(&self, key: &str) -> Option<&[i64]> {
        self.get(key)?.as_long_array()
    }
}

impl IntoIterator for Compound {
    type Item = (String, Tag);
    type IntoIter = std::vec::IntoIter<(String, Tag)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<K: Into<String>, V: Into<Tag>> FromIterator<(K, V)> for Compound {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut compound = Compound::new();
        for (k, v) in iter {
            compound.insert(k, v);
        }
        compound
    }
}
