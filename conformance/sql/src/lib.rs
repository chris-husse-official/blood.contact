//! `sqlparser`: its whole syntax tree, some hundred types, as Blood's own.

use sqlparser::dialect::{self, Dialect};
use sqlparser::parser::Parser;

/// Blood gets every type that a statement can hold.
#[cfg_attr(blood, blood::expose(data))]
pub use sqlparser::ast::Statement;

#[cfg_attr(blood, blood::expose)]
pub use sqlparser::parser::ParserError;

#[cfg_attr(blood, blood::visible)]
#[derive(Clone, Copy)]
pub enum Sql {
    Generic,
    Ansi,
    Postgres,
    MySql,
    Sqlite,
    DuckDb,
}

impl Sql {
    fn dialect(self) -> &'static dyn Dialect {
        match self {
            Sql::Generic => &dialect::GenericDialect {},
            Sql::Ansi => &dialect::AnsiDialect {},
            Sql::Postgres => &dialect::PostgreSqlDialect {},
            Sql::MySql => &dialect::MySqlDialect {},
            Sql::Sqlite => &dialect::SQLiteDialect {},
            Sql::DuckDb => &dialect::DuckDbDialect {},
        }
    }
}

#[cfg_attr(blood, blood::visible)]
pub fn parse(sql: Sql, text: &str) -> Result<Vec<Statement>, ParserError> {
    Parser::parse_sql(sql.dialect(), text)
}

#[cfg_attr(blood, blood::visible)]
pub fn to_sql(statement: &Statement) -> String {
    statement.to_string()
}

/// How the tree looks to Rust, to compare it with what Blood has given back.
#[cfg_attr(blood, blood::visible)]
pub fn debug(statements: &[Statement]) -> String {
    format!("{statements:?}")
}

#[cfg_attr(blood, blood::visible)]
pub fn oracle_debug(sql: Sql, text: &str) -> Result<String, ParserError> {
    Parser::parse_sql(sql.dialect(), text).map(|statements| format!("{statements:?}"))
}
