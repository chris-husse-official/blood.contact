//! Types that can hold themselves: which ones do, how much stack a value of one needs, and what the crate asks the system about
//! its stack.

use crate::kinds::scalar::make as scalar;
use crate::subset::{Data, Definition};
use std::collections::{HashMap, HashSet};

/// The stack that a value of a type that holds itself needs, up to the next one in it: room for a panic, and for the
/// functions in between, which have every field of each type in between in their frames. The sizes count as they are
/// on a 64-bit target, so the number is the same everywhere. Without optimization, both of Blood's backends need up to
/// three quarters of what [`frames`] says for `sqlparser`'s large types, and Rust less.
pub fn margin(definitions: &[Definition]) -> u64 {
    let recursive = definitions.iter().filter(|d| d.is_recursive);
    (1 << 16) + 2 * recursive.map(|d| frames(definitions, d)).max().unwrap_or(0)
}

/// The bytes of all fields of the type, and of those of what it holds that does not look at the stack itself.
fn frames(definitions: &[Definition], definition: &Definition) -> u64 {
    let fields = definition.variants.iter().flat_map(|v| &v.fields);
    let own = fields.clone().map(|(_, _, data)| data.frame(definitions)).sum::<u64>();
    let mut names = HashSet::new();
    fields.for_each(|(_, _, data)| data.names(&mut names));
    let held = definitions.iter().filter(|d| !d.is_recursive && names.contains(d.name.as_str()));
    own + held.map(|d| frames(definitions, d)).max().unwrap_or(0)
}

/// The names of the types that hold themselves, and of those that hold one of these.
pub fn recursive(definitions: &[Definition]) -> (HashSet<String>, HashSet<String>) {
    let held: HashMap<&str, HashSet<&str>> = definitions
        .iter()
        .map(|d| {
            let mut names = HashSet::new();
            d.variants.iter().flat_map(|v| &v.fields).for_each(|(_, _, data)| data.names(&mut names));
            (d.name.as_str(), names)
        })
        .collect();
    let mut reached = HashMap::new();
    for name in held.keys() {
        let (mut seen, mut next) = (HashSet::new(), vec![*name]);
        while let Some(name) = next.pop() {
            next.extend(held[name].iter().copied().filter(|other| seen.insert(*other)));
        }
        reached.insert(*name, seen);
    }
    let own: HashSet<&str> =
        reached.iter().filter(|(name, all)| all.contains(*name)).map(|(n, _)| *n).collect();
    let holders = reached.iter().filter(|(name, all)| own.contains(*name) || !all.is_disjoint(&own));
    let holders = holders.map(|(name, _)| name.to_string()).collect();
    (own.into_iter().map(String::from).collect(), holders)
}

impl Data {
    /// The names of all definitions in it.
    pub fn names<'a>(&'a self, names: &mut HashSet<&'a str>) {
        match self {
            Data::Named(name) => {
                names.insert(name);
            }
            Data::List { of, .. }
            | Data::Boxed(of)
            | Data::Option(of)
            | Data::Bound(of)
            | Data::Array(of, _)
            | Data::Listed(of, _)
            | Data::Set { of, .. } => of.names(names),
            Data::Result(a, b) | Data::Map { key: a, value: b, .. } => {
                a.names(names);
                b.names(names);
            }
            Data::Tuple(parts) => parts.iter().for_each(|part| part.names(names)),
            Data::Unit | Data::Scalar(_) | Data::Ordering | Data::String | Data::OsPath | Data::Object { .. } => {}
        }
    }

    /// Its bytes in memory, about as many as each language needs.
    fn size(&self, definitions: &[Definition]) -> u64 {
        match self {
            Data::Unit => 0,
            Data::Scalar(name) => 8 * scalar::words(name) as u64,
            Data::Boxed(_) | Data::Ordering => 8,
            Data::Object { size, .. } => *size,
            Data::String | Data::OsPath | Data::List { .. } => 24,
            Data::Map { .. } | Data::Set { .. } => 64,
            Data::Option(some) | Data::Bound(some) => 8 + some.size(definitions),
            Data::Result(ok, error) => 8 + ok.size(definitions).max(error.size(definitions)),
            Data::Tuple(parts) => parts.iter().map(|part| part.size(definitions)).sum(),
            Data::Array(of, len) | Data::Listed(of, len) => of.size(definitions) * len,
            // Ends: what holds itself does so in a box, a list or a map.
            Data::Named(name) => {
                let definition = definitions.iter().find(|d| d.name == *name).expect("defined");
                let variants = definition.variants.iter();
                let sizes =
                    variants.map(|v| v.fields.iter().map(|(_, _, data)| data.size(definitions)).sum::<u64>());
                8 + sizes.max().unwrap_or(0)
            }
        }
    }

    /// What a function that makes such a value has of it in its frame: the value, and what goes into a box or a list
    /// before it is there.
    fn frame(&self, definitions: &[Definition]) -> u64 {
        let inside = match self {
            Data::Unit | Data::Scalar(_) | Data::Ordering | Data::String | Data::OsPath | Data::Named(_) | Data::Object { .. } => 0,
            Data::Boxed(of) | Data::List { of, .. } | Data::Set { of, .. } | Data::Option(of) | Data::Bound(of) => {
                of.frame(definitions)
            }
            // Its elements are made in place.
            Data::Array(of, _) | Data::Listed(of, _) => of.frame(definitions),
            Data::Result(a, b) | Data::Map { key: a, value: b, .. } => {
                a.frame(definitions) + b.frame(definitions)
            }
            Data::Tuple(parts) => parts.iter().map(|part| part.frame(definitions)).sum(),
        };
        self.size(definitions) + inside
    }
}

/// Where the stack of a thread ends. Only for a crate with types that hold themselves.
pub const STACK: &str = r#"
        /// Where the stack has come to, more or less.
        #[inline]
        fn here() -> usize {
            let here = 0u8;
            rt::hint::black_box(&raw const here).addr()
        }

        /// Stops a value that is nested too deeply, while there is still stack for that. A place below `stack` is on
        /// another stack than expected, as a sanitizer has them, and says nothing.
        #[inline]
        fn check(stack: usize) {
            if here().wrapping_sub(stack) < MARGIN {
                too_deep();
            }
        }

        #[cold]
        #[inline(never)]
        fn too_deep() -> ! {
            rt::panic!("a value for Blood or from there is nested so deeply that the stack has no room for it");
        }

        /// Where the stack ends for a value that is written: it may use half of what is left, so that there is as much
        /// again to drop it.
        #[inline]
        pub fn stack_to_write() -> usize {
            let end = stack_end();
            let half = here().saturating_sub(end) / 2;
            end + half.saturating_sub(MARGIN)
        }

        #[cfg(target_family = "wasm")]
        pub fn stack_end() -> usize {
            // Blood links the stack in front of everything else.
            0
        }

        /// The lowest address that the stack of this thread may use. Asked once per thread, for that takes some time.
        #[cfg(any(all(target_os = "linux", target_env = "gnu"), target_vendor = "apple", windows))]
        #[inline]
        pub fn stack_end() -> usize {
            rt::thread_local! {
                static END: rt::cell::Cell<usize> = const { rt::cell::Cell::new(0) };
            }
            let known = END.get();
            if known != 0 {
                return known;
            }
            let end = ask().unwrap_or_else(assumed);
            END.set(end);
            end
        }

        #[cfg(not(any(
            target_family = "wasm",
            all(target_os = "linux", target_env = "gnu"),
            target_vendor = "apple",
            windows
        )))]
        #[inline]
        pub fn stack_end() -> usize {
            assumed()
        }

        /// For a system that does not say: threads have at least this much, as a rule.
        #[cfg(not(target_family = "wasm"))]
        fn assumed() -> usize {
            here().saturating_sub(1 << 19)
        }

        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        #[cold]
        fn ask() -> Option<usize> {
            unsafe extern "C" {
                fn pthread_self() -> usize;
                fn pthread_getattr_np(thread: usize, attributes: *mut u64) -> i32;
                fn pthread_attr_getstack(attributes: *const u64, start: *mut usize, size: *mut usize) -> i32;
                fn pthread_attr_getguardsize(attributes: *const u64, size: *mut usize) -> i32;
                fn pthread_attr_destroy(attributes: *mut u64) -> i32;
            }
            // More than any target needs for a `pthread_attr_t`.
            let mut attributes = [0u64; 32];
            let attributes = attributes.as_mut_ptr();
            let (mut start, mut size, mut guard) = (0, 0, 0);
            unsafe {
                if pthread_getattr_np(pthread_self(), attributes) != 0 {
                    return None;
                }
                let failed = pthread_attr_getstack(attributes, &mut start, &mut size)
                    | pthread_attr_getguardsize(attributes, &mut guard);
                pthread_attr_destroy(attributes);
                // Some versions count the guard as a part of the stack.
                (failed == 0).then_some(start + guard)
            }
        }

        #[cfg(target_vendor = "apple")]
        #[cold]
        fn ask() -> Option<usize> {
            unsafe extern "C" {
                fn pthread_self() -> usize;
                fn pthread_get_stackaddr_np(thread: usize) -> usize;
                fn pthread_get_stacksize_np(thread: usize) -> usize;
            }
            unsafe { pthread_get_stackaddr_np(pthread_self()).checked_sub(pthread_get_stacksize_np(pthread_self())) }
        }

        #[cfg(windows)]
        #[cold]
        fn ask() -> Option<usize> {
            unsafe extern "system" {
                fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
            }
            let (mut low, mut high) = (0, 0);
            unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
            Some(low)
        }
"#;
