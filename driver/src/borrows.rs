//! The lifetimes in a signature: what a result borrows, and from which parameters, and what a body could keep.
//!
//! This is what makes it safe to lend to Rust: the caller in Blood is only held to what [`sources`] returns, so
//! every other relation between two lifetimes that the body may rely on is refused here.
//!
//! Everything here is read off rustc's types, never off the source text, so lifetimes that are left out or come
//! through an alias count like written ones.

use crate::generic;
use crate::subset::{Object, Passed, Plain, PlainKind, Shape};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_infer::infer::outlives::env::OutlivesEnvironment;
use rustc_middle::ty::{self, Clause, FnSig, GenericArgsRef, Region, Ty, TyCtxt, TypingEnv, Variance};
use rustc_span::sym;
use rustc_trait_selection::regions::OutlivesEnvironmentBuildExt;

/// Where a lifetime of a result comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Source {
    pub parameter: usize,
    /// The lifetime of the parameter's opaque type, counted from 0: the result borrows what the parameter borrows
    /// itself. `None`: it borrows from the parameter, that is what a `&` of it, a `&str` or a slice points to.
    pub lifetime: Option<usize>,
}

/// Every lifetime in the type, as often as it stands there. Those that are not written are there, too.
pub fn lifetimes<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Vec<Region<'tcx>> {
    let mut found = Vec::new();
    tcx.for_each_free_region(&ty, |r| found.push(r));
    found
}

/// `'a: 'b`, `'a: 'static` and trait bounds can turn one lifetime into another, so that the signature alone no
/// longer says what is borrowed.
pub fn check_bounds<'tcx>(tcx: TyCtxt<'tcx>, bounds: Vec<Clause<'tcx>>) -> Result<(), String> {
    let mut bounded = false;
    for bound in bounds {
        // `u64: 'a` holds for every lifetime, and so does it for a value of Blood.
        if let ty::ClauseKind::TypeOutlives(of) = bound.kind().skip_binder()
            && lifetimes(tcx, of.0).is_empty()
        {
            continue;
        }
        tcx.for_each_free_region(&bound, |_| bounded = true);
    }
    if bounded { Err("it has a bound on a lifetime".into()) } else { Ok(()) }
}

/// The type as its `pub type` spells it, if it is exposed under one, and how many lifetimes that has.
pub type Alias<'a, 'tcx> = &'a dyn Fn(Ty<'tcx>) -> Option<(Ty<'tcx>, usize)>;

/// The lifetimes of the type that Blood keeps a lender for. A type under a `pub type` has those of the `pub type`:
/// where that says `'a` twice, a method may rely on it, so the two may not differ, nor may `'static` be shorter.
fn counted<'tcx>(
    tcx: TyCtxt<'tcx>,
    alias: Alias<'_, 'tcx>,
    ty: Ty<'tcx>,
) -> Result<Vec<Region<'tcx>>, String> {
    let Some((spelled, count)) = alias(ty) else {
        return match *ty.kind() {
            ty::Ref(outer, to, _) => Ok([vec![outer], counted(tcx, alias, to)?].concat()),
            _ => Ok(lifetimes(tcx, ty)),
        };
    };
    let mut found = vec![None; count];
    for (name, stands_for) in lifetimes(tcx, spelled).into_iter().zip(lifetimes(tcx, ty)) {
        let known = match name.kind() {
            ty::ReEarlyParam(parameter) => *found[parameter.index as usize].get_or_insert(stands_for),
            _ => name,
        };
        if known != stands_for {
            return Err(format!("`{ty}` is not `{spelled}`, as Blood knows it, for any lifetimes"));
        }
    }
    Ok(found.into_iter().flatten().collect())
}

/// The sources of each lifetime in the result `output`, in the order in which they stand in it. One without a
/// source is `'static`. An error never borrows: it is a copy.
///
/// Refuses what Blood could not hold the caller to, if the body relies on no more than what is `known`.
/// [`check_bounds`] has to come first.
pub fn sources<'tcx>(
    known: &Known<'tcx>,
    signature: FnSig<'tcx>,
    output: Ty<'tcx>,
    result: &Shape,
    parameters: &[(String, Shape)],
    alias: Alias<'_, 'tcx>,
) -> Result<Vec<Vec<Source>>, String> {
    let (tcx, inputs) = (known.tcx, signature.inputs());
    let lent: Vec<Vec<(Region<'tcx>, Source)>> =
        inputs.iter().enumerate().map(|(i, ty)| places(tcx, alias, i, *ty)).collect::<Result<_, _>>()?;
    // The value of a stream is made for the call, and a `Cow` in it owns its text. A `&str` in it does not.
    let is_owned = |s: &Source| {
        let shape = &parameters[s.parameter].1;
        s.lifetime.is_some() && matches!(shape, Shape::Nested(nested) if nested.passed != Passed::AsTexts)
    };
    let for_static =
        |places: &Vec<(Region<'tcx>, Source)>| places.iter().any(|(r, s)| r.is_static() && !is_owned(s));
    if let Some(i) = lent.iter().position(for_static) {
        return Err(format!("`{}` is borrowed for `'static`, which Blood cannot promise", parameters[i].0));
    }
    check_links(known, inputs, &lent, parameters)?;
    check_implied(known, inputs)?;

    let mut all = Vec::new();
    for lifetime in kept(tcx, alias, output, result)? {
        if lifetime.is_static() {
            all.push(Vec::new());
            continue;
        }
        let mut sources = Vec::new();
        for (i, places) in lent.iter().enumerate() {
            // What is borrowed for a longer lifetime may be handed out for a shorter one, and it does not matter
            // which type says that it is longer.
            let reaches = |r: Region<'tcx>| known.outlives(r, lifetime);
            let mut here: Vec<_> = places.iter().filter(|(r, _)| reaches(*r)).map(|(_, s)| *s).collect();
            // The parameter keeps what it borrows itself, for as long as it is lent.
            if here.iter().any(|s| s.lifetime.is_none()) {
                here.retain(|s| s.lifetime.is_none());
            }
            for source in &here {
                check_source(*source, &parameters[i], result, places.len())?;
            }
            sources.extend(here);
        }
        // No argument has the lifetime, so the caller may choose `'static`, as for `Iter::default()`. A closure could
        // have it in a type that is not looked at here.
        let takes_closure = parameters.iter().any(|(_, shape)| matches!(shape, Shape::Closure(_)));
        if sources.is_empty() && takes_closure {
            return Err("its result borrows from none of its parameters. One that keeps a closure of Blood's borrows \
                        nothing: write `'static` for its lifetime there"
                .into());
        }
        all.push(sources);
    }
    Ok(all)
}

/// The lifetimes in the result that matter to Blood. The one of a `&` does not if a copy crosses.
fn kept<'tcx>(
    tcx: TyCtxt<'tcx>,
    alias: Alias<'_, 'tcx>,
    output: Ty<'tcx>,
    result: &Shape,
) -> Result<Vec<Region<'tcx>>, String> {
    match (result, output.kind()) {
        (Shape::Plain(Plain { kind: PlainKind::Option, variants }), ty::Adt(_, args)) => {
            kept(tcx, alias, args.type_at(0), &variants[1].fields[0].shape)
        }
        (Shape::Copied(copied), ty::Ref(_, to, _)) => kept(tcx, alias, *to, copied),
        // What it points to may borrow for longer, but Blood does not get to that.
        (Shape::Str | Shape::Slice { .. }, ty::Ref(lifetime, ..)) => Ok(vec![*lifetime]),
        (Shape::Plain(Plain { kind: PlainKind::Tuple, variants }), ty::Tuple(parts)) => {
            let parts = parts.iter().zip(&variants[0].fields);
            Ok(parts
                .map(|(part, field)| kept(tcx, alias, part, &field.shape))
                .collect::<Result<Vec<_>, _>>()?
                .concat())
        }
        (Shape::Plain(Plain { kind: PlainKind::Several, variants }), ty::Array(of, _)) => {
            let all = variants[0].fields.iter().map(|part| kept(tcx, alias, *of, &part.shape));
            Ok(all.collect::<Result<Vec<_>, _>>()?.concat())
        }
        (Shape::Plain(Plain { kind: PlainKind::Parts(_), variants }), ty::Adt(adt, args)) => {
            let fields = adt.variants().iter().flat_map(|v| &v.fields).zip(variants.iter().flat_map(|v| &v.fields));
            let all = fields.map(|(field, part)| {
                kept(tcx, alias, generic::normalized(tcx, adt.did(), field.ty(tcx, args)), &part.shape)
            });
            Ok(all.collect::<Result<Vec<_>, _>>()?.concat())
        }
        // Copies, whatever a `Cow` among them borrows.
        (Shape::Nested(_) | Shape::Cow(_) | Shape::Rows(_) | Shape::Plain(Plain { kind: PlainKind::Array, .. }), _) => {
            Ok(vec![])
        }
        _ => counted(tcx, alias, output),
    }
}

/// The lifetimes in the type of the `i`-th parameter, and what each stands for. An `Option` adds nothing to them.
fn places<'tcx>(
    tcx: TyCtxt<'tcx>,
    alias: Alias<'_, 'tcx>,
    i: usize,
    ty: Ty<'tcx>,
) -> Result<Vec<(Region<'tcx>, Source)>, String> {
    let own = |ty| {
        let numbered = counted(tcx, alias, ty)?.into_iter().enumerate();
        Ok(numbered.map(|(n, r)| (r, Source { parameter: i, lifetime: Some(n) })).collect::<Vec<_>>())
    };
    let ty = match *ty.kind() {
        ty::Adt(adt, args) if tcx.is_diagnostic_item(sym::Option, adt.did()) => args.type_at(0),
        _ => ty,
    };
    match *ty.kind() {
        // A borrow with a name of its own is an object that borrows.
        _ if alias(ty).is_some() => own(ty),
        ty::Ref(outer, to, _) => {
            Ok([vec![(outer, Source { parameter: i, lifetime: None })], own(to)?].concat())
        }
        _ => own(ty),
    }
}

/// Refuses a function that could keep what one parameter borrows inside another one, or inside itself. It needs one
/// lifetime for both, or one for the place that the other outlives. If every type that names the lifetime of a place
/// may also stand for a shorter one, there is no place to keep anything in: that takes a `&mut` or a cell around the
/// lifetime, which fix it.
fn check_links<'tcx>(
    known: &Known<'tcx>,
    inputs: &[Ty<'tcx>],
    lent: &[Vec<(Region<'tcx>, Source)>],
    parameters: &[(String, Shape)],
) -> Result<(), String> {
    let all: Vec<_> = lent.iter().flatten().collect();
    let name = |s: &Source| &parameters[s.parameter].0;
    let shrinks =
        |(lifetime, s): &(Region<'tcx>, Source)| is_covariant(known.tcx, inputs[s.parameter], *lifetime);
    for (n, place) in all.iter().enumerate() {
        for other in &all[..n] {
            let ((lifetime, source), (first_lifetime, first)) = (place, other);
            if lifetime == first_lifetime {
                if shrinks(place) && shrinks(other) {
                    continue;
                }
                return Err(if first.parameter == source.parameter {
                    format!(
                        "the lifetime `{lifetime}` stands twice in the type of `{}`: leave out the one of the `&`",
                        name(source)
                    )
                } else {
                    format!(
                        "the lifetime `{lifetime}` links `{}` and `{}`: give each a lifetime of its own",
                        name(first),
                        name(source)
                    )
                });
            }
            // What a type says of its own lifetimes is known wherever the value goes, so [`sources`] counts it.
            if first.parameter == source.parameter {
                continue;
            }
            for ((long, from), kept) in [(place, other), (other, place)] {
                if known.outlives(*long, kept.0) && !shrinks(kept) {
                    return Err(format!(
                        "its types are only valid if `{long}` outlives `{}`, so it could keep what `{}` borrows \
                         inside `{}`: give each a lifetime of its own",
                        kept.0,
                        name(from),
                        name(&kept.1)
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Whether a `ty` is also one with a shorter `lifetime`.
fn is_covariant<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, lifetime: Region<'tcx>) -> bool {
    let holds = |ty| lifetimes(tcx, ty).contains(&lifetime);
    match *ty.kind() {
        _ if !holds(ty) => true,
        ty::Ref(_, to, mutability) => {
            if mutability.is_mut() {
                !holds(to)
            } else {
                is_covariant(tcx, to, lifetime)
            }
        }
        ty::Slice(of) | ty::Array(of, _) => is_covariant(tcx, of, lifetime),
        ty::Tuple(parts) => parts.iter().all(|part| is_covariant(tcx, part, lifetime)),
        ty::Adt(adt, args) => args.iter().zip(tcx.variances_of(adt.did())).all(|(arg, variance)| {
            let fits = matches!(variance, Variance::Covariant | Variance::Bivariant);
            match (arg.as_region(), arg.as_type()) {
                (Some(r), _) => r != lifetime || fits,
                (_, Some(ty)) => !holds(ty) || fits && is_covariant(tcx, ty, lifetime),
                _ => true,
            }
        }),
        _ => false,
    }
}

/// What types say about which lifetime outlives which, just by being types: `&'a &'b str` is only one if `'b`
/// outlives `'a`.
pub struct Known<'tcx> {
    tcx: TyCtxt<'tcx>,
    item: DefId,
    env: OutlivesEnvironment<'tcx>,
    /// All that stand in the types.
    lifetimes: Vec<Region<'tcx>>,
}

impl<'tcx> Known<'tcx> {
    /// What the body of `item` may rely on: that the types in its signature are valid, with what a future `gives`,
    /// and those that its `impl` is for. rustc's `assumed_wf_types` says the same, but only for the crate that is
    /// compiled.
    pub fn in_body(
        tcx: TyCtxt<'tcx>,
        item: DefId,
        args: GenericArgsRef<'tcx>,
        signature: FnSig<'tcx>,
        gives: Ty<'tcx>,
    ) -> Self {
        let mut types = signature.inputs_and_output.to_vec();
        types.push(gives);
        if let Some(of) = tcx.impl_of_assoc(item) {
            types.push(tcx.type_of(of).instantiate(tcx, args));
            if let Some(of_trait) = tcx.impl_opt_trait_ref(of) {
                types.extend(of_trait.instantiate(tcx, args).args.types());
            }
        }
        Known::by(tcx, item, types)
    }

    /// What these types say.
    fn by(tcx: TyCtxt<'tcx>, item: DefId, types: Vec<Ty<'tcx>>) -> Self {
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(TypingEnv::non_body_analysis(tcx, item));
        let lifetimes = types.iter().flat_map(|ty| lifetimes(tcx, *ty)).collect();
        let env = OutlivesEnvironment::new(&infcx, CRATE_DEF_ID, env, types);
        Known { tcx, item, env, lifetimes }
    }

    /// Whether `long` is `short` or outlives it.
    fn outlives(&self, long: Region<'tcx>, short: Region<'tcx>) -> bool {
        long == short || self.env.free_region_map().sub_free_regions(self.tcx, short, long)
    }
}

/// Refuses a function whose body may rely on one lifetime outliving another: it could then keep what is lent for the
/// longer one in a place for the shorter one. The type of one parameter may say so, except about `'static`: then the
/// caller has such a value, and Blood knows both of its owners. [`check_links`] looks at the other parameters.
fn check_implied<'tcx>(known: &Known<'tcx>, inputs: &[Ty<'tcx>]) -> Result<(), String> {
    let (tcx, item) = (known.tcx, known.item);
    let by_parameter: Vec<_> = inputs.iter().map(|ty| Known::by(tcx, item, vec![*ty])).collect();
    let mut all = vec![tcx.lifetimes.re_static];
    all.extend(known.lifetimes.iter());
    // For the message: `'_` says little.
    all.sort_by_key(|r| !r.is_named(tcx));
    for long in all.iter().filter(|r| !r.is_static()) {
        for short in all.iter().filter(|r| *r != long) {
            let is_known =
                !short.is_static() && by_parameter.iter().any(|known| known.outlives(*long, *short));
            if known.outlives(*long, *short) && !is_known {
                return Err(format!(
                    "its types are only valid if `{long}` outlives `{short}`, which Blood cannot promise"
                ));
            }
        }
    }
    Ok(())
}

/// Refuses a parameter that cannot lend what the result borrows. `lifetimes` counts those in its type.
fn check_source(
    source: Source,
    (name, shape): &(String, Shape),
    result: &Shape,
    lifetimes: usize,
) -> Result<(), String> {
    // A `Cow` in it is one that owns its text.
    if let Shape::Nested(_) = shape {
        return Err(format!("its result borrows from `{name}`, which crosses as a copy"));
    }
    // What a value borrows itself, Blood keeps for it, whichever way the value is passed.
    if source.lifetime.is_some() {
        return Ok(());
    }
    // An object that is lent as `&mut` lends on: Blood lets nobody read it, either, while the result lives.
    let why = match shape.optional().unwrap_or(shape) {
        Shape::Slice { element, .. } if element.holds_element() => {
            "whose values Rust only has during the call: return which one it is, or take a `Vec`"
        }
        // Blood lets others read the elements of a list that lends, so nothing may still change them. A slice
        // or a text as the result cannot, but an object could, and so could a `&mut` slice.
        Shape::Slice { mutable: true, .. } if result.opaque().is_some() || result.has_places() => {
            "which is a `&mut` slice. Take a `&` slice"
        }
        Shape::Ref { to, .. } => match &**to {
            Shape::Object(Object { name: of, drop_symbol: None, .. }) => {
                let or_its_own = if lifetimes > 1 {
                    format!(", or return what it borrows itself, with the lifetime `'a` of `{of}<'a>`")
                } else {
                    String::new()
                };
                return Err(format!(
                    "its result borrows from `{name}`, which is `Copy`: Blood may lend a temporary copy. \
                     Return the part by value{or_its_own}"
                ));
            }
            Shape::Plain(_) | Shape::String | Shape::Vec(_) => "which crosses as a copy",
            Shape::Values { .. } => {
                "whose values Rust only has during the call: return which one it is, or a value itself"
            }
            // The copy has the same buffers, but Rust would give the address of the copy itself.
            Shape::Element { .. } => {
                return Err(format!(
                    "its result borrows from `{name}`, a value of Blood that Rust only has during the call: return \
                     which one it is, or take the value without the `&` and give it back"
                ));
            }
            _ => return Ok(()),
        },
        _ => return Ok(()),
    };
    Err(format!("its result borrows from `{name}`, {why}"))
}
