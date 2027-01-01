//! Algorithms that ask nothing of the weights, and what a graph can be written as.

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::RandomState;

use upstream::data::{Element, ElementIterator, FromElements};
use upstream::dot::Dot;
use upstream::graph::{self, Graph};
use upstream::graph6::{FromGraph6, ToGraph6};
use upstream::visit::{
    EdgeRef, GetAdjacencyMatrix, GraphBase, IntoEdgeReferences, IntoNeighbors, IntoNeighborsDirected,
    IntoNodeIdentifiers, NodeCompactIndexable, NodeIndexable, Reversed, Visitable,
};
use upstream::{EdgeType, acyclic, adj, algo, csr, graphmap, stable_graph};

use crate::{DfsSpace, EdgeIndex, NodeIndex};

/// Algorithms for a graph of every kind.
pub trait Algorithms: GraphBase<NodeId: Copy> {
    /// By hand: functions-by-trait.
    fn kosaraju_scc(&self) -> Vec<Vec<Self::NodeId>>;
    /// By hand: functions-by-trait.
    fn tarjan_scc(&self) -> Vec<Vec<Self::NodeId>>;
    /// By hand: functions-by-trait.
    fn is_cyclic_directed(&self) -> bool;
}

impl<G> Algorithms for G
where
    G: GraphBase<NodeId: Copy> + Visitable,
    for<'a> &'a G: IntoNeighborsDirected
        + IntoNodeIdentifiers
        + NodeIndexable
        + Visitable
        + GraphBase<NodeId = G::NodeId, EdgeId = G::EdgeId>,
{
    fn kosaraju_scc(&self) -> Vec<Vec<G::NodeId>> {
        algo::kosaraju_scc(self)
    }
    fn tarjan_scc(&self) -> Vec<Vec<G::NodeId>> {
        algo::tarjan_scc(self)
    }
    fn is_cyclic_directed(&self) -> bool {
        algo::is_cyclic_directed(self)
    }
}

/// `tarjan_scc` where there is no way back along an edge.
pub trait OneWay {
    /// By hand: functions-by-trait.
    fn tarjan_scc(&self) -> Vec<Vec<u32>>;
}

macro_rules! one_way {
    ($([$($param:tt)*] $graph:ty;)*) => {$(
        impl<$($param)*> OneWay for $graph {
            fn tarjan_scc(&self) -> Vec<Vec<u32>> {
                algo::tarjan_scc(self)
            }
        }
    )*};
}
one_way! {
    [E] adj::List<E, u32>;
    [N, E, Ty: EdgeType] csr::Csr<N, E, Ty, u32>;
}

/// `kosaraju_scc` of a view of a graph.
pub trait Strong {
    /// By hand: functions-by-trait.
    fn kosaraju_scc(&self) -> Vec<Vec<NodeIndex>>;
}

impl<N, E> Strong for Reversed<&graph::DiGraph<N, E, u32>> {
    fn kosaraju_scc(&self) -> Vec<Vec<NodeIndex>> {
        algo::kosaraju_scc(Reversed(self.0))
    }
}

/// The number of components.
pub trait Connected {
    /// By hand: functions-by-trait.
    fn connected_components(&self) -> usize;
}

impl<G> Connected for G
where
    for<'a> &'a G: NodeCompactIndexable + IntoEdgeReferences,
{
    fn connected_components(&self) -> usize {
        algo::connected_components(self)
    }
}

/// What `adjacency_matrix` gives: a type of its own for each kind of graph.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub struct AdjacencyMatrix(Box<dyn std::any::Any + Send + Sync>);

/// Whether two nodes are next to each other.
pub trait Adjacent: GraphBase<NodeId: Copy> {
    /// By hand: functions-by-trait.
    fn adjacency_matrix(&self) -> AdjacencyMatrix;
    /// By hand: functions-by-trait.
    fn is_adjacent(&self, matrix: &AdjacencyMatrix, a: Self::NodeId, b: Self::NodeId) -> bool;
    /// The source and the target of each edge.
    ///
    /// By hand: functions-by-trait.
    fn edge_references_ends(&self) -> Vec<(Self::NodeId, Self::NodeId)>;
}

impl<G> Adjacent for G
where
    G: GraphBase<NodeId: Copy> + GetAdjacencyMatrix<AdjMatrix: Send + Sync + 'static>,
    for<'a> &'a G: IntoEdgeReferences + GraphBase<NodeId = G::NodeId, EdgeId = G::EdgeId>,
{
    fn adjacency_matrix(&self) -> AdjacencyMatrix {
        AdjacencyMatrix(Box::new(GetAdjacencyMatrix::adjacency_matrix(self)))
    }
    fn is_adjacent(&self, matrix: &AdjacencyMatrix, a: G::NodeId, b: G::NodeId) -> bool {
        GetAdjacencyMatrix::is_adjacent(
            self,
            matrix.0.downcast_ref().expect("the matrix of such a graph"),
            a,
            b,
        )
    }
    fn edge_references_ends(&self) -> Vec<(G::NodeId, G::NodeId)> {
        IntoEdgeReferences::edge_references(self).map(|edge| (edge.source(), edge.target())).collect()
    }
}

/// The same where the matrix comes from a reference.
pub trait AdjacentCsr {
    /// By hand: functions-by-trait.
    fn adjacency_matrix(&self) -> AdjacencyMatrix;
    /// By hand: functions-by-trait.
    fn is_adjacent(&self, matrix: &AdjacencyMatrix, a: u16, b: u16) -> bool;
    /// The source and the target of each edge.
    ///
    /// By hand: functions-by-trait.
    fn edge_references_ends(&self) -> Vec<(u16, u16)>;
}

impl<N, E, Ty: EdgeType> AdjacentCsr for csr::Csr<N, E, Ty, u16> {
    fn adjacency_matrix(&self) -> AdjacencyMatrix {
        AdjacencyMatrix(Box::new(GetAdjacencyMatrix::adjacency_matrix(&self)))
    }
    fn is_adjacent(&self, matrix: &AdjacencyMatrix, a: u16, b: u16) -> bool {
        GetAdjacencyMatrix::is_adjacent(
            &self,
            matrix.0.downcast_ref().expect("the matrix of such a graph"),
            a,
            b,
        )
    }
    fn edge_references_ends(&self) -> Vec<(u16, u16)> {
        IntoEdgeReferences::edge_references(self).map(|edge| (edge.source(), edge.target())).collect()
    }
}

/// `maximal_cliques`, and the matrix for one that is written in Blood.
pub trait Cliques {
    /// By hand: functions-by-trait.
    fn maximal_cliques(&self) -> Vec<HashSet<NodeIndex>>;
}

impl<N, E, Ty: EdgeType> Cliques for Graph<N, E, Ty, u32> {
    fn maximal_cliques(&self) -> Vec<HashSet<NodeIndex>> {
        algo::maximal_cliques(self).into_iter().map(|clique| clique.into_iter().collect()).collect()
    }
}

/// Simple paths, and whether two graphs are alike.
pub trait Alike<N, E>: Sized {
    /// All that `all_simple_paths` gives, or the first `take` of it.
    ///
    /// By hand: functions-by-trait.
    fn all_simple_paths(
        &self,
        from: NodeIndex,
        to: NodeIndex,
        min_intermediate_nodes: usize,
        max_intermediate_nodes: Option<usize>,
        take: Option<usize>,
    ) -> Vec<Vec<NodeIndex>>;
    /// By hand: functions-by-trait.
    fn all_simple_paths_multi(
        &self,
        from: NodeIndex,
        to: HashSet<NodeIndex>,
        min_intermediate_nodes: usize,
        max_intermediate_nodes: Option<usize>,
    ) -> Vec<Vec<NodeIndex>>;
    /// By hand: functions-by-trait.
    fn is_isomorphic(&self, other: &Self) -> bool;
    /// By hand: functions-by-trait.
    fn is_isomorphic_subgraph(&self, other: &Self) -> bool;
    /// By hand: functions-by-trait.
    fn is_isomorphic_matching(
        &self,
        other: &Self,
        node_match: impl FnMut(&N, &N) -> bool,
        edge_match: impl FnMut(&E, &E) -> bool,
    ) -> bool;
    /// All that the iterator gives.
    ///
    /// By hand: functions-by-trait.
    fn subgraph_isomorphisms_iter(
        &self,
        other: &Self,
        node_match: impl FnMut(&N, &N) -> bool,
        edge_match: impl FnMut(&E, &E) -> bool,
    ) -> Option<Vec<Vec<u64>>>;
}

impl<N, E, Ty: EdgeType> Alike<N, E> for Graph<N, E, Ty, u32> {
    fn all_simple_paths(
        &self,
        from: NodeIndex,
        to: NodeIndex,
        min_intermediate_nodes: usize,
        max_intermediate_nodes: Option<usize>,
        take: Option<usize>,
    ) -> Vec<Vec<NodeIndex>> {
        algo::all_simple_paths::<Vec<_>, _, RandomState>(
            self,
            from,
            to,
            min_intermediate_nodes,
            max_intermediate_nodes,
        )
        .take(take.unwrap_or(usize::MAX))
        .collect()
    }
    fn all_simple_paths_multi(
        &self,
        from: NodeIndex,
        to: HashSet<NodeIndex>,
        min_intermediate_nodes: usize,
        max_intermediate_nodes: Option<usize>,
    ) -> Vec<Vec<NodeIndex>> {
        let to: hashbrown::HashSet<NodeIndex, RandomState> = to.into_iter().collect();
        algo::all_simple_paths_multi::<Vec<_>, _, RandomState>(
            self,
            from,
            &to,
            min_intermediate_nodes,
            max_intermediate_nodes,
        )
        .collect()
    }
    fn is_isomorphic(&self, other: &Self) -> bool {
        algo::is_isomorphic(self, other)
    }
    fn is_isomorphic_subgraph(&self, other: &Self) -> bool {
        algo::is_isomorphic_subgraph(self, other)
    }
    fn is_isomorphic_matching(
        &self,
        other: &Self,
        node_match: impl FnMut(&N, &N) -> bool,
        edge_match: impl FnMut(&E, &E) -> bool,
    ) -> bool {
        algo::is_isomorphic_matching(self, other, node_match, edge_match)
    }
    fn subgraph_isomorphisms_iter(
        &self,
        other: &Self,
        mut node_match: impl FnMut(&N, &N) -> bool,
        mut edge_match: impl FnMut(&E, &E) -> bool,
    ) -> Option<Vec<Vec<u64>>> {
        let (a, b) = (&self, &other);
        let all = algo::subgraph_isomorphisms_iter(a, b, &mut node_match, &mut edge_match)?;
        Some(all.map(|mapping| mapping.into_iter().map(|at| at as u64).collect()).collect())
    }
}

#[cfg_attr(blood, blood::expose)]
pub type Dominators = algo::dominators::Dominators<NodeIndex>;
#[cfg_attr(blood, blood::expose)]
pub type DominatorsIter<'a> = algo::dominators::DominatorsIter<'a, NodeIndex>;
#[cfg_attr(blood, blood::expose)]
pub type DominatedByIter<'a> = algo::dominators::DominatedByIter<'a, NodeIndex>;

#[cfg_attr(blood, blood::expose)]
pub type TarjanScc = algo::TarjanScc<NodeIndex>;

/// The functions of `TarjanScc`, which are generic over the graph.
pub trait Tarjan {
    /// `tarjan_scc.run(graph, each)`.
    ///
    /// By hand: functions-by-trait.
    fn tarjan_scc_run(&self, tarjan_scc: &mut TarjanScc, each: impl FnMut(Vec<NodeIndex>));
    /// `tarjan_scc.node_component_index(graph, node)`.
    ///
    /// By hand: functions-by-trait.
    fn node_component_index(&self, tarjan_scc: &TarjanScc, node: NodeIndex) -> usize;
}

impl<N, E, Ty: EdgeType> Tarjan for Graph<N, E, Ty, u32> {
    fn tarjan_scc_run(&self, tarjan_scc: &mut TarjanScc, mut each: impl FnMut(Vec<NodeIndex>)) {
        tarjan_scc.run(self, |component| each(component.to_vec()))
    }
    fn node_component_index(&self, tarjan_scc: &TarjanScc, node: NodeIndex) -> usize {
        tarjan_scc.node_component_index(self, node)
    }
}

/// `Cycle<NodeIndex>`: a node that is in the cycle.
///
/// By hand: object-in-error.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, PartialEq, Debug)]
pub struct Cycle {
    pub node_id: NodeIndex,
}

/// Algorithms for a graph with directed edges.
pub trait DiAlgorithms<N, E>: Sized {
    /// By hand: functions-by-trait.
    fn is_cyclic_undirected(&self) -> bool;
    /// By hand: functions-by-trait.
    fn toposort(&self) -> Result<Vec<NodeIndex>, Cycle>;
    /// `toposort(graph, Some(space))`.
    ///
    /// By hand: functions-by-trait.
    fn toposort_in(&self, space: &mut DfsSpace) -> Result<Vec<NodeIndex>, Cycle>;
    /// By hand: functions-by-trait.
    fn has_path_connecting(&self, from: NodeIndex, to: NodeIndex) -> bool;
    /// `has_path_connecting(graph, from, to, Some(space))`.
    ///
    /// By hand: functions-by-trait.
    fn has_path_connecting_in(&self, from: NodeIndex, to: NodeIndex, space: &mut DfsSpace) -> bool;
    /// `DfsSpace::new(graph)`.
    ///
    /// By hand: functions-by-trait.
    fn dfs_space(&self) -> DfsSpace;
    /// `condensation`, which gives a graph with lists at its nodes: these lists, and its edges.
    ///
    /// By hand: other-instances.
    fn condensation(self, make_acyclic: bool) -> (Vec<Vec<N>>, Vec<(u32, u32, E)>);
    /// `dominators::simple_fast`.
    ///
    /// By hand: functions-by-trait.
    fn simple_fast(&self, root: NodeIndex) -> Dominators;
    /// By hand: functions-by-trait.
    fn complement(&self, output: &mut Self, weight: E)
    where
        N: Clone,
        E: Clone;
    /// The neighbors of each node, by its place in the order, and the place of each node.
    ///
    /// By hand: functions-by-trait.
    fn dag_to_toposorted_adjacency_list(
        &self,
        toposort: Vec<NodeIndex>,
    ) -> (Vec<Vec<NodeIndex>>, Vec<NodeIndex>);
}

impl<N, E> DiAlgorithms<N, E> for graph::DiGraph<N, E, u32> {
    fn is_cyclic_undirected(&self) -> bool {
        algo::is_cyclic_undirected(self)
    }
    fn toposort(&self) -> Result<Vec<NodeIndex>, Cycle> {
        algo::toposort(self, None).map_err(|cycle| Cycle { node_id: cycle.node_id() })
    }
    fn toposort_in(&self, space: &mut DfsSpace) -> Result<Vec<NodeIndex>, Cycle> {
        algo::toposort(self, Some(space)).map_err(|cycle| Cycle { node_id: cycle.node_id() })
    }
    fn has_path_connecting(&self, from: NodeIndex, to: NodeIndex) -> bool {
        algo::has_path_connecting(self, from, to, None)
    }
    fn has_path_connecting_in(&self, from: NodeIndex, to: NodeIndex, space: &mut DfsSpace) -> bool {
        algo::has_path_connecting(self, from, to, Some(space))
    }
    fn dfs_space(&self) -> DfsSpace {
        DfsSpace::new(self)
    }
    fn condensation(self, make_acyclic: bool) -> (Vec<Vec<N>>, Vec<(u32, u32, E)>) {
        let (nodes, edges) = algo::condensation(self, make_acyclic).into_nodes_edges();
        let edges = edges
            .into_iter()
            .map(|edge| (edge.source().index() as u32, edge.target().index() as u32, edge.weight));
        (nodes.into_iter().map(|node| node.weight).collect(), edges.collect())
    }
    fn simple_fast(&self, root: NodeIndex) -> Dominators {
        algo::dominators::simple_fast(self, root)
    }
    fn complement(&self, output: &mut Self, weight: E)
    where
        N: Clone,
        E: Clone,
    {
        upstream::operator::complement(self, output, weight)
    }
    fn dag_to_toposorted_adjacency_list(
        &self,
        toposort: Vec<NodeIndex>,
    ) -> (Vec<Vec<NodeIndex>>, Vec<NodeIndex>) {
        let (list, places) = algo::tred::dag_to_toposorted_adjacency_list::<_, NodeIndex>(self, &toposort);
        (
            list.node_identifiers().map(|node| IntoNeighbors::neighbors(&list, node).collect()).collect(),
            places,
        )
    }
}

/// `dag_transitive_reduction_closure`.
pub trait ListAlgorithms: Sized {
    /// By hand: object-beside-list.
    fn dag_transitive_reduction_closure(&self) -> (Self, Self);
}

impl ListAlgorithms for adj::List<(), u8> {
    fn dag_transitive_reduction_closure(&self) -> (Self, Self) {
        algo::tred::dag_transitive_reduction_closure(self)
    }
}

/// Algorithms for a graph with undirected edges.
pub trait UnAlgorithms<N, E> {
    /// By hand: functions-by-trait.
    fn is_bipartite_undirected(&self, start: NodeIndex) -> bool;
    /// By hand: functions-by-trait.
    fn articulation_points(&self) -> HashSet<NodeIndex>
    where
        N: Clone,
        E: Clone + PartialOrd;
    /// The source, the target and the index of each.
    ///
    /// By hand: functions-by-trait.
    fn bridges(&self) -> Vec<crate::Ends>;
    /// By hand: functions-by-trait.
    fn dsatur_coloring(&self) -> (HashMap<NodeIndex, u64>, u64);
    /// By hand: functions-by-trait.
    fn greedy_matching(&self) -> algo::Matching<&graph::UnGraph<N, E, u32>>;
    /// By hand: functions-by-trait.
    fn maximum_matching(&self) -> algo::Matching<&graph::UnGraph<N, E, u32>>;
}

impl<N, E> UnAlgorithms<N, E> for graph::UnGraph<N, E, u32> {
    fn is_bipartite_undirected(&self, start: NodeIndex) -> bool {
        algo::is_bipartite_undirected(self, start)
    }
    fn articulation_points(&self) -> HashSet<NodeIndex>
    where
        N: Clone,
        E: Clone + PartialOrd,
    {
        algo::articulation_points::articulation_points(self).into_iter().collect()
    }
    fn bridges(&self) -> Vec<crate::Ends> {
        algo::bridges::bridges(self).map(|edge| (edge.source(), edge.target(), edge.id())).collect()
    }
    fn dsatur_coloring(&self) -> (HashMap<NodeIndex, u64>, u64) {
        let (colors, count) = algo::dsatur_coloring(self);
        (colors.into_iter().map(|(node, color)| (node, color as u64)).collect(), count as u64)
    }
    fn greedy_matching(&self) -> algo::Matching<&graph::UnGraph<N, E, u32>> {
        algo::greedy_matching(self)
    }
    fn maximum_matching(&self) -> algo::Matching<&graph::UnGraph<N, E, u32>> {
        algo::maximum_matching(self)
    }
}

/// `maximum_matching` where nodes can be missing.
pub trait StableUnAlgorithms<N, E> {
    /// By hand: functions-by-trait.
    fn maximum_matching(&self) -> algo::Matching<&stable_graph::StableUnGraph<N, E, u32>>;
}

impl<N, E> StableUnAlgorithms<N, E> for stable_graph::StableUnGraph<N, E, u32> {
    fn maximum_matching(&self) -> algo::Matching<&stable_graph::StableUnGraph<N, E, u32>> {
        algo::maximum_matching(self)
    }
}

macro_rules! matchings {
    ($($name:ident $edges:ident $nodes:ident $graph:ty;)*) => {$(
        #[cfg_attr(blood, blood::expose(traits = [Matched]))]
        pub type $name<
            'a,
            N: Clone + Default + PartialEq + PartialOrd + Debug,
            E: Clone + Default + PartialEq + PartialOrd + Debug,
        > = algo::Matching<&'a $graph>;
        impl<N, E> Matched for algo::Matching<&$graph> {
            fn edges(&self) -> Vec<(NodeIndex, NodeIndex)> {
                self.edges().collect()
            }
            fn nodes(&self) -> Vec<NodeIndex> {
                self.nodes().collect()
            }
        }
    )*};
}

/// The iterators of a `Matching`, as lists: each borrows from what borrows the graph.
pub trait Matched {
    /// By hand: linked-lifetimes.
    fn edges(&self) -> Vec<(NodeIndex, NodeIndex)>;
    /// By hand: linked-lifetimes.
    fn nodes(&self) -> Vec<NodeIndex>;
}

matchings! {
    Matching MatchedEdges MatchedNodes graph::UnGraph<N, E, u32>;
    StableMatching StableMatchedEdges StableMatchedNodes stable_graph::StableUnGraph<N, E, u32>;
}

/// `greedy_feedback_arc_set`.
pub trait StableDiByHand {
    /// The index of each edge.
    ///
    /// By hand: functions-by-trait.
    fn greedy_feedback_arc_set(&self) -> Vec<EdgeIndex>;
}

impl<N, E> StableDiByHand for stable_graph::StableDiGraph<N, E, u32> {
    fn greedy_feedback_arc_set(&self) -> Vec<EdgeIndex> {
        algo::greedy_feedback_arc_set(self).map(|edge| edge.id()).collect()
    }
}

/// An iterator over `Element<N, E>`, the parts that a graph is made of. Here it is the list of them.
pub struct Parts<N, E>(Vec<Element<N, E>>);

#[cfg_attr(blood, blood::expose(traits = [PartsByHand]))]
pub type ElementList<
    N: Clone + Default + PartialEq + PartialOrd + Debug,
    E: Clone + Default + PartialEq + PartialOrd + Debug,
> = Parts<N, E>;

/// Parts out of lists, and fewer of them.
pub trait PartsByHand<N, E>: Sized {
    /// A `Node` for each of `nodes`, and then an `Edge` for each of `edges`.
    ///
    /// By hand: generic-data.
    fn new(nodes: Vec<N>, edges: Vec<(u32, u32, E)>) -> Self;
    /// `filter_elements` with a closure that keeps all edges, and looks at the nodes.
    ///
    /// By hand: generic-data.
    fn filter_elements(self, keep: impl FnMut(&N) -> bool) -> Self;
}

impl<N, E> PartsByHand<N, E> for Parts<N, E> {
    fn new(nodes: Vec<N>, edges: Vec<(u32, u32, E)>) -> Self {
        let nodes = nodes.into_iter().map(|weight| Element::Node { weight });
        let edges = edges.into_iter().map(|(source, target, weight)| Element::Edge {
            source: source as usize,
            target: target as usize,
            weight,
        });
        Parts(nodes.chain(edges).collect())
    }
    fn filter_elements(self, mut keep: impl FnMut(&N) -> bool) -> Self {
        let all = self.0.into_iter().filter_elements(|element| match element {
            Element::Node { weight } => keep(weight),
            Element::Edge { .. } => true,
        });
        Parts(all.collect())
    }
}

/// Minimum spanning trees, and graphs out of parts.
pub trait Elements<N, E>: Sized {
    /// By hand: generic-data.
    fn min_spanning_tree(&self) -> ElementList<N, E>;
    /// By hand: generic-data.
    fn min_spanning_tree_prim(&self) -> ElementList<N, E>;
    /// By hand: generic-data.
    fn from_elements(elements: ElementList<N, E>) -> Self;
}

macro_rules! elements {
    ($($graph:ident::$type:ident)*) => {$(
        impl<N, E, Ty: EdgeType> Elements<N, E> for $graph::$type<N, E, Ty, u32>
        where
            N: Clone,
            E: Clone + PartialOrd,
        {
            fn min_spanning_tree(&self) -> ElementList<N, E> {
                Parts(algo::min_spanning_tree(self).collect())
            }
            fn min_spanning_tree_prim(&self) -> ElementList<N, E> {
                Parts(algo::min_spanning_tree_prim(self).collect())
            }
            fn from_elements(elements: ElementList<N, E>) -> Self {
                FromElements::from_elements(elements.0)
            }
        }
    )*};
}
elements!(graph::Graph stable_graph::StableGraph);

/// `StableGraph::<(), (), Undirected, usize>::from_elements`.
///
/// By hand: generic-data.
#[cfg_attr(blood, blood::visible)]
pub fn stable_un_graph_usize_from_elements(nodes: u64, edges: Vec<(u64, u64)>) -> crate::StableUnGraphUsize {
    let nodes = (0..nodes).map(|_| Element::Node { weight: () });
    let edges =
        edges.into_iter().map(|(a, b)| Element::Edge { source: a as usize, target: b as usize, weight: () });
    FromElements::from_elements(nodes.chain(edges))
}

#[cfg_attr(blood, blood::expose(data))]
pub use upstream::dot::Config;
#[cfg_attr(blood, blood::expose(data))]
pub use upstream::dot::RankDir;

/// A graph as Graphviz reads it.
pub trait WithDot {
    /// `format!("{:?}", Dot::with_config(graph, config))`.
    ///
    /// By hand: debug-text.
    fn dot_with_config(&self, config: Vec<Config>) -> String;
}

macro_rules! dot {
    ($([$($param:tt)*] $graph:ty;)*) => {$(
        impl<$($param)*> WithDot for $graph {
            fn dot_with_config(&self, config: Vec<Config>) -> String {
                format!("{:?}", Dot::with_config(self, &config))
            }
        }
    )*};
}
dot! {
    [N: Debug, E: Debug, Ty: EdgeType] Graph<N, E, Ty, u32>;
    [N: Debug, E: Debug, Ty: EdgeType] stable_graph::StableGraph<N, E, Ty, u32>;
    [N: Debug + graphmap::NodeTrait, E: Debug, Ty: EdgeType] graphmap::GraphMap<N, E, Ty, RandomState>;
    [E: Debug] adj::List<E, u32>;
}

/// `format!("{}", Dot::new(graph))`, for texts.
///
/// By hand: debug-text.
#[cfg_attr(blood, blood::visible)]
pub fn dot_display(graph: &crate::TextGraph) -> String {
    Dot::new(graph).to_string()
}

/// `Dot::with_attr_getters`, with the weight for each closure.
pub trait WithAttrGetters {
    /// By hand: closure-in-type.
    fn dot_with_attr_getters(
        &self,
        config: Vec<Config>,
        edge: impl Fn(&str) -> String,
        node: impl Fn(&str) -> String,
    ) -> String;
}

impl<Ty: EdgeType> WithAttrGetters for Graph<String, String, Ty, u32> {
    fn dot_with_attr_getters(
        &self,
        config: Vec<Config>,
        edge: impl Fn(&str) -> String,
        node: impl Fn(&str) -> String,
    ) -> String {
        let edge = |_, e: graph::EdgeReference<'_, String>| edge(e.weight());
        let node = |_, n: (NodeIndex, &String)| node(n.1);
        format!("{:?}", Dot::with_attr_getters(self, &config, &edge, &node))
    }
}

/// The graph6 form, for undirected graphs without weights.
pub trait Graph6: Sized {
    /// By hand: functions-by-trait.
    fn graph6_string(&self) -> String;
    /// By hand: functions-by-trait.
    fn from_graph6_string(text: String) -> Self;
}

impl<G: FromGraph6> Graph6 for G
where
    G: ToGraph6,
{
    fn graph6_string(&self) -> String {
        ToGraph6::graph6_string(self)
    }
    fn from_graph6_string(text: String) -> Self {
        FromGraph6::from_graph6_string(text)
    }
}

/// By hand: functions-by-trait.
#[cfg_attr(blood, blood::visible)]
pub fn get_graph6_representation(graph: &crate::UnGraph16) -> String {
    upstream::graph6::get_graph6_representation(graph)
}

/// By hand: types-of-rust.
#[cfg_attr(blood, blood::visible)]
pub fn from_graph6_representation(text: String) -> (usize, Vec<(u16, u16)>) {
    upstream::graph6::from_graph6_representation(text)
}

/// What an `Acyclic` has besides.
pub trait AcyclicByHand<N, E>: Sized {
    /// `Build::add_edge`.
    ///
    /// By hand: functions-by-trait.
    fn add_edge(&mut self, a: NodeIndex, b: NodeIndex, weight: E) -> Option<EdgeIndex>;
    /// By hand: functions-by-trait.
    fn add_node(&mut self, weight: N) -> NodeIndex;
    /// By hand: functions-by-trait.
    fn node_count(&self) -> usize;
    /// By hand: opaque-results.
    fn nodes_iter(&self) -> Vec<NodeIndex>;
    /// `get_position(a) < get_position(b)`.
    ///
    /// By hand: functions-by-trait.
    fn comes_before(&self, a: NodeIndex, b: NodeIndex) -> bool;
    /// `at_position(get_position(node))`.
    ///
    /// By hand: functions-by-trait.
    fn at_its_position(&self, node: NodeIndex) -> Option<NodeIndex>;
}

macro_rules! acyclic {
    ($($graph:ty)*) => {$(
        impl<N: 'static, E: 'static> AcyclicByHand<N, E> for acyclic::Acyclic<$graph> {
            fn add_edge(&mut self, a: NodeIndex, b: NodeIndex, weight: E) -> Option<EdgeIndex> {
                upstream::data::Build::add_edge(self, a, b, weight)
            }
            fn add_node(&mut self, weight: N) -> NodeIndex {
                upstream::data::Build::add_node(self, weight)
            }
            fn node_count(&self) -> usize {
                upstream::visit::NodeCount::node_count(self)
            }
            fn nodes_iter(&self) -> Vec<NodeIndex> {
                self.nodes_iter().collect()
            }
            fn comes_before(&self, a: NodeIndex, b: NodeIndex) -> bool {
                self.get_position(a) < self.get_position(b)
            }
            fn at_its_position(&self, node: NodeIndex) -> Option<NodeIndex> {
                self.at_position(self.get_position(node))
            }
        }
    )*};
}
acyclic!(graph::DiGraph<N, E, u32> stable_graph::StableDiGraph<N, E, u32>);

/// What an `Acyclic` graph map has besides.
pub trait AcyclicMapByHand {
    /// By hand: functions-by-trait.
    fn add_node(&mut self, node: u64) -> u64;
    /// By hand: functions-by-trait.
    fn try_update_edge(&mut self, a: u64, b: u64) -> bool;
}

impl AcyclicMapByHand for crate::AcyclicGraphMap {
    fn add_node(&mut self, node: u64) -> u64 {
        upstream::data::Build::add_node(self, node as usize) as u64
    }
    fn try_update_edge(&mut self, a: u64, b: u64) -> bool {
        self.try_update_edge(a as usize, b as usize, ()).is_ok()
    }
}
