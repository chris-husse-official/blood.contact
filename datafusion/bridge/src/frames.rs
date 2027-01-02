//! What a session reads, and data frames where a list of expressions or an option of a borrow is needed.

use crate::*;
use upstream::error::DataFusionError;
use upstream::logical_expr::ScalarUDF;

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
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn call(ctx: &SessionContext, name: &str, args: Exprs) -> Result<Expr, DataFusionError> {
    use upstream::execution::FunctionRegistry;
    if let Ok(function) = ctx.udf(name) {
        return Ok(ScalarUDF::call(&function, args));
    }
    Ok(ctx.udaf(name)?.call(args))
}
