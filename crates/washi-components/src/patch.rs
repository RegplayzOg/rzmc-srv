use crate::codec::tags_equal;
use washi_nbt::Tag;

#[derive(Debug, Clone)]
pub struct PatchEntry {
    pub component: u16,
    pub value: Option<Tag>,
}

impl PartialEq for PatchEntry {
    fn eq(&self, other: &Self) -> bool {
        self.component == other.component
            && match (&self.value, &other.value) {
                (Some(a), Some(b)) => tags_equal(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ComponentPatch {
    entries: Vec<PatchEntry>,
}

impl PartialEq for ComponentPatch {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl ComponentPatch {
    pub const fn new() -> Self {
        Self { entries: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[PatchEntry] {
        &self.entries
    }

    fn find(&self, component: u16) -> Result<usize, usize> {
        self.entries.binary_search_by_key(&component, |e| e.component)
    }

    pub fn lookup(&self, component: u16) -> Option<&Option<Tag>> {
        self.find(component).ok().map(|i| &self.entries[i].value)
    }

    pub fn put(&mut self, component: u16, value: Option<Tag>) {
        match self.find(component) {
            Ok(i) => self.entries[i].value = value,
            Err(i) => self.entries.insert(i, PatchEntry { component, value }),
        }
    }

    pub fn clear_entry(&mut self, component: u16) {
        if let Ok(i) = self.find(component) {
            self.entries.remove(i);
        }
    }
}
