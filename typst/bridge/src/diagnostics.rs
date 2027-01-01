//! What typst says about a document.

use crate::Path;
use upstream::WorldExt;
use upstream::diag::{Severity, SourceDiagnostic};
use upstream::syntax::DiagSpan;

/// Why there is no document.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Problems {
    pub errors: Vec<Diagnostic>,
    pub warnings: Vec<Diagnostic>,
}

/// `SourceDiagnostic`, whose spans are numbers that only the world can look up.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Diagnostic {
    pub is_error: bool,
    pub message: String,
    pub place: Option<Place>,
    pub hints: Vec<String>,
    /// The calls, imports and rules that led there, the innermost one first.
    pub trace: Vec<(String, Option<Place>)>,
}

/// A part of a file.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Place {
    pub file: Path,
    /// In bytes.
    pub start: u64,
    pub end: u64,
    /// Of the start, from 1 on. The column counts characters.
    pub line: u64,
    pub column: u64,
}

fn place(world: &crate::World, span: DiagSpan) -> Option<Place> {
    use upstream::World;
    let (id, range) = (span.id()?, world.range(span)?);
    // A file of data has no source, and no lines if it is no text.
    let lines = world.source(id).ok();
    let (line, column) = lines.and_then(|source| source.lines().byte_to_line_column(range.start)).map_or((0, 0), |(l, c)| (l + 1, c + 1));
    Some(Place { file: id.into(), start: range.start as u64, end: range.end as u64, line: line as u64, column: column as u64 })
}

pub(crate) fn all(world: &crate::World, of: &[SourceDiagnostic]) -> Vec<Diagnostic> {
    let one = |d: &SourceDiagnostic| Diagnostic {
        is_error: d.severity == Severity::Error,
        message: d.message.to_string(),
        place: place(world, d.span),
        hints: d.hints.iter().map(|hint| hint.v.to_string()).collect(),
        trace: d.trace.iter().map(|point| (point.v.to_string(), place(world, point.span.into()))).collect(),
    };
    of.iter().map(one).collect()
}
