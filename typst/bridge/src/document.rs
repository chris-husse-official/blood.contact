//! A document, and what can be made of it.

use crate::{Problems, World, diagnostics};
use serde::Serialize;
use serde::de::DeserializeOwned;
use upstream::comemo::Track;
use upstream::engine::Sink;
use upstream::foundations::{Context, LocatableSelector, Scope, Smart};
use upstream::introspection::{EmptyIntrospector, Introspector};
use upstream::layout::{Abs, Frame, FrameItem};
use upstream::routines::SpanMode;
use upstream::syntax::{Span, SyntaxMode};

#[cfg_attr(blood, blood::expose(traits = [Export]))]
pub use typst_layout::PagedDocument as Document;
#[cfg_attr(blood, blood::expose(data))]
pub use typst_pdf::PdfStandard;

/// `PdfOptions`, whose standards have private fields.
#[derive(Clone, Debug, Default)]
#[cfg_attr(blood, blood::visible(data))]
pub struct PdfSettings {
    pub standards: Vec<PdfStandard>,
    pub untagged: bool,
    pub pretty: bool,
    /// Identifies the document between versions of it.
    pub ident: Option<String>,
}

/// `DocumentInfo`
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Info {
    pub title: Option<String>,
    pub author: Vec<String>,
    pub description: Option<String>,
    pub keywords: Vec<String>,
}

fn write_text(frame: &Frame, into: &mut String) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => write_text(&group.frame, into),
            FrameItem::Text(text) => {
                if !into.is_empty() {
                    into.push(' ');
                }
                into.push_str(&text.text);
            }
            _ => {}
        }
    }
}

/// The functions of typst that take a document, and its fields. By hand: lists of objects (`&[Page]`).
pub trait Export {
    fn page_count(&self) -> usize;
    /// Width and height in points.
    fn page_size(&self, page: usize) -> Option<(f64, f64)>;
    /// The texts of the page in the order in which they are drawn.
    fn page_text(&self, page: usize) -> Option<String>;
    fn about(&self) -> Info;
    /// `typst_svg::svg`
    fn svg(&self, page: usize) -> Option<String>;
    /// `typst_svg::svg_merged`, with the gap in points.
    fn svg_merged(&self, gap: f64) -> String;
}

impl Export for Document {
    fn page_count(&self) -> usize {
        self.pages().len()
    }
    fn page_size(&self, page: usize) -> Option<(f64, f64)> {
        self.pages().get(page).map(|page| (page.frame.width().to_pt(), page.frame.height().to_pt()))
    }
    fn page_text(&self, page: usize) -> Option<String> {
        let mut text = String::new();
        write_text(&self.pages().get(page)?.frame, &mut text);
        Some(text)
    }
    fn about(&self) -> Info {
        use upstream::model::Document;
        let (info, texts) = (self.info(), |all: &[upstream::ecow::EcoString]| all.iter().map(|t| t.to_string()).collect());
        Info {
            title: info.title.as_ref().map(|t| t.to_string()),
            author: texts(&info.author),
            description: info.description.as_ref().map(|t| t.to_string()),
            keywords: texts(&info.keywords),
        }
    }
    fn svg(&self, page: usize) -> Option<String> {
        self.pages().get(page).map(|page| typst_svg::svg(page, &Default::default()))
    }
    fn svg_merged(&self, gap: f64) -> String {
        typst_svg::svg_merged(self, &Default::default(), Abs::pt(gap))
    }
}

/// `typst_pdf::pdf`. By hand: its errors need the world to say where they are.
#[cfg_attr(blood, blood::visible)]
pub fn pdf(document: &Document, world: &World, settings: PdfSettings) -> Result<Vec<u8>, Problems> {
    let fail = |message: String| {
        let error = upstream::diag::SourceDiagnostic::error(Span::detached(), message);
        Problems { errors: diagnostics::all(world, &[error]), warnings: Vec::new() }
    };
    let standards = typst_pdf::PdfStandards::new(&settings.standards).map_err(|e| fail(e.message().to_string()))?;
    let options = typst_pdf::PdfOptions {
        standards,
        tagged: !settings.untagged,
        pretty: settings.pretty,
        ident: settings.ident.map_or(Smart::Auto, Smart::Custom),
        ..Default::default()
    };
    typst_pdf::pdf(document, &options).map_err(|errors| Problems { errors: diagnostics::all(world, &errors), warnings: Vec::new() })
}

/// What `typst query` does: the elements that the selector finds, as values of `T`, or that field of each.
#[cfg_attr(blood, blood::visible)]
pub fn query<T: DeserializeOwned>(document: &Document, world: &World, selector: &str, field: Option<&str>) -> Result<Vec<T>, String> {
    use upstream::World;
    let (library, mut sink) = (world.library(), Sink::new());
    let world: &dyn World = world;
    let value = (library.routines.eval_string)(
        world.track(),
        library,
        sink.track_mut(),
        (&EmptyIntrospector as &dyn Introspector).track(),
        Context::none().track(),
        selector,
        SpanMode::Uniform(Span::detached()),
        SyntaxMode::Code,
        Scope::default(),
    );
    let selector = value.map_err(|errors| errors.iter().map(|e| e.message.to_string()).collect::<Vec<_>>().join("\n"))?;
    let selector = selector.cast::<LocatableSelector>().map_err(|e| e.message().to_string())?;
    let found = document.introspector().query(&selector.0);
    let as_t = |value: &dyn erased::ToJson| serde_json::from_value(value.to_json()?).map_err(|e| e.to_string());
    found.iter().map(|content| match field {
        Some(field) => as_t(&content.field_by_name(field).map_err(|e| e.to_string())?),
        None => as_t(content),
    }).collect()
}

mod erased {
    /// `Serialize`, for elements and for values.
    pub trait ToJson {
        fn to_json(&self) -> Result<serde_json::Value, String>;
    }
    impl<V: super::Serialize> ToJson for V {
        fn to_json(&self) -> Result<serde_json::Value, String> {
            serde_json::to_value(self).map_err(|e| e.to_string())
        }
    }
}
