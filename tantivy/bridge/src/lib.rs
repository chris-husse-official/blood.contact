//! Tantivy for Blood: a schema, an index in memory or in a directory, documents, queries and what they find.

pub use data::*;
pub use documents::*;
pub use native::*;
pub use queries::*;

pub mod data;
pub mod documents;
pub mod native;
pub mod queries;

pub use upstream::schema::Document as DocumentMethods;

// The schema.
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::DateOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::DateTimePrecision;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::FacetOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::BytesOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::IpAddrOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::FieldEntry;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::IndexRecordOption;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::JsonObjectOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::NumericOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::Schema;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::SchemaBuilder;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::Term;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::TextFieldIndexing;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::TextOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::schema::Type;

// The index.
#[cfg_attr(blood, blood::expose(with = [writer(D = TantivyDocument), writer_with_num_threads(D = TantivyDocument)]))]
pub use upstream::Index;
#[cfg_attr(blood, blood::expose)]
pub use upstream::index::IndexBuilder;
#[cfg_attr(blood, blood::expose)]
pub use upstream::IndexReader;
#[cfg_attr(blood, blood::expose)]
pub use upstream::IndexReaderBuilder;
#[cfg_attr(blood, blood::expose)]
pub use upstream::ReloadPolicy;
#[cfg_attr(blood, blood::expose(with = [doc(D = TantivyDocument), search(C = Count)]))]
pub use upstream::Searcher;
#[cfg_attr(blood, blood::expose(traits = [DocumentMethods]))]
pub use upstream::TantivyDocument;
#[cfg_attr(blood, blood::expose)]
pub type PreparedCommit<'a> = upstream::indexer::PreparedCommit<'a, TantivyDocument>;
#[cfg_attr(blood, blood::expose)]
pub type IndexWriter = upstream::IndexWriter<TantivyDocument>;
