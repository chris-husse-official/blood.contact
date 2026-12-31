//! What a result borrows, and from which parameters.
//!
//! Everything here is read off rustc's types, never off the source text, so lifetimes that are left out or come
//! through an alias count like written ones.

use crate::subset::{Object, Plain, PlainKind, Shape};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_infer::infer::outlives::env::OutlivesEnvironment;
use rustc_middle::ty::{self, Clause, FnSig, Region, Ty, TyCtxt, TypingEnv, Variance};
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
    tcx.for_each_free_region(&bounds, |_| bounded = true);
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
    if let ty::Ref(outer, to, _) = *ty.kind() {
        return Ok([vec![outer], counted(tcx, alias, to)?].concat());
    }
    let Some((spelled, count)) = alias(ty) else { return Ok(lifetimes(tcx, ty)) };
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
/// Refuses what Blood could not hold the caller to. [`check_bounds`] has to come first.
pub fn sources<'tcx>(
    tcx: TyCtxt<'tcx>,
    item: DefId,
    signature: FnSig<'tcx>,
    output: Ty<'tcx>,
    result: &Shape,
    parameters: &[(String, Shape)],
    alias: Alias<'_, 'tcx>,
) -> Result<Vec<Vec<Source>>, String> {
    let inputs = signature.inputs();
    let lent: Vec<Vec<(Region<'tcx>, Source)>> =
        inputs.iter().enumerate().map(|(i, ty)| places(tcx, alias, i, *ty)).collect::<Result<_, _>>()?;
    if let Some(i) = lent.iter().position(|places| places.iter().any(|(r, _)| r.is_static())) {
        return Err(format!("`{}` is borrowed for `'static`, which Blood cannot promise", parameters[i].0));
    }
    check_links(tcx, inputs, &lent, parameters)?;
    check_implied(tcx, item, signature)?;

    let known: Vec<_> = inputs.iter().map(|ty| outlives(tcx, item, &[*ty])).collect();
    let mut all = Vec::new();
    for lifetime in kept(tcx, alias, output, result)? {
        if lifetime.is_static() {
            all.push(Vec::new());
            continue;
        }
        let mut sources = Vec::new();
        for (i, places) in lent.iter().enumerate() {
            // What is borrowed for a longer lifetime may be handed out for a shorter one.
            let reaches = |r: Region<'tcx>| {
                r == lifetime || known[i].free_region_map().sub_free_regions(tcx, lifetime, r)
            };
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
        if sources.is_empty() {
            return Err("its result borrows from none of its parameters".into());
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
        (Shape::Copied(_), ty::Ref(_, to, _)) => counted(tcx, alias, *to),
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
        ty::Ref(outer, to, _) => {
            Ok([vec![(outer, Source { parameter: i, lifetime: None })], own(to)?].concat())
        }
        _ => own(ty),
    }
}

/// Refuses a function that could keep what one parameter borrows inside another one, or inside itself. It needs
/// one lifetime for both. If every type that names it may also stand for a shorter one, there is no place to
/// keep anything in: that takes a `&mut` or a cell around the lifetime, which fix it.
fn check_links<'tcx>(
    tcx: TyCtxt<'tcx>,
    inputs: &[Ty<'tcx>],
    lent: &[Vec<(Region<'tcx>, Source)>],
    parameters: &[(String, Shape)],
) -> Result<(), String> {
    let all: Vec<_> = lent.iter().flatten().collect();
    for (n, (lifetime, source)) in all.iter().enumerate() {
        let Some((_, first)) = all[..n].iter().find(|(other, _)| other == lifetime) else { continue };
        let shrinks = |s: &Source| is_covariant(tcx, inputs[s.parameter], *lifetime);
        if shrinks(first) && shrinks(source) {
            continue;
        }
        let name = |s: &Source| &parameters[s.parameter].0;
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

/// What the types alone say about which lifetime outlives which.
fn outlives<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, types: &[Ty<'tcx>]) -> OutlivesEnvironment<'tcx> {
    let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(TypingEnv::non_body_analysis(tcx, item));
    OutlivesEnvironment::new(&infcx, CRATE_DEF_ID, env, types.iter().copied())
}

/// Refuses a signature whose types make one lifetime outlive another: `&'a &'b str` is only a type if `'b`
/// outlives `'a`, so the function may rely on it. It could then keep what is lent for `'b` in a place for `'a`.
/// The type of one parameter may say so: then the caller has such a value, and Blood knows both of its owners.
fn check_implied<'tcx>(tcx: TyCtxt<'tcx>, item: DefId, signature: FnSig<'tcx>) -> Result<(), String> {
    let known = outlives(tcx, item, signature.inputs_and_output);
    let by_parameter: Vec<_> = signature.inputs().iter().map(|ty| outlives(tcx, item, &[*ty])).collect();
    let mut all = vec![tcx.lifetimes.re_static];
    all.extend(signature.inputs_and_output.iter().flat_map(|ty| lifetimes(tcx, ty)));
    // For the message: `'_` says little.
    all.sort_by_key(|r| !r.is_named(tcx));
    for long in all.iter().filter(|r| !r.is_static()) {
        for short in all.iter().filter(|r| *r != long) {
            let says = |known: &OutlivesEnvironment<'tcx>| {
                known.free_region_map().sub_free_regions(tcx, *short, *long)
            };
            if says(&known) && !by_parameter.iter().any(says) {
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
    // What a value borrows itself, Blood keeps for it, whichever way the value is passed.
    if source.lifetime.is_some() {
        return Ok(());
    }
    let why = match shape.optional().unwrap_or(shape) {
        // Blood sees the `&mut` end with the call, so it would allow a `&self` call while the result
        // is alive. With a `RefCell` inside, that call can free what the result points to.
        Shape::Ref { mutable: true, .. } => {
            "which is `&mut`. Make it a `&self` method, or change the object in one method or free \
             function and borrow in another"
        }
        // The elements of a `&mut` slice are plain data, which only `&mut` can change. So it may lend, but
        // not to a value that Blood would let others use at the same time.
        Shape::Slice { mutable: true, .. } if result.opaque().is_some() => {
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
            Shape::Plain(_) => "which crosses as a copy",
            _ => return Ok(()),
        },
        _ => return Ok(()),
    };
    Err(format!("its result borrows from `{name}`, {why}"))
}
