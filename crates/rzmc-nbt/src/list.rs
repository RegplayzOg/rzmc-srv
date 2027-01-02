use crate::error::NbtError;
use crate::tag::{Tag, TagType};

#[derive(Debug, Clone, PartialEq)]
pub struct List {
    element_type: TagType,
    items: Vec<Tag>,
}

impl Default for List {
    fn default() -> Self {
        List::new()
    }
}

impl List {
    pub fn new() -> List {
        List {
            element_type: TagType::End,
            items: Vec::new(),
        }
    }

    pub fn empty_of(element_type: TagType) -> List {
        List {
            element_type,
            items: Vec::new(),
        }
    }

    pub fn from_vec(items: Vec<Tag>) -> Result<List, NbtError> {
        let mut list = List::new();
        for item in items {
            list.push(item)?;
        }
        Ok(list)
    }

    pub(crate) fn from_parts_unchecked(element_type: TagType, items: Vec<Tag>) -> List {
        List {
            element_type,
            items,
        }
    }

    pub fn element_type(&self) -> TagType {
        self.element_type
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn push(&mut self, tag: Tag) -> Result<(), NbtError> {
        let found = tag.tag_type();
        if self.element_type == TagType::End {
            self.element_type = found;
        } else if self.element_type != found {
            return Err(NbtError::ListTypeMismatch {
                expected: self.element_type,
                found,
            });
        }
        self.items.push(tag);
        Ok(())
    }

    pub fn get(&self, index: usize) -> Option<&Tag> {
        self.items.get(index)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Tag> {
        self.items.iter()
    }

    pub fn as_slice(&self) -> &[Tag] {
        &self.items
    }

    pub fn into_vec(self) -> Vec<Tag> {
        self.items
    }

    pub fn pop(&mut self) -> Option<Tag> {
        self.items.pop()
    }

    pub fn remove(&mut self, index: usize) -> Tag {
        self.items.remove(index)
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

impl<'a> IntoIterator for &'a List {
    type Item = &'a Tag;
    type IntoIter = std::slice::Iter<'a, Tag>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl IntoIterator for List {
    type Item = Tag;
    type IntoIter = std::vec::IntoIter<Tag>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}
