#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Handshake,
    Status,
    Login,
    Configuration,
    Play,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Clientbound,
    Serverbound,
}

#[derive(Debug)]
pub struct PropertyDef {
    pub name: &'static str,
    pub values: &'static [&'static str],
}

#[derive(Debug)]
pub struct BlockDef {
    pub name: &'static str,
    pub properties: &'static [PropertyDef],
    pub default_state: u32,
    pub first_state: u32,
    pub last_state: u32,
}

impl BlockDef {
    pub fn state_count(&self) -> u32 {
        self.last_state - self.first_state + 1
    }

    pub fn contains_state(&self, state: u32) -> bool {
        state >= self.first_state && state <= self.last_state
    }

    pub fn decode(&self, state: u32) -> Option<Vec<(&'static str, &'static str)>> {
        if !self.contains_state(state) {
            return None;
        }
        let mut rest = (state - self.first_state) as usize;
        let mut out = Vec::with_capacity(self.properties.len());
        for property in self.properties.iter().rev() {
            let n = property.values.len();
            out.push((property.name, property.values[rest % n]));
            rest /= n;
        }
        out.reverse();
        Some(out)
    }

    pub fn encode(&self, values: &[(&str, &str)]) -> Option<u32> {
        let mut offset = 0usize;
        for property in self.properties {
            let chosen = values
                .iter()
                .find(|(name, _)| *name == property.name)
                .map(|(_, value)| *value);
            let index = match chosen {
                Some(value) => property.values.iter().position(|v| *v == value)?,
                None => {
                    let default = self.decode(self.default_state)?;
                    let value = default.iter().find(|(n, _)| *n == property.name)?.1;
                    property.values.iter().position(|v| *v == value)?
                }
            };
            offset = offset * property.values.len() + index;
        }
        Some(self.first_state + offset as u32)
    }
}

#[derive(Debug)]
pub struct Registry {
    pub name: &'static str,
    pub entries: &'static [&'static str],
    pub ids: &'static phf::Map<&'static str, u32>,
}

impl Registry {
    pub fn id_of(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }

    pub fn name_of(&self, id: u32) -> Option<&'static str> {
        self.entries.get(id as usize).copied()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug)]
pub struct SyncedRegistry {
    pub name: &'static str,
    pub entries: &'static [&'static str],
}

impl SyncedRegistry {
    pub fn id_of(&self, name: &str) -> Option<u32> {
        self.entries.binary_search(&name).ok().map(|i| i as u32)
    }

    pub fn name_of(&self, id: u32) -> Option<&'static str> {
        self.entries.get(id as usize).copied()
    }
}

#[derive(Debug)]
pub struct TagDef {
    pub name: &'static str,
    pub entries: &'static [&'static str],
}

#[derive(Debug)]
pub struct TagRegistry {
    pub registry: &'static str,
    pub tags: &'static [TagDef],
}

impl TagRegistry {
    pub fn get(&self, tag: &str) -> Option<&'static [&'static str]> {
        self.tags
            .binary_search_by(|t| t.name.cmp(tag))
            .ok()
            .map(|i| self.tags[i].entries)
    }
}
