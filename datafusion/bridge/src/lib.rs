//! Apache DataFusion for Blood: SQL and data frames over CSV, Parquet and tables in memory.

use std::cell::Cell;
use std::future::Future;
use std::sync::LazyLock;
use tokio::runtime::{Handle, Runtime};

pub mod data;
pub mod frames;
pub mod functions;
pub mod native;

pub use data::*;
pub use frames::*;
pub use functions::*;
pub use native::*;

#[cfg_attr(blood, blood::expose)]
pub use upstream::execution::context::SQLOptions;
#[cfg_attr(blood, blood::expose(with = [select(expr_list = Exprs)]))]
pub use upstream::prelude::DataFrame;
// Without `get_extension` and `with_extension`, which keep a value by its type: all types of Blood are one to Rust.
#[cfg_attr(blood, blood::expose(methods = [
    new, set_bool, set_u64, set_usize, set_str, with_batch_size, with_target_partitions, with_information_schema, batch_size,
    target_partitions, information_schema, with_create_default_catalog_and_schema, with_default_catalog_and_schema,
    with_collect_statistics, collect_statistics,
]))]
pub use upstream::prelude::SessionConfig;
#[cfg_attr(blood, blood::expose(with = [read_csv(P = &str), read_parquet(P = &str)]))]
pub use upstream::prelude::SessionContext;
#[cfg_attr(blood, blood::expose)]
pub use upstream::datasource::file_format::options::CsvReadOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::datasource::file_format::options::ParquetReadOptions;
/// A column with exactly this name.
#[cfg_attr(blood, blood::expose)]
pub use upstream::prelude::ident;
#[cfg_attr(blood, blood::expose(traits = [Add, Sub, Mul, Div, Rem]))]
pub use upstream::prelude::Expr;
pub use std::ops::{Add, Div, Mul, Rem, Sub};
#[cfg_attr(blood, blood::expose)]
pub use upstream::logical_expr::SortExpr;
#[cfg_attr(blood, blood::expose)]
pub use upstream::dataframe::DataFrameWriteOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::common::config::CsvOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::common::config::TableParquetOptions;
#[cfg_attr(blood, blood::expose)]
pub use upstream::common::JoinType;
#[cfg_attr(blood, blood::expose)]
pub use upstream::logical_expr::Volatility;
#[cfg_attr(blood, blood::expose)]
pub use upstream::arrow::record_batch::RecordBatch;

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("a runtime"));

/// Some functions that are not `async` start work on the runtime of their thread.
#[cfg_attr(blood, blood::enter)]
pub fn enter() {
    thread_local! { static IS_READY: Cell<bool> = const { Cell::new(false) } }
    #[cold]
    fn enter_for_good(is_ready: &Cell<bool>) {
        // The threads of a runtime have it already, and count what enters and leaves.
        if Handle::try_current().is_err() {
            is_ready.set(true);
            std::mem::forget(RUNTIME.enter());
        }
    }
    IS_READY.with(|is_ready| if !is_ready.get() { enter_for_good(is_ready) });
}

#[cfg_attr(blood, blood::block_on)]
pub fn block_on<F: Future>(future: F) -> F::Output {
    tokio::task::block_in_place(|| RUNTIME.block_on(future))
}

#[cfg_attr(blood, blood::spawn)]
pub fn spawn<F: Future<Output = ()> + Send + 'static>(future: F) {
    RUNTIME.spawn(future);
}
