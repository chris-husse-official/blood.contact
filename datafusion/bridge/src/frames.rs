//! What a session reads, and data frames where a list of expressions or an option of a borrow is needed.

use crate::*;
use upstream::error::DataFusionError;
use upstream::logical_expr::ScalarUDF;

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
/// By hand: other-instances.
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
    frame.sort(by.iter().map(|(name, ascending)| ident(name).sort(*ascending, false)).collect())
}

/// By hand: other-instances.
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
