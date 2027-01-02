# Raising features.toml with agents: design

**Intent.** Blood should be able to use as much of Rust as possible. `features.toml` says what is missing; 228 features are open on 2027-01-01 (204 `no`, 14 `unknown`, 10 `never`). Agents build them, and the ratchet
only rises. New crates show what is missing in the list. The owner wants Bevy (https://bevy.org/).

**Goals.** As many features as possible at `yes`, each with its test. Bevy usable from Blood, as far as it goes, and what it still needs written down as features.

**Not goals.** Going around a gap by hand-written Rust. New refusals or weaker safety to get a `yes`. Publishing anything.

**Decided by the owner**
- Five agents at a time. When one finishes, the next one starts.
- An agent makes an issue only for what it has tried and could not build.
- It starts now, and `import-crates-directly` moves onto today's `main`.
- Bevy is to be supported.

**Approaches.** (1) Five slots and a queue: *chosen*. (2) Ten agents at once: a check after a change of the compiler costs 30 CPU minutes, and there are 16 cores. (3) Rounds of five: slots stand idle until the slowest is done.

**Calls of the session, approved with the design**
- Areas follow the modules of the code, so that two agents seldom change one file. Areas that share files are never run together.
- `i128` and `u128` are a struct of two words in Blood's `std`, as Blood has no such number.
- If Blood itself has to change, the agent writes the issue for Blood's public tracker as a draft. The owner decides whether it is posted.
- What `import-crates-directly` settles is held back: `module.same_name`, `module.glob`, `crate.several`, `crate.indirect`, `generics.type.marked`, `trait.listed.visible_type`.

**Left to the agents.** How each feature is built, and in which order inside an area: first what a crate needs.
