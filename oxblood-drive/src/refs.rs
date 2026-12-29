//! Short names for nodes, like `ek3f`, made from their ids. A node has the same one as long as it lives, and usually
//! after the app was built and started again too.

use std::collections::HashMap;

use oxblood_core::IdMap;

#[derive(Clone, Debug, Default)]
pub struct Refs {
    names: IdMap<String>,
    ids: HashMap<String, u64>,
    /// Role, name and key of a node when it was last seen, to say what a dead ref was
    seen: IdMap<String>,
}

/// No vowels, so no words come out.
const REF_LETTERS: &[u8; 30] = b"0123456789bcdfghjkmnpqrstvwxyz";

fn stir(id: u64) -> u64 {
    let h = (id ^ (id >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^ (h >> 32)
}

impl Refs {
    pub fn new() -> Refs {
        Refs::default()
    }

    /// The ref of a node, made when it's new. Longer when a node with the same start was there first.
    pub fn name(&mut self, id: u64) -> String {
        if let Some(name) = self.names.get(&id) {
            return name.clone();
        }
        let mut rest = stir(id);
        let mut name = String::from("e");
        loop {
            name.push(REF_LETTERS[(rest % 30) as usize].into());
            rest /= 30;
            if (name.len() > 3 && !self.ids.contains_key(&name)) || name.len() > 12 {
                break;
            }
        }
        self.names.insert(id, name.clone());
        self.ids.insert(name.clone(), id);
        name
    }

    pub fn id(&self, name: &str) -> Option<u64> {
        self.ids.get(name).copied()
    }

    /// Gives it a ref and keeps `title`, for when it's gone.
    pub fn remember(&mut self, id: u64, title: String) {
        self.name(id);
        self.seen.insert(id, title);
    }

    /// `ek3f button "Save" #save`, also when the node is gone.
    pub fn who(&self, id: u64) -> String {
        format!("{} {}", self.names.get(&id).map_or("", String::as_str), self.last_seen(id))
    }

    /// Role, name and key as last seen, without the ref.
    pub fn last_seen(&self, id: u64) -> &str {
        self.seen.get(&id).map_or("", String::as_str)
    }

    /// The ids of all nodes that have a ref.
    pub fn known(&self) -> impl Iterator<Item = u64> {
        self.names.keys().copied()
    }

    /// `text` without the refs of these nodes, which are different in every tree.
    #[cfg(test)]
    pub(crate) fn strip(&self, mut text: String) -> String {
        for name in self.names.values() {
            text = text.replace(&format!("{name} "), "");
        }
        text
    }
}
