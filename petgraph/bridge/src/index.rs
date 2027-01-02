//! Indices of nodes and edges: plain data in Blood, so that they can be compared, listed and be keys.

use upstream::graph;

/// A `NodeIndex` of any size.
///
/// By hand: object-in-data.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Node {
    pub index: u64,
}

/// An `EdgeIndex` of any size.
///
/// By hand: object-in-data.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Edge {
    pub index: u64,
}

macro_rules! indices {
    ($($size:ident $node:ident $edge:ident)*) => {$(
        #[cfg_attr(blood, blood::expose(as = Node))]
        pub type $node = graph::NodeIndex<$size>;
        #[cfg_attr(blood, blood::expose(as = Edge))]
        pub type $edge = graph::EdgeIndex<$size>;
        impl From<&$node> for Node {
            fn from(node: &$node) -> Node {
                Node { index: node.index() as u64 }
            }
        }
        impl From<Node> for $node {
            fn from(node: Node) -> $node {
                <$node>::new(node.index as usize)
            }
        }
        impl From<&$edge> for Edge {
            fn from(edge: &$edge) -> Edge {
                Edge { index: edge.index() as u64 }
            }
        }
        impl From<Edge> for $edge {
            fn from(edge: Edge) -> $edge {
                <$edge>::new(edge.index as usize)
            }
        }
    )*};
}

indices! {
    u8 NodeIndex8 EdgeIndex8
    u16 NodeIndex16 EdgeIndex16
    u32 NodeIndex EdgeIndex
    usize NodeIndexUsize EdgeIndexUsize
}

/// The index that stands for no node: `NodeIndex::end`.
///
/// By hand: stand-in-methods.
#[cfg_attr(blood, blood::visible)]
pub fn node_end() -> NodeIndex {
    NodeIndex::end()
}
