//! A `&mut` of an object as an argument, and one that may be absent. The object can be one that Rust has lent.

use super::LendTree;

#[cfg_attr(blood, blood::visible)]
pub fn swap_trees(a: &mut LendTree, b: &mut LendTree) {
    std::mem::swap(a, b);
}

/// The result borrows from the tree.
#[cfg_attr(blood, blood::visible)]
pub fn longer_name<'t>(tree: &'t mut LendTree, more: &str) -> &'t str {
    tree.rename(&format!("{}{more}", tree.name())).name()
}

/// Puts the number of kids where there is something to put it into, and says how many of the two were there.
#[cfg_attr(blood, blood::visible)]
pub fn count_into(tree: Option<&mut LendTree>, counts: Option<&mut [u8]>) -> usize {
    let (has_tree, has_counts) = (tree.is_some(), counts.is_some());
    if let Some(tree) = tree {
        tree.rename("counted");
        if let Some(counts) = counts {
            counts.fill(tree.kids.len() as u8);
        }
    }
    usize::from(has_tree) + usize::from(has_counts)
}

/// Blood's values, an object without a `&mut` that Rust lends, and a list of objects.
#[cfg_attr(blood, blood::visible)]
pub fn turn_all<T>(values: Option<&mut [T]>, ring: Option<&mut crate::held::copied::HeldRing>, trees: Option<&mut [LendTree]>) -> u32 {
    let mut done = 0;
    if let Some(values) = values {
        values.reverse();
        done += 1;
    }
    if let Some(ring) = ring {
        ring.clear();
        done += 10;
    }
    if let Some(trees) = trees {
        trees.reverse();
        done += 100;
    }
    done
}

impl LendTree {
    /// A method with another one of its type.
    pub fn take_kids(&mut self, from: Option<&mut LendTree>) -> usize {
        if let Some(from) = from {
            self.kids.append(&mut from.kids);
        }
        self.kids.len()
    }
}
