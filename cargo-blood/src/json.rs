//! The little that is needed to read JSON that is always well-formed: cargo's, the request that `blood` writes with `std.json`,
//! and what this repository's tools write themselves. And the one way in which they write a string.
//!
//! The driver has this file as a module, too.

/// The value of a member of this object itself. A nested object may use the same key.
pub fn member<'a>(object: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = object.trim_start().strip_prefix('{')?;
    loop {
        rest = rest.trim_start_matches([',', ' ', '\n']);
        let (name, after) = rest.split_at(end(rest));
        let value = after.trim_start().strip_prefix(':')?.trim_start();
        let (value, after) = value.split_at(end(value));
        if string(name)? == key {
            return Some(value);
        }
        rest = after;
    }
}

/// The string that is the value of a member.
pub fn string_member(object: &str, key: &str) -> Option<String> {
    string(member(object, key)?)
}

/// The strings of a list.
pub fn strings(list: &str) -> Vec<String> {
    items(list).into_iter().filter_map(string).collect()
}

/// The values of a list.
pub fn items(list: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut rest = list.strip_prefix('[').unwrap_or_default();
    loop {
        rest = rest.trim_start_matches([',', ' ', '\n']);
        let end = end(rest);
        // At the `]`, or where no value can start.
        if end == 0 {
            return items;
        }
        let (item, after) = rest.split_at(end);
        items.push(item.trim_end());
        rest = after;
    }
}

/// The string at the start of `json`.
fn string(json: &str) -> Option<String> {
    let mut chars = json.strip_prefix('"')?.chars();
    let mut string = String::new();
    loop {
        string.push(match chars.next()? {
            '"' => return Some(string),
            '\\' => match chars.next()? {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'b' => '\u{8}',
                'f' => '\u{c}',
                // Cargo, `std.json` and `quoted` escape only control characters this way, so never a half of a pair.
                'u' => {
                    let code: String = chars.by_ref().take(4).collect();
                    char::from_u32(u32::from_str_radix(&code, 16).ok()?)?
                }
                c => c,
            },
            c => c,
        });
    }
}

/// A text between quotes, as JSON and TOML have it, and Rust if nothing in it is a control character.
pub fn quoted(text: &str) -> String {
    let mut quoted = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => quoted.extend(['\\', c]),
            _ if c.is_control() => quoted += &format!("\\u{:04x}", u32::from(c)),
            _ => quoted.push(c),
        }
    }
    quoted + "\""
}

/// Where the value at the start of `json` ends.
fn end(json: &str) -> usize {
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in json.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '{' | '[' => depth += 1,
            // The end of what a plain value stands in.
            ',' | ':' | '}' | ']' if depth == 0 => return i,
            '}' | ']' => depth -= 1,
            _ => {}
        }
        if depth == 0 && !quoted && matches!(c, '"' | '}' | ']') {
            return i + 1;
        }
    }
    json.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_of_the_object_itself() {
        let json = r#"{"a":{"b":"wrong","c":["}"]},"n":[],"b":"/a \"b\"\\\u000a/é","fresh":true,"last":3}"#;
        assert_eq!(string_member(json, "b").unwrap(), "/a \"b\"\\\n/é");
        assert_eq!(string_member(member(json, "a").unwrap(), "b").unwrap(), "wrong");
        assert_eq!(member(json, "fresh"), Some("true"));
        assert_eq!(member(json, "last"), Some("3"));
        assert_eq!(member(json, "c"), None);
        assert_eq!(string_member(json, "last"), None);
    }

    #[test]
    fn what_is_written_is_read() {
        let text = "/a \"b\"\\\n\u{1}\u{7f}\u{85}/é😀";
        assert_eq!(quoted(text), "\"/a \\\"b\\\"\\\\\\u000a\\u0001\\u007f\\u0085/é😀\"");
        assert_eq!(string(&quoted(text)).unwrap(), text);
        // All that `std.json` escapes, in its way.
        let blood = r#""\b\t\n\f\r\u0000\u000b\u001f\"\\é😀""#;
        assert_eq!(string(blood).unwrap(), "\u{8}\t\n\u{c}\r\0\u{b}\u{1f}\"\\é😀");
    }

    #[test]
    fn strings_of_a_list() {
        assert_eq!(strings(r#"["x, y","]",""]"#), ["x, y", "]", ""]);
        assert!(strings("[]").is_empty());
    }

    #[test]
    fn objects_of_a_list() {
        let list = "[ {\"a\": {\"b\": [1, 2]}, \"c\": \"x\"} ,\n  { \"c\" : \"y\" }\n]";
        let objects = items(list);
        assert_eq!(objects, ["{\"a\": {\"b\": [1, 2]}, \"c\": \"x\"}", "{ \"c\" : \"y\" }"]);
        assert_eq!(member(member(objects[0], "a").unwrap(), "b").map(items).unwrap(), ["1", "2"]);
        assert_eq!(string_member(objects[1], "c").unwrap(), "y");
    }

    #[test]
    fn a_malformed_list_ends() {
        assert_eq!(items("[1, :2]"), ["1"]);
        assert_eq!(items("[1, }"), ["1"]);
    }
}
