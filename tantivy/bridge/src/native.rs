//! What Rust finds in the same documents with the same queries, one line for each query.

use crate::*;
use upstream::collector::TopDocs;
use upstream::schema::{STORED, TEXT, Value};

#[cfg_attr(blood, blood::visible)]
pub fn native(titles: Vec<String>, queries: Vec<String>) -> Result<Vec<String>, TantivyError> {
    let mut schema = Schema::builder();
    let title = schema.add_text_field("title", TEXT | STORED);
    let index = Index::create_in_ram(schema.build());
    let mut writer: IndexWriter = index.writer_with_num_threads(1, 20_000_000)?;
    for text in &titles {
        let mut document = TantivyDocument::new();
        document.add_text(title, text);
        writer.add_document(document)?;
    }
    writer.commit()?;
    let searcher = index.reader()?.searcher();
    let parser = QueryParser::for_index(&index, vec![title]);
    let found = queries.iter().map(|text| {
        let query = match parser.parse_query(text) {
            Ok(query) => query,
            Err(e) => return Ok(format!("{text}: {e}")),
        };
        let found = searcher.search(&query, &TopDocs::with_limit(20).order_by_score())?;
        let found: Result<Vec<_>, TantivyError> = found
            .iter()
            .map(|(score, at)| {
                let document: TantivyDocument = searcher.doc(*at)?;
                Ok(format!("{} {}", score.to_bits(), document.get_first(title).and_then(|v| v.as_str()).unwrap_or("")))
            })
            .collect();
        Ok(format!("{text}: {}", found?.join(", ")))
    });
    found.collect()
}
