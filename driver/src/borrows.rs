//! The lifetimes in a signature: what a result borrows, and from which parameters, and what a body could keep.
//!
//! This is what makes it safe to lend to Rust: the caller in Blood is only held to what [`sources`] returns, so
//! every other relation between two lifetimes that the body may rely on is refused here.
//!
//! Everything here is read off rustc's types, never off the source text, so lifetimes that are left out or come
//! through an alias count like written ones.

use crate::generic;
use crate::kinds::{element, forever};
use crate::reasons;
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

/// A lifetime of the object behind the `&mut` parameter number `parameter`, or behind a `&` of one with a cell. After the
/// call the object may also hold what the sources in `from` borrow, so Blood keeps these for it from then on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Keep {
    pub parameter: usize,
    /// Counted as in [`Source::lifetime`].
    pub lifetime: usize,
    pub from: Vec<Source>,
}

/// What the checker in Blood is told about the borrows in a call.
pub struct Borrows {
    /// The sources of each lifetime in the result: see [`sources`].
    pub result: Vec<Vec<Source>>,
    pub keeps: Vec<Keep>,
}

/// Every lifetime in the type, as often as it stands there. Those that are not written are there, too.
pub fn lifetimes<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Vec<Region<'tcx>> {
    let mut found = Vec::new();
    tcx.for_each_free_region(&ty, |r| found.push(r));
    found
}

/// The first lifetime outlives the second.
pub type Outlives<'tcx> = (Region<'tcx>, Region<'tcx>);

/// What `bounds` say about which lifetime outlives which. Refused if one says anything else about a lifetime, as
/// `T: Trait<'a>` does: an `impl` could turn it into another one, and the signature would not show that.
pub fn said_by_bounds<'tcx>(
    tcx: TyCtxt<'tcx>,
    bounds: Vec<Clause<'tcx>>,
) -> Result<Vec<Outlives<'tcx>>, String> {
    let mut said = Vec::new();
    for bound in bounds {
        match bound.kind().skip_binder() {
            ty::ClauseKind::RegionOutlives(of) => said.push((of.0, of.1)),
            // None is in `u64`, for which this holds always, and none in a value of Blood.
            ty::ClauseKind::TypeOutlives(of) => {
                said.extend(lifetimes(tcx, of.0).into_iter().map(|r| (r, of.1)))
            }
            _ => {
                let mut bounded = false;
                tcx.for_each_free_region(&bound, |_| bounded = true);
                // What holds for every lifetime, as `&'a str: Ord` does, says nothing about this one.
                if bounded && !generic::holds(tcx, generic::without_bounds(tcx), bound) {
                    return Err("it has a bound on a lifetime that is not only `'a: 'b`".into());
                }
            }
        }
    }
    Ok(said)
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

/// The sources of each lifetime in the result, and then in the error if there is one, in the order in which they stand there.
/// One without a source is `'static`. And what the call may put into an argument. `outputs` are the types of the two, each
/// with what Blood gets for it.
///
/// Refuses what Blood could not hold the caller to, if the body relies on no more than what is `known`.
pub fn sources<'tcx>(
    known: &Known<'tcx>,
    signature: FnSig<'tcx>,
    outputs: &[(Ty<'tcx>, &Shape)],
    parameters: &[(String, Shape)],
    alias: Alias<'_, 'tcx>,
) -> Result<Borrows, String> {
    let (tcx, inputs) = (known.tcx, signature.inputs());
    let lent: Vec<Vec<(Region<'tcx>, Source)>> =
        inputs.iter().enumerate().map(|(i, ty)| {
            // Rust gets a copy that is there for ever, and nothing of Blood's.
            if forever::take::is_one(*ty, &parameters[i].1) { Ok(Vec::new()) } else { places(tcx, alias, i, *ty) }
        }).collect::<Result<_, _>>()?;
    // The value of a stream is made for the call, and a `Cow` in it owns its text. A `&str` in it does not, nor a `&Path`.
    let is_owned = |s: &Source| {
        let shape = &parameters[s.parameter].1;
        let owns = |passed| matches!(passed, Passed::ByValue | Passed::ByRef | Passed::AsSlice);
        s.lifetime.is_some() && matches!(shape, Shape::Nested(nested) if owns(nested.passed))
    };
    let for_static = |places: &Vec<(Region<'tcx>, Source)>| {
        places.iter().any(|(r, s)| known.outlives(*r, tcx.lifetimes.re_static) && !is_owned(s))
    };
    // What bounds and types make `'static` is refused by its name, and first.
    check_implied(known)?;
    if let Some(i) = lent.iter().position(for_static) {
        return Err(format!("`{}` is borrowed for `'static`, which Blood cannot promise", parameters[i].0));
    }
    let keeps = check_links(known, inputs, &lent, parameters, is_owned)?;

    let mut all = Vec::new();
    let mut all_kept = Vec::new();
    for (output, shape) in outputs {
        all_kept.extend(kept(tcx, alias, *output, shape)?.into_iter().map(|(lifetime, part)| (lifetime, part, *shape)));
    }
    for (lifetime, part, result) in all_kept {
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
                // Blood gets its own value back then, and not the copy of it that Rust has seen.
                if source.lifetime.is_none() && part.is_some_and(|part| element::back::can_be(part, &parameters[i].1)) {
                    continue;
                }
                check_source(*source, &parameters[i], !is_read(result), places.len())?;
            }
            sources.extend(here);
        }
        // No argument has the lifetime, so the caller may choose `'static`, as for `Iter::default()`. A closure could
        // have it in a type that is not looked at here.
        let takes_closure = parameters.iter().any(|(_, shape)| matches!(shape, Shape::Closure(_)));
        if sources.is_empty() && takes_closure && !known.only_of_closures.contains(&lifetime) {
            return Err(reasons::borrows_from_nothing().into());
        }
        all.push(sources);
    }
    Ok(Borrows { result: all, keeps })
}

/// Whether such a result only lets Blood read what it borrows, as a slice or a text does.
fn is_read(result: &Shape) -> bool {
    result.opaque().is_none() && !result.has_places() && result.all_lent_mut().is_empty()
}

/// A lifetime in a result that matters to Blood, and what is borrowed for it, if that is one thing with this lifetime alone.
type Kept<'a, 'tcx> = (Region<'tcx>, Option<&'a Shape>);

/// The lifetimes in the result that matter to Blood. The one of a `&` does not if a copy crosses.
fn kept<'a, 'tcx>(
    tcx: TyCtxt<'tcx>,
    alias: Alias<'_, 'tcx>,
    output: Ty<'tcx>,
    result: &'a Shape,
) -> Result<Vec<Kept<'a, 'tcx>>, String> {
    match (result, output.kind()) {
        (Shape::Plain(Plain { kind: PlainKind::Option, variants, .. }), ty::Adt(_, args)) => {
            kept(tcx, alias, args.type_at(0), &variants[1].fields[0].shape)
        }
        (Shape::Copied(copied), ty::Ref(_, to, _)) => kept(tcx, alias, *to, copied),
        // What it points to may borrow for longer, but Blood does not get to that.
        (Shape::Str | Shape::Slice { .. }, ty::Ref(lifetime, ..)) => Ok(vec![(*lifetime, Some(result))]),
        (Shape::Plain(Plain { kind: PlainKind::Tuple, variants, .. }), ty::Tuple(parts)) => {
            let parts = parts.iter().zip(&variants[0].fields);
            Ok(parts
                .map(|(part, field)| kept(tcx, alias, part, &field.shape))
                .collect::<Result<Vec<_>, _>>()?
                .concat())
        }
        (Shape::Plain(Plain { kind: PlainKind::Several, variants, .. }), ty::Array(of, _)) => {
            let all = variants[0].fields.iter().map(|part| kept(tcx, alias, *of, &part.shape));
            Ok(all.collect::<Result<Vec<_>, _>>()?.concat())
        }
        (Shape::Plain(Plain { kind: PlainKind::Parts(_), variants, .. }), ty::Adt(adt, args)) => {
            let fields =
                adt.variants().iter().flat_map(|v| &v.fields).zip(variants.iter().flat_map(|v| &v.fields));
            let all = fields.map(|(field, part)| {
                kept(tcx, alias, generic::normalized(tcx, adt.did(), field.ty(tcx, args)), &part.shape)
            });
            Ok(all.collect::<Result<Vec<_>, _>>()?.concat())
        }
        // Copies, whatever a `Cow` among them borrows, or an error that is its text.
        (
            Shape::Nested(_)
            | Shape::Message { .. }
            | Shape::Cow(_)
            | Shape::Rows(_)
            | Shape::Plain(Plain { kind: PlainKind::Array, .. }),
            _,
        ) => Ok(vec![]),
        _ => {
            let all = counted(tcx, alias, output)?;
            let part = Some(result).filter(|_| all.len() == 1);
            Ok(all.into_iter().map(|lifetime| (lifetime, part)).collect())
        }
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

/// What the function could put into one parameter of what another one borrows, or of what the parameter borrows for another
/// lifetime. It needs one lifetime for both, or one for the place that the other outlives. If every type that names the
/// lifetime of a place may also stand for a shorter one, there is no place to keep anything in: that takes a `&mut` or a
/// cell around the lifetime, which fix it.
///
/// Where such a place is in an object that Blood lends for the call, and that has the place for itself alone, Blood keeps
/// the new owner for the object: a [`Keep`]. Refused wherever else one is, as somebody could look into it whom Blood has not
/// told.
fn check_links<'tcx>(
    known: &Known<'tcx>,
    inputs: &[Ty<'tcx>],
    lent: &[Vec<(Region<'tcx>, Source)>],
    parameters: &[(String, Shape)],
    is_owned: impl Fn(&Source) -> bool,
) -> Result<Vec<Keep>, String> {
    let tcx = known.tcx;
    // What the wrapper makes for the call has borrowed nothing, whatever its type says.
    let all: Vec<_> = lent.iter().flatten().filter(|(_, s)| !is_owned(s)).collect();
    let name = |s: &Source| &parameters[s.parameter].0;
    let by_itself: Vec<_> = inputs.iter().map(|ty| Known::of_type(tcx, known.item, *ty)).collect();
    let mut keeps: Vec<Keep> = Vec::new();
    for (n, place) in all.iter().enumerate() {
        for (m, other) in all.iter().enumerate().filter(|(m, _)| *m != n) {
            let ((kept, at), (long, from)) = (*place, *other);
            if !known.outlives(*long, *kept) || is_covariant(tcx, inputs[at.parameter], *kept) {
                continue;
            }
            let is_same = at.parameter == from.parameter;
            // What a type says of its own lifetimes is known wherever the value goes, so [`sources`] counts it.
            if is_same && long != kept && by_itself[at.parameter].outlives(*long, *kept) {
                continue;
            }
            // What a parameter is lent for cannot be in the parameter itself: nobody could ever use the object again.
            let is_around = is_same && (at.lifetime.is_none() || from.lifetime.is_none());
            match place_of(tcx, inputs[at.parameter], &parameters[at.parameter].1, *kept)
                .filter(|_| !is_around)
            {
                Some(Place::Gone) => continue,
                Some(Place::Lent) => {
                    check_source(*from, &parameters[from.parameter], true, lent[from.parameter].len())
                        .map_err(|why| {
                            why.replace(
                                "its result borrows",
                                &format!("`{}` can keep a borrow for `{long}`", name(at)),
                            )
                        })?;
                    let lifetime = at.lifetime.expect("not the one of the `&`");
                    let (parameter, from) = (at.parameter, *from);
                    match keeps.iter_mut().find(|k| (k.parameter, k.lifetime) == (parameter, lifetime)) {
                        Some(keep) => keep.from.push(from),
                        None => keeps.push(Keep { parameter, lifetime, from: vec![from] }),
                    }
                    continue;
                }
                None => {}
            }
            let (first, second) = if m < n { (from, at) } else { (at, from) };
            return Err(if long != kept {
                format!(
                    "its types are only valid if `{long}` outlives `{kept}`, so it could keep what `{}` borrows inside \
                     `{}`: give each a lifetime of its own",
                    name(from),
                    name(at)
                )
            } else if is_same {
                format!(
                    "the lifetime `{long}` stands twice in the type of `{}`: leave out the one of the `&`",
                    name(at)
                )
            } else {
                format!(
                    "the lifetime `{long}` links `{}` and `{}`: give each a lifetime of its own",
                    name(first),
                    name(second)
                )
            });
        }
    }
    Ok(keeps)
}

/// Where a parameter has the place that a function can put a borrow into.
enum Place {
    /// In an object of Blood's that is there after the call.
    Lent,
    /// In an object that the function has taken over.
    Gone,
}

/// The place for a borrow of the `lifetime` in a parameter of the type `ty`, if it is in an object and nobody can look into
/// it but through that object.
///
/// - Behind a `&mut`, a type that may also stand for one with a shorter lifetime has no place that another value shares:
///   in Rust, too, its owner may take it for one with a shorter lifetime, and then put something in that lives no longer.
/// - Any other type has to have the place in itself: see [`has_alone`].
fn place_of<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, shape: &Shape, lifetime: Region<'tcx>) -> Option<Place> {
    let is_alone = |ty| has_alone(tcx, ty, lifetime, &mut Vec::new());
    match (shape, ty.kind()) {
        (Shape::Object(_), _) => is_alone(ty).then_some(Place::Gone),
        (Shape::Ref { to, .. }, ty::Ref(_, of, mutability)) if matches!(**to, Shape::Object(_)) => {
            let is_alone = mutability.is_mut() && is_covariant(tcx, *of, lifetime) || is_alone(*of);
            is_alone.then_some(Place::Lent)
        }
        _ => None,
    }
}

/// Whether every place for a borrow of the `lifetime` is inside of the value itself, and in no memory that another value
/// leads to as well: in cells that it owns, or in lists of these. It goes through the private fields, too, and says no to
/// every pointer and to `PhantomData`, which can stand for one.
fn has_alone<'tcx>(
    tcx: TyCtxt<'tcx>,
    ty: Ty<'tcx>,
    lifetime: Region<'tcx>,
    seen: &mut Vec<Ty<'tcx>>,
) -> bool {
    if !lifetimes(tcx, ty).contains(&lifetime) || seen.contains(&ty) {
        return true;
    }
    match *ty.kind() {
        // Nobody writes through a `&`, and what a `&mut` leads to stays somewhere else.
        ty::Ref(_, to, mutability) => {
            !lifetimes(tcx, to).contains(&lifetime)
                || !mutability.is_mut() && is_covariant(tcx, to, lifetime)
                || is_only_bound(tcx, to, lifetime)
        }
        ty::Slice(of) | ty::Array(of, _) => has_alone(tcx, of, lifetime, seen),
        ty::Tuple(parts) => parts.iter().all(|part| has_alone(tcx, part, lifetime, seen)),
        ty::Adt(adt, args) => {
            let is_std = ["core", "alloc", "std"].contains(&tcx.crate_name(adt.did().krate).as_str());
            if is_std {
                let owns = OWNERS.iter().any(|of| tcx.is_diagnostic_item(*of, adt.did())) || adt.is_box();
                return owns && args.types().all(|of| has_alone(tcx, of, lifetime, seen));
            }
            seen.push(ty);
            adt.all_fields().all(|field| {
                let of = generic::normalized(tcx, adt.did(), field.ty(tcx, args));
                has_alone(tcx, of, lifetime, seen)
            })
        }
        _ => false,
    }
}

/// Whether `ty` is a `dyn Trait + 'a` that has the `lifetime` nowhere but there. Then it has no place for a borrow, also behind a
/// `&mut`: no value without a known size can be put there, and no method of the trait can name the lifetime. Rust relies on the
/// same, as it takes a `&mut (dyn Trait + 'long)` for a `&mut (dyn Trait + 'short)`.
fn is_only_bound<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, lifetime: Region<'tcx>) -> bool {
    matches!(*ty.kind(), ty::Dynamic(..)) && is_covariant(tcx, ty, lifetime)
}

/// The types of the standard library that hold what their parameters say, and share it with nobody.
const OWNERS: [rustc_span::Symbol; 9] = [
    sym::Cell,
    sym::RefCell,
    sym::Mutex,
    sym::RwLock,
    sym::Option,
    sym::Vec,
    sym::VecDeque,
    sym::HashMap,
    sym::BTreeMap,
];

/// Whether a `ty` is also one with a shorter `lifetime`.
pub fn is_covariant<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, lifetime: Region<'tcx>) -> bool {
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
        ty::Dynamic(bounds, _) => {
            let mut named = false;
            tcx.for_each_free_region(&bounds, |r| named |= r == lifetime);
            !named
        }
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
    /// All that stand in the types and the bounds.
    lifetimes: Vec<Region<'tcx>>,
    /// What bounds say.
    said: Vec<Outlives<'tcx>>,
    /// Those that say nothing but how long a closure lives which Rust keeps. Blood gives one that lives for ever.
    only_of_closures: Vec<Region<'tcx>>,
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
        said: Vec<Outlives<'tcx>>,
    ) -> Self {
        let mut types = signature.inputs_and_output.to_vec();
        types.push(gives);
        if let Some(of) = tcx.impl_of_assoc(item) {
            types.push(tcx.type_of(of).instantiate(tcx, args));
            if let Some(of_trait) = tcx.impl_opt_trait_ref(of) {
                types.extend(of_trait.instantiate(tcx, args).args.types());
            }
        }
        Known::by(tcx, item, TypingEnv::non_body_analysis(tcx, item), types, said)
    }

    /// The same, where the caller may choose `'static` for these.
    pub fn with_closures_for(mut self, lifetimes: Vec<Region<'tcx>>) -> Self {
        self.only_of_closures = lifetimes;
        self
    }

    /// What the type says by itself, wherever a value of it is.
    fn of_type(tcx: TyCtxt<'tcx>, item: DefId, ty: Ty<'tcx>) -> Self {
        Known::by(tcx, item, generic::without_bounds(tcx), vec![ty], Vec::new())
    }

    fn by(
        tcx: TyCtxt<'tcx>,
        item: DefId,
        env: TypingEnv<'tcx>,
        types: Vec<Ty<'tcx>>,
        said: Vec<Outlives<'tcx>>,
    ) -> Self {
        let (infcx, env) = tcx.infer_ctxt().build_with_typing_env(env);
        let mut lifetimes: Vec<_> = types.iter().flat_map(|ty| lifetimes(tcx, *ty)).collect();
        lifetimes.extend(said.iter().flat_map(|(long, short)| [*long, *short]));
        let env = OutlivesEnvironment::new(&infcx, CRATE_DEF_ID, env, types);
        Known { tcx, item, env, lifetimes, said, only_of_closures: Vec::new() }
    }

    /// Whether `long` is `short` or outlives it.
    pub fn outlives(&self, long: Region<'tcx>, short: Region<'tcx>) -> bool {
        let by_types =
            |long, short| long == short || self.env.free_region_map().sub_free_regions(self.tcx, short, long);
        let mut reached = vec![long];
        let mut next = 0;
        while let Some(from) = reached.get(next).copied() {
            if by_types(from, short) {
                return true;
            }
            let further = self.said.iter().filter(|(long, _)| by_types(from, *long)).map(|(_, short)| *short);
            let further: Vec<_> = further.filter(|r| !reached.contains(r)).collect();
            reached.extend(further);
            next += 1;
        }
        false
    }
}

/// Refuses a function whose body may rely on a lifetime being `'static`: it could then keep what is lent for it where nobody
/// ever lets go of it. That one lifetime outlives another is no promise that Blood has to keep: for the one that is
/// outlived, the caller can always choose one that is short enough, unless there is a place that fixes it, and
/// [`check_links`] looks at these.
fn check_implied(known: &Known<'_>) -> Result<(), String> {
    let of_static = known.tcx.lifetimes.re_static;
    match known.lifetimes.iter().find(|r| !r.is_static() && known.outlives(**r, of_static)) {
        Some(long) => Err(format!(
            "its types are only valid if `{long}` outlives `'static`, which Blood cannot promise"
        )),
        None => Ok(()),
    }
}

/// Refuses a parameter that cannot lend what the result borrows. `changes` says whether more can be done with what borrows
/// than to read, and `lifetimes` counts those in the type of the parameter.
fn check_source(
    source: Source,
    (name, shape): &(String, Shape),
    changes: bool,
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
        Shape::Slice { element, .. } if matches!(**element, Shape::Object(_)) => {
            "whose objects are next to each other only during the call: return which one it is, or take a `Vec`"
        }
        // Blood lets others read the elements of a list that lends, so nothing may still change them. A slice
        // or a text as the result cannot, but an object could, and so could a `&mut` slice.
        Shape::Slice { mutable: true, .. } if changes => if reasons::is_import() { "which is a `&mut` slice" } else { "which is a `&mut` slice. Take a `&` slice" },
        Shape::Ref { to, .. } => match &**to {
            Shape::Object(Object { name: of, drop_symbol: None, .. }) => {
                let or_its_own = if lifetimes > 1 {
                    format!(", or return what it borrows itself, with the lifetime `'a` of `{of}<'a>`")
                } else {
                    String::new()
                };
                return Err(format!(
                    "its result borrows from `{name}`, which is `Copy`: Blood may lend a temporary copy. \
                     Return the part by value{or_its_own}, or mark `{of}` with `one_owner`"
                ));
            }
            Shape::Scalar(_) | Shape::Plain(_) | Shape::Str | Shape::String | Shape::Vec(_) | Shape::Nested(_) => "which crosses as a copy",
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
