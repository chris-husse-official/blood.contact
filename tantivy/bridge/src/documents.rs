//! Documents, and how they get into an index and out of it.

use crate::*;
use serde::{Serialize, de::DeserializeOwned};
use upstream::schema::{STRING, TEXT, Value};

/// `TEXT`: words in lower case, with their positions.
///
/// By hand: constants.
#[cfg_attr(blood, blood::visible)]
pub fn text() -> TextOptions {
    TEXT
}

/// `STRING`: the whole text is one term.
///
/// By hand: constants.
#[cfg_attr(blood, blood::visible)]
pub fn string() -> TextOptions {
    STRING
}

/// `index.writer(budget)` for a `TantivyDocument`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn writer(index: &Index, memory_in_bytes: usize) -> Result<IndexWriter, TantivyError> {
    index.writer(memory_in_bytes)
}

/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn writer_with_num_threads(index: &Index, threads: usize, memory_in_bytes: usize) -> Result<IndexWriter, TantivyError> {
    index.writer_with_num_threads(threads, memory_in_bytes)
}

/// `searcher.doc(address)` for a `TantivyDocument`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn doc(searcher: &Searcher, address: DocAddress) -> Result<TantivyDocument, TantivyError> {
    searcher.doc(address)
}

/// `document.get_first(field)`, as a value of its own.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn first(document: &TantivyDocument, field: Field) -> Option<OwnedValue> {
    document.get_first(field).map(OwnedValue::from)
}

/// The text of `document.get_first(field)`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn first_text(document: &TantivyDocument, field: Field) -> Option<&str> {
    document.get_first(field)?.as_str()
}

/// `document.field_values()`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn values(document: &TantivyDocument) -> Vec<(Field, OwnedValue)> {
    document.field_values().map(|(field, value)| (field, value.into())).collect()
}

/// What `doc!` does with pairs.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn document(values: Vec<(Field, OwnedValue)>) -> TantivyDocument {
    let mut document = TantivyDocument::new();
    values.iter().for_each(|(field, value)| document.add_field_value(*field, value));
    document
}

/// A document out of any value with the names of the fields, through serde.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn document_of<T: Serialize>(schema: &Schema, value: &T) -> Result<TantivyDocument, String> {
    let json = serde_json::to_string(value).map_err(|e| e.to_string())?;
    TantivyDocument::parse_json(schema, &json).map_err(|e| e.to_string())
}

/// What is stored of a document as any value that has a list for each field, as a document can have several values for one.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn value_of<T: DeserializeOwned>(schema: &Schema, document: &TantivyDocument) -> Result<T, String> {
    serde_json::from_str(&document.to_json(schema)).map_err(|e| e.to_string())
}

/// `document.add_field_value(field, &value)`.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn add_value(document: &mut TantivyDocument, field: Field, value: OwnedValue) {
    document.add_field_value(field, &value);
}
