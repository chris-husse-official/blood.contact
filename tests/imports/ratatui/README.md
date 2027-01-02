# `ratatui`, as it is today

The crate [ratatui](https://crates.io/crates/ratatui) 0.30.2 with its default features, imported by its name in [`package.blood`](package.blood). 2823 functions
are there and 1438 are left out: `blood rust ratatui` lists them, each with its reason.

[`ratchet.tests`](ratchet.tests) has each test and how far it comes. `just import ratatui` runs them all and keeps it up to date.

- **Source:** https://github.com/ratatui/ratatui, tag `ratatui-v0.30.2`, `ratatui-core/`, `ratatui-widgets/` and `ratatui/`. Each test has the name that `cargo test -- --list` gives it there.
- **Licence:** MIT, as the crate's own: [LICENSE](LICENSE). A translated test is a derived work.

`strum` and `time` are named beside it in `package.blood`: types of them stand in the functions of `ratatui`. So is `unicode-width`, for its version: with 0.2.3, two of ratatui's own tests fail in Rust too.

One function of `rstest` with its cases is one test, with a table. The two tests of `Buffer::pos_of` for a place outside need a `debug_assert!`, which a release build does not have.

## What is not translated

Of 1618 tests, 209 call something that the crate keeps to itself, and 82 are about Rust only: the size of a type, a macro, another crate, a feature that is not imported, or an example that must not compile or does not run.

| File | Calls something private | For example | About Rust only |
|---|---|---|---|
| `ratatui-core/src/backend.rs` |  |  | 6 |
| `ratatui-core/src/backend/test.rs` | 2 | `backend::test::buffer_view` | 1 |
| `ratatui-core/src/buffer/assert.rs` |  |  | 3 |
| `ratatui-core/src/buffer/buffer.rs` |  |  | 2 |
| `ratatui-core/src/buffer/cell.rs` | 1 | `Cell::append_symbol` |  |
| `ratatui-core/src/layout/layout.rs` | 11 | the fields of `Layout` |  |
| `ratatui-core/src/layout/rect.rs` |  |  | 1 |
| `ratatui-core/src/style.rs` |  |  | 1 |
| `ratatui-core/src/style/stylize.rs` | 3 | `Color::stylize_debug` and `ColorDebugKind` | 5 |
| `ratatui-core/src/symbols/border.rs` | 1 | `from_line_set` |  |
| `ratatui-core/src/terminal.rs` |  |  | 5 |
| `ratatui-core/src/terminal/buffers.rs` | 7 | `Terminal.buffers` | 1 |
| `ratatui-core/src/terminal/cursor.rs` | 4 | `Terminal.last_known_cursor_pos` |  |
| `ratatui-core/src/terminal/init.rs` | 4 | `Terminal.viewport`, `Terminal.last_known_area`, `Terminal.buffers` | 2 |
| `ratatui-core/src/terminal/inline.rs` | 2 | `terminal::inline::compute_inline_size` | 1 |
| `ratatui-core/src/terminal/render.rs` | 7 | `Terminal.hidden_cursor` | 4 |
| `ratatui-core/src/terminal/resize.rs` | 7 | `Terminal.last_known_area` |  |
| `ratatui-core/src/terminal/viewport.rs` |  |  | 1 |
| `ratatui-core/src/text.rs` |  |  | 1 |
| `ratatui-core/src/text/line.rs` |  |  | 4 |
| `ratatui-core/src/text/masked.rs` | 1 | `Masked.inner` |  |
| `ratatui-core/src/text/span.rs` |  |  | 1 |
| `ratatui-core/src/text/text.rs` |  |  | 2 |
| `ratatui-core/src/widgets/stateful_widget.rs` |  |  | 1 |
| `ratatui-core/src/widgets/widget.rs` |  |  | 1 |
| `ratatui-widgets/src/as_ref.rs` |  |  | 1 |
| `ratatui-widgets/src/barchart.rs` | 2 | the field `BarChart.data` |  |
| `ratatui-widgets/src/barchart/bar.rs` | 2 | the fields `Bar.label` and `Bar.value` |  |
| `ratatui-widgets/src/barchart/bar_group.rs` | 1 | the fields `BarGroup.label` and `BarGroup.bars` |  |
| `ratatui-widgets/src/block.rs` | 21 | `Block::vertical_space` | 2 |
| `ratatui-widgets/src/block/padding.rs` |  |  | 1 |
| `ratatui-widgets/src/borders.rs` |  |  | 6 |
| `ratatui-widgets/src/calendar.rs` | 1 | `calendar::sunday_based_weeks` |  |
| `ratatui-widgets/src/canvas.rs` | 2 | `canvas::PatternGrid, canvas::CharGrid` |  |
| `ratatui-widgets/src/chart.rs` | 3 | `Chart::layout` |  |
| `ratatui-widgets/src/gauge.rs` | 5 | the fields `LineGauge::filled_style` and `unfilled_style` |  |
| `ratatui-widgets/src/list/item.rs` | 11 | the field `ListItem::content` |  |
| `ratatui-widgets/src/logo.rs` | 5 | the field `RatatuiLogo::size` |  |
| `ratatui-widgets/src/mascot.rs` | 2 | the field `RatatuiMascot::eye_state` |  |
| `ratatui-widgets/src/paragraph.rs` | 10 | the field `Paragraph.alignment`, which no getter gives | 2 |
| `ratatui-widgets/src/reflow.rs` | 20 | `crate::reflow` (`WordWrapper`, `LineTruncator`) |  |
| `ratatui-widgets/src/scrollbar.rs` | 3 | `Scrollbar::part_lengths` |  |
| `ratatui-widgets/src/sparkline.rs` | 6 | the field `Sparkline::data` |  |
| `ratatui-widgets/src/table.rs` | 31 | `Table::get_column_widths` |  |
| `ratatui-widgets/src/table/cell.rs` | 2 | the field `Cell::content` |  |
| `ratatui-widgets/src/table/row.rs` | 6 | the field `Row::cells` |  |
| `ratatui-widgets/src/tabs.rs` | 5 | the fields of `Tabs`, as it builds one from them |  |
| `ratatui/src/init.rs` |  |  | 13 |
| `ratatui/src/lib.rs` |  |  | 7 |
| `ratatui/src/prelude.rs` |  |  | 1 |
| `ratatui/src/widgets.rs` | 5 | `WidgetRef`, public only with the feature `unstable-widget-ref` | 5 |
| `ratatui/src/widgets/stateful_widget_ref.rs` | 5 | `StatefulWidgetRef`, public only with the feature `unstable-widget-ref` |  |
| `ratatui/src/widgets/widget_ref.rs` | 11 | `WidgetRef`, public only with the feature `unstable-widget-ref` |  |
| `tests/` |  |  | 1 |
