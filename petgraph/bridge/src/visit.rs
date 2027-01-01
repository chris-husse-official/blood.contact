//! Walks through a graph, and views of one.

use upstream::graph::Graph;
use upstream::visit::{
    self, EdgeFiltered, EdgeRef, GraphBase, IntoEdgeReferences, IntoEdges, IntoEdgesDirected, IntoNeighbors,
    IntoNodeIdentifiers, NodeFiltered, NodeIndexable, NodeRef, Reversed, UndirectedAdaptor, VisitMap,
    Visitable, Walker as _,
};
use upstream::{Directed, Direction, EdgeType, graph, graphmap, stable_graph};

use crate::{EdgeIndex, NodeIndex, NodeIndexUsize};
// The marks name these.
#[cfg(blood)]
#[allow(unused_imports)]
use crate::{Strong, UndirectedView};

/// The nodes that a walk has seen.
#[cfg_attr(blood, blood::expose)]
pub use fixedbitset::FixedBitSet as Seen;

macro_rules! walks {
    ($($(#[$doc:meta])* $name:ident = $type:ty;)*) => {$(
        $(#[$doc])*
        #[cfg_attr(blood, blood::expose(traits = [Discovered]))]
        pub type $name = $type;
    )*};
}

walks! {
    Dfs = visit::Dfs<NodeIndex, Seen>;
    Bfs = visit::Bfs<NodeIndex, Seen>;
    DfsPostOrder = visit::DfsPostOrder<NodeIndex, Seen>;
    /// Of a graph with room for more nodes.
    DfsUsize = visit::Dfs<NodeIndexUsize, Seen>;
    BfsUsize = visit::Bfs<NodeIndexUsize, Seen>;
    DfsPostOrderUsize = visit::DfsPostOrder<NodeIndexUsize, Seen>;
    /// Of a graph whose nodes are numbers.
    NumberDfs = visit::Dfs<u32, Seen>;
    NumberBfs = visit::Bfs<u32, Seen>;
    NumberDfsPostOrder = visit::DfsPostOrder<u32, Seen>;
}
#[cfg_attr(blood, blood::expose)]
pub type Topo = visit::Topo<NodeIndex, Seen>;
#[cfg_attr(blood, blood::expose)]
pub type DfsSpace = upstream::algo::DfsSpace<NodeIndex, Seen>;

/// `visit_map`, and what a walk has as its public field `discovered`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub struct Visited(Seen);

impl Visited {
    /// By hand: functions-by-trait.
    pub fn visit(&mut self, node: NodeIndex) -> bool {
        self.0.visit(node)
    }
    /// By hand: functions-by-trait.
    pub fn is_visited(&self, node: NodeIndex) -> bool {
        self.0.is_visited(&node)
    }
}

/// The public field `discovered`.
pub trait Discovered {
    /// `discovered.is_visited(node)`, and `discovered[node]`.
    ///
    /// By hand: object-in-data.
    fn is_visited(&self, node: u64) -> bool;
    /// `discovered`, as a copy.
    ///
    /// By hand: object-in-data.
    fn discovered(&self) -> Visited;
}

macro_rules! discovered {
    ($($walk:ident)*) => {$(
        impl<N> Discovered for visit::$walk<N, Seen> {
            fn is_visited(&self, node: u64) -> bool {
                self.discovered.is_visited(&NodeIndex::new(node as usize))
            }
            fn discovered(&self) -> Visited {
                Visited(self.discovered.clone())
            }
        }
    )*};
}
discovered!(Dfs Bfs DfsPostOrder);

/// Walks, each of whose functions is generic over the graph. What is an iterator in Rust is a list.
pub trait Walk: GraphBase<NodeId: Copy + PartialEq> + Visitable {
    /// By hand: functions-by-trait.
    fn dfs_new(&self, start: Self::NodeId) -> visit::Dfs<Self::NodeId, Self::Map>;
    /// By hand: functions-by-trait.
    fn dfs_next(&self, dfs: &mut visit::Dfs<Self::NodeId, Self::Map>) -> Option<Self::NodeId>;
    /// By hand: functions-by-trait.
    fn dfs_reset(&self, dfs: &mut visit::Dfs<Self::NodeId, Self::Map>);
    /// `dfs.iter(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn dfs_iter(&self, dfs: visit::Dfs<Self::NodeId, Self::Map>) -> Vec<Self::NodeId>;
    /// `dfs.iter(graph).clone()`.
    ///
    /// By hand: functions-by-trait.
    fn dfs_iter_clone(&self, dfs: visit::Dfs<Self::NodeId, Self::Map>) -> Vec<Self::NodeId>
    where
        Self::Map: Clone;
    /// By hand: functions-by-trait.
    fn bfs_new(&self, start: Self::NodeId) -> visit::Bfs<Self::NodeId, Self::Map>;
    /// By hand: functions-by-trait.
    fn bfs_next(&self, bfs: &mut visit::Bfs<Self::NodeId, Self::Map>) -> Option<Self::NodeId>;
    /// By hand: functions-by-trait.
    fn bfs_iter(&self, bfs: visit::Bfs<Self::NodeId, Self::Map>) -> Vec<Self::NodeId>;
    /// By hand: functions-by-trait.
    fn bfs_iter_clone(&self, bfs: visit::Bfs<Self::NodeId, Self::Map>) -> Vec<Self::NodeId>
    where
        Self::Map: Clone;
    /// By hand: functions-by-trait.
    fn post_order_new(&self, start: Self::NodeId) -> visit::DfsPostOrder<Self::NodeId, Self::Map>;
    /// By hand: functions-by-trait.
    fn post_order_next(&self, dfs: &mut visit::DfsPostOrder<Self::NodeId, Self::Map>)
    -> Option<Self::NodeId>;
}

impl<G> Walk for G
where
    G: GraphBase<NodeId: Copy + PartialEq> + Visitable,
    for<'a> &'a G:
        IntoNeighbors + GraphBase<NodeId = G::NodeId, EdgeId = G::EdgeId> + Visitable<Map = G::Map>,
{
    fn dfs_new(&self, start: G::NodeId) -> visit::Dfs<G::NodeId, G::Map> {
        visit::Dfs::new(self, start)
    }
    fn dfs_next(&self, dfs: &mut visit::Dfs<G::NodeId, G::Map>) -> Option<G::NodeId> {
        dfs.next(self)
    }
    fn dfs_reset(&self, dfs: &mut visit::Dfs<G::NodeId, G::Map>) {
        dfs.reset(self)
    }
    fn dfs_iter(&self, dfs: visit::Dfs<G::NodeId, G::Map>) -> Vec<G::NodeId> {
        dfs.iter(self).collect()
    }
    fn dfs_iter_clone(&self, dfs: visit::Dfs<G::NodeId, G::Map>) -> Vec<G::NodeId>
    where
        G::Map: Clone,
    {
        #[allow(clippy::redundant_clone)]
        dfs.iter(self).clone().collect()
    }
    fn bfs_new(&self, start: G::NodeId) -> visit::Bfs<G::NodeId, G::Map> {
        visit::Bfs::new(self, start)
    }
    fn bfs_next(&self, bfs: &mut visit::Bfs<G::NodeId, G::Map>) -> Option<G::NodeId> {
        bfs.next(self)
    }
    fn bfs_iter(&self, bfs: visit::Bfs<G::NodeId, G::Map>) -> Vec<G::NodeId> {
        bfs.iter(self).collect()
    }
    fn bfs_iter_clone(&self, bfs: visit::Bfs<G::NodeId, G::Map>) -> Vec<G::NodeId>
    where
        G::Map: Clone,
    {
        #[allow(clippy::redundant_clone)]
        bfs.iter(self).clone().collect()
    }
    fn post_order_new(&self, start: G::NodeId) -> visit::DfsPostOrder<G::NodeId, G::Map> {
        visit::DfsPostOrder::new(self, start)
    }
    fn post_order_next(&self, dfs: &mut visit::DfsPostOrder<G::NodeId, G::Map>) -> Option<G::NodeId> {
        dfs.next(self)
    }
}

/// A walk through a map of nodes, which is an object of its own, as its type has the type of the nodes in it.
pub trait MapWalk<N> {
    /// All that `Dfs::new(graph, start)` visits, one `next` after the other.
    ///
    /// By hand: functions-by-trait.
    fn dfs_next(&self, start: N) -> Vec<N>;
    /// `Dfs::new(graph, start).iter(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn dfs_iter(&self, start: N) -> Vec<N>;
}

impl<N: graphmap::NodeTrait, E, Ty: EdgeType> MapWalk<N>
    for graphmap::GraphMap<N, E, Ty, std::hash::RandomState>
{
    fn dfs_next(&self, start: N) -> Vec<N> {
        let mut dfs = visit::Dfs::new(self, start);
        std::iter::from_fn(|| dfs.next(self)).collect()
    }
    fn dfs_iter(&self, start: N) -> Vec<N> {
        visit::Dfs::new(self, start).iter(self).collect()
    }
}

/// In an order in which each node comes after all that lead to it.
pub trait Order {
    /// By hand: functions-by-trait.
    fn topo_new(&self) -> Topo;
    /// By hand: functions-by-trait.
    fn topo_with_initials(&self, initials: Vec<NodeIndex>) -> Topo;
    /// By hand: functions-by-trait.
    fn topo_next(&self, topo: &mut Topo) -> Option<NodeIndex>;
}

impl<N, E> Order for graph::DiGraph<N, E, u32> {
    fn topo_new(&self) -> Topo {
        visit::Topo::new(self)
    }
    fn topo_with_initials(&self, initials: Vec<NodeIndex>) -> Topo {
        visit::Topo::with_initials(self, initials)
    }
    fn topo_next(&self, topo: &mut Topo) -> Option<NodeIndex> {
        topo.next(self)
    }
}

/// What every graph has through the traits in `visit`, for a borrow of it. What is an iterator in Rust is a list.
pub trait Nodes: GraphBase<NodeId: Copy> {
    /// By hand: functions-by-trait.
    fn node_identifiers(&self) -> Vec<Self::NodeId>;
}

impl<G> Nodes for G
where
    G: GraphBase<NodeId: Copy>,
    for<'a> &'a G: IntoNodeIdentifiers + GraphBase<NodeId = G::NodeId, EdgeId = G::EdgeId>,
{
    fn node_identifiers(&self) -> Vec<G::NodeId> {
        IntoNodeIdentifiers::node_identifiers(self).collect()
    }
}

/// `node_references`: each node, as the number of its index, with its weight.
pub trait NodeWeightsByHand<N> {
    /// By hand: functions-by-trait.
    fn node_references(&self) -> Vec<(u64, N)>;
}

macro_rules! node_references {
    ($([$($param:tt)*] $graph:ty, $weight:ty;)*) => {$(
        impl<$($param)*> NodeWeightsByHand<$weight> for $graph {
            fn node_references(&self) -> Vec<(u64, $weight)> {
                visit::IntoNodeReferences::node_references(self).map(|node| (NodeIndexable::to_index(self, node.id()) as u64, node.weight().clone())).collect()
            }
        }
    )*};
}

node_references! {
    [N: Clone, E, Ty: EdgeType] Graph<N, E, Ty, u32>, N;
    [N: Clone, E, Ty: EdgeType] stable_graph::StableGraph<N, E, Ty, u32>, N;
    [N: Clone, E, Ty: EdgeType] upstream::csr::Csr<N, E, Ty, u32>, N;
}

/// What a depth first search tells: `DfsEvent`, with the indices of a `Graph`.
///
/// By hand: generic-data.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DfsEvent {
    Discover(NodeIndex, u64),
    TreeEdge(NodeIndex, NodeIndex),
    BackEdge(NodeIndex, NodeIndex),
    CrossForwardEdge(NodeIndex, NodeIndex),
    Finish(NodeIndex, u64),
}

/// `Control<NodeIndex>`.
///
/// By hand: generic-data.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Continue,
    Prune,
    Break(NodeIndex),
}

/// A depth first search, and the places for what one has seen.
pub trait Search {
    /// `depth_first_search`. Gives what the closure stopped with.
    ///
    /// By hand: generic-data.
    fn depth_first_search(
        &self,
        start: Option<NodeIndex>,
        visitor: impl FnMut(DfsEvent) -> Control,
    ) -> Control;
    /// `visit_map`: a place for each node of the graph.
    ///
    /// By hand: functions-by-trait.
    fn visit_map(&self) -> Visited;
}

impl<N, E> Search for graph::DiGraph<N, E, u32> {
    fn depth_first_search(
        &self,
        start: Option<NodeIndex>,
        mut visitor: impl FnMut(DfsEvent) -> Control,
    ) -> Control {
        let control = visit::depth_first_search(self, start, |event| {
            let event = match event {
                visit::DfsEvent::Discover(n, t) => DfsEvent::Discover(n, t.0 as u64),
                visit::DfsEvent::TreeEdge(a, b) => DfsEvent::TreeEdge(a, b),
                visit::DfsEvent::BackEdge(a, b) => DfsEvent::BackEdge(a, b),
                visit::DfsEvent::CrossForwardEdge(a, b) => DfsEvent::CrossForwardEdge(a, b),
                visit::DfsEvent::Finish(n, t) => DfsEvent::Finish(n, t.0 as u64),
            };
            match visitor(event) {
                Control::Continue => visit::Control::Continue,
                Control::Prune => visit::Control::Prune,
                Control::Break(at) => visit::Control::Break(at),
            }
        });
        match control {
            visit::Control::Continue => Control::Continue,
            visit::Control::Prune => Control::Prune,
            visit::Control::Break(at) => Control::Break(at),
        }
    }
    fn visit_map(&self) -> Visited {
        Visited(Visitable::visit_map(self))
    }
}

/// A view of a graph. It lends the graph, and has what the view changes.
macro_rules! views {
    ($($traits:tt $name:ident $over:ident;)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = $traits))]
        pub type $name<
            'a,
            N: Clone + Default + PartialEq + PartialOrd + std::fmt::Debug,
            E: Clone + Default + PartialEq + PartialOrd + std::fmt::Debug,
        > = $over<&'a Graph<N, E, Directed, u32>>;
    )*};
}

views! {
    [Walk, ViewEdges, Strong] ReversedGraph Reversed;
    [Walk, Nodes, UndirectedView] UndirectedGraph UndirectedAdaptor;
}

/// The views of a graph.
pub trait Views<N, E> {
    /// `Reversed(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn reversed(&self) -> Reversed<&Graph<N, E, Directed, u32>>;
    /// `UndirectedAdaptor(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn undirected(&self) -> UndirectedAdaptor<&Graph<N, E, Directed, u32>>;
}

impl<N, E> Views<N, E> for Graph<N, E, Directed, u32> {
    fn reversed(&self) -> Reversed<&Graph<N, E, Directed, u32>> {
        Reversed(self)
    }
    fn undirected(&self) -> UndirectedAdaptor<&Graph<N, E, Directed, u32>> {
        UndirectedAdaptor(self)
    }
}

/// An edge: where it comes from, where it leads to, and its index.
pub type Ends = (NodeIndex, NodeIndex, EdgeIndex);

fn ends<R: EdgeRef<NodeId = NodeIndex, EdgeId = EdgeIndex>>(edge: R) -> Ends {
    (edge.source(), edge.target(), edge.id())
}

/// The edges of a view.
pub trait ViewEdges {
    /// By hand: functions-by-trait.
    fn edges(&self, node: NodeIndex) -> Vec<Ends>;
    /// By hand: functions-by-trait.
    fn edges_directed(&self, node: NodeIndex, direction: Direction) -> Vec<Ends>;
}

impl<N, E> ViewEdges for Reversed<&Graph<N, E, Directed, u32>> {
    fn edges(&self, node: NodeIndex) -> Vec<Ends> {
        IntoEdges::edges(self, node).map(ends).collect()
    }
    fn edges_directed(&self, node: NodeIndex, direction: Direction) -> Vec<Ends> {
        IntoEdgesDirected::edges_directed(self, node, direction).map(ends).collect()
    }
}

/// The same for an undirected graph.
pub trait UnViews {
    /// `Reversed(graph).edges(node)`.
    ///
    /// By hand: functions-by-trait.
    fn reversed_edges(&self, node: NodeIndex) -> Vec<Ends>;
    /// `Reversed(graph).edges_directed(node, direction)`.
    ///
    /// By hand: functions-by-trait.
    fn reversed_edges_directed(&self, node: NodeIndex, direction: Direction) -> Vec<Ends>;
}

impl<N, E> UnViews for graph::UnGraph<N, E, u32> {
    fn reversed_edges(&self, node: NodeIndex) -> Vec<Ends> {
        IntoEdges::edges(Reversed(self), node).map(ends).collect()
    }
    fn reversed_edges_directed(&self, node: NodeIndex, direction: Direction) -> Vec<Ends> {
        IntoEdgesDirected::edges_directed(Reversed(self), node, direction).map(ends).collect()
    }
}

/// `NodeFiltered` and `EdgeFiltered`: each function makes the view with the closure, and uses it once.
pub trait Filtered<E> {
    /// `NodeFiltered::from_fn(graph, keep).edges_directed(node, direction)`.
    ///
    /// By hand: closure-in-type.
    fn node_filtered_from_fn_edges_directed(
        &self,
        keep: impl Fn(NodeIndex) -> bool,
        node: NodeIndex,
        direction: Direction,
    ) -> Vec<Ends>;
    /// `EdgeFiltered::from_fn(graph, keep).edges_directed(node, direction)`.
    ///
    /// By hand: closure-in-type.
    fn edge_filtered_from_fn_edges_directed(
        &self,
        keep: impl Fn(&E) -> bool,
        node: NodeIndex,
        direction: Direction,
    ) -> Vec<Ends>;
    /// What a `DfsPostOrder` visits of `NodeFiltered`, one `next` after the other.
    ///
    /// By hand: closure-in-type.
    fn node_filtered_post_order_next(
        &self,
        keep: impl Fn(NodeIndex) -> bool,
        start: NodeIndex,
    ) -> Vec<NodeIndex>;
    /// `dfs.next(&NodeFiltered(graph, seen))`.
    ///
    /// By hand: closure-in-type.
    fn visited_post_order_next(&self, seen: &Visited, dfs: &mut DfsPostOrder) -> Option<NodeIndex>;
    /// What a `Dfs` visits of `EdgeFiltered`, one `next` after the other.
    ///
    /// By hand: closure-in-type.
    fn edge_filtered_from_fn_dfs_next(&self, keep: impl Fn(&E) -> bool, start: NodeIndex) -> Vec<NodeIndex>;
    /// The same of `Reversed(&filtered)`.
    ///
    /// By hand: closure-in-type.
    fn edge_filtered_from_fn_reversed_dfs_next(
        &self,
        keep: impl Fn(&E) -> bool,
        start: NodeIndex,
    ) -> Vec<NodeIndex>;
    /// A `DfsPostOrder` that has visited all it can of `EdgeFiltered`.
    ///
    /// By hand: closure-in-type.
    fn edge_filtered_from_fn_post_order_next(
        &self,
        keep: impl Fn(&E) -> bool,
        start: NodeIndex,
    ) -> DfsPostOrder;
    /// The weights of `EdgeFiltered::from_fn(graph, keep).edge_references()`.
    ///
    /// By hand: closure-in-type.
    fn edge_filtered_from_fn_edge_references(&self, keep: impl Fn(&E) -> bool) -> Vec<E>
    where
        E: Clone;
    /// `connected_components(&EdgeFiltered::from_fn(graph, keep))`.
    ///
    /// By hand: closure-in-type.
    fn edge_filtered_from_fn_connected_components(&self, keep: impl Fn(&E) -> bool) -> usize;
}

impl<N, E, Ty: EdgeType> Filtered<E> for Graph<N, E, Ty, u32> {
    fn node_filtered_from_fn_edges_directed(
        &self,
        keep: impl Fn(NodeIndex) -> bool,
        node: NodeIndex,
        direction: Direction,
    ) -> Vec<Ends> {
        NodeFiltered::from_fn(self, keep).edges_directed(node, direction).map(ends).collect()
    }
    fn edge_filtered_from_fn_edges_directed(
        &self,
        keep: impl Fn(&E) -> bool,
        node: NodeIndex,
        direction: Direction,
    ) -> Vec<Ends> {
        EdgeFiltered::from_fn(self, |edge: graph::EdgeReference<'_, E, u32>| keep(edge.weight()))
            .edges_directed(node, direction)
            .map(ends)
            .collect()
    }
    fn node_filtered_post_order_next(
        &self,
        keep: impl Fn(NodeIndex) -> bool,
        start: NodeIndex,
    ) -> Vec<NodeIndex> {
        let view = NodeFiltered::from_fn(self, keep);
        let mut dfs = visit::DfsPostOrder::new(&view, start);
        std::iter::from_fn(|| dfs.next(&view)).collect()
    }
    fn visited_post_order_next(&self, seen: &Visited, dfs: &mut DfsPostOrder) -> Option<NodeIndex> {
        dfs.next(&NodeFiltered(self, seen.0.clone()))
    }
    fn edge_filtered_from_fn_dfs_next(&self, keep: impl Fn(&E) -> bool, start: NodeIndex) -> Vec<NodeIndex> {
        let view = EdgeFiltered::from_fn(self, |edge: graph::EdgeReference<'_, E, u32>| keep(edge.weight()));
        let mut dfs = visit::Dfs::new(&view, start);
        std::iter::from_fn(|| dfs.next(&view)).collect()
    }
    fn edge_filtered_from_fn_reversed_dfs_next(
        &self,
        keep: impl Fn(&E) -> bool,
        start: NodeIndex,
    ) -> Vec<NodeIndex> {
        let view = EdgeFiltered::from_fn(self, |edge: graph::EdgeReference<'_, E, u32>| keep(edge.weight()));
        let mut dfs = visit::Dfs::new(&Reversed(&view), start);
        std::iter::from_fn(|| dfs.next(&Reversed(&view))).collect()
    }
    fn edge_filtered_from_fn_post_order_next(
        &self,
        keep: impl Fn(&E) -> bool,
        start: NodeIndex,
    ) -> DfsPostOrder {
        let view = EdgeFiltered::from_fn(self, |edge: graph::EdgeReference<'_, E, u32>| keep(edge.weight()));
        let mut dfs = visit::DfsPostOrder::new(&view, start);
        while dfs.next(&view).is_some() {}
        dfs
    }
    fn edge_filtered_from_fn_edge_references(&self, keep: impl Fn(&E) -> bool) -> Vec<E>
    where
        E: Clone,
    {
        EdgeFiltered::from_fn(self, |edge: graph::EdgeReference<'_, E, u32>| keep(edge.weight()))
            .edge_references()
            .map(|edge| edge.weight().clone())
            .collect()
    }
    fn edge_filtered_from_fn_connected_components(&self, keep: impl Fn(&E) -> bool) -> usize {
        upstream::algo::connected_components(&EdgeFiltered::from_fn(
            self,
            |edge: graph::EdgeReference<'_, E, u32>| keep(edge.weight()),
        ))
    }
}

/// The functions of `WalkNeighbors`, each of which needs the graph.
pub trait Walker<W> {
    /// `walk.next(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn walk_next(&self, walk: &mut W) -> Option<(EdgeIndex, NodeIndex)>;
    /// `walk.next_node(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn walk_next_node(&self, walk: &mut W) -> Option<NodeIndex>;
    /// `walk.next_edge(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn walk_next_edge(&self, walk: &mut W) -> Option<EdgeIndex>;
}

macro_rules! walkers {
    ($($module:ident::$graph:ident)*) => {$(
        impl<N, E, Ty: EdgeType> Walker<$module::WalkNeighbors<u32>> for $module::$graph<N, E, Ty, u32> {
            fn walk_next(&self, walk: &mut $module::WalkNeighbors<u32>) -> Option<(EdgeIndex, NodeIndex)> {
                walk.next(self)
            }
            fn walk_next_node(&self, walk: &mut $module::WalkNeighbors<u32>) -> Option<NodeIndex> {
                walk.next_node(self)
            }
            fn walk_next_edge(&self, walk: &mut $module::WalkNeighbors<u32>) -> Option<EdgeIndex> {
                walk.next_edge(self)
            }
        }
    )*};
}
walkers!(graph::Graph stable_graph::StableGraph);
