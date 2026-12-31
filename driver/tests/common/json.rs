//! A reader for the view, written apart from the code that writes it. It panics on anything that is not JSON.

use std::ops::Index;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(u64),
    String(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(text: &str) -> Json {
        let mut rest = text;
        let value = value(&mut rest);
        assert_eq!(rest.trim(), "", "text after the end");
        value
    }

    pub fn str(&self) -> &str {
        let Json::String(s) = self else { panic!("not a string: {self:?}") };
        s
    }

    pub fn list(&self) -> &[Json] {
        let Json::List(l) = self else { panic!("not a list: {self:?}") };
        l
    }

    pub fn keys(&self) -> Vec<&str> {
        let Json::Object(o) = self else { panic!("not an object: {self:?}") };
        o.iter().map(|(k, _)| k.as_str()).collect()
    }

    /// The entry of this list whose `key` is `name`.
    pub fn find(&self, key: &str, name: &str) -> &Json {
        let found = self.list().iter().find(|e| matches!(&e[key], Json::String(s) if s == name));
        found.unwrap_or_else(|| panic!("no {key} `{name}` in {self:?}"))
    }
}

impl Index<&str> for Json {
    type Output = Json;
    fn index(&self, key: &str) -> &Json {
        let Json::Object(o) = self else { panic!("not an object: {self:?}") };
        &o.iter().find(|(k, _)| k == key).unwrap_or_else(|| panic!("no `{key}` in {self:?}")).1
    }
}

fn eat(rest: &mut &str, token: &str) -> bool {
    let found = rest.trim_start().strip_prefix(token);
    found.inspect(|after| *rest = after).is_some()
}

fn expect(rest: &mut &str, token: &str) {
    assert!(eat(rest, token), "expected {token} at {rest}");
}

/// What stands between `open`, which is already read, and `close`.
fn separated<T>(rest: &mut &str, close: &str, item: impl Fn(&mut &str) -> T) -> Vec<T> {
    let mut items = Vec::new();
    if !eat(rest, close) {
        items.push(item(rest));
        while eat(rest, ",") {
            items.push(item(rest));
        }
        expect(rest, close);
    }
    items
}

fn value(rest: &mut &str) -> Json {
    if eat(rest, "null") {
        Json::Null
    } else if eat(rest, "true") {
        Json::Bool(true)
    } else if eat(rest, "false") {
        Json::Bool(false)
    } else if eat(rest, "[") {
        Json::List(separated(rest, "]", value))
    } else if eat(rest, "{") {
        let members = separated(rest, "}", |rest| {
            let key = string(rest);
            expect(rest, ":");
            (key, value(rest))
        });
        for (i, (key, _)) in members.iter().enumerate() {
            assert!(members[..i].iter().all(|(k, _)| k != key), "`{key}` twice");
        }
        Json::Object(members)
    } else if rest.trim_start().starts_with('"') {
        Json::String(string(rest))
    } else {
        *rest = rest.trim_start();
        let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let (number, after) = rest.split_at(end);
        *rest = after;
        Json::Number(number.parse().unwrap_or_else(|_| panic!("no value at {number}{after}")))
    }
}

fn string(rest: &mut &str) -> String {
    expect(rest, "\"");
    let (mut text, mut chars) = (String::new(), rest.chars());
    loop {
        match chars.next().expect("a string ends") {
            '"' => break,
            '\\' => match chars.next().expect("a string ends") {
                c @ ('"' | '\\' | '/') => text.push(c),
                'u' => {
                    let code: String = chars.by_ref().take(4).collect();
                    text.push(char::from_u32(u32::from_str_radix(&code, 16).unwrap()).unwrap());
                }
                c => panic!("unknown escape \\{c}"),
            },
            c => {
                assert!(!c.is_control(), "a control character in a string");
                text.push(c);
            }
        }
    }
    *rest = chars.as_str();
    text
}
