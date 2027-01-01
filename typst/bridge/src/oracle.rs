//! What Rust makes of one file, for the tests to compare with: nothing here comes from Blood but the text.

use upstream::foundations::{Bytes, Datetime, Duration};
use upstream::syntax::{FileId, Source};
use upstream::text::{Font, FontBook};
use upstream::utils::LazyHash;
use upstream::{Library, LibraryExt, World, diag};

struct Alone {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    source: Source,
}

impl World for Alone {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.source.id()
    }
    fn source(&self, _: FileId) -> diag::FileResult<Source> {
        Ok(self.source.clone())
    }
    fn file(&self, _: FileId) -> diag::FileResult<Bytes> {
        Err(diag::FileError::AccessDenied)
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// The PDF, and the SVG of every page.
#[cfg_attr(blood, blood::visible)]
pub fn oracle(text: &str) -> (Vec<u8>, Vec<String>) {
    let fonts: Vec<Font> = typst_assets::fonts().flat_map(|data| Font::iter(Bytes::new(data))).collect();
    let world = Alone {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
        source: Source::detached(text),
    };
    let document = upstream::compile::<typst_layout::PagedDocument>(&world).output.unwrap();
    let pages = document.pages().iter().map(|page| typst_svg::svg(page, &Default::default())).collect();
    (typst_pdf::pdf(&document, &Default::default()).unwrap(), pages)
}


/// The bytes that `malloc` has given out and not got back, for a test that nothing is left behind. 0 where that is not
/// known.
#[cfg_attr(blood, blood::visible)]
pub fn heap_in_use() -> u64 {
    #[cfg(target_env = "gnu")]
    {
        #[repr(C)]
        struct Info([usize; 10]);
        unsafe extern "C" {
            safe fn mallinfo2() -> Info;
        }
        let Info(all) = mallinfo2();
        // `uordblks`, and `hblkhd` for the blocks that are mapped.
        (all[7] + all[4]) as u64
    }
    #[cfg(not(target_env = "gnu"))]
    0
}

/// One of the files of typst-assets.
#[cfg_attr(blood, blood::visible)]
pub fn font_file(index: usize) -> Option<Vec<u8>> {
    typst_assets::fonts().nth(index).map(<[u8]>::to_vec)
}
