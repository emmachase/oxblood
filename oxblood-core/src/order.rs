//! What's painted over what. Painting goes through [`Ui::order`] forward and the pointer backward, so they always agree.

use std::mem;

use crate::*;

impl Place {
    /// Above everything that isn't, wherever it's declared.
    pub fn floats(self) -> bool {
        !matches!(self, Place::Inline | Place::Absolute)
    }
}

/// Fills [`Ui::order`]: parents before what's inside, siblings by `z` and then by declaration, and floating nodes after
/// everything else. A float inside a float comes after it. One with a higher `z` comes after all others and theirs.
pub fn arrange(ui: &mut Ui) {
    let mut order = mem::take(&mut ui.order);
    order.clear();
    if !ui.nodes.is_empty() {
        let z = |n: u32| ui.nodes[n as usize].style.z;
        let mut floats = vec![0];
        let mut next = 0;
        while next < floats.len() {
            let mut first = next;
            for i in next + 1..floats.len() {
                if z(floats[i]) < z(floats[first]) {
                    first = i;
                }
            }
            // The others stay in order
            floats[next..=first].rotate_right(1);
            let root = floats[next];
            next += 1;
            arrange_from(&ui.nodes, root, &mut order, &mut floats);
        }
    }
    ui.order = order;
}

/// Adds `root` and what's inside it, and collects the floats in it.
fn arrange_from(nodes: &[Node], root: u32, order: &mut Vec<u32>, floats: &mut Vec<u32>) {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        order.push(n);
        let from = stack.len();
        let mut layered = false;
        let mut at = nodes[n as usize].first;
        while at != NIL {
            let node = &nodes[at as usize];
            if node.style.place.floats() {
                floats.push(at);
            } else {
                layered |= node.style.z != 0;
                stack.push(at);
            }
            at = node.next;
        }
        let children = &mut stack[from..];
        if layered {
            children.sort_by_key(|child| nodes[*child as usize].style.z);
        }
        // The last one pushed is taken first
        children.reverse();
    }
}
