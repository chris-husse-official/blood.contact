//! Queries, and what collects what they find.

use crate::*;
use upstream::Order;
use upstream::aggregation::{AggregationCollector, agg_req::Aggregations};
use upstream::collector::{Count, FacetCollector, TopDocs};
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
#[cfg_attr(blood, blood::expose)]
pub use upstream::snippet::SnippetGenerator;

/// Each of these is the value of its type in a box, as a `dyn Query` needs it.
///
/// By hand: trait-objects.
macro_rules! boxed {
    ($($name:ident: $of:ident),* $(,)?) => { $(
        /// By hand: trait-objects.
        #[cfg_attr(blood, blood::visible)]
        pub fn $name(query: $of) -> Query {
            Box::new(query)
        }
    )* };
}

boxed!(of_term: TermQuery, of_phrase: PhraseQuery, of_fuzzy: FuzzyTermQuery, of_regex: RegexQuery, of_boolean: BooleanQuery);

/// `BooleanQuery::new(vec![(a, first), (b, second)])`.
///
/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn combined(a: Occur, first: Query, b: Occur, second: Query) -> BooleanQuery {
    BooleanQuery::new(vec![(a, first), (b, second)])
}

/// `PhraseQuery::new(words)` for words of one field.
///
/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn phrase(field: Field, words: Vec<String>) -> PhraseQuery {
    PhraseQuery::new(words.iter().map(|word| Term::from_field_text(field, word)).collect())
}

/// `searcher.search(query, &TopDocs::with_limit(limit).and_offset(offset).order_by_score())`.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn search(searcher: &Searcher, query: &Query, limit: usize, offset: usize) -> Result<Vec<(f32, DocAddress)>, TantivyError> {
    searcher.search(query, &TopDocs::with_limit(limit).and_offset(offset).order_by_score())
}

/// The same in the order of a fast field of numbers, the largest first.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn search_by_number(searcher: &Searcher, query: &Query, field: &str, limit: usize) -> Result<Vec<(Option<u64>, DocAddress)>, TantivyError> {
    searcher.search(query, &TopDocs::with_limit(limit).order_by_u64_field(field, Order::Desc))
}

/// `searcher.search(query, &Count)`.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn count(searcher: &Searcher, query: &Query) -> Result<usize, TantivyError> {
    searcher.search(query, &Count)
}

/// How many of what the query finds are at each place below `root`, of a field of facets.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn facets(searcher: &Searcher, query: &Query, field: &str, root: &str) -> Result<Vec<(Facet, u64)>, TantivyError> {
    let mut collector = FacetCollector::for_field(field);
    collector.add_facet(root);
    let counts = searcher.search(query, &collector)?;
    Ok(counts.get(root).map(|(facet, count)| (facet.clone(), count)).collect())
}

/// An aggregation as Elasticsearch writes it, and its result, both as JSON.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn aggregate(searcher: &Searcher, query: &Query, request: &str) -> Result<String, TantivyError> {
    let request: Aggregations = serde_json::from_str(request).map_err(|e| TantivyError::InvalidArgument(e.to_string()))?;
    let result = searcher.search(query, &AggregationCollector::from_aggs(request, Default::default()))?;
    serde_json::to_string(&result).map_err(|e| TantivyError::InternalError(e.to_string()))
}

/// `SnippetGenerator::create(searcher, query, field)`.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn snippet_generator(searcher: &Searcher, query: &Query, field: Field) -> Result<SnippetGenerator, TantivyError> {
    SnippetGenerator::create(searcher, query, field)
}

/// `generator.snippet_from_doc(document)`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn snippet_of(generator: &SnippetGenerator, document: &TantivyDocument) -> Snippet {
    generator.snippet_from_doc(document)
}

/// `snippet.highlighted()`: where each match begins and ends in the fragment, in bytes.
///
/// By hand: range-results.
#[cfg_attr(blood, blood::visible)]
pub fn highlighted(snippet: &Snippet) -> Vec<(usize, usize)> {
    snippet.highlighted().iter().map(|range| (range.start, range.end)).collect()
}

/// `RangeQuery::new(Bound::Included(from), Bound::Excluded(to))`, where `None` is no bound.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn of_range(from: Option<Term>, to: Option<Term>) -> Query {
    use std::ops::Bound;
    let from = from.map_or(Bound::Unbounded, Bound::Included);
    Box::new(upstream::query::RangeQuery::new(from, to.map_or(Bound::Unbounded, Bound::Excluded)))
}
