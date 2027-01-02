//! Which types these are. They may stand everywhere but behind a `&mut`, and no slice of them is read in place: Blood has
//! other bytes for them, or may have some that are no value in Rust.

use crate::kinds::scalar::take::scalar;
use crate::subset::Collector;
use rustc_middle::ty::{self, AdtDef, Ty, TypeVisitableExt, TypingEnv};
use rustc_span::sym;

impl<'tcx> Collector<'_, 'tcx> {
    /// The name of a type that is one of these. One that the crate exposes, or that crosses as another, is what the crate says.
    pub fn known(&self, ty: Ty<'tcx>) -> Option<&'static str> {
        match *ty.kind() {
            ty::RawPtr(to, mutability) => {
                // With a length or a table of functions next to it, it is more than an address.
                let is_thin = to.is_sized(self.tcx, TypingEnv::fully_monomorphized());
                let name = if mutability.is_mut() { "pointer_mut" } else { "pointer" };
                (is_thin && !to.has_free_regions()).then_some(name)
            }
            ty::Int(ty::IntTy::I128) => Some("i128"),
            ty::Uint(ty::UintTy::U128) => Some("u128"),
            ty::Adt(adt, args) => {
                let name = match args.types().next() {
                    Some(of) => self.known_of(adt, of)?,
                    None => self.known_alone(adt)?,
                };
                (self.exposed_as(ty).is_none() && self.stand_in(ty).is_none()).then_some(name)
            }
            _ => None,
        }
    }

    /// One with a type argument.
    fn known_of(&self, adt: AdtDef<'tcx>, of: Ty<'tcx>) -> Option<&'static str> {
        if !self.tcx.is_diagnostic_item(sym::NonZero, adt.did()) {
            return None;
        }
        Some(match scalar(of)? {
            "u8" => "nonzero_u8",
            "u16" => "nonzero_u16",
            "u32" => "nonzero_u32",
            "u64" => "nonzero_u64",
            "usize" => "nonzero_usize",
            "i8" => "nonzero_i8",
            "i16" => "nonzero_i16",
            "i32" => "nonzero_i32",
            "i64" => "nonzero_i64",
            "isize" => "nonzero_isize",
            _ => return None,
        })
    }

    /// One without type arguments.
    fn known_alone(&self, adt: AdtDef<'tcx>) -> Option<&'static str> {
        let marked = [
            (sym::Duration, "duration"),
            (sym::Instant, "instant"),
            (sym::IpAddr, "ip"),
            (sym::Ipv4Addr, "ipv4"),
            (sym::Ipv6Addr, "ipv6"),
        ];
        if let Some((_, name)) = marked.iter().find(|(mark, _)| self.tcx.is_diagnostic_item(*mark, adt.did())) {
            return Some(name);
        }
        // rustc marks neither of these.
        if self.is_at(adt, ["std", "time", "SystemTime"]) {
            Some("system_time")
        } else if self.is_at(adt, ["core", "socket_addr", "SocketAddr"]) {
            Some("socket_address")
        } else {
            None
        }
    }

    /// Whether a type has this name in a module of this name, in this crate of the standard library.
    pub fn is_at(&self, adt: AdtDef<'tcx>, [krate, module, name]: [&str; 3]) -> bool {
        let (tcx, did) = (self.tcx, adt.did());
        tcx.crate_name(did.krate).as_str() == krate
            && tcx.item_name(did).as_str() == name
            && tcx.opt_item_name(tcx.parent(did)).is_some_and(|parent| parent.as_str() == module)
    }
}

/// The number that a `NonZero` holds.
pub fn inside_nonzero(name: &str) -> Option<&'static str> {
    let inside = name.strip_prefix("nonzero_")?;
    ["u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize"].into_iter().find(|n| *n == inside)
}

/// Whether the scalar is one of these.
pub fn is_known(name: &str) -> bool {
    matches!(
        name,
        "duration" | "instant" | "system_time" | "i128" | "u128" | "ipv4" | "ipv6" | "ip" | "socket_address" | "pointer" | "pointer_mut"
    ) || inside_nonzero(name).is_some()
}
