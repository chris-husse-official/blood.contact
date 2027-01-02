//! Values that Blood holds itself: what is in a table, by column and by row.

use crate::RecordBatch;
use serde::de::DeserializeOwned;
use std::sync::Arc;
use upstream::arrow::array::*;
use upstream::arrow::compute::cast;
use upstream::arrow::datatypes::{DataType, Field, Int64Type, Schema, TimeUnit};
use upstream::common::ScalarValue;
use upstream::error::DataFusionError;

/// The types of columns that have a type in Blood. Others are turned into the nearest one.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Int,
    UInt,
    Float,
    Text,
    /// Microseconds since 1970.
    Time,
    Bytes,
}

/// A column: one list for all of it, so that a long one is no work for each value.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Bool(Vec<Option<bool>>),
    Int(Vec<Option<i64>>),
    UInt(Vec<Option<u64>>),
    Float(Vec<Option<f64>>),
    Text(Vec<Option<String>>),
    Time(Vec<Option<i64>>),
    Bytes(Vec<Option<Vec<u8>>>),
}

/// One value.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Text(String),
    Time(i64),
    Bytes(Vec<u8>),
}

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Debug)]
pub struct Column {
    pub name: String,
    /// The name that Arrow has for the type.
    pub kind: String,
    pub is_nullable: bool,
}

impl Kind {
    pub(crate) fn of(self) -> DataType {
        match self {
            Kind::Bool => DataType::Boolean,
            Kind::Int => DataType::Int64,
            Kind::UInt => DataType::UInt64,
            Kind::Float => DataType::Float64,
            Kind::Text => DataType::Utf8,
            Kind::Time => DataType::Timestamp(TimeUnit::Microsecond, None),
            Kind::Bytes => DataType::Binary,
        }
    }

    fn nearest(of: &DataType) -> Kind {
        use DataType::*;
        match of {
            Boolean => Kind::Bool,
            Int8 | Int16 | Int32 | Int64 => Kind::Int,
            UInt8 | UInt16 | UInt32 | UInt64 => Kind::UInt,
            Float16 | Float32 | Float64 | Decimal32(..) | Decimal64(..) | Decimal128(..) | Decimal256(..) => Kind::Float,
            Date32 | Date64 | Timestamp(..) => Kind::Time,
            Binary | LargeBinary | BinaryView | FixedSizeBinary(_) => Kind::Bytes,
            _ => Kind::Text,
        }
    }
}

impl Values {
    pub(crate) fn from_arrow(column: &dyn Array) -> Result<Values, DataFusionError> {
        let kind = Kind::nearest(column.data_type());
        let column = cast(column, &kind.of())?;
        Ok(match kind {
            Kind::Bool => Values::Bool(column.as_boolean().iter().collect()),
            Kind::Int => Values::Int(column.as_primitive::<Int64Type>().iter().collect()),
            Kind::UInt => Values::UInt(column.as_any().downcast_ref::<UInt64Array>().expect("the type of the cast").iter().collect()),
            Kind::Float => Values::Float(column.as_any().downcast_ref::<Float64Array>().expect("the type of the cast").iter().collect()),
            Kind::Text => Values::Text(column.as_string::<i32>().iter().map(|x| x.map(str::to_owned)).collect()),
            Kind::Time => {
                let all = column.as_any().downcast_ref::<TimestampMicrosecondArray>().expect("the type of the cast");
                Values::Time(all.iter().collect())
            }
            Kind::Bytes => Values::Bytes(column.as_binary::<i32>().iter().map(|x| x.map(<[u8]>::to_vec)).collect()),
        })
    }

    pub(crate) fn into_arrow(self) -> ArrayRef {
        match self {
            Values::Bool(all) => Arc::new(BooleanArray::from(all)),
            Values::Int(all) => Arc::new(Int64Array::from(all)),
            Values::UInt(all) => Arc::new(UInt64Array::from(all)),
            Values::Float(all) => Arc::new(Float64Array::from(all)),
            Values::Text(all) => Arc::new(StringArray::from(all)),
            Values::Time(all) => Arc::new(TimestampMicrosecondArray::from(all)),
            Values::Bytes(all) => Arc::new(all.iter().map(|x| x.as_deref()).collect::<BinaryArray>()),
        }
    }

    fn at(&self, i: usize) -> Value {
        fn or_null<T: Clone>(of: &Option<T>, make: impl Fn(T) -> Value) -> Value {
            of.clone().map_or(Value::Null, make)
        }
        match self {
            Values::Bool(all) => or_null(&all[i], Value::Bool),
            Values::Int(all) => or_null(&all[i], Value::Int),
            Values::UInt(all) => or_null(&all[i], Value::UInt),
            Values::Float(all) => or_null(&all[i], Value::Float),
            Values::Text(all) => or_null(&all[i], Value::Text),
            Values::Time(all) => or_null(&all[i], Value::Time),
            Values::Bytes(all) => or_null(&all[i], Value::Bytes),
        }
    }
}

impl From<Value> for ScalarValue {
    fn from(value: Value) -> ScalarValue {
        match value {
            Value::Null => ScalarValue::Null,
            Value::Bool(x) => x.into(),
            Value::Int(x) => x.into(),
            Value::UInt(x) => x.into(),
            Value::Float(x) => x.into(),
            Value::Text(x) => ScalarValue::Utf8(Some(x)),
            Value::Time(x) => ScalarValue::TimestampMicrosecond(Some(x), None),
            Value::Bytes(x) => ScalarValue::Binary(Some(x)),
        }
    }
}

/// A table in memory, each column by its name.
///
/// By hand: other-instances.
#[cfg_attr(blood, blood::visible)]
pub fn record_batch(columns: Vec<(String, Values)>) -> Result<RecordBatch, DataFusionError> {
    let (fields, arrays): (Vec<_>, Vec<_>) = columns
        .into_iter()
        .map(|(name, values)| {
            let array = values.into_arrow();
            (Field::new(name, array.data_type().clone(), true), array)
        })
        .unzip();
    Ok(RecordBatch::try_new(Arc::new(Schema::new(fields)), arrays)?)
}

/// What a query gives: its rows in pieces.
#[cfg_attr(blood, blood::expose(methods = [len, pop, piece, num_rows, columns, column, rows, pretty], traits = [Rows]))]
pub type Batches = Vec<RecordBatch>;

/// What a program asks of all pieces together.
pub trait Rows {
    fn piece(&self, i: usize) -> Option<&RecordBatch>;
    fn num_rows(&self) -> usize;
    /// The names and types of the columns. No piece, no columns.
    fn columns(&self) -> Vec<Column>;
    /// The whole column, from all pieces.
    fn column(&self, name: &str) -> Result<Values, DataFusionError>;
    fn rows(&self) -> Result<Vec<Vec<Value>>, DataFusionError>;
    /// As a table of text.
    fn pretty(&self) -> Result<String, DataFusionError>;
}

impl Rows for Batches {
    fn piece(&self, i: usize) -> Option<&RecordBatch> {
        self.get(i)
    }

    fn num_rows(&self) -> usize {
        self.iter().map(RecordBatch::num_rows).sum()
    }

    fn columns(&self) -> Vec<Column> {
        self.first().map(columns_of).unwrap_or_default()
    }

    fn column(&self, name: &str) -> Result<Values, DataFusionError> {
        let parts: Vec<&dyn Array> = self.iter().filter_map(|b| b.column_by_name(name)).map(|c| c.as_ref()).collect();
        if parts.is_empty() {
            return Err(DataFusionError::Plan(format!("no column {name}")));
        }
        Values::from_arrow(&upstream::arrow::compute::concat(&parts)?)
    }

    fn rows(&self) -> Result<Vec<Vec<Value>>, DataFusionError> {
        let mut rows = Vec::with_capacity(self.num_rows());
        for batch in self {
            let columns: Result<Vec<Values>, _> = batch.columns().iter().map(|c| Values::from_arrow(c)).collect();
            let columns = columns?;
            rows.extend((0..batch.num_rows()).map(|i| columns.iter().map(|c| c.at(i)).collect::<Vec<_>>()));
        }
        Ok(rows)
    }

    fn pretty(&self) -> Result<String, DataFusionError> {
        Ok(upstream::arrow::util::pretty::pretty_format_batches(self)?.to_string())
    }
}

/// The names and types of the columns of one piece.
#[cfg_attr(blood, blood::visible)]
pub fn columns_of(batch: &RecordBatch) -> Vec<Column> {
    let about = |f: &Arc<Field>| Column { name: f.name().clone(), kind: f.data_type().to_string(), is_nullable: f.is_nullable() };
    batch.schema().fields().iter().map(about).collect()
}

/// Each row as a value that has a field for each column, through serde.
#[cfg_attr(blood, blood::visible)]
pub fn rows_of<T: DeserializeOwned>(batches: &Batches) -> Result<Vec<T>, String> {
    let names = batches.columns();
    let rows = batches.rows().map_err(|e| e.to_string())?;
    let json = |value| match value {
        Value::Null => serde_json::Value::Null,
        Value::Bool(x) => x.into(),
        Value::Int(x) | Value::Time(x) => x.into(),
        Value::UInt(x) => x.into(),
        Value::Float(x) => x.into(),
        Value::Text(x) => x.into(),
        Value::Bytes(x) => x.into(),
    };
    let row = |values: Vec<Value>| names.iter().map(|c| c.name.clone()).zip(values.into_iter().map(json)).collect();
    // `collect` into a `Result` of a list may use the room of the list that it comes from, and keeps the address of code for that.
    let mut made = Vec::with_capacity(rows.len());
    for values in rows {
        made.push(serde_json::from_value(serde_json::Value::Object(row(values))).map_err(|e| e.to_string())?);
    }
    Ok(made)
}


#[cfg_attr(blood, blood::expose(as = Failure))]
pub use upstream::error::DataFusionError as Error;

/// What a program tells apart. What the crate adds on the way (`Context`, `Diagnostic`) is not its own kind.
#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    Sql,
    Plan,
    Schema,
    Execution,
    NotImplemented,
    Arrow,
    Parquet,
    Io,
    ObjectStore,
    ResourcesExhausted,
    Internal,
    External,
    Other,
}

#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct Failure {
    pub kind: FailureKind,
    pub message: String,
}

impl From<&DataFusionError> for Failure {
    fn from(e: &DataFusionError) -> Failure {
        let kind = match e.find_root() {
            DataFusionError::SQL(..) => FailureKind::Sql,
            DataFusionError::Plan(_) | DataFusionError::Configuration(_) => FailureKind::Plan,
            DataFusionError::SchemaError(..) => FailureKind::Schema,
            DataFusionError::Execution(_) | DataFusionError::ExecutionJoin(_) => FailureKind::Execution,
            DataFusionError::NotImplemented(_) => FailureKind::NotImplemented,
            DataFusionError::ArrowError(..) => FailureKind::Arrow,
            DataFusionError::ParquetError(_) => FailureKind::Parquet,
            DataFusionError::IoError(_) => FailureKind::Io,
            DataFusionError::ObjectStore(_) => FailureKind::ObjectStore,
            DataFusionError::ResourcesExhausted(_) => FailureKind::ResourcesExhausted,
            DataFusionError::Internal(_) => FailureKind::Internal,
            DataFusionError::External(_) => FailureKind::External,
            _ => FailureKind::Other,
        };
        Failure { kind, message: e.to_string() }
    }
}

#[cfg_attr(blood, blood::expose(as = TableName))]
pub use upstream::common::TableReference;

/// The name of a table as SQL writes it: `sales`, or `schema.sales`.
#[cfg_attr(blood, blood::visible(data))]
#[derive(Clone, Debug)]
pub struct TableName {
    pub name: String,
}

impl From<&TableReference> for TableName {
    fn from(t: &TableReference) -> TableName {
        TableName { name: t.to_string() }
    }
}

impl From<TableName> for TableReference {
    fn from(t: TableName) -> TableReference {
        TableReference::parse_str(&t.name)
    }
}
