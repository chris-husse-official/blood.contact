//! The little that is needed to read cargo's JSON, which is always well-formed.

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
    let mut strings = Vec::new();
    let mut rest = list.strip_prefix('[').unwrap_or_default();
    while let Some(string) = string(rest) {
        strings.push(string);
        rest = rest[end(rest)..].trim_start_matches([',', ' ', '\n']);
    }
    strings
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
                // Cargo escapes only control characters this way.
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
    fn strings_of_a_list() {
        assert_eq!(strings(r#"["x, y","]",""]"#), ["x, y", "]", ""]);
        assert!(strings("[]").is_empty());
    }
}
