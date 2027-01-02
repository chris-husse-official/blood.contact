//! Why something cannot cross, in two voices. Whoever writes a bridge can change the Rust and the marks, so the reason says
//! how. Whoever imports a crate can do neither, and has never heard of marks: for them it names the obstacle in the crate.
//!
//! Only reasons that differ are here. The others stand where they are found.

use std::borrow::Cow;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};

/// Who reads the reasons. One process has one of the two.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Bridge,
    Import,
}

static IMPORTS: AtomicBool = AtomicBool::new(false);

pub fn set_import() {
    IMPORTS.store(true, Ordering::Relaxed);
}

pub fn mode() -> Mode {
    if IMPORTS.load(Ordering::Relaxed) { Mode::Import } else { Mode::Bridge }
}

pub fn is_import() -> bool {
    mode() == Mode::Import
}

/// The first text for a bridge, and the second one for an import.
fn either(bridge: &'static str, import: &'static str) -> &'static str {
    if is_import() { import } else { bridge }
}

/// For an import, the reason without what stands behind its last colon: how whoever writes the Rust could change it.
pub fn advised(reason: &str) -> &str {
    if is_import() { reason.rsplit_once(": ").map_or(reason, |(why, _)| why) } else { reason }
}

/// Stands in front of a reason that says all by itself, wherever in another one it is: see [`settled`].
const WHOLE: char = '\u{1}';

/// The reason as an importing user gets it. `is_name` says which words are names with a crate and modules in front, and of
/// these only the last part is left.
pub fn settled(reason: &str, is_name: impl Fn(&str) -> bool) -> String {
    let reason = reason.rsplit(WHOLE).next().unwrap_or_default();
    let reason = reason.strip_prefix("it ").unwrap_or(reason);
    let (mut text, mut rest) = (String::new(), reason);
    while let Some(start) = rest.find(is_part) {
        let (before, from) = rest.split_at(start);
        let (word, after) = from.split_at(from.find(|c| !is_part(c)).unwrap_or(from.len()));
        text += before;
        // One at the end of a sentence has its dot behind it.
        let name = word.trim_end_matches('.');
        text += if is_name(name) { crate::subset::last(name) } else { name };
        text += &word[name.len()..];
        rest = after;
    }
    text + rest
}

/// Whether the character can be in a name such as `civil.Date`.
fn is_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.'
}

// ---- types

pub fn no_name() -> &'static str {
    either(
        "is generic, so Blood needs a name for it with these parameters: `#[blood::expose] pub type`",
        "has no name in Blood",
    )
}

/// For a generic type that is no data. `holds` and `why` say what the part of it is that is none.
pub fn no_data_and_no_name(holds: &str, why: &str) -> String {
    match mode() {
        Mode::Bridge => {
            format!("is no data: it {holds}{why}. As an object it needs a name: `#[blood::expose] pub type`")
        }
        Mode::Import => format!("has no name in Blood, and is no data: it {holds}{why}"),
    }
}

/// For a container `name` of any values where the values are `Copy`, or the other way round.
pub fn other_copies(name: &str) -> String {
    match mode() {
        Mode::Bridge => format!(
            "is `{name}` but for the bound `Copy`, and values with it are of another type in Rust: ask for it both in \
             `pub type {name}<T: Copy>` and here, or in neither"
        ),
        Mode::Import => {
            format!("is `{name}` but for the bound `Copy`, and values with it are of another type in Rust")
        }
    }
}

pub fn private_type() -> &'static str {
    either("is private to its crate, so it cannot be exposed to Blood", "is private to its crate")
}

pub fn no_c_layout() -> &'static str {
    either(
        "is not laid out as in C, so Blood cannot read a slice of it: add `#[repr(C)]` and use only \
         fixed-size scalars and such structs as fields",
        "is not laid out as in C, so Blood cannot read a slice of it",
    )
}

pub fn packed() -> &'static str {
    either(
        "is packed and has a field that is not `Copy`, which could not be borrowed: remove `packed`, or keep it \
         private and expose functions that give its parts",
        "is packed and has a field that is not `Copy`, which could not be borrowed",
    )
}

pub fn no_fields_known() -> &'static str {
    either("is `#[non_exhaustive]`, so no other crate can make one", "is `non_exhaustive`, so no other crate can make one")
}

pub fn no_variants_known() -> &'static str {
    either(
        "is `#[non_exhaustive]`: only a type marked as `data` may hold it",
        "is `non_exhaustive`, so it may get more variants",
    )
}

pub fn crosses_anyway() -> &'static str {
    either("needs no mark: such a value crosses to Blood as it is", "crosses to Blood as it is, and needs no name there")
}

pub fn blood_has_it() -> &'static str {
    either("needs no mark: Blood has this type", "is a type that Blood has itself")
}

/// Why the type itself cannot be there.
pub fn no_type(why: String) -> String {
    match mode() {
        Mode::Bridge => format!("cannot be exposed: {why}"),
        Mode::Import => why,
    }
}

pub fn no_type_by_that_name(why: String) -> String {
    match mode() {
        Mode::Bridge => format!("cannot be exposed: {why}. Rename it"),
        Mode::Import => why,
    }
}

// ---- types that are not there, for an import only

/// `why` is its own reason.
pub fn not_imported(ty: impl Display, why: &str) -> Cow<'static, str> {
    format!("{WHOLE}needs the type `{ty}`, which is not imported: {why}").into()
}

/// For one of the standard library that has a name, and that only another one of those has to do with.
pub fn not_used(ty: impl Display) -> Cow<'static, str> {
    format!("{WHOLE}needs the type `{ty}` of Rust's standard library, which is not imported").into()
}

pub fn of_another_crate(ty: impl Display, krate: impl Display) -> Cow<'static, str> {
    format!("{WHOLE}needs the type `{ty}` of the crate `{krate}`: add `{krate}` to `crates`").into()
}

pub fn kept_private(ty: impl Display, krate: impl Display) -> Cow<'static, str> {
    format!("{WHOLE}needs the type `{ty}`, which `{krate}` keeps to itself").into()
}

// ---- items, for an import only

pub const CONSTANT: &str = "is a constant, and Blood gets types and functions only";
pub const STATIC: &str = "is a `static`, and Blood gets types and functions only";
pub const MACRO: &str = "is a macro, which only Rust can run";
pub const TRAIT: &str = "is a trait: its methods are at the types that have it";
/// Of one that no type of the import has, not even in part.
pub const TRAIT_OF_NOBODY: &str = "is a trait, and no type of the import has it";
/// Of `type Item` in a trait.
pub const TYPE_IN_TRAIT: &str = "is a type inside a trait, and what the methods give already says which one it is";
pub const TRAIT_OF_STD: &str = "is a trait of Rust's standard library, and Blood gets types and functions only";
/// Of a whole crate of it that another one shows as its own.
pub const ALL_OF_STD: &str = "is Rust's standard library, and only the types of it that the crate needs are there";
pub const UNION: &str = "is a union, and nothing says what is in it";
/// Of an enum, for what takes it apart.
pub const UNSTABLE_VARIANTS: &str = "has variants that are not stable in Rust, and a value can be one of those";
pub const OF_C: &str = "is a type of C that only C knows";
pub const VARIANT: &str = "is a variant, and is there under its enum";
pub const SHORT_NAME: &str = "is another name for a type with open parameters, and only a name for one form is a type of its own";
pub const OF_STD: &str = "is a type of Rust's standard library with parameters, which has no name in Blood";
pub const NAME_TAKEN: &str = "has a name that another type of the crate has";

/// Of a `pub type` for what is no struct and no enum.
pub fn name_for(ty: impl Display) -> String {
    format!("is another name for `{ty}`, and only structs and enums have names in Blood")
}

/// `by` is the path in Blood.
pub fn elsewhere(by: &str) -> String {
    format!("is there as `{by}`")
}

/// For the methods of a trait.
pub fn trait_for_some(of: impl Display) -> String {
    format!("is of the trait `{of}`, which the type has for some lifetimes or parameters only")
}

/// For those of a trait with parameters that an `impl` leaves open: `impl<T, U> Turns<T> for U`.
pub fn trait_left_open(of: impl Display) -> String {
    format!("is of the trait `{of}`, and nothing says with which types Blood could use that")
}

/// For a trait that `krate` has for every type with some bounds, and a type that belongs to another crate of the import.
pub fn trait_of_another_crate(krate: &str) -> String {
    format!("is a trait that the crate `{krate}` has for all types of a kind, and only its own types get the methods")
}

/// For a trait that an `impl` has for `&T`, and not for `T` itself.
pub fn trait_of_borrows(of: impl Display) -> String {
    format!("is of the trait `{of}`, which only a borrow of the type has")
}

/// For all that a type has from a trait of the crate `krate`, which is not in the list.
pub fn trait_to_add(krate: &str) -> String {
    format!("is a trait of the crate `{krate}`: add `{krate}` to `crates`")
}

/// For a trait that a type `other`, which is none of the import, has with this one: `impl From<Name> for String`.
pub fn trait_of_other_type(other: &str) -> String {
    format!("is a trait that `{other}` has with this type, and only the types of the import get methods")
}

/// For all methods of a trait at once.
pub const WHOLE_TRAIT_FOR_SOME: &str = "is a trait that the type has for some lifetimes or parameters only";
pub const FORMATS: &str = "is a trait for the formats of Rust's `format!`, and only what `Display` and `Debug` write is a text in Blood";

/// For the methods of a trait that give another type with the value in it, as `map` and `filter` of an iterator.
pub fn around_itself(methods: &[impl Display]) -> String {
    let names: Vec<_> = methods.iter().map(|name| format!("`{name}`")).collect();
    format!("its methods {} give types of Rust's standard library around this one, which have no name in Blood", names.join(", "))
}

// ---- type parameters

pub fn any_type_with(of: impl Display) -> String {
    format!("{WHOLE}works for any type with the trait `{of}`, and no type of Blood has it")
}

/// For a trait of a serde that has neither its feature `alloc` nor `std`.
pub fn serde_without_texts(of: impl Display) -> String {
    format!("{WHOLE}works for any type with serde's `{of}`, and no type of Blood has it where serde is built without its feature `alloc`")
}

/// A bound that no value of Blood can meet.
pub struct Unknown {
    pub parameter: String,
    /// The trait, with its arguments.
    pub of: String,
    pub is_bare_serde: bool,
}

impl Unknown {
    fn for_import(self) -> String {
        if self.is_bare_serde { serde_without_texts(self.of) } else { any_type_with(self.of) }
    }
}

/// For a bound that no value of Blood has: `bound` is all of it, and `of` its trait.
pub fn no_such_value(bound: impl Display, of: impl Display) -> String {
    match mode() {
        Mode::Bridge => format!("it needs `{bound}`"),
        Mode::Import => any_type_with(of),
    }
}

const OPEN: &str = "is generic, and nothing says for which types Blood could call it";

/// For a type parameter that is not one of the container.
pub fn method_not_filled(unknown: Option<Unknown>) -> String {
    match (mode(), unknown) {
        (Mode::Bridge, _) => {
            "generic: pick its types in the mark, `with = [..]`, or expose it through a free function".into()
        }
        (_, Some(unknown)) => unknown.for_import(),
        (_, None) => OPEN.into(),
    }
}

/// The same for a free function. `could` is whether a type of Blood could have the trait if that had a mark.
pub fn function_not_filled(unknown: Option<Unknown>, could: bool) -> String {
    match (mode(), unknown) {
        (Mode::Bridge, Some(Unknown { parameter, of, .. })) => {
            let or = match could {
                true => "mark the trait `#[blood::visible]`, for types of Blood to implement it",
                false => "say how they have it, with an `impl` for `crate::__blood_any::Any<N, P>`",
            };
            format!(
                "it needs `{parameter}: {of}`, which no type of Blood has for Rust: expose a free function that picks the types, \
                 or {or}"
            )
        }
        (Mode::Bridge, None) => "generic: expose a free function that picks the types".into(),
        (_, Some(unknown)) => unknown.for_import(),
        (_, None) => OPEN.into(),
    }
}

pub fn a_constant() -> &'static str {
    either(
        "generic: expose a free function that picks the types",
        "has a constant as a parameter, and Blood has none of those",
    )
}

pub fn any_length() -> &'static str {
    either("it is for an array of any length: expose a free function for a list", "is for an array of any length")
}

pub fn only_one_with_serde(name: &str) -> String {
    let more = either(": give it one of them too, or expose two functions", "");
    format!("its type parameter `{name}` has neither `Serialize` nor `Deserialize`, but another one has{more}")
}

pub fn more_than_serde(name: &str, bound: impl Display) -> String {
    let more = either(": expose a function without that bound", "");
    format!("its type parameter `{name}` needs `{bound}`, and a Blood value has only what serde needs{more}")
}

/// What `needs` are in Rust, for `of` them by their names in the view.
pub fn bounds(names: impl Iterator<Item = &'static str>) -> String {
    let spelled = |name: &'static str| if is_import() && name == "eq" { "Eq" } else { crate::erased::spelled(name) };
    let mut all: Vec<_> = names.map(spelled).collect();
    if is_import() {
        // As everybody writes it: `Hash + Eq`.
        all.sort_by_key(|name| ["Hash", "Eq"].iter().position(|first| first == name).unwrap_or(2));
    }
    all.join(" + ")
}

/// The function needs more of a value than the type `name` asks for, which is `has`. That can have the mark itself, or there is
/// a `pub type`.
pub fn not_asked(name: &str, parameter: impl Display, bounds: &str, has: &str, is_marked_itself: bool) -> String {
    match mode() {
        Mode::Bridge => {
            let how = match is_marked_itself {
                true => format!(
                    "Write the bound where `{name}` is defined if it should, or a `#[blood::expose] pub type` with it instead of \
                     the mark there"
                ),
                false => format!("Write `pub type {name}<{parameter}: {bounds}>` if it should"),
            };
            format!("it needs `{parameter}: {bounds}`, and `{name}` does not ask that of its values. {how}")
        }
        Mode::Import if has.is_empty() => {
            format!("{WHOLE}needs `{parameter}: {bounds}`, and `{name}` asks for nothing")
        }
        Mode::Import => format!("{WHOLE}needs `{parameter}: {bounds}`, and `{name}` asks only for `{has}`"),
    }
}

// ---- functions

pub fn parameter(name: &str, ty: impl Display, why: &str) -> String {
    match mode() {
        Mode::Bridge => format!("`{name}` has the type `{ty}`, which {why}"),
        Mode::Import => format!("takes a `{ty}`, which {why}"),
    }
}

pub fn result(ty: impl Display, why: &str) -> String {
    match mode() {
        Mode::Bridge => format!("the result `{ty}` {why}"),
        Mode::Import => format!("gives a `{ty}`, which {why}"),
    }
}

/// For an `impl Trait` without a box that has a name. `alias` would be one, and `why` says what is wrong with those there.
pub fn result_without_a_box(ty: &str, alias: &str, why: &str) -> String {
    match mode() {
        Mode::Bridge => format!(
            "the result `{ty}` has no name, and Blood needs one: `#[blood::expose] {alias}`, and Rust's value goes into \
             such a box{why}"
        ),
        Mode::Import => result(ty, no_name()),
    }
}

pub fn box_holds_nothing_borrowed(name: impl Display) -> String {
    format!("borrows, and `{name}` holds nothing borrowed: `pub type Name<'a> = Box<dyn .. + 'a>;` does")
}

/// For a value of Blood `value` inside something that Rust makes of it.
pub fn holds_a_value(value: impl Display) -> String {
    let more = either(". Make all of it the type parameter, or write a function that takes it apart", "");
    format!(
        "holds a `{value}`: a value of Blood's own stands alone, in a `Vec` or in a slice, and in a result in an `Option` or \
         a tuple{more}"
    )
}

/// For a closure `name` that Rust may keep, and that gets values of `element` which Rust makes.
pub fn kept_and_made(element: &str, name: &str) -> String {
    let more = either(
        ". Write a function for one type, or mark the crate `#![blood::tells_types(16)]` and ask for `'static`",
        "",
    );
    format!(
        "Rust can make values of the type `{element}`, and may keep the closure `{name}`, which gets some: then nobody would \
         know for which type of Blood one is made{more}"
    )
}

pub fn borrows_from_nothing() -> &'static str {
    either(
        "its result borrows from none of its parameters. One that keeps a closure of Blood's borrows nothing: write `'static` \
         for its lifetime there",
        "its result borrows from none of its parameters, and takes a closure, which could be what it borrows from",
    )
}

pub const UNSAFE: &str = "is `unsafe`, and Blood cannot promise what it asks for";

/// For a method of a type of another crate that Blood gets only if the mark names it.
pub fn unsafe_to_be_named() -> &'static str {
    either("unsafe to call: `methods = [.., name]` has it beside the others, for a caller with `std.Unsafe`", UNSAFE)
}

/// The same. An import takes no notice of such a method.
pub const HIDDEN: &str = "the crate hides it from its documentation: `methods = [.., name]` has it beside the others";

pub fn closure_of_values() -> &'static str {
    either(
        "is a closure of Rust's that gets or gives a value of a type parameter, and Blood can only call \
         those for types of Rust: write a `pub type` for one type",
        "is a closure of Rust's that gets or gives a value of a type parameter, and Blood can only call \
         those for types of Rust",
    )
}

pub fn symbol_taken(symbol: &str, other: &str) -> String {
    match mode() {
        Mode::Bridge => format!("its wrapper would be `{symbol}`, and `{other}` has that one already"),
        Mode::Import => format!("cannot be told from `{other}` by its name"),
    }
}

/// For a function that gives a future.
pub fn no_runtime() -> &'static str {
    either(
        "it is `async` or returns a future, and the crate does not say how to run one: mark a function \
         `#[blood::block_on] fn block_on<F: Future>(future: F) -> F::Output` that hands it to your runtime",
        "gives a future, which an import can't wait for yet",
    )
}

/// For an import only.
pub const ASYNC: &str = "is `async`, which an import can't wait for yet";

/// For an error with a name that crosses as its text all the same.
pub fn error_as_text(ty: impl Display, why: &str) -> String {
    let more = either(": remove its mark, and Blood gets its text", "");
    format!("the error `{ty}` {why}{more}")
}

pub fn error_name_taken(ty: impl Display, name: &str, other: &str, how: &str) -> String {
    let more = if is_import() { String::new() } else { format!(": {how}") };
    format!("the error `{ty}` crosses as its text under the name `{name}`, which {other} has already{more}")
}

/// For an error that is data, but for its part `part`.
pub fn error_part(ty: impl Display, part: impl Display, how: &str) -> String {
    format!("the error `{ty}` is plain data, but `{part}` {how}")
}

// ---- the whole library

const TELLS_APART: &str = "asks which type it was given, and all types of Blood are one to Rust";

/// For a bound `T: Any`.
pub fn needs_any() -> String {
    match mode() {
        Mode::Bridge => "it needs `T: Any`, with which Rust tells types apart, and all types of Blood are one to it. With \
                         `#![blood::tells_types(16)]` on the crate, Rust has a type for each of the first 16"
            .into(),
        Mode::Import => format!("{WHOLE}{TELLS_APART}"),
    }
}

/// For an import only: what calls a function that [`crate::told_apart`] has found.
pub const ASKS_FOR_THE_TYPE: &str = TELLS_APART;

/// The same for [`crate::makers`].
pub const KEEPS_A_MAKER: &str =
    "keeps code that makes values for later, when nobody can say of which type of Blood they have to be";
