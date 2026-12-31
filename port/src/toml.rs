//! The part of TOML that the files of a port use: tables, lists of tables, and texts, lists of texts and whole numbers.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(u64),
    List(Vec<String>),
}

#[derive(Debug, Default)]
pub struct Table {
    /// `a` for `[a]`, `[[a]]` and what stands before the first header has the name ``.
    pub name: String,
    pub line: usize,
    pub values: BTreeMap<String, Value>,
}

impl Table {
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.values.get(key) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    pub fn list(&self, key: &str) -> &[String] {
        match self.values.get(key) {
            Some(Value::List(list)) => list,
            _ => &[],
        }
    }
}

/// The tables in their order. An error starts with the line.
pub fn parse(source: &str) -> Result<Vec<Table>, String> {
    let mut tables = vec![Table::default()];
    let mut lines = source.lines().enumerate();
    while let Some((i, line)) = lines.next() {
        let number = i + 1;
        let line = without_comment(line);
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            let name =
                name.trim_start_matches('[').trim_end_matches(']').trim().trim_matches('"').to_string();
            tables.push(Table { name, line: number, values: BTreeMap::new() });
            continue;
        }
        let (key, value) =
            line.split_once('=').ok_or(format!("line {number}: neither a header nor `key = value`"))?;
        let mut value = value.trim().to_string();
        // A list may take several lines.
        while value.starts_with('[') && !value.ends_with(']') {
            let (_, more) = lines.next().ok_or(format!("line {number}: the list has no end"))?;
            value.push_str(without_comment(more));
        }
        let key = key.trim().to_string();
        let value = parse_value(&value)
            .ok_or(format!("line {number}: `{key}` is no text, number or list of texts"))?;
        if tables.last_mut().unwrap().values.insert(key.clone(), value).is_some() {
            return Err(format!("line {number}: `{key}` is there twice"));
        }
    }
    Ok(tables)
}

fn without_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        match c {
            '"' if !escaped => quoted = !quoted,
            '#' if !quoted => return line[..at].trim(),
            _ => {}
        }
        escaped = quoted && c == '\\' && !escaped;
    }
    line.trim()
}

fn parse_value(text: &str) -> Option<Value> {
    if let Some(inner) = text.strip_prefix('[') {
        let mut rest = inner.strip_suffix(']')?.trim();
        let mut list = Vec::new();
        while !rest.is_empty() {
            let (item, after) = parse_text(rest)?;
            list.push(item);
            let after = after.trim_start();
            rest = after.strip_prefix(',').or(after.is_empty().then_some(""))?.trim_start();
        }
        return Some(Value::List(list));
    }
    if text.starts_with('"') {
        let (text, rest) = parse_text(text)?;
        return rest.is_empty().then_some(Value::Text(text));
    }
    text.parse().ok().map(Value::Number)
}

/// The text at the start, and what follows it.
fn parse_text(source: &str) -> Option<(String, &str)> {
    let mut chars = source.strip_prefix('"')?.char_indices();
    let mut text = String::new();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => return Some((text, &source[at + 2..])),
            '\\' => text.push(match chars.next()?.1 {
                'n' => '\n',
                't' => '\t',
                c @ ('"' | '\\') => c,
                _ => return None,
            }),
            c => text.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_and_values() {
        let source =
            "a = \"x # \\\"y\\\"\" # note\n[[t]]\nn = 3\nl = [\n  \"p, q\", # one\n  \"r\",\n]\n[u]\n";
        let tables = parse(source).unwrap();
        assert_eq!(tables.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["", "t", "u"]);
        assert_eq!(tables[0].text("a"), Some("x # \"y\""));
        assert_eq!(tables[1].values["n"], Value::Number(3));
        assert_eq!(tables[1].list("l"), ["p, q", "r"]);
        assert_eq!(tables[1].line, 2);
    }

    #[test]
    fn mistakes_have_a_line() {
        for (source, said) in [
            ("a = \"x\"\na = \"y\"", "line 2: `a` is there twice"),
            ("a", "line 1: neither a header nor `key = value`"),
            ("a = [\"x\"", "line 1: the list has no end"),
            ("a = yes", "line 1: `a` is no text, number or list of texts"),
        ] {
            assert_eq!(parse(source).unwrap_err(), said);
        }
    }
}
