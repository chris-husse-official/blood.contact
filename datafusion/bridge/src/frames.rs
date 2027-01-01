//! What a session reads, and data frames where a list of expressions or an option of a borrow is needed.

use crate::*;
use upstream::datasource::file_format::options::{CsvReadOptions, ParquetReadOptions};
use upstream::error::DataFusionError;
use upstream::logical_expr::ScalarUDF;

/// How a CSV file is written down.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug)]
pub struct CsvOptions {
    pub has_header: bool,
    /// One of ASCII.
    pub delimiter: char,
    /// How many rows are looked at to find the types.
    pub infer_rows: usize,
}

impl Default for CsvOptions {
    fn default() -> CsvOptions {
        CsvOptions { has_header: true, delimiter: ',', infer_rows: 1000 }
    }
}

impl CsvOptions {
    fn options(&self) -> CsvReadOptions<'static> {
        CsvReadOptions::new().has_header(self.has_header).delimiter(self.delimiter as u8).schema_infer_max_records(self.infer_rows)
    }
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub async fn register_csv(ctx: &SessionContext, table: &str, path: &str, options: CsvOptions) -> Result<(), DataFusionError> {
    ctx.register_csv(table, path, options.options()).await
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub async fn read_csv(ctx: &SessionContext, path: &str, options: CsvOptions) -> Result<DataFrame, DataFusionError> {
    ctx.read_csv(path, options.options()).await
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub async fn register_parquet(ctx: &SessionContext, table: &str, path: &str) -> Result<(), DataFusionError> {
    ctx.register_parquet(table, path, ParquetReadOptions::default()).await
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub async fn read_parquet(ctx: &SessionContext, path: &str) -> Result<DataFrame, DataFusionError> {
    ctx.read_parquet(path, ParquetReadOptions::default()).await
}

/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn register_batch(ctx: &SessionContext, table: &str, batch: RecordBatch) -> Result<(), DataFusionError> {
    ctx.register_batch(table, batch).map(|_| ())
}

/// Whether there was such a table.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn deregister_table(ctx: &SessionContext, table: &str) -> Result<bool, DataFusionError> {
    ctx.deregister_table(table).map(|old| old.is_some())
}

/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn register_view(ctx: &SessionContext, name: &str, frame: DataFrame) -> Result<(), DataFusionError> {
    ctx.register_table(name, frame.into_view()).map(|_| ())
}

/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub async fn collect(frame: DataFrame) -> Result<Batches, DataFusionError> {
    frame.collect().await.map(Batches)
}

/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub async fn write_csv(frame: DataFrame, path: &str, options: DataFrameWriteOptions) -> Result<(), DataFusionError> {
    frame.write_csv(path, options, None).await.map(|_| ())
}

/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub async fn write_parquet(frame: DataFrame, path: &str, options: DataFrameWriteOptions) -> Result<(), DataFusionError> {
    frame.write_parquet(path, options, None).await.map(|_| ())
}

/// `frame.with_param_values(..)` for the `$1`, `$2` of a query.
///
/// By hand: conversions.
#[cfg_attr(blood, blood::visible)]
pub fn with_values(frame: DataFrame, values: Vec<Value>) -> Result<DataFrame, DataFusionError> {
    let values: Vec<upstream::common::ScalarValue> = values.into_iter().map(Into::into).collect();
    frame.with_param_values(values)
}

/// A list of expressions.
///
/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
#[derive(Default)]
pub struct Exprs(Vec<Expr>);

impl Exprs {
    pub fn new() -> Exprs {
        Exprs::default()
    }

    pub fn with(mut self, expr: Expr) -> Exprs {
        self.0.push(expr);
        self
    }
}

/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn select(frame: DataFrame, exprs: Exprs) -> Result<DataFrame, DataFusionError> {
    frame.select(exprs.0)
}

/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn aggregate(frame: DataFrame, group: Exprs, values: Exprs) -> Result<DataFrame, DataFusionError> {
    frame.aggregate(group.0, values.0)
}

/// Sorts by columns, each with whether the smallest comes first.
///
/// By hand: lists-of-objects.
#[cfg_attr(blood, blood::visible)]
pub fn sort(frame: DataFrame, by: Vec<(String, bool)>) -> Result<DataFrame, DataFusionError> {
    frame.sort(by.iter().map(|(name, ascending)| col(name).sort(*ascending, false)).collect())
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn col(name: &str) -> Expr {
    upstream::prelude::ident(name)
}

/// By hand: trait-parameters.
#[cfg_attr(blood, blood::visible)]
pub fn lit(value: Value) -> Expr {
    Expr::Literal(value.into(), None)
}

/// A function of the session, by its name.
///
/// By hand: trait-objects.
#[cfg_attr(blood, blood::visible)]
pub fn call(ctx: &SessionContext, name: &str, args: Exprs) -> Result<Expr, DataFusionError> {
    use upstream::execution::FunctionRegistry;
    if let Ok(function) = ctx.udf(name) {
        return Ok(ScalarUDF::call(&function, args.0));
    }
    Ok(ctx.udaf(name)?.call(args.0))
}

/// The same as `a + b` and so on of Rust.
///
/// By hand: generic-traits.
#[cfg_attr(blood, blood::visible)]
pub fn arithmetic(a: Expr, operator: char, b: Expr) -> Result<Expr, DataFusionError> {
    Ok(match operator {
        '+' => a + b,
        '-' => a - b,
        '*' => a * b,
        '/' => a / b,
        '%' => a % b,
        _ => return Err(DataFusionError::Plan(format!("no operator {}", operator))),
    })
}
