# Raising features.toml: Implementation Plan

> **For agentic workers:** one agent for each area, in a worktree of its own. The features of an area are the steps.

**Goal:** every open feature of `features.toml` is `yes`, or was really tried.

**Architecture:** five slots, which are the worktrees beside the primary checkout, and a queue of areas. Each feature lands on the local `main` through the full gate, so that the others build on it.

**Spec:** [the design](../specs/2027-01-01-raise-features-design.md)

## Global Constraints

- Read `omc/AGENTS.md`, `docs/bridge.md`, `docs/add-crate.md` and `docs/status.md` first. The rules of `docs/add-crate.md` ("When you work on a feature") hold.
- Work only in your own worktree and its `blood-fork/`. `main` changes only through `../land.sh`. **Push nothing.**
- One feature at a time: `just features <id>`; its smallest example, red; build it; its test in `rust/src/`; `yes` in `features.toml` with `test`, `driver` and `blood`; remove `rust/missing/<id>.rs`.
- A feature is `yes` only if Blood can use it in the ordinary way, in every position that `docs/bridge.md` names for its kind. A part that works is split off with `part_of`, and the other part stays `no`.
- **Safety comes first.** Safe Blood code never causes undefined behaviour through safe Rust (`docs/bridge.md`, section 6). If a feature needs that to give way, it stays `no`, with the reason. What has to be refused has a case in `rust/refused/`.
- No test, feature or refusal is weakened or removed to get green. No test depends on speed. No name of a crate in the driver, the compiler or `std`.
- Each kind has its own module on both sides. Files that ask all kinds only call them. Names that Blood adds are inside of a type or of `Rust`, never beside those of the crate.
- After a change of the fork: `just fork-check`, as the released Blood compiles it. Call `blood` in `blood-fork/` only with a `--db` under `target/blood-db/`: without one it throws the databases of others away. After a change of the form of the view: one more than the `schema_version` of `main` when you land.
- `just check` after every feature. Land each finished feature, or a few small ones together: commit both repositories, then `../land.sh`. It runs `just check` on the merged result and can queue behind others: start it with `setsid nohup`, log to `.cache/`, and poll. A conflict is resolved by keeping both sides.
- **Nobody runs `just verify`**, also no part of it: it is too heavy for five agents. It runs once before `main` is pushed, by whoever coordinates.
- **Take what the others have landed:** merge `main` (and `local/overnight` of the primary checkout in `blood-fork/`) once before each new feature. `land.sh` merges again. Not after every commit: each merge can mean another compiler to build. Merge, never rebase.
- **Tried and failed:** post nothing, as the repository of `origin` is public. Write a draft: what was tried, where it stopped, the smallest example. It goes to `tasks/issues/<id>.md`, or to `tasks/blood-issues/<id>.md` if Blood itself has to change.
  No issue for what was not tried. No names of persons and no addresses in an issue.
- The crates in `crates` of a feature show what it is for. If a workaround "By hand" for it exists in one of them, replace it and run `just port <crate>`. No other suites of crates.
- Install nothing on the system. Downloads by cargo are fine. Stop only what you started. Keep your worktree below 35 GB: delete a `target/` you no longer need.
- At most one build or test of yours at a time: five agents share 16 cores.
- Commits end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- Ask nobody: decide, and write down what you decided. The end is a report: each feature with its new status, what landed, which issues and drafts, what you saw that is wrong elsewhere. Only what you have run.

## Review Focus

1. **A `yes` that holds in one position only,** as a parameter but not inside a closure or an `async` function: the generator `e2e/kinds/generate.py` gets every new kind of value.
2. **A borrow that outlives its owner:** each feature that lends has a case in `rust/refused/` that keeps it too long.
3. **Something dropped twice or never:** each feature that moves an object counts its drops, also on the way out through an error and a panic.
4. **wasm32:** a test that cannot run there says why in its first line.
5. **Two landings that are each green and red together:** `land.sh` checks what was merged, never the branch alone. What only `just verify` finds shows before the push.

## Order

First: 10 generics, 5 dyn, 4 lifetimes, 1 closures, 13 bevy. Then, as slots become free and as far as "Not together with" allows: 3 objects, 9 values, 6 structs, 2 async, 8 data, 7 changed, 11 traits, 12 crates.
What area 13 finds can change the order.

## Areas

### Area 1: closures (29)

**Files:** `kinds/closure*/`, `closures.blood`, `closure_lent.blood`, `closure_kept.blood`
**Not together with:** -

- [x] Needed by crates: `closure.in_type.generic`, `closure.gets_generic_object`, `closure.gives_borrow`, `closure.by_trait`, `closure.gives_future`
- [x] The rest: `closure.async`, `closure.fn_pointer`, `closure.gets_mut_slice`, `closure.gives_copy_object`, `closure.gives_open`, `closure.kept.captures` (never), `closure.kept.clone_mut`, `closure.kept.copy`, `closure.lent_static`, `closure.named_lifetime`, `closure.one_param_for_several`, `closure.other_bound`, `closure.trap_inside` (never), `serde.closure`, `type.closure.given`, `type.closure.param.kept_copy`, `type.closure.param.option`, `type.copy_object.closure.answer`, `type.fn_pointer.param`, `type.slice.mut.closure.given`, `type.std.cow.str.closure.answer`, `type.str.closure.answer`, `type.string.mut.closure.given`, `type.tuple.object.closure.given`

### Area 2: async (14)

**Files:** `kinds/operation/`, `operation.blood`, `call.blood`
**Not together with:** -

- [x] Needed by crates: `fn.async.start_borrows`, `trait.listed.async_method` (unknown), `type.impl_trait.future.param`, `type.str.async.started`
- [x] The rest: `async.poll`, `async.sink` (unknown), `async.spawn`, `fn.async.start_lent_closure`, `fn.async.start_makes_t`, `fn.async.start_not_send`, `method.pin_self`, `target.wasm32.async_select`, `target.wasm32.async_start` (unknown), `type.std.pin`

### Area 3: objects (17)

**Files:** `kinds/object/`, `kinds/slice/`, `lent.blood`, `object.blood`
**Not together with:** 4

- [ ] Needed by crates: `type.slice.object.param`, `method.deref`, `type.object.ref.result.generic`, `method.of_copy.lends`, `type.copy_object.lends`, `type.object.mut.option.param`, `type.slice.object.result`
- [ ] The rest: `thread.mut_in_scope` (never), `method.rc_self`, `type.copy_object.vec`, `type.dst.bare`, `type.object.box`, `type.object.map`, `type.object.vec.unnamed`, `type.std.arc.value`, `type.std.mutex.lock`, `type.std.rc.value`

### Area 4: lifetimes (17)

**Files:** `borrows.rs`, `subset/borrowed.rs`, `kinds/outcome/`, `borrow.blood`, `lent.blood`
**Not together with:** 3

- [x] Needed by crates: `lifetime.bound_outlives`, `lifetime.static_param`, `lifetime.links_params`, `result.error.guard`, `type.object.error.borrowed`, `generics.picked.lender`, `lifetime.borrowed_argument`, `result.error.borrowing_value`, `type.struct.borrowed.public`
- [x] The rest: `lifetime.impl_for_some`, `lifetime.invariant`, `lifetime.value_of_blood`, `result.error.no_text`, `result.error.source`, `type.slice.element.from_param`, `type.slice.mut.same_param` (tried: Blood has to change), `type.std.result.silent_error`

### Area 5: dyn (15)

**Files:** `kinds/object/{boxed,closure}.rs`, `subset/{fills,instances}.rs`, `object.blood`
**Not together with:** 11

- [x] Needed by crates: `impl_result.iterator.unnamed`, `impl_result.iterator.of_t`, `dyn.by_blood`, `dyn.coerce`, `trait.listed.collect_borrows`, `trait.listed.iterator_adapters`, `type.impl_trait.result.element`, `type.trait_object.ref.param`, `impl_arg.iterator.lazy`
- [x] The rest: `closure.given_holds_lent`, `impl_arg.read_write`, `impl_result.other` (unknown), `type.closure.result.unnamed`, `type.fn_pointer.result`, `type.impl_trait.result.unnamed`

### Area 6: structs (21)

**Files:** `kinds/{plain,parts,tuple}/`, `kinds/data/structs.rs`, `plain.blood`, `parts.blood`, `tuple.blood`
**Not together with:** 8

- [ ] Needed by crates: `type.enum.generic`, `type.object.field`, `type.struct.generic.public`, `type.struct.mixed`, `type.tuple.object_and_nested.result`
- [ ] The rest: `method.value.of_data.mut`, `type.enum.empty` (unknown), `type.enum.object.construct`, `type.enum.object.mut_part`, `type.enum.object.nested_part`, `type.enum.slice`, `type.phantom_data.public` (unknown), `type.struct.mut.param`, `type.struct.nested.ref.result`, `type.struct.non_exhaustive`, `type.struct.repr.packed.vec`, `type.tuple.five`, `type.tuple.mut_object.result`, `type.tuple.object.param`, `type.tuple.one`, `type.union`

### Area 7: changed (16)

**Files:** `kinds/{place,option}/`, `subset/positions.rs`, `place.blood`, `option.blood`, `call.blood`
**Not together with:** 3, 8

- [ ] Needed by crates: `type.std.option.mut.param`
- [ ] The rest: `type.ref.element.option.param`, `type.ref.number.option.param`, `type.ref.ref.param`, `type.ref_mut.element.param`, `type.ref_mut.number.param`, `type.ref_mut.number.result`, `type.slice.data.option.param`, `type.slice.mut.option.param`, `type.slice.mut.other.param`, `type.slice.option.param`, `type.std.option.ref_to_option`, `type.std.vec.mut.data.param`, `type.str.mut`, `type.string.mut.option.param`, `type.string.mut.result`

### Area 8: data (26)

**Files:** `kinds/data/`, `kinds/{array,slice,rows}/`, `data.blood`, `stream.blood`, `slice.blood`
**Not together with:** 6, 7

- [ ] Needed by crates: `type.slice.data.result`
- [ ] The rest: `type.array.empty`, `type.array.long_other`, `type.array.object.closure`, `type.array.object.many`, `type.slice.box`, `type.slice.number.tuple.param`, `type.slice.number.vec.result`, `type.slice.repr_rust.param`, `type.std.bound.nested`, `type.std.bound.text.param`, `type.std.box.element`, `type.std.btreemap.element`, `type.std.btreemap.key`, `type.std.hashmap.element`, `type.std.hashmap.hasher`, `type.std.hashmap.key`, `type.std.ordering.nested`, `type.std.result.value.element`, `type.std.set.element`, `type.std.vec.ordering`, `type.std.vec.ref.element.param`, `type.std.vec.row_nested`, `type.std.vecdeque.element`, `type.str.tuple.param`, `type.str.vec.result`

### Area 9: values (16)

**Files:** `kinds/scalar/`, `kinds/object/take.rs`, `scalar.blood`, Blood's `std`
**Not together with:** -

- [ ] Needed by crates: `type.std.range.result`, `type.int.i128`, `type.int.u128`, `type.nonzero.named` (unknown), `type.nonzero.value`
- [ ] The rest: `type.never`, `type.raw_pointer`, `type.std.c_str`, `type.std.instant.value`, `type.std.io_slice`, `type.std.ip.value`, `type.std.os_str`, `type.std.path.buf.value`, `type.std.path.ref.param`, `type.std.range.param`, `type.std.system_time`

### Area 10: generics (20)

**Files:** `erased/`, `kinds/{element,serde,exact}/`, `subset/chosen.rs`, `element.blood`, `glue.blood`, `serde.blood`
**Not together with:** -

- [ ] Needed by crates: `generics.bound.clone_linear`, `generics.bound.equivalent.other`, `generics.bound.own_trait.implemented`, `serde.object`, `generics.const.open`, `generics.rust_type`, `serde.other_format`, `generics.bound.with_argument`, `generics.picked.tuple`
- [ ] The rest: `generics.bound.recursive` (never), `serde.object_inside` (never), `generics.bound.any.asked`, `generics.bound.pointer`, `generics.const.array_impl`, `generics.name_twice`, `generics.object_as_value.eq_hash` (never), `serde.derive_of_data` (unknown), `serde.inside_type`, `serde.other_bounds`, `serde.reader_kept`

### Area 11: traits (18)

**Files:** `traits.rs`, `marks.rs`, `subset/{methods,names,callable,free}.rs`, `render.blood`
**Not together with:** 5

- [x] Needed by crates: `fn.unsafe`, `trait.debug`, `const.free`, `trait.clone_from`, `trait.for_std_type`, `fn.hidden.beside_all`, `operator.equal_other_type`
- [x] The rest: `operator.equal` (never), `operator.arithmetic` (never), `const.associated`, `fn.name_not_ascii`, `fn.target_feature`, `operator.order` (never), `static.mut`, `static.shared`, `trait.listed.associated_const`, `trait.listed.some_lifetimes`, `trait.whole`

### Area 12: crates (13)

**Files:** `main.rs`, `cargo-blood/`, `wrappers/runtime.rs`, the wasm part of the gates
**Not together with:** -

- [ ] Needed by crates: `crate.features` (unknown), `crate.ctor`
- [ ] The rest: `crate.allocator.wasm32`, `crate.build_script` (unknown), `crate.cfg` (unknown), `crate.no_std` (unknown), `macro.attribute` (unknown), `panic.abort`, `panic.payload` (never), `panic.stack_overflow`, `target.other` (unknown), `target.wasm32.panic`, `target.wasm32.threads`

### Area 13: bevy, and new crates

**Files:** `bevy/` (new), `features.toml`, `gaps.toml`, `docs/status.md`
**Not together with:** -

- [ ] Read how Bevy is used (`App`, plugins, systems, `Query`, `Component` and other derives, resources, events, schedules), and find for each what Blood would write and which feature it needs. Add `"bevy"` to `crates` of the features, and the missing ones as new entries with their example in `rust/missing/`.
- [ ] Start small and without a window: the ECS and `App` with the minimal plugins. A bridge in `bevy/bridge`, tests in `bevy/src`, `bevy/ratchet.tests`. What needs a library of the system that is not there is left out and named.
- [ ] A Blood program that has components and a system of its own, and runs some updates. If a feature is missing for that and no other agent has its area, build it. Otherwise say which one it is in the report, first of all.
- [ ] `tasks/bevy.md`: what works, what is missing for a game with a window, in order, each by the id of its feature.

### Held back

`crate.indirect`, `crate.several`, `generics.type.marked`, `module.glob`, `module.same_name`, `trait.listed.visible_type`: `import-crates-directly` settles them.
