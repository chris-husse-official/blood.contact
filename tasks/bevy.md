# Bevy from Blood

State of 2027-01-01. Bevy 0.20.1, the newest release, without a window: `bevy/bridge`, its tests in `bevy/src`. Each line has the id of the feature in [features.toml](../features.toml) that it needs: `just features crate=bevy`.

## What works

`bevy/src/moving_tests.blood` is the program of Bevy's readme: entities that move. `bevy/src/systems_tests.blood` has the rest, and `bevy/src/transform_tests.blood` Bevy's `Transform` with types of Blood.

```blood
let app = bevy.App.new()
defer app.release()
let position = app.component<Position>("Position")
let velocity = app.component<Velocity>("Velocity")

let moving = bevy.System.new("move")
let movers = moving.change2(position, velocity)
app.add_system(.Update, move moving, movers, { mut movers, mut queries, mut resources, mut commands =>
    queries.change2(movers, { id, mut p, v => p.x += v.dx; p.y += v.dy })
})
app.update()
```

| A Bevy program in Rust | In Blood now |
|---|---|
| `#[derive(Component)] struct Position` | any type of Blood that threads may share, and `app.component<Position>("Position")` once. The handle says which component is meant |
| `#[derive(Resource)]`, `insert_resource(x)` | `let score = app.resource("Score", x)` |
| `fn f(q: Query<(&mut A, &B), Without<C>>)` | `let q = system.change2(a, b)`, `q.without(mut system, c)`, and in the system `queries.change2(q, { id, mut a, b => .. })`, `queries.change2_at(q, id, ..)`, `queries.look2(q, ..)` |
| `Query<&A>`, `<(&A, &B)>`, `<(&A, &B, &C)>`, `<&mut A>`, `<(&mut A, &B, &C)>`, `<(&mut A, &mut B)>` | `query1`, `query2`, `query3`, `change1`, `change3`, `change_both` |
| `Res<T>`, `ResMut<T>`, `Res<Time>` | `system.reads(r)`, `system.changes(r)`; `resources.get(r)`, `resources.get_mut(r)`, `resources.time()` |
| `Local<T>` | the state of the closure |
| `Commands`: `spawn`, `insert`, `remove`, `despawn` | `commands.spawn_empty()`, `entity.put(a, x)`, `entity.take_off(a)`, `entity.despawn()` |
| `MessageWriter<T>`, `MessageReader<T>` | `app.message<Hit>("Hit")`, `system.sends`, `system.receives`; `resources.send`, `resources.received` |
| `.before(f)`, `.after(f)`, `.in_set(s)` | by name: `system.after("move")` |
| `fn f(world: &mut World)` | `app.add_world_system(.Update, "name", state, { mut state, mut world => .. })` |
| `Query<(&mut Transform, &Speed)>` | `system.change2_transform(app.transform(), speed)`, and in the system `queries.change2_transform(q, { _, mut t, s => t.translation.x += s.by.x })`. `query1_global`, `query2_global` for `&GlobalTransform` |
| `Transform::from_xyz(..)`, `ChildOf(ship)`, `TransformPlugin` | `entity.put_transform(bevy.Transform.from_xyz(..))`, `entity.belong_to(ship)`, `app.add_transform_plugin()` |
| `impl Plugin` | a function of Blood that gets `mut app: bevy.App` |
| `add_plugins(MinimalPlugins)`, `app.run()` | `app.add_minimal_plugins()`, `app.run()` |

**How.** Bevy finds a component by its `TypeId`, and all types of Blood are one type to Rust. But Bevy also takes components that are described by size and alignment, and queries and systems that are built while the program runs. So each
`app.component<T>()` is a new component for Bevy. A `Component<T>` can only be made by that, holds for one world, and Blood's checker keeps its `T`: no value is ever read as one of another type. Bevy's scheduler sees what each system reads and
changes, and runs systems side by side on its threads.

**Different from Rust.** What a query lends as `mut` counts as changed, whether it was or not. A component found by its id costs more than one that Rust knows when it compiles; nobody has measured it.

## What is missing for the ordinary form, in order

1. `generics.bound.own_trait.implemented` works: a trait of the library's that is `visible` or exposed is one that types of Blood implement. Functions without a value (`fn name() -> String`) work as well. `Component` has an associated type and constants, which are `generics.bound.own_trait.associated`, so the bridge would write `impl Component for Any<N, P>` itself. Not tried with Bevy.
2. `generics.bound.any.asked` works with the mark `blood::tells_types(16)` on the crate: that many types of Blood have a `TypeId` of their own, one more is a trap. With 1 it could replace the handles, `app.component<T>()`. Not tried with Bevy; each type multiplies the time to build what is generic over a component, and the handles have no such limit.
3. `generics.picked.visible_type` and `generics.picked.trait_method` work. Each component of Bevy's that is in a query with Blood's is one more pick of the same generic method: `#[blood::visible(with = [query1(A = _), query1(A = Transform)])]` on `System`.
   What is left by hand in `bevy/bridge/src/placed.rs`, 22 functions, is there for the copy of a `Transform`: see 4.
4. **`type.copy_object.mut.closure.given`** (new; closures). `Transform` is `Copy` with public fields, one of which (`Quat`) is private inside. Blood can't change one that Rust has lent. Its fields are no gap any more (`type.object.field`): an exposed
  `Transform` has `translation()`, `set_translation(..)` and so on. The bridge has plain data
  in its place and copies it in and out. That gives the syntax of Rust, `t.translation.x += 1.0`, but has to be written for each such component.
5. **Bug 10 of [status.md](../docs/status.md)** (the compiler). A closure that gets a `mut` and adds to a list outside of itself is refused if the query is used again: `queries.change1(q, { _, mut h => lines.push("${h.left}") })`. Way around: change first, then look with `look1`.
6. Done: **a `&mut` that Rust has lent, as an argument** (`type.object.mut.param.lent`). A function of the bridge with `&mut Commands` takes a `Commands.Mut`, which is what `commands` is in a system.
7. Done in the driver: **`method.deref`**. An alias of `Mut<T>` or `Res<T>` can have `traits = [DetectChanges, Deref, DerefMut]`, and the methods of a known `T` by name. Left is to lend it in place of the value, in the bridge.
8. **`type.copy_object.slice.param`** (area 3). `entity.add_children(&[a, b])`. `add_child` works; what it gives back (`&mut Self`, for a chain) has to be released.
9. **`closure.open_parameters`** (done for types of Rust). The mark says what a system gets, `add_systems(schedule = Update, M = (IsFunctionSystem, fn(Time, Commands)))`, and `app.add_systems_time_commands(..)` takes a closure for it.
    `add_system`, `run_if` and observers are still by hand: a `Query` or a `Res` of a type of Blood needs 1 and 2 first.

## For a game with a window

Not tried: each of these needs more of Bevy, and some a library of the system.

1. `Sprite`, `Camera2d`, `Mesh3d`, .. as components beside those of Blood, as `Transform` is now: numbers 3 and 4 above.
2. Assets: `Handle<Image>`, `Assets<T>`, `AssetServer`. A `Handle<T>` of a type of Rust's is an object with a name of its own.
3. `ButtonInput<KeyCode>` and the other resources of Bevy's, in `resources`.
4. `DefaultPlugins` with `winit`, `wgpu` and a font: on Linux Bevy's own list asks for the headers of ALSA and udev, and a window for those of Wayland or X11. Nothing was installed or looked for.
5. States, observers and hooks, `run_if`, `ParamSet`, queries with `Option`, `Or`, `Changed` and `Added`.

## The bridge

- It depends on `bevy_internal` and not on `bevy`: that crate is `pub use bevy_internal::*` and alone asks for Rust 1.97.1. Two features of the pinned compiler are switched on for two crates, as they became stable later (`bevy/bridge/Cargo.toml`).
- Features: `std` and `multi_threaded`. No window, no renderer, no assets, no reflection of Blood's types. From nothing the library took about 46 s of wall time here (16 cores, with the cache of `kache` on), 2 min 32 s of processor time, and after a change of the bridge 15 s.
