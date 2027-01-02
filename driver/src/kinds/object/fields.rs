//! The public fields of a struct that is an object: one that borrows, as no data has a lifetime, or one with a part that Blood
//! cannot see into. Anybody in Rust may still read and change these fields, and make one of them if there are no others. So
//! may Blood: with `new`, and for each field with a method that reads it, `set_<field>`, and `<field>_mut` where a `&mut` of it
//! can cross.
//!
//! All are described as if the crate had them, `fn new(text: &'a str) -> Quoted<'a>` and `fn text(&self) -> &'a str`, and
//! everything that is asked of a signature is asked of these.

use crate::borrows;
use crate::erased;
use crate::generic;
use crate::kinds::forever;
use crate::marks::ExposedType;
use crate::subset::{Collector, Function, Refusal, Shape, check_stable};
use rustc_middle::ty::{self, AdtDef, GenericArgsRef, Region, Ty};

/// The function that makes one.
const NEW: &str = "new";

/// One of the functions.
pub struct OpenField<'tcx> {
    pub name: String,
    pub args: GenericArgsRef<'tcx>,
    pub parameters: Vec<(String, Ty<'tcx>)>,
    pub gives: Ty<'tcx>,
    /// What the wrapper calls, and what stands around it.
    pub path: String,
    pub around: (String, String),
}

/// How a field is lent.
enum Lent {
    /// As what it is: its type is `Copy`.
    Copied,
    /// As another owner of what is shared, which crosses as data.
    Shared,
    Borrowed,
    /// An `Option` as one of a borrow.
    Inside,
}

impl<'tcx> Collector<'_, 'tcx> {
    /// The struct whose fields Blood can use, if the type is one.
    fn open_struct(&self, t: &ExposedType) -> Option<AdtDef<'tcx>> {
        let ty::Adt(adt, _) = *t.ty(self.tcx).kind() else { return None };
        adt.is_struct().then_some(adt)
    }

    fn is_enum(&self, t: &ExposedType) -> bool {
        t.ty(self.tcx).ty_adt_def().is_some_and(|adt| adt.is_enum())
    }

    fn is_union(&self, t: &ExposedType) -> bool {
        t.ty(self.tcx).ty_adt_def().is_some_and(|adt| adt.is_union())
    }

    /// Whether everybody can use the field.
    fn is_open_field(&self, field: &ty::FieldDef) -> bool {
        let tcx = self.tcx;
        field.vis.is_public()
            && !field.safety.is_unsafe()
            && !tcx.is_doc_hidden(field.did)
            && check_stable(tcx, field.did).is_ok()
    }

    /// Whether there is a field that Blood can use.
    pub fn has_open_fields(&self, t: &ExposedType) -> bool {
        self.open_struct(t).is_some_and(|adt| adt.all_fields().any(|field| self.is_open_field(field)))
    }

    /// Whether all of the type is its fields, which everybody can see.
    fn is_made_of_fields(&self, adt: AdtDef<'tcx>) -> bool {
        // What a crate does when the value goes away, or asks of whoever makes one, is for its own functions.
        !adt.has_dtor(self.tcx)
            && !adt.non_enum_variant().is_field_list_non_exhaustive()
            && adt.all_fields().all(|field| self.is_open_field(field))
    }

    /// The type as its functions call it, and its arguments.
    fn in_functions(&self, t: &ExposedType) -> (GenericArgsRef<'tcx>, Ty<'tcx>) {
        let (tcx, item) = (self.tcx, t.named());
        // Each lifetime of the type is one of the function.
        let lifetime = |p: &ty::GenericParamDef| {
            Region::new_late_param(tcx, item, ty::LateParamRegionKind::Named(p.def_id)).into()
        };
        let args = erased::arguments(tcx, item, |_| erased::WORDS, lifetime);
        (args, tcx.type_of(item).instantiate(tcx, args))
    }

    /// The same, and each of its open fields: see [`Self::fields_in`].
    fn with_fields(&self, t: &ExposedType) -> (GenericArgsRef<'tcx>, Ty<'tcx>, Vec<(String, String, Ty<'tcx>)>) {
        let (args, ty) = self.in_functions(t);
        let ty::Adt(adt, of) = *ty.kind() else { unreachable!("looked at before") };
        (args, ty, self.fields_in(adt, of))
    }

    /// The types of the fields through which a value of Blood's can get into one of the type.
    pub fn open_field_types(&self, t: &ExposedType) -> Vec<Ty<'tcx>> {
        if self.is_enum(t) {
            return self.held_types(self.in_functions(t).1);
        }
        if !self.has_open_fields(t) && !self.is_union(t) {
            return Vec::new();
        }
        self.with_fields(t).2.into_iter().map(|(_, _, ty)| ty).collect()
    }

    /// What Blood can do with the open fields of the type, or how it makes a variant of an enum.
    pub fn open_fields(&self, t: &ExposedType) -> Vec<OpenField<'tcx>> {
        let is_object = self.objects.contains_key(&self.erased(t.ty(self.tcx)));
        if is_object && self.is_enum(t) {
            let (args, ty) = self.in_functions(t);
            return self.constructors(t, args, ty);
        }
        if is_object && self.is_union(t) {
            let (args, ty) = self.in_functions(t);
            let of_call = Region::new_late_param(self.tcx, t.named(), ty::LateParamRegionKind::Anon(u32::MAX));
            return self.union_fields(t, args, ty, Ty::new_mut_ref(self.tcx, of_call, ty));
        }
        let Some(adt) = self.open_struct(t).filter(|_| is_object && self.has_open_fields(t)) else {
            return Vec::new();
        };
        let (tcx, item) = (self.tcx, t.named());
        let (args, ty, fields) = self.with_fields(t);
        let mut all = Vec::new();
        let mut add = |name: String, parameters, gives, path: String, before: &str, after: String| {
            all.push(OpenField { name, args, parameters, gives, path, around: (before.into(), after) });
        };
        if self.is_made_of_fields(adt) {
            let path = &self.paths[&item];
            let (names, given): (Vec<_>, Vec<_>) = (fields.iter().enumerate())
                .map(|(i, (_, ident, _))| (format!("a{i}"), format!("{ident}: a{i}")))
                .unzip();
            let make = format!("(|{}| {path} {{ {} }})", names.join(", "), given.join(", "));
            let parameters = fields.iter().map(|(name, _, ty)| (name.clone(), *ty)).collect();
            add(NEW.into(), parameters, ty, make, "", String::new());
        }
        // No other lifetime has this number.
        let of_call = Region::new_late_param(tcx, item, ty::LateParamRegionKind::Anon(u32::MAX));
        let own = |mutable| {
            let ty = if mutable { Ty::new_mut_ref(tcx, of_call, ty) } else { Ty::new_imm_ref(tcx, of_call, ty) };
            ("self".to_string(), ty)
        };
        for (name, ident, field) in fields {
            let (lent, gives) = self.lent_field(field, of_call, false);
            let (before, after) = match lent {
                Lent::Copied => ("", ""),
                Lent::Shared => ("", ".clone()"),
                Lent::Borrowed => ("&", ""),
                Lent::Inside => ("", ".as_ref()"),
            };
            add(name.clone(), vec![own(false)], gives, String::new(), before, format!(".{ident}{after}"));
            let set = format!("; this.{ident} = value; }}");
            let parameters = vec![own(true), ("value".into(), field)];
            add(format!("set_{name}"), parameters, tcx.types.unit, String::new(), "{ let (this, value) = ", set);
            let (lent, gives) = self.lent_field(field, of_call, true);
            // Most fields have nothing that could be changed in place, and that needs no reason.
            if self.result(gives).is_ok() {
                let (before, after) = if let Lent::Inside = lent { ("", ".as_mut()") } else { ("&mut ", "") };
                add(format!("{name}_mut"), vec![own(true)], gives, String::new(), before, format!(".{ident}{after}"));
            }
        }
        all
    }

    /// What a function gives that lends the field for `lifetime`.
    fn lent_field(&self, field: Ty<'tcx>, lifetime: Region<'tcx>, mutable: bool) -> (Lent, Ty<'tcx>) {
        let tcx = self.tcx;
        if !mutable && tcx.type_is_copy_modulo_regions(generic::without_bounds(tcx), field) {
            return (Lent::Copied, field);
        }
        if !mutable && self.is_shared(field) && self.data_type(field).is_ok() {
            return (Lent::Shared, field);
        }
        let borrow = |ty| {
            if mutable { Ty::new_mut_ref(tcx, lifetime, ty) } else { Ty::new_imm_ref(tcx, lifetime, ty) }
        };
        match *field.kind() {
            ty::Adt(adt, args) if self.is_option(adt) => {
                let some = borrow(args.type_at(0));
                (Lent::Inside, Ty::new_adt(tcx, adt, tcx.mk_args(&[some.into()])))
            }
            _ => (Lent::Borrowed, borrow(field)),
        }
    }

    /// The name of each open field in Blood and in Rust, and its type. One with a position is called as in other structs.
    pub fn fields_in(&self, adt: AdtDef<'tcx>, args: GenericArgsRef<'tcx>) -> Vec<(String, String, Ty<'tcx>)> {
        let tcx = self.tcx;
        let named = |field: &ty::FieldDef| {
            let is_position = field.name.as_str().starts_with(|c: char| c.is_ascii_digit());
            let name = if is_position { format!("f{}", field.name) } else { field.name.to_string() };
            let ty = generic::normalized(tcx, adt.did(), field.ty(tcx, args));
            (name, field.ident(tcx).to_string(), ty)
        };
        adt.all_fields().filter(|field| self.is_open_field(field)).map(named).collect()
    }

    /// Describes one of them, or says why it cannot cross.
    pub fn open_field(&mut self, t: &ExposedType, field: OpenField<'tcx>) -> Result<Function, String> {
        let OpenField { name, args, parameters, gives, path, around } = field;
        let (tcx, item) = (self.tcx, t.named());
        let signature = tcx.mk_fn_sig(
            parameters.iter().map(|(_, ty)| *ty),
            gives,
            false,
            rustc_hir::Safety::Safe,
            rustc_abi::ExternAbi::Rust,
        );
        let why = |name: &str, Refusal { ty, why }: Refusal<'tcx>| format!("{name} `{ty}`, which {why}");
        let parameters = parameters.into_iter().map(|(name, ty)| {
            let shape = self.parameter(ty).map_err(|e| why(&format!("`{name}` has the type"), e))?;
            Ok((name, shape))
        });
        let parameters: Vec<(String, Shape)> = parameters.collect::<Result<_, String>>()?;
        let result = self.result(gives).map_err(|e| why("it gives a", e))?;
        let elements = self.elements_of((item, args), false, signature, &Default::default(), Default::default())?;
        let known = borrows::Known::in_body(tcx, item, args, signature, gives, Vec::new());
        let borrows::Borrows { result: borrows, keeps } =
            borrows::sources(&known, signature, &[(gives, &result)], &parameters, &|ty| self.alias(ty))?;
        let for_ever = (signature.inputs().iter().zip(&parameters).enumerate())
            .filter(|(_, (ty, (_, shape)))| forever::take::is_one(**ty, shape))
            .map(|(i, _)| i)
            .collect();
        let symbol = self.symbol(&format!("{}__{name}", t.name), format!("{}::{name}", t.name), t.span)?;
        Ok(Function {
            owner: Some(t.name.to_string()),
            name,
            path,
            symbol,
            lent_symbol: None,
            by_place: Default::default(),
            generics: Vec::new(),
            parameters,
            result,
            error: None,
            borrows,
            keeps,
            elements,
            awaited: None,
            around,
            through: "",
            joined: Vec::new(),
            for_ever,
            pinned: Vec::new(),
            polled: None,
            unwrapped: Vec::new(),
            behind: Vec::new(),
            care: Default::default(),
            is_turned: false,
        })
    }
}
