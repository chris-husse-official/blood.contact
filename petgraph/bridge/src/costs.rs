//! Algorithms that add up what each edge costs. The type of a cost has to be a number of Rust's.

use std::collections::HashMap;

use upstream::EdgeType;
use upstream::algo;
use upstream::graph::{self, EdgeReference};
use upstream::graphmap;
use upstream::visit::UndirectedAdaptor;

use crate::NodeIndex;

/// `Paths<NodeIndex, K>` for costs of a type.
macro_rules! paths {
    ($($name:ident $number:ty;)*) => {$(
        /// By hand: generic-data.
        #[cfg_attr(blood, blood::visible)]
        #[derive(Clone, PartialEq, Debug)]
        pub struct $name {
            pub distances: Vec<$number>,
            pub predecessors: Vec<Option<NodeIndex>>,
        }
        impl From<algo::bellman_ford::Paths<NodeIndex, $number>> for $name {
            fn from(paths: algo::bellman_ford::Paths<NodeIndex, $number>) -> $name {
                $name { distances: paths.distances, predecessors: paths.predecessors }
            }
        }
    )*};
}

paths! {
    Paths i32;
    PathsF64 f64;
    PathsF32 f32;
}

/// `NegativeCycle`.
///
/// By hand: object-in-error.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, PartialEq, Debug)]
pub struct NegativeCycle {}

impl From<algo::NegativeCycle> for NegativeCycle {
    fn from(_: algo::NegativeCycle) -> NegativeCycle {
        NegativeCycle {}
    }
}

/// What `with_dynamic_goal` gives.
///
/// By hand: generic-data.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, PartialEq, Debug)]
pub struct AlgoResult {
    pub scores: HashMap<NodeIndex, i32>,
    pub goal_node: Option<NodeIndex>,
}

type Table = HashMap<(NodeIndex, NodeIndex), i32>;

macro_rules! costs {
    ($($costs:ident $graph:ident;)*) => {$(
        /// The functions with a closure that says what an edge costs.
        pub trait $costs<E> {
            /// By hand: functions-by-trait.
            fn dijkstra(
                &self,
                start: NodeIndex,
                goal: Option<NodeIndex>,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> HashMap<NodeIndex, i32>;
            /// By hand: functions-by-trait.
            fn dijkstra_f32(
                &self,
                start: NodeIndex,
                goal: Option<NodeIndex>,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
            ) -> HashMap<NodeIndex, f32>;
            /// By hand: functions-by-trait.
            fn with_dynamic_goal(
                &self,
                start: NodeIndex,
                is_goal: impl FnMut(NodeIndex) -> bool,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> AlgoResult;
            /// By hand: functions-by-trait.
            fn bidirectional_dijkstra(
                &self,
                start: NodeIndex,
                goal: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Option<i32>;
            /// By hand: functions-by-trait.
            fn astar(
                &self,
                start: NodeIndex,
                is_goal: impl FnMut(NodeIndex) -> bool,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
                estimate: impl FnMut(NodeIndex) -> i32,
            ) -> Option<(i32, Vec<NodeIndex>)>;
            /// By hand: functions-by-trait.
            fn astar_f32(
                &self,
                start: NodeIndex,
                is_goal: impl FnMut(NodeIndex) -> bool,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
                estimate: impl FnMut(NodeIndex) -> f32,
            ) -> Option<(f32, Vec<NodeIndex>)>;
            /// By hand: functions-by-trait.
            fn spfa(
                &self,
                source: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Result<Paths, NegativeCycle>;
            /// By hand: functions-by-trait.
            fn spfa_f64(
                &self,
                source: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f64,
            ) -> Result<PathsF64, NegativeCycle>;
            /// By hand: functions-by-trait.
            fn spfa_f32(
                &self,
                source: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
            ) -> Result<PathsF32, NegativeCycle>;
            /// By hand: functions-by-trait.
            fn johnson(&self, cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32) -> Result<Table, NegativeCycle>;
            /// By hand: functions-by-trait.
            fn johnson_f32(
                &self,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
            ) -> Result<HashMap<(NodeIndex, NodeIndex), f32>, NegativeCycle>;
            /// By hand: functions-by-trait.
            fn floyd_warshall(
                &self,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Result<Table, NegativeCycle>;
            /// By hand: functions-by-trait.
            fn floyd_warshall_path(
                &self,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Result<(Table, Vec<Vec<Option<u64>>>), NegativeCycle>;
            /// By hand: functions-by-trait.
            fn k_shortest_path(
                &self,
                start: NodeIndex,
                goal: Option<NodeIndex>,
                k: usize,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> HashMap<NodeIndex, i32>;
            /// By hand: functions-by-trait.
            fn page_rank(&self, damping_factor: f32, iterations: usize) -> Vec<f32>;
            /// By hand: functions-by-trait.
            fn page_rank_f64(&self, damping_factor: f64, iterations: usize) -> Vec<f64>;
        }

        impl<N, E> $costs<E> for graph::$graph<N, E, u32> {
            fn dijkstra(
                &self,
                start: NodeIndex,
                goal: Option<NodeIndex>,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> HashMap<NodeIndex, i32> {
                algo::dijkstra(self, start, goal, cost).into_iter().collect()
            }
            fn dijkstra_f32(
                &self,
                start: NodeIndex,
                goal: Option<NodeIndex>,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
            ) -> HashMap<NodeIndex, f32> {
                algo::dijkstra(self, start, goal, cost).into_iter().collect()
            }
            fn with_dynamic_goal(
                &self,
                start: NodeIndex,
                mut is_goal: impl FnMut(NodeIndex) -> bool,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> AlgoResult {
                let found = algo::dijkstra::with_dynamic_goal(self, start, |node| is_goal(*node), cost);
                AlgoResult { scores: found.scores.into_iter().collect(), goal_node: found.goal_node }
            }
            fn bidirectional_dijkstra(
                &self,
                start: NodeIndex,
                goal: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Option<i32> {
                algo::bidirectional_dijkstra(self, start, goal, cost)
            }
            fn astar(
                &self,
                start: NodeIndex,
                is_goal: impl FnMut(NodeIndex) -> bool,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
                estimate: impl FnMut(NodeIndex) -> i32,
            ) -> Option<(i32, Vec<NodeIndex>)> {
                algo::astar(self, start, is_goal, cost, estimate)
            }
            fn astar_f32(
                &self,
                start: NodeIndex,
                is_goal: impl FnMut(NodeIndex) -> bool,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
                estimate: impl FnMut(NodeIndex) -> f32,
            ) -> Option<(f32, Vec<NodeIndex>)> {
                algo::astar(self, start, is_goal, cost, estimate)
            }
            fn spfa(
                &self,
                source: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Result<Paths, NegativeCycle> {
                Ok(algo::spfa(self, source, cost)?.into())
            }
            fn spfa_f64(
                &self,
                source: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f64,
            ) -> Result<PathsF64, NegativeCycle> {
                Ok(algo::spfa(self, source, cost)?.into())
            }
            fn spfa_f32(
                &self,
                source: NodeIndex,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
            ) -> Result<PathsF32, NegativeCycle> {
                Ok(algo::spfa(self, source, cost)?.into())
            }
            fn johnson(&self, cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32) -> Result<Table, NegativeCycle> {
                Ok(algo::johnson(self, cost)?.into_iter().collect())
            }
            fn johnson_f32(
                &self,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> f32,
            ) -> Result<HashMap<(NodeIndex, NodeIndex), f32>, NegativeCycle> {
                Ok(algo::johnson(self, cost)?.into_iter().collect())
            }
            fn floyd_warshall(
                &self,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Result<Table, NegativeCycle> {
                Ok(algo::floyd_warshall(self, cost)?.into_iter().collect())
            }
            fn floyd_warshall_path(
                &self,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> Result<(Table, Vec<Vec<Option<u64>>>), NegativeCycle> {
                let (table, previous) = algo::floyd_warshall::floyd_warshall_path(self, cost)?;
                let row = |row: Vec<Option<usize>>| row.into_iter().map(|at| at.map(|at| at as u64)).collect();
                Ok((table.into_iter().collect(), previous.into_iter().map(row).collect()))
            }
            fn k_shortest_path(
                &self,
                start: NodeIndex,
                goal: Option<NodeIndex>,
                k: usize,
                cost: impl FnMut(EdgeReference<'_, E, u32>) -> i32,
            ) -> HashMap<NodeIndex, i32> {
                algo::k_shortest_path(self, start, goal, k, cost).into_iter().collect()
            }
            fn page_rank(&self, damping_factor: f32, iterations: usize) -> Vec<f32> {
                algo::page_rank(self, damping_factor, iterations)
            }
            fn page_rank_f64(&self, damping_factor: f64, iterations: usize) -> Vec<f64> {
                algo::page_rank(self, damping_factor, iterations)
            }
        }
    )*};
}

costs! {
    DiCosts DiGraph;
    UnCosts UnGraph;
}

/// Costs in a graph whose nodes are values.
pub trait MapCosts<N, E> {
    /// By hand: functions-by-trait.
    fn dijkstra(&self, start: N, goal: Option<N>, cost: impl FnMut(&E) -> i32) -> Vec<(N, i32)>;
}

impl<N: graphmap::NodeTrait, E, Ty: EdgeType> MapCosts<N, E>
    for graphmap::GraphMap<N, E, Ty, std::hash::RandomState>
{
    fn dijkstra(&self, start: N, goal: Option<N>, mut cost: impl FnMut(&E) -> i32) -> Vec<(N, i32)> {
        algo::dijkstra(self, start, goal, |(_, _, weight)| cost(weight)).into_iter().collect()
    }
}

/// `astar` for a graph whose edges can be walked both ways.
pub trait UndirectedView {
    /// By hand: functions-by-trait.
    fn astar(
        &self,
        start: NodeIndex,
        is_goal: impl FnMut(NodeIndex) -> bool,
        cost: impl FnMut() -> i32,
        estimate: impl FnMut(NodeIndex) -> i32,
    ) -> Option<(i32, Vec<NodeIndex>)>;
    /// The targets of `edges(node)`.
    ///
    /// By hand: functions-by-trait.
    fn edges(&self, node: NodeIndex) -> Vec<NodeIndex>;
    /// By hand: functions-by-trait.
    fn neighbors(&self, node: NodeIndex) -> Vec<NodeIndex>;
}

impl<N, E> UndirectedView for UndirectedAdaptor<&graph::DiGraph<N, E, u32>> {
    fn astar(
        &self,
        start: NodeIndex,
        is_goal: impl FnMut(NodeIndex) -> bool,
        mut cost: impl FnMut() -> i32,
        estimate: impl FnMut(NodeIndex) -> i32,
    ) -> Option<(i32, Vec<NodeIndex>)> {
        algo::astar(self, start, is_goal, |_| cost(), estimate)
    }
    fn edges(&self, node: NodeIndex) -> Vec<NodeIndex> {
        use upstream::visit::{EdgeRef, IntoEdges};
        IntoEdges::edges(self, node).map(|edge| edge.target()).collect()
    }
    fn neighbors(&self, node: NodeIndex) -> Vec<NodeIndex> {
        upstream::visit::IntoNeighbors::neighbors(self, node).collect()
    }
}

/// Algorithms that read the weights themselves, which have to be floats of Rust's.
pub trait FloatPaths {
    type Node;
    type Paths;

    /// By hand: functions-by-trait.
    fn bellman_ford(&self, source: Self::Node) -> Result<Self::Paths, NegativeCycle>;
    /// By hand: functions-by-trait.
    fn find_negative_cycle(&self, source: Self::Node) -> Option<Vec<Self::Node>>;
}

macro_rules! float_paths {
    ($($graph:ty, $paths:ty;)*) => {$(
        impl FloatPaths for $graph {
            type Node = NodeIndex;
            type Paths = $paths;

            fn bellman_ford(&self, source: NodeIndex) -> Result<$paths, NegativeCycle> {
                Ok(algo::bellman_ford(self, source)?.into())
            }
            fn find_negative_cycle(&self, source: NodeIndex) -> Option<Vec<NodeIndex>> {
                algo::find_negative_cycle(self, source)
            }
        }
    )*};
}
float_paths! {
    crate::FloatGraph, PathsF64;
    crate::FloatGraphF32, PathsF32;
    crate::UnFloatGraphF32, PathsF32;
}

impl FloatPaths for crate::FloatCsr {
    type Node = u32;
    type Paths = PathsF64;

    fn bellman_ford(&self, source: u32) -> Result<PathsF64, NegativeCycle> {
        let paths = algo::bellman_ford(self, source)?;
        let predecessors =
            paths.predecessors.into_iter().map(|node| node.map(|node| NodeIndex::new(node as usize)));
        Ok(PathsF64 { distances: paths.distances, predecessors: predecessors.collect() })
    }
    fn find_negative_cycle(&self, source: u32) -> Option<Vec<u32>> {
        algo::find_negative_cycle(self, source)
    }
}

/// The greatest flow from one node to another. Gives it and the flow of each edge.
pub trait Flow {
    type Amount;

    /// By hand: functions-by-trait.
    fn ford_fulkerson(&self, source: NodeIndex, destination: NodeIndex) -> (Self::Amount, Vec<Self::Amount>);
    /// By hand: functions-by-trait.
    fn dinics(&self, source: NodeIndex, destination: NodeIndex) -> (Self::Amount, Vec<Self::Amount>);
}

macro_rules! flow {
    ($($graph:ident $amount:ty;)*) => {$(
        impl Flow for crate::$graph {
            type Amount = $amount;

            fn ford_fulkerson(&self, source: NodeIndex, destination: NodeIndex) -> ($amount, Vec<$amount>) {
                algo::ford_fulkerson(self, source, destination)
            }
            fn dinics(&self, source: NodeIndex, destination: NodeIndex) -> ($amount, Vec<$amount>) {
                algo::dinics(self, source, destination)
            }
        }
    )*};
}
flow! {
    FlowU16 u16;
    FlowF32 f32;
    FlowU8F32 f32;
    FlowU8 u8;
    FlowU32 u32;
    StableFlowU16 u16;
    StableFlowU32 u32;
}

/// `steiner_tree`.
pub trait Steiner {
    /// By hand: functions-by-trait.
    fn steiner_tree(&self, terminals: Vec<NodeIndex>) -> crate::SteinerTree;
}

/// What a test asks of a tree.
pub trait SteinerByHand {
    /// `connected_components(&UnGraph::from(tree))`.
    ///
    /// By hand: other-instances.
    fn connected_components(&self) -> usize;
}

impl SteinerByHand for crate::SteinerTree {
    fn connected_components(&self) -> usize {
        algo::connected_components(&graph::UnGraph::from(self.clone()))
    }
}

impl Steiner for crate::SteinerGraph {
    fn steiner_tree(&self, terminals: Vec<NodeIndex>) -> crate::SteinerTree {
        algo::steiner_tree(self, &terminals)
    }
}
