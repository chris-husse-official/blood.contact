//! Functions of Blood's in SQL.

use crate::*;
use std::sync::Arc;
use upstream::arrow::array::Array;
use upstream::error::DataFusionError;
use upstream::logical_expr::{ColumnarValue, ScalarFunctionImplementation};

/// A function that gets whole columns and gives one, all of the same length. It is called for each piece of a table, and
/// from several threads at once.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn register_udf(
    ctx: &SessionContext,
    name: &str,
    takes: Vec<Kind>,
    gives: Kind,
    volatility: Volatility,
    f: impl Fn(Vec<Values>) -> Result<Values, String> + Send + Sync + 'static,
) {
    let call: ScalarFunctionImplementation = Arc::new(move |args: &[ColumnarValue]| {
        let rows = args.iter().find_map(|a| if let ColumnarValue::Array(a) = a { Some(a.len()) } else { None });
        let columns: Result<Vec<Values>, _> = ColumnarValue::values_to_arrays(args)?.iter().map(|a| Values::from_arrow(a)).collect();
        let result = f(columns?).map_err(DataFusionError::Execution)?.into_arrow();
        let want = rows.unwrap_or(1);
        if result.len() != want || *result.data_type() != gives.of() {
            return Err(DataFusionError::Execution(format!("the function gives {} values of {} for {want} of {}", result.len(), result.data_type(), gives.of())));
        }
        Ok(ColumnarValue::Array(result))
    });
    let takes = takes.into_iter().map(Kind::of).collect();
    ctx.register_udf(upstream::logical_expr::create_udf(name, takes, gives.of(), volatility, call));
}
