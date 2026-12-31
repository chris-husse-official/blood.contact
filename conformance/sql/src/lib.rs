//! `sqlparser`: its whole syntax tree, some hundred types, as Blood's own.

use sqlparser::ast::{Expr, Query, SelectItem, SetExpr};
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

/// `SELECT (SELECT (.. 1))`, deeper than the parser would go.
#[cfg_attr(blood, blood::visible)]
pub fn nested(levels: usize) -> Statement {
    let mut query = select_one();
    for _ in 1..levels {
        let mut outer = select_one();
        *item(&mut outer) = Expr::Subquery(query);
        query = outer;
    }
    Statement::Query(query)
}

#[cfg_attr(blood, blood::visible)]
pub fn levels(mut statement: Statement) -> usize {
    let Statement::Query(query) = &mut statement else { return 0 };
    let (mut query, mut levels) = (query, 1);
    while let Expr::Subquery(inner) = item(query) {
        (query, levels) = (inner, levels + 1);
    }
    levels
}

fn select_one() -> Box<Query> {
    let mut all = Parser::parse_sql(&dialect::GenericDialect {}, "SELECT 1").expect("valid");
    let Some(Statement::Query(query)) = all.pop() else { unreachable!("it is a query") };
    query
}

/// The first expression that the query selects.
fn item(query: &mut Query) -> &mut Expr {
    let SetExpr::Select(select) = &mut *query.body else { unreachable!("made by `select_one`") };
    let [SelectItem::UnnamedExpr(expression)] = &mut select.projection[..] else {
        unreachable!("made by `select_one`")
    };
    expression
}
