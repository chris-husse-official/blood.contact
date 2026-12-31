//! `petgraph`: values at the nodes and at the edges.

#[cfg_attr(blood, blood::expose)]
pub type Graph<N, E> = petgraph::graph::DiGraph<N, E, u32>;

#[cfg_attr(blood, blood::expose(methods = [index]))]
pub type Node = petgraph::graph::NodeIndex<u32>;

#[cfg_attr(blood, blood::expose(methods = [index]))]
pub type Edge = petgraph::graph::EdgeIndex<u32>;

/// The way from one node to another that costs least, and what it costs.
#[cfg_attr(blood, blood::visible)]
pub fn shortest<N, E>(
    graph: &Graph<N, E>,
    from: Node,
    to: Node,
    mut cost: impl FnMut(&E) -> u64,
) -> Option<(u64, Vec<u32>)> {
    let (cost, way) =
        petgraph::algo::astar(graph, from, |n| n == to, |edge| cost(edge.weight()), |_| 0)?;
    Some((cost, way.into_iter().map(|n| n.index() as u32).collect()))
}
