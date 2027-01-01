//! What typst asks for while it compiles.

use crate::{Document, Problems, diagnostics};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use upstream::diag::{FileError, FileResult, PackageError};
use upstream::foundations::{Bytes, Datetime, Dict, Duration, Value};
use upstream::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use upstream::text::{Font, FontBook};
use upstream::utils::LazyHash;
use upstream::{Library, LibraryExt};

/// Why there is no file. `FileError` holds a `PathBuf` and types of typst's.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(blood, blood::visible(data))]
pub enum Missing {
    NotFound,
    AccessDenied,
    IsDirectory,
    /// The whole package is not there.
    NoPackage,
    Other(String),
}

/// A file that a document asks for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(blood, blood::visible(data))]
pub struct Path {
    /// As in `@preview/example:0.1.0`, for a file of a package.
    pub package: Option<String>,
    /// From the root of the project or of the package, without a slash in front.
    pub path: String,
}

impl From<FileId> for Path {
    fn from(id: FileId) -> Self {
        let package = match id.root() {
            VirtualRoot::Package(of) => Some(of.to_string()),
            VirtualRoot::Project => None,
        };
        Path { package, path: id.vpath().get_without_slash().into() }
    }
}

type Files = Box<dyn Fn(Path) -> Result<Vec<u8>, Missing> + Send + Sync>;

/// An implementation of the trait `World`. It asks for each file once, until [`World::forget`].
#[cfg_attr(blood, blood::visible)]
pub struct World {
    // Boxed: a `LazyHash` is aligned to 16 bytes, and an object of Blood to 8.
    library: Box<LazyHash<Library>>,
    book: Box<LazyHash<FontBook>>,
    fonts: Vec<Font>,
    main: FileId,
    files: Files,
    known: Mutex<HashMap<FileId, FileResult<Bytes>>>,
    sources: Mutex<HashMap<FileId, FileResult<Source>>>,
    today: Option<Datetime>,
}

/// The fonts of typst-assets, read once.
fn embedded() -> &'static [Font] {
    static FONTS: OnceLock<Vec<Font>> = OnceLock::new();
    FONTS.get_or_init(|| typst_assets::fonts().flat_map(|data| Font::iter(Bytes::new(data))).collect())
}

impl World {
    /// A world with the embedded fonts, whose main file is `main`, and which has no date.
    /// By hand: a trait that Blood would implement.
    pub fn new(main: &str, files: impl Fn(Path) -> Result<Vec<u8>, Missing> + Send + Sync + 'static) -> Result<World, String> {
        let main = VirtualPath::new(main).map_err(|e| e.to_string())?;
        let fonts = embedded().to_vec();
        Ok(World {
            library: Box::new(LazyHash::new(Library::default())),
            book: Box::new(LazyHash::new(FontBook::from_fonts(&fonts))),
            fonts,
            main: RootedPath::new(VirtualRoot::Project, main).intern(),
            files: Box::new(files),
            known: Mutex::default(),
            sources: Mutex::default(),
            today: None,
        })
    }

    /// The day that `datetime.today()` gives.
    pub fn set_today(&mut self, year: i32, month: u8, day: u8) -> bool {
        self.today = Datetime::from_ymd(year, month, day);
        self.today.is_some()
    }

    /// Adds all fonts of a file, and gives how many it has. They come before the ones that are there.
    pub fn add_fonts(&mut self, data: Vec<u8>) -> u64 {
        let mut fonts: Vec<_> = Font::iter(Bytes::new(data)).collect();
        let count = fonts.len() as u64;
        fonts.append(&mut self.fonts);
        self.fonts = fonts;
        *self.book = LazyHash::new(FontBook::from_fonts(&self.fonts));
        count
    }

    /// The names of the families that a document can use.
    pub fn families(&self) -> Vec<String> {
        self.book.families().map(|(name, _)| name.to_owned()).collect()
    }

    /// What a document finds in `sys.inputs`.
    fn build(&mut self, inputs: Dict) {
        *self.library = LazyHash::new(Library::builder().with_inputs(inputs).build());
    }

    /// `sys.inputs` as the command line has it, all texts.
    pub fn set_inputs(&mut self, inputs: Vec<(String, String)>) {
        let value = |text: String| Value::Str(text.into());
        self.build(inputs.into_iter().map(|(key, text)| (key.into(), value(text))).collect());
    }

    /// Asks for every file again, and compiles again only what depends on one that is another now.
    pub fn forget(&mut self) {
        self.known.get_mut().unwrap().clear();
        self.sources.get_mut().unwrap().clear();
    }

    fn bytes(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(known) = self.known.lock().unwrap().get(&id) {
            return known.clone();
        }
        // Without the lock: the closure may take its time, or compile something itself.
        let found = (self.files)(id.into()).map(Bytes::new).map_err(|missing| match missing {
            Missing::NotFound => FileError::NotFound(id.vpath().get_without_slash().into()),
            Missing::AccessDenied => FileError::AccessDenied,
            Missing::IsDirectory => FileError::IsDirectory,
            Missing::NoPackage => match id.root() {
                VirtualRoot::Package(of) => FileError::Package(PackageError::NotFound(of.clone())),
                VirtualRoot::Project => FileError::NotFound(id.vpath().get_without_slash().into()),
            },
            Missing::Other(why) => FileError::Other(Some(why.into())),
        });
        self.known.lock().unwrap().entry(id).or_insert(found).clone()
    }
}

/// What a document finds in `sys.inputs`, from a value of any type that is an object in JSON.
#[cfg_attr(blood, blood::visible)]
pub fn set_inputs_from<T: Serialize>(world: &mut World, inputs: T) -> Result<(), String> {
    let json = serde_json::to_value(inputs).map_err(|e| e.to_string())?;
    world.build(Dict::deserialize(json).map_err(|e| e.to_string())?);
    Ok(())
}

impl upstream::World for World {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }
    fn main(&self) -> FileId {
        self.main
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if let Some(known) = self.sources.lock().unwrap().get(&id) {
            return known.clone();
        }
        let source = self.bytes(id).and_then(|bytes| {
            let text = String::from_utf8(bytes.to_vec()).map_err(|_| FileError::InvalidUtf8)?;
            Ok(Source::new(id, text))
        });
        self.sources.lock().unwrap().entry(id).or_insert(source).clone()
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.bytes(id)
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.get(index).cloned()
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        self.today
    }
}

/// `typst::compile`. By hand: generic in the kind of document.
#[cfg_attr(blood, blood::visible)]
pub fn compile(world: &World) -> Result<Document, Problems> {
    let compiled = upstream::compile::<Document>(world);
    let problems = |errors: Vec<_>| Problems { errors, warnings: diagnostics::all(world, &compiled.warnings) };
    compiled.output.map_err(|errors| problems(diagnostics::all(world, &errors)))
}

/// The warnings of a document that compiles or not. typst remembers what it has compiled, so asking after
/// [`compile`] is cheap. By hand: an object next to a list of data.
#[cfg_attr(blood, blood::visible)]
pub fn warnings(world: &World) -> Vec<diagnostics::Diagnostic> {
    diagnostics::all(world, &upstream::compile::<Document>(world).warnings)
}

/// `comemo::evict`: forgets what no call has used for so many of these calls. typst keeps every result until then.
#[cfg_attr(blood, blood::visible)]
pub fn evict(max_age: usize) {
    upstream::comemo::evict(max_age);
}
