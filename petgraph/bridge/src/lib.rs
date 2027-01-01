//! `petgraph` for Blood: a name for each of its types, and a function for what has no such name.
//!
//! What is written by hand calls one function of the crate. The line `By hand:` names the entry in `gaps.toml` that says why
//! `blood::expose` does not do it.

mod algo;
mod costs;
mod index;
mod visit;

pub use algo::*;
pub use costs::*;
pub use index::*;
pub use visit::*;

pub use std::convert::From;
use std::fmt::Debug;
pub use std::iter::{ExactSizeIterator, Iterator};
pub use std::ops::Index;

use upstream::data::{DataMap, DataMapMut};
pub use upstream::visit::{EdgeIndexable, EdgeRef, NodeIndexable};
use upstream::visit::{IntoEdgeReferences, IntoEdges, IntoNeighbors, IntoNodeReferences, NodeCount};
pub use upstream::{Directed, Undirected};
use upstream::{EdgeType, acyclic, adj, csr, graph, graphmap, matrix_graph, stable_graph, unionfind};

#[cfg_attr(blood, blood::expose)]
pub use upstream::Direction;
#[cfg_attr(blood, blood::expose)]
pub use upstream::csr::CsrError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::graph::GraphError;
#[cfg_attr(blood, blood::expose)]
pub use upstream::matrix_graph::MatrixError;

/// Names for the same type with other parameters. The weights have what a graph can ask of them later.
macro_rules! graphs {
    ($($traits:tt $name:ident = $($graph:ident)::+ <N, E, $($rest:ty),*>;)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = $traits))]
        pub type $name<
            N: Clone + Default + PartialEq + PartialOrd + Debug,
            E: Clone + Default + PartialEq + PartialOrd + Debug,
        > = $($graph)::+ <N, E, $($rest),*>;
    )*};
}

graphs! {
    [Index, Walk]
    DiGraphUsize = graph::Graph<N, E, Directed, usize>;
    [Index, NodeIndexable, EdgeIndexable, From, Edges, Nodes, Elements, Raw, Walker, Walk, NodeWeightsByHand, Views, Filtered, Order, Algorithms, Connected, Tarjan, DiAlgorithms, DiCosts, Alike, Adjacent, Cliques, WithDot, DiByHand, Search]
    DiGraph = graph::Graph<N, E, Directed, u32>;
    [Index, NodeIndexable, EdgeIndexable, From, Edges, Nodes, Elements, Raw, Walker, Walk, NodeWeightsByHand, UnViews, Filtered, Algorithms, Connected, Tarjan, UnAlgorithms, UnCosts, Alike, Adjacent, Cliques, WithDot]
    UnGraph = graph::Graph<N, E, Undirected, u32>;
    [Index, NodeIndexable, EdgeIndexable, From, Edges, Nodes, Elements, Stable, Walker, Walk, NodeWeightsByHand, Algorithms, WithDot, StableDiByHand]
    StableDiGraph = stable_graph::StableGraph<N, E, Directed, u32>;
    [Index, NodeIndexable, EdgeIndexable, From, Edges, Nodes, Elements, Stable, Walker, Walk, NodeWeightsByHand, Algorithms, WithDot, StableUnAlgorithms]
    StableUnGraph = stable_graph::StableGraph<N, E, Undirected, u32>;
    [Index, NodeIndexable, Edges, Nodes, Algorithms, Adjacent]
    DiMatrix = matrix_graph::MatrixGraph<N, E, std::hash::RandomState, Directed, Option<E>, u16>;
    [Index, NodeIndexable, Edges, Nodes, Adjacent]
    UnMatrix = matrix_graph::MatrixGraph<N, E, std::hash::RandomState, Undirected, Option<E>, u16>;
    [Index, NodeIndexable, Nodes, NodeWeightsByHand, Walk, OneWay, CsrByHand]
    DiCsr = csr::Csr<N, E, Directed, u32>;
    [Index, NodeIndexable, Nodes, NodeWeightsByHand, Walk, OneWay, CsrByHand]
    UnCsr = csr::Csr<N, E, Undirected, u32>;
}

/// A weight of Blood's. It has what the weights of a graph have, which is where it comes from.
macro_rules! lends {
    ($($(#[$mark:meta])* $name:ident<$($life:lifetime,)* $($param:ident),*> = $type:ty;)*) => {$(
        $(#[$mark])*
        pub type $name<$($life,)* $($param: Clone + Default + PartialEq + PartialOrd + Debug),*> = $type;
    )*};
}

lends! {
    #[cfg_attr(blood, blood::expose)]
    Neighbors<'a, E> = graph::Neighbors<'a, E, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    DiEdges<'a, E> = graph::Edges<'a, E, Directed, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    UnEdges<'a, E> = graph::Edges<'a, E, Undirected, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    DiEdgesConnecting<'a, E> = graph::EdgesConnecting<'a, E, Directed, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    UnEdgesConnecting<'a, E> = graph::EdgesConnecting<'a, E, Undirected, u32>;
    #[cfg_attr(blood, blood::expose(traits = [EdgeRef]))]
    EdgeReference<'a, E> = graph::EdgeReference<'a, E, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    EdgeReferences<'a, E> = graph::EdgeReferences<'a, E, u32>;
    #[cfg_attr(blood, blood::expose)]
    DiExternals<'a, N> = graph::Externals<'a, N, Directed, u32>;
    #[cfg_attr(blood, blood::expose)]
    UnExternals<'a, N> = graph::Externals<'a, N, Undirected, u32>;
    #[cfg_attr(blood, blood::expose)]
    NodeWeightsMut<'a, N> = graph::NodeWeightsMut<'a, N, u32>;
    #[cfg_attr(blood, blood::expose)]
    EdgeWeightsMut<'a, E> = graph::EdgeWeightsMut<'a, E, u32>;

    #[cfg_attr(blood, blood::expose)]
    StableNeighbors<'a, E> = stable_graph::Neighbors<'a, E, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    StableDiEdges<'a, E> = stable_graph::Edges<'a, E, Directed, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    StableUnEdges<'a, E> = stable_graph::Edges<'a, E, Undirected, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    StableDiEdgesConnecting<'a, E> = stable_graph::EdgesConnecting<'a, E, Directed, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    StableUnEdgesConnecting<'a, E> = stable_graph::EdgesConnecting<'a, E, Undirected, u32>;
    #[cfg_attr(blood, blood::expose(traits = [EdgeRef]))]
    StableEdgeReference<'a, E> = stable_graph::EdgeReference<'a, E, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    StableEdgeReferences<'a, E> = stable_graph::EdgeReferences<'a, E, u32>;
    #[cfg_attr(blood, blood::expose)]
    StableDiExternals<'a, N> = stable_graph::Externals<'a, N, Directed, u32>;
    #[cfg_attr(blood, blood::expose)]
    StableUnExternals<'a, N> = stable_graph::Externals<'a, N, Undirected, u32>;
    #[cfg_attr(blood, blood::expose)]
    ListEdgeIndices<'a, E> = adj::EdgeIndices<'a, E, u32>;
    #[cfg_attr(blood, blood::expose)]
    StableNodeIndices<'a, N> = stable_graph::NodeIndices<'a, N, u32>;
    #[cfg_attr(blood, blood::expose)]
    StableEdgeIndices<'a, E> = stable_graph::EdgeIndices<'a, E, u32>;

    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    DiCsrEdges<'a, E> = csr::Edges<'a, E, Directed, u32>;
    #[cfg_attr(blood, blood::expose(traits = [Listed]))]
    UnCsrEdges<'a, E> = csr::Edges<'a, E, Undirected, u32>;
    #[cfg_attr(blood, blood::expose(traits = [EdgeRef]))]
    DiCsrEdgeReference<'a, E> = csr::EdgeReference<'a, E, Directed, u32>;
    #[cfg_attr(blood, blood::expose(traits = [EdgeRef]))]
    UnCsrEdgeReference<'a, E> = csr::EdgeReference<'a, E, Undirected, u32>;

    #[cfg_attr(blood, blood::expose)]
    DiMatrixNeighbors<'a, E> = matrix_graph::Neighbors<'a, Directed, Option<E>, u16>;
    #[cfg_attr(blood, blood::expose)]
    UnMatrixNeighbors<'a, E> = matrix_graph::Neighbors<'a, Undirected, Option<E>, u16>;
    #[cfg_attr(blood, blood::expose(traits = [ListedByEnds]))]
    DiMatrixEdges<'a, E> = matrix_graph::Edges<'a, Directed, Option<E>, u16>;
    #[cfg_attr(blood, blood::expose(traits = [ListedByEnds]))]
    UnMatrixEdges<'a, E> = matrix_graph::Edges<'a, Undirected, Option<E>, u16>;

    #[cfg_attr(blood, blood::expose(traits = [NodeIndexable, Nodes, Walk, OneWay, ListByHand, WithDot]))]
    List<E> = adj::List<E, u32>;
    #[cfg_attr(blood, blood::expose(traits = [EdgeRef]))]
    ListEdgeReference<'a, E> = adj::EdgeReference<'a, E, u32>;
    #[cfg_attr(blood, blood::expose)]
    ListEdgeReferences<'a, E> = adj::EdgeReferences<'a, E, u32>;
    #[cfg_attr(blood, blood::expose)]
    ListOutgoingReferences<'a, E> = adj::OutgoingEdgeReferences<'a, E, u32>;
}

#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub type NodeIndices = graph::NodeIndices<u32>;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub type EdgeIndices = graph::EdgeIndices<u32>;
#[cfg_attr(blood, blood::expose(traits = [ExactSizeIterator]))]
pub type ListNodeIndices = adj::NodeIndices<u32>;
#[cfg_attr(blood, blood::expose)]
pub type WalkNeighbors = graph::WalkNeighbors<u32>;
#[cfg_attr(blood, blood::expose)]
pub type StableWalkNeighbors = stable_graph::WalkNeighbors<u32>;
#[cfg_attr(blood, blood::expose)]
pub type ListEdgeIndex = adj::EdgeIndex<u32>;
#[cfg_attr(blood, blood::expose)]
pub type List16EdgeIndex = adj::EdgeIndex<u16>;
#[cfg_attr(blood, blood::expose)]
pub type List8EdgeIndex = adj::EdgeIndex<u8>;
#[cfg_attr(blood, blood::expose)]
pub type ListOutgoing = adj::OutgoingEdgeIndices<u32>;

/// A graph whose nodes are the keys of a map.
macro_rules! maps {
    ($([$($more:ident)*] $name:ident $ty:ident $neighbors:ident $directed:ident $edges:ident $edges_directed:ident $all:ident $all_mut:ident;)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = [MapByHand, Nodes, MapWalk, MapCosts, WithDot $(, $more)*]))]
        pub type $name<N: Copy + Ord + std::hash::Hash + Debug, E: Clone + Default + PartialEq + PartialOrd + Debug> =
            graphmap::GraphMap<N, E, $ty, std::hash::RandomState>;
        #[cfg_attr(blood, blood::expose)]
        pub type $neighbors<'a, N: Copy + Ord + std::hash::Hash + Debug> = graphmap::Neighbors<'a, N, $ty>;
        #[cfg_attr(blood, blood::expose)]
        pub type $directed<'a, N: Copy + Ord + std::hash::Hash + Debug> = graphmap::NeighborsDirected<'a, N, $ty>;
        #[cfg_attr(blood, blood::expose)]
        pub type $edges<'a, N: Copy + Ord + std::hash::Hash + Debug, E: Clone + Default + PartialEq + PartialOrd + Debug> =
            graphmap::Edges<'a, N, E, $ty, std::hash::RandomState>;
        #[cfg_attr(blood, blood::expose)]
        pub type $edges_directed<'a, N: Copy + Ord + std::hash::Hash + Debug, E: Clone + Default + PartialEq + PartialOrd + Debug> =
            graphmap::EdgesDirected<'a, N, E, $ty, std::hash::RandomState>;
        #[cfg_attr(blood, blood::expose)]
        pub type $all<'a, N: Copy + Ord + std::hash::Hash + Debug, E: Clone + Default + PartialEq + PartialOrd + Debug> =
            graphmap::AllEdges<'a, N, E, $ty>;
        #[cfg_attr(blood, blood::expose)]
        pub type $all_mut<'a, N: Copy + Ord + std::hash::Hash + Debug, E: Clone + Default + PartialEq + PartialOrd + Debug> =
            graphmap::AllEdgesMut<'a, N, E, $ty>;
    )*};
}

maps! {
    [Algorithms DiMapByHand] DiGraphMap Directed DiMapNeighbors DiMapNeighborsDirected DiMapEdges DiMapEdgesDirected DiMapAllEdges DiMapAllEdgesMut;
    [Algorithms] UnGraphMap Undirected UnMapNeighbors UnMapNeighborsDirected UnMapEdges UnMapEdgesDirected UnMapAllEdges UnMapAllEdgesMut;
}
#[cfg_attr(blood, blood::expose)]
pub type MapNodes<'a, N: Copy + Ord + std::hash::Hash + Debug> = graphmap::Nodes<'a, N>;

/// Graphs without weights, whose indices have another size.
macro_rules! units {
    ($($traits:tt $name:ident = $type:ty;)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = $traits))]
        pub type $name = $type;
    )*};
}

units! {
    [] DiGraph8 = graph::Graph<(), (), Directed, u8>;
    [] UnGraph8 = graph::Graph<(), (), Undirected, u8>;
    [Edges, Nodes, Adjacent] DiGraph16 = graph::Graph<(), (), Directed, u16>;
    [Edges, Nodes, Adjacent, Graph6] UnGraph16 = graph::Graph<(), (), Undirected, u16>;
    [Edges, Nodes, Adjacent] StableDiGraph16 = stable_graph::StableGraph<(), (), Directed, u16>;
    [Edges, Nodes, Adjacent, Graph6] StableUnGraph16 = stable_graph::StableGraph<(), (), Undirected, u16>;
    [Nodes, Adjacent] DiGraphMap16 = graphmap::GraphMap<u16, (), Directed>;
    [Nodes, Adjacent, Graph6] UnGraphMap16 = graphmap::GraphMap<u16, (), Undirected>;
    [Edges, Nodes, Adjacent] DiMatrix16 = matrix_graph::DiMatrix<(), ()>;
    [Edges, Nodes, Adjacent, Graph6] UnMatrix16 = matrix_graph::UnMatrix<(), ()>;
    [Nodes, AdjacentCsr] DiCsr16 = csr::Csr<(), (), Directed, u16>;
    [Nodes, AdjacentCsr, Graph6] UnCsr16 = csr::Csr<(), (), Undirected, u16>;
    [Nodes, Adjacent] List16 = adj::List<(), u16>;
    [Nodes, ListAlgorithms] List8 = adj::List<(), u8>;
    [] DiMatrix8 = matrix_graph::MatrixGraph<(), u32, std::hash::RandomState, Directed, Option<u32>, u8>;
    [] NotZeroMatrix = matrix_graph::MatrixGraph<(), i32, std::hash::RandomState, Directed, matrix_graph::NotZero<i32>, u16>;
    [] NotZeroF32Matrix = matrix_graph::MatrixGraph<(), f32, std::hash::RandomState, Directed, matrix_graph::NotZero<f32>, u16>;
    [] StableUnGraphUsize = stable_graph::StableGraph<(), (), Undirected, usize>;
    [] UnionFind = unionfind::UnionFind<u32>;
    [] UnionFind8 = unionfind::UnionFind<u8>;
}

/// Graphs whose weights the algorithm adds up, which needs numbers of Rust's.
macro_rules! numbers {
    ($($traits:tt $name:ident = $($graph:ident)::+ <$node:ty, $edge:ty, $ty:ident>;)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = $traits))]
        pub type $name = $($graph)::+ <$node, $edge, $ty, u32>;
    )*};
}

numbers! {
    [Edges, Flow] FlowU16 = graph::Graph<u64, u16, Directed>;
    [Edges, Flow] FlowF32 = graph::Graph<u64, f32, Directed>;
    [Edges, Flow] FlowU8F32 = graph::Graph<u8, f32, Directed>;
    [Edges, Flow] FlowU8 = graph::Graph<u8, u8, Directed>;
    [Edges, Flow] FlowU32 = graph::Graph<(), u32, Directed>;
    [Edges, Flow] StableFlowU16 = stable_graph::StableGraph<u64, u16, Directed>;
    [Edges, Flow] StableFlowU32 = stable_graph::StableGraph<(), u32, Directed>;
    [Edges, FloatPaths] FloatGraph = graph::Graph<(), f64, Directed>;
    [Edges, FloatPaths] FloatGraphF32 = graph::Graph<(), f32, Directed>;
    [Edges, FloatPaths] UnFloatGraphF32 = graph::Graph<(), f32, Undirected>;
    [FloatPaths, FloatCsrByHand] FloatCsr = csr::Csr<(), f64, Directed>;
    [Edges, Steiner] SteinerGraph = graph::Graph<(), i32, Undirected>;
    [Nodes, Stable, SteinerByHand] SteinerTree = stable_graph::StableGraph<(), i32, Undirected>;
}

/// Graphs with texts of Rust's at their nodes and edges.
#[cfg_attr(blood, blood::expose)]
pub type TextGraph = stable_graph::StableGraph<String, String, Directed, u32>;
#[cfg_attr(blood, blood::expose(traits = [WithDot, WithAttrGetters]))]
pub type TextUnGraph = graph::Graph<String, String, Undirected, u32>;
#[cfg_attr(blood, blood::expose(traits = [WithDot, WithAttrGetters]))]
pub type TextDiGraph = graph::Graph<String, String, Directed, u32>;

/// A directed graph that refuses an edge which would close a cycle.
#[cfg_attr(blood, blood::expose(traits = [AcyclicByHand]))]
pub type AcyclicGraph<
    N: Clone + Default + PartialEq + PartialOrd + Debug,
    E: Clone + Default + PartialEq + PartialOrd + Debug,
> = acyclic::Acyclic<graph::Graph<N, E, Directed, u32>>;
#[cfg_attr(blood, blood::expose(traits = [AcyclicByHand]))]
pub type AcyclicStableGraph<
    N: Clone + Default + PartialEq + PartialOrd + Debug,
    E: Clone + Default + PartialEq + PartialOrd + Debug,
> = acyclic::Acyclic<stable_graph::StableGraph<N, E, Directed, u32>>;
#[cfg_attr(blood, blood::expose(traits = [AcyclicMapByHand]))]
pub type AcyclicGraphMap = acyclic::Acyclic<graphmap::GraphMap<usize, (), Directed>>;
#[cfg_attr(blood, blood::expose)]
pub use upstream::acyclic::TopologicalPosition;

/// What a test compares of the edges that Rust lends one by one, each of which is an object.
pub trait Listed<E> {
    /// Where each edge comes from and leads to, its index and its weight.
    ///
    /// By hand: collect-borrows.
    fn listed(self) -> Vec<(u32, u32, u32, E)>;
}

macro_rules! listed {
    ($($(#[$($param:tt)*])? $edges:ty;)*) => {$(
        impl<E: Clone $(, $($param)*)?> Listed<E> for $edges {
            fn listed(self) -> Vec<(u32, u32, u32, E)> {
                self.map(|edge| (edge.source().index() as u32, edge.target().index() as u32, edge.id().index() as u32, edge.weight().clone()))
                    .collect()
            }
        }
    )*};
}

listed! {
    #[Ty: EdgeType] graph::Edges<'_, E, Ty, u32>;
    #[Ty: EdgeType] graph::EdgesConnecting<'_, E, Ty, u32>;
    graph::EdgeReferences<'_, E, u32>;
    #[Ty: EdgeType] stable_graph::Edges<'_, E, Ty, u32>;
    #[Ty: EdgeType] stable_graph::EdgesConnecting<'_, E, Ty, u32>;
    stable_graph::EdgeReferences<'_, E, u32>;
}

impl<E: Clone, Ty: EdgeType> Listed<E> for csr::Edges<'_, E, Ty, u32> {
    fn listed(self) -> Vec<(u32, u32, u32, E)> {
        self.map(|edge| (edge.source(), edge.target(), edge.id() as u32, edge.weight().clone())).collect()
    }
}

/// The same of a matrix, whose edges are known by the nodes that they connect.
pub trait ListedByEnds<E> {
    /// By hand: collect-borrows.
    fn listed(self) -> Vec<(u32, u32, E)>;
}

impl<E: Clone, Ty: EdgeType> ListedByEnds<E> for matrix_graph::Edges<'_, Ty, Option<E>, u16> {
    fn listed(self) -> Vec<(u32, u32, E)> {
        self.map(|(source, target, weight)| (source.index() as u32, target.index() as u32, weight.clone()))
            .collect()
    }
}

/// A graph that is made of edges.
pub trait Edges: Sized {
    type Node;
    type Weight;

    /// With a weight for each edge.
    ///
    /// By hand: functions-by-trait.
    fn extend_with_edges(&mut self, edges: Vec<(Self::Node, Self::Node, Self::Weight)>);
    /// Each weight is the default of its type.
    ///
    /// By hand: functions-by-trait.
    fn extend_with_edges_default(&mut self, edges: Vec<(Self::Node, Self::Node)>);
    /// By hand: functions-by-trait.
    fn from_edges(edges: Vec<(Self::Node, Self::Node, Self::Weight)>) -> Self;
    /// By hand: functions-by-trait.
    fn from_edges_default(edges: Vec<(Self::Node, Self::Node)>) -> Self;
}

macro_rules! edges {
    ($($graph:ty, [$($param:tt)*];)*) => {$(
        impl<N: Default, E: Default, Ty: EdgeType, $($param)*> Edges for $graph {
            type Node = Ix;
            type Weight = E;

            fn extend_with_edges(&mut self, edges: Vec<(Self::Node, Self::Node, E)>) {
                self.extend_with_edges(edges)
            }
            fn extend_with_edges_default(&mut self, edges: Vec<(Self::Node, Self::Node)>) {
                self.extend_with_edges(edges)
            }
            fn from_edges(edges: Vec<(Self::Node, Self::Node, E)>) -> Self {
                <$graph>::from_edges(edges)
            }
            fn from_edges_default(edges: Vec<(Self::Node, Self::Node)>) -> Self {
                <$graph>::from_edges(edges)
            }
        }
    )*};
}

edges! {
    graph::Graph<N, E, Ty, Ix>, [Ix: graph::IndexType];
    stable_graph::StableGraph<N, E, Ty, Ix>, [Ix: graph::IndexType];
    matrix_graph::MatrixGraph<N, E, S, Ty, Null, Ix>,
        [S: std::hash::BuildHasher + Default, Null: matrix_graph::Nullable<Wrapped = E>, Ix: graph::IndexType];
}

/// What a `Graph` keeps, and lends as slices of its own structs.
pub trait Raw<N, E> {
    /// `raw_nodes`: the weight of each, as a copy.
    ///
    /// By hand: lists-of-objects.
    fn raw_nodes(&self) -> Vec<N>;
    /// `raw_edges`: the source, the target and the weight of each, as a copy.
    ///
    /// By hand: lists-of-objects.
    fn raw_edges(&self) -> Vec<(u32, u32, E)>;
    /// By hand: opaque-results.
    fn node_weights(&self) -> Vec<N>;
    /// By hand: opaque-results.
    fn edge_weights(&self) -> Vec<E>;
    /// Both weights, to change the first with the second.
    ///
    /// By hand: other-instances.
    fn index_twice_mut(&mut self, node: NodeIndex, edge: EdgeIndex) -> (&mut N, &mut E);
    /// `retain_edges` with a closure that only asks where an edge leads.
    ///
    /// By hand: lent-generic-object.
    fn retain_edges(&mut self, keep: impl FnMut((NodeIndex, NodeIndex), &E) -> bool);
}

impl<N: Clone, E: Clone, Ty: EdgeType> Raw<N, E> for graph::Graph<N, E, Ty, u32> {
    fn raw_nodes(&self) -> Vec<N> {
        self.raw_nodes().iter().map(|node| node.weight.clone()).collect()
    }
    fn node_weights(&self) -> Vec<N> {
        self.node_weights().cloned().collect()
    }
    fn edge_weights(&self) -> Vec<E> {
        self.edge_weights().cloned().collect()
    }
    fn raw_edges(&self) -> Vec<(u32, u32, E)> {
        self.raw_edges()
            .iter()
            .map(|edge| (edge.source().index() as u32, edge.target().index() as u32, edge.weight.clone()))
            .collect()
    }
    fn index_twice_mut(&mut self, node: NodeIndex, edge: EdgeIndex) -> (&mut N, &mut E) {
        self.index_twice_mut(node, edge)
    }
    fn retain_edges(&mut self, mut keep: impl FnMut((NodeIndex, NodeIndex), &E) -> bool) {
        self.retain_edges(|graph, edge| keep(graph.edge_endpoints(edge).unwrap(), &graph[edge]))
    }
}

/// What a `StableGraph` has besides.
pub trait Stable<N, E> {
    /// By hand: functions-by-trait.
    fn edge_references(&self) -> stable_graph::EdgeReferences<'_, E, u32>;
    /// By hand: opaque-results.
    fn node_weights(&self) -> Vec<N>;
    /// By hand: opaque-results.
    fn edge_weights(&self) -> Vec<E>;
    /// Adds one to each weight, or whatever `change` does.
    ///
    /// By hand: opaque-results.
    fn node_weights_mut(&mut self, change: impl FnMut(&mut N)) -> u64;
    /// By hand: opaque-results.
    fn edge_weights_mut(&mut self, change: impl FnMut(&mut E)) -> u64;
    /// By hand: lent-generic-object.
    fn retain_edges(&mut self, keep: impl FnMut((NodeIndex, NodeIndex), &E) -> bool);
    /// By hand: lent-generic-object.
    fn retain_nodes(&mut self, keep: impl FnMut(NodeIndex, &N) -> bool);
}

impl<N: Clone, E: Clone, Ty: EdgeType> Stable<N, E> for stable_graph::StableGraph<N, E, Ty, u32> {
    fn edge_references(&self) -> stable_graph::EdgeReferences<'_, E, u32> {
        IntoEdgeReferences::edge_references(self)
    }
    fn node_weights(&self) -> Vec<N> {
        self.node_weights().cloned().collect()
    }
    fn edge_weights(&self) -> Vec<E> {
        self.edge_weights().cloned().collect()
    }
    fn node_weights_mut(&mut self, change: impl FnMut(&mut N)) -> u64 {
        self.node_weights_mut().map(change).count() as u64
    }
    fn edge_weights_mut(&mut self, change: impl FnMut(&mut E)) -> u64 {
        self.edge_weights_mut().map(change).count() as u64
    }
    fn retain_edges(&mut self, mut keep: impl FnMut((NodeIndex, NodeIndex), &E) -> bool) {
        self.retain_edges(|graph, edge| keep(graph.edge_endpoints(edge).unwrap(), &graph[edge]))
    }
    fn retain_nodes(&mut self, mut keep: impl FnMut(NodeIndex, &N) -> bool) {
        self.retain_nodes(|graph, node| keep(node, &graph[node]))
    }
}

/// Functions for a graph with directed edges.
pub trait DiByHand<N, E> {
    /// By hand: other-instances.
    fn into_edge_type(self) -> graph::UnGraph<N, E, u32>;
}

impl<N, E> DiByHand<N, E> for graph::DiGraph<N, E, u32> {
    fn into_edge_type(self) -> graph::UnGraph<N, E, u32> {
        self.into_edge_type()
    }
}

/// What a `GraphMap` has besides.
pub trait MapByHand<N, E>: Sized {
    /// By hand: functions-by-trait.
    fn from_edges(edges: Vec<(N, N, E)>) -> Self;
    /// By hand: functions-by-trait.
    fn from_edges_default(edges: Vec<(N, N)>) -> Self;
    /// By hand: functions-by-trait.
    fn extend(&mut self, edges: Vec<(N, N, E)>);
    /// `map[(a, b)]`.
    ///
    /// By hand: other-instances.
    fn index_edge(&self, a: N, b: N) -> &E;
}

/// What goes from a `GraphMap` to a `Graph` and back, for directed edges. The `Graph` is a list of its nodes and one of its
/// edges here: with nodes that are `Copy` it is another type in Rust than the one that Blood has a name for.
pub trait DiMapByHand<N, E>: Sized {
    /// By hand: other-instances.
    fn into_graph(self) -> (Vec<N>, Vec<(u32, u32, E)>);
    /// By hand: other-instances.
    fn from_graph(nodes: Vec<N>, edges: Vec<(u32, u32, E)>) -> Self;
    /// `is_isomorphic(graph, self)`.
    ///
    /// By hand: functions-by-trait.
    fn is_isomorphic_to_graph(&self, nodes: Vec<N>, edges: Vec<(u32, u32, E)>) -> bool;
}

/// The graph with these nodes and these edges.
fn graph_of<N, E>(nodes: Vec<N>, edges: Vec<(u32, u32, E)>) -> graph::DiGraph<N, E, u32> {
    let mut graph = graph::DiGraph::default();
    for node in nodes {
        graph.add_node(node);
    }
    for (a, b, weight) in edges {
        graph.add_edge(a.into(), b.into(), weight);
    }
    graph
}

impl<N: graphmap::NodeTrait, E: Clone> DiMapByHand<N, E>
    for graphmap::GraphMap<N, E, Directed, std::hash::RandomState>
{
    fn into_graph(self) -> (Vec<N>, Vec<(u32, u32, E)>) {
        let graph: graph::DiGraph<N, E, u32> = self.into_graph();
        (Raw::node_weights(&graph), Raw::raw_edges(&graph))
    }
    fn from_graph(nodes: Vec<N>, edges: Vec<(u32, u32, E)>) -> Self {
        Self::from_graph(graph_of(nodes, edges))
    }
    fn is_isomorphic_to_graph(&self, nodes: Vec<N>, edges: Vec<(u32, u32, E)>) -> bool {
        upstream::algo::is_isomorphic(&graph_of(nodes, edges), self)
    }
}

impl<N: graphmap::NodeTrait, E: Default, Ty: EdgeType> MapByHand<N, E>
    for graphmap::GraphMap<N, E, Ty, std::hash::RandomState>
{
    fn from_edges(edges: Vec<(N, N, E)>) -> Self {
        Self::from_edges(edges)
    }
    fn from_edges_default(edges: Vec<(N, N)>) -> Self {
        Self::from_edges(edges)
    }
    fn extend(&mut self, edges: Vec<(N, N, E)>) {
        Extend::extend(self, edges)
    }
    fn index_edge(&self, a: N, b: N) -> &E {
        &self[(a, b)]
    }
}

/// A `GraphMap` with a hasher of its own.
#[cfg_attr(blood, blood::expose)]
pub type FxGraphMap<
    N: Copy + Ord + std::hash::Hash + Debug,
    E: Clone + Default + PartialEq + PartialOrd + Debug,
> = graphmap::GraphMap<N, E, Directed, fxhash::FxBuildHasher>;

/// What a `Csr` has besides.
pub trait CsrByHand<E>: Sized {
    /// By hand: functions-by-trait.
    fn from_sorted_edges(edges: Vec<(u32, u32, E)>) -> Result<Self, csr::EdgesNotSorted>;
    /// By hand: functions-by-trait.
    fn from_sorted_edges_default(edges: Vec<(u32, u32)>) -> Result<Self, csr::EdgesNotSorted>;
}

impl<N: Default + Clone, E: Default + Clone, Ty: EdgeType> CsrByHand<E> for csr::Csr<N, E, Ty, u32> {
    fn from_sorted_edges(edges: Vec<(u32, u32, E)>) -> Result<Self, csr::EdgesNotSorted> {
        from_sorted(edges)
    }
    fn from_sorted_edges_default(edges: Vec<(u32, u32)>) -> Result<Self, csr::EdgesNotSorted> {
        from_sorted(edges)
    }
}

/// `Csr::from_sorted_edges`, which is there for directed graphs only.
fn from_sorted<N: Default + Clone, E: Default + Clone, Ty: EdgeType, Edge>(
    edges: Vec<Edge>,
) -> Result<csr::Csr<N, E, Ty, u32>, csr::EdgesNotSorted>
where
    Edge: Clone + upstream::IntoWeightedEdge<E, NodeId = u32>,
{
    csr::Csr::from_sorted_edges(&edges)
}

/// `Csr::from_sorted_edges` and `edge_references`, with weights of Rust's.
pub trait FloatCsrByHand: Sized {
    /// By hand: functions-by-trait.
    fn from_sorted_edges(edges: Vec<(u32, u32, f64)>) -> Result<Self, csr::EdgesNotSorted>;
    /// The source, the target and the weight of each.
    ///
    /// By hand: functions-by-trait.
    fn edge_references(&self) -> Vec<(u32, u32, f64)>;
}

impl FloatCsrByHand for FloatCsr {
    fn from_sorted_edges(edges: Vec<(u32, u32, f64)>) -> Result<Self, csr::EdgesNotSorted> {
        csr::Csr::from_sorted_edges(&edges)
    }
    fn edge_references(&self) -> Vec<(u32, u32, f64)> {
        IntoEdgeReferences::edge_references(self).map(|e| (e.source(), e.target(), *e.weight())).collect()
    }
}

/// What a `List` has only through traits for a borrow of it.
pub trait ListByHand<E> {
    /// By hand: functions-by-trait.
    fn node_count(&self) -> usize;
    /// By hand: functions-by-trait.
    fn node_references(&self) -> Vec<u32>;
    /// By hand: functions-by-trait.
    fn edge_references(&self) -> adj::EdgeReferences<'_, E, u32>;
    /// By hand: functions-by-trait.
    fn add_node_from_edges(&mut self, edges: Vec<(u32, E)>) -> u32;
    /// By hand: functions-by-trait.
    fn edges(&self, from: u32) -> adj::OutgoingEdgeReferences<'_, E, u32>;
    /// By hand: functions-by-trait.
    fn neighbors(&self, from: u32) -> Vec<u32>;
    /// By hand: functions-by-trait.
    fn edge_weight(&self, edge: &ListEdgeIndex) -> Option<&E>;
    /// By hand: functions-by-trait.
    fn edge_weight_mut(&mut self, edge: &ListEdgeIndex) -> Option<&mut E>;
}

impl<E> ListByHand<E> for adj::List<E, u32> {
    fn node_count(&self) -> usize {
        NodeCount::node_count(self)
    }
    fn node_references(&self) -> Vec<u32> {
        IntoNodeReferences::node_references(self).collect()
    }
    fn add_node_from_edges(&mut self, edges: Vec<(u32, E)>) -> u32 {
        self.add_node_from_edges(edges.into_iter())
    }
    fn edge_references(&self) -> adj::EdgeReferences<'_, E, u32> {
        IntoEdgeReferences::edge_references(self)
    }
    fn edges(&self, from: u32) -> adj::OutgoingEdgeReferences<'_, E, u32> {
        IntoEdges::edges(self, from)
    }
    fn neighbors(&self, from: u32) -> Vec<u32> {
        IntoNeighbors::neighbors(self, from).collect()
    }
    fn edge_weight(&self, edge: &ListEdgeIndex) -> Option<&E> {
        DataMap::edge_weight(self, *edge)
    }
    fn edge_weight_mut(&mut self, edge: &ListEdgeIndex) -> Option<&mut E> {
        DataMapMut::edge_weight_mut(self, *edge)
    }
}
