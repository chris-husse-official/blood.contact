//! Queries, and what collects what they find.

use crate::*;
use upstream::Order;
use upstream::aggregation::{AggregationCollector, agg_req::Aggregations};
use upstream::collector::{FacetCollector, TopDocs};
#[cfg_attr(blood, blood::expose)]
pub use upstream::collector::Count;
pub use upstream::query::Query as QueryMethods;

/// Any query. It is what the parser makes.
#[cfg_attr(blood, blood::expose(methods = [explain, count], traits = [QueryMethods]))]
pub type Query = Box<dyn upstream::query::Query>;

#[cfg_attr(blood, blood::expose)]
pub use upstream::query::BooleanQuery;
#[cfg_attr(blood, blood::expose)]
pub use upstream::query::Explanation;
#[cfg_attr(blood, blood::expose)]
pub use upstream::query::FuzzyTermQuery;
#[cfg_attr(blood, blood::expose)]
pub use upstream::query::Occur;
#[cfg_attr(blood, blood::expose)]
pub use upstream::query::PhraseQuery;
#[cfg_attr(blood, blood::expose)]
pub use upstream::query::QueryParser;
#[cfg_attr(blood, blood::expose)]
pub use upstream::query::RegexQuery;
#[cfg_attr(blood, blood::expose)]
pub use upstream::query::TermQuery;
#[cfg_attr(blood, blood::expose)]
pub use upstream::snippet::Snippet;
#[cfg_attr(blood, blood::expose(with = [snippet_from_doc(D = TantivyDocument)]))]
pub use upstream::snippet::SnippetGenerator;

/// The words of a `PhraseQuery`, of one field.
#[cfg_attr(blood, blood::expose(methods = [new, push, len]))]
pub type Terms = Vec<Term>;

/// `searcher.search(query, &TopDocs::with_limit(limit).and_offset(offset).order_by_score())`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn search(searcher: &Searcher, query: &Query, limit: usize, offset: usize) -> Result<Vec<(f32, DocAddress)>, TantivyError> {
    searcher.search(query, &TopDocs::with_limit(limit).and_offset(offset).order_by_score())
}

/// The same in the order of a fast field of numbers, the largest first.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn search_by_number(searcher: &Searcher, query: &Query, field: &str, limit: usize) -> Result<Vec<(Option<u64>, DocAddress)>, TantivyError> {
    searcher.search(query, &TopDocs::with_limit(limit).order_by_u64_field(field, Order::Desc))
}

/// How many of what the query finds are at each place below `root`, of a field of facets.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn facets(searcher: &Searcher, query: &Query, field: &str, root: &str) -> Result<Vec<(Facet, u64)>, TantivyError> {
    let mut collector = FacetCollector::for_field(field);
    collector.add_facet(root);
    let counts = searcher.search(query, &collector)?;
    Ok(counts.get(root).map(|(facet, count)| (facet.clone(), count)).collect())
}

/// An aggregation as Elasticsearch writes it, and its result, both as JSON.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn aggregate(searcher: &Searcher, query: &Query, request: &str) -> Result<String, TantivyError> {
    let request: Aggregations = serde_json::from_str(request).map_err(|e| TantivyError::InvalidArgument(e.to_string()))?;
    let result = searcher.search(query, &AggregationCollector::from_aggs(request, Default::default()))?;
    serde_json::to_string(&result).map_err(|e| TantivyError::InternalError(e.to_string()))
}

/// `RangeQuery::new(Bound::Included(from), Bound::Excluded(to))`, where `None` is no bound.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn of_range(from: Option<Term>, to: Option<Term>) -> Query {
    use std::ops::Bound;
    let from = from.map_or(Bound::Unbounded, Bound::Included);
    Box::new(upstream::query::RangeQuery::new(from, to.map_or(Bound::Unbounded, Bound::Excluded)))
}
