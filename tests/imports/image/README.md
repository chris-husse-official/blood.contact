# `image`, as it is today

The crate [image](https://crates.io/crates/image) 0.25.10 with the features `png` and `jpeg`, imported by its name in [`package.blood`](package.blood) alone. 604 functions
are there and 655 are left out: `blood rust image` lists them, each with its reason.

[`ratchet.tests`](ratchet.tests) has each test and how far it comes. `just import image` runs them all and keeps it up to date.

- **Source:** https://github.com/image-rs/image, tag `v0.25.10`. Each test has the name that `cargo test -- --list` gives it there.
- **Licence:** MIT or Apache-2.0, as the crate's own: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE). A translated test is a derived work.

The files in `data/` are those of the crate's `tests/` and `examples/` that the tests read, unchanged. Where Rust's test names a path in `tests/`, Blood's names the same file in `data/`.

## What is not translated

Of 263 tests, 26 call something that the crate keeps to itself, and 37 are about Rust only: the size of a type, a macro, another crate, a feature that is not imported, or an example that must not compile or does not run.

| File | Calls something private | For example | About Rust only |
|---|---|---|---|
| `src/codecs/jpeg/encoder.rs` | 6 | `codecs::jpeg::encoder::build_jfif_header` |  |
| `src/color.rs` | 1 | `color::IntoColor` |  |
| `src/error.rs` |  |  | 1 |
| `src/imageops/mod.rs` | 1 | `imageops::overlay_bounds_ext` | 3 |
| `src/images/buffer.rs` | 1 | the field `ConvertColorOptions::transform` | 3 |
| `src/images/dynimage.rs` | 3 | the field `ConvertColorOptions::transform` | 2 |
| `src/images/flat.rs` |  |  | 1 |
| `src/images/generic_image.rs` |  |  | 1 |
| `src/io/decoder.rs` |  |  | 2 |
| `src/io/encoder.rs` |  |  | 2 |
| `src/io/free_functions.rs` | 2 | `io::free_functions::load_rect` |  |
| `src/io/image_reader_type.rs` |  |  | 2 |
| `src/lib.rs` |  |  | 9 |
| `src/math/utils.rs` | 7 | `math::utils::resize_dimensions` |  |
| `src/metadata/cicp.rs` | 4 | `metadata::cicp::CicpRgb::cast_pixels` | 1 |
| `src/utils/mod.rs` | 1 | `utils::expand_bits` |  |
| `tests/` |  |  | 10 |
