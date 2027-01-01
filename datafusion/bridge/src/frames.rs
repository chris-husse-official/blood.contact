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

/// `frame.with_param_values(..)` for the `$1`, `$2` of a query.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn with_values(frame: DataFrame, values: Vec<Value>) -> Result<DataFrame, DataFusionError> {
    let values: Vec<upstream::common::ScalarValue> = values.into_iter().map(Into::into).collect();
    frame.with_param_values(values)
}

/// A list of expressions: `let list = Exprs.new()`, `list.push(expr)`.
#[cfg_attr(blood, blood::expose(methods = [new, push, len]))]
pub type Exprs = Vec<Expr>;
/// What `sort` takes: `expr.sort(ascending, nulls_first)` for each column.
#[cfg_attr(blood, blood::expose(methods = [new, push, len]))]
pub type SortExprs = Vec<SortExpr>;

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
        return Ok(ScalarUDF::call(&function, args));
    }
    Ok(ctx.udaf(name)?.call(args))
}
