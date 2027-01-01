//! Tokens of Rust and of Blood, as far as counting needs them: words, marks and literals, without comments.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Word,
    Text,
    Number,
    Mark,
}

#[derive(Clone, Copy, Debug)]
pub struct Token<'a> {
    pub kind: Kind,
    /// A string literal with its quotes. A mark is one character.
    pub text: &'a str,
    pub line: usize,
}

impl Token<'_> {
    pub fn is(&self, text: &str) -> bool {
        self.kind != Kind::Text && self.text == text
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    Blood,
}

pub fn lex(source: &str, language: Language) -> Vec<Token<'_>> {
    let mut lexer = Lexer { source, at: 0, line: 1, language, tokens: Vec::new() };
    while lexer.at < source.len() {
        lexer.token();
    }
    lexer.tokens
}

struct Lexer<'a> {
    source: &'a str,
    at: usize,
    line: usize,
    language: Language,
    tokens: Vec<Token<'a>>,
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.source[self.at..]
    }

    /// Goes on by `len` bytes, or to the end.
    fn skip(&mut self, len: usize) -> &'a str {
        let text = &self.rest()[..len.min(self.rest().len())];
        self.line += text.matches('\n').count();
        self.at += text.len();
        text
    }

    fn push(&mut self, kind: Kind, len: usize) {
        let line = self.line;
        let text = self.skip(len);
        self.tokens.push(Token { kind, text, line });
    }

    fn token(&mut self) {
        let rest = self.rest();
        let first = rest.chars().next().unwrap();
        if first.is_whitespace() {
            self.skip(first.len_utf8());
        } else if rest.starts_with("//") {
            self.skip(rest.find('\n').unwrap_or(rest.len()));
        } else if rest.starts_with("/*") && self.language == Language::Rust {
            self.skip(block_comment(rest));
        } else if let Some(len) = self.string(rest) {
            self.push(Kind::Text, len);
        } else if first == '\'' {
            match quoted_char(rest) {
                Some(len) => self.push(Kind::Text, len),
                // A lifetime: the mark, and then its name as a word.
                None => self.push(Kind::Mark, 1),
            }
        } else if first == '_' || first.is_alphabetic() {
            let raw = if rest.starts_with("r#") { 2 } else { 0 };
            self.push(Kind::Word, raw + word(&rest[raw..]));
        } else if first.is_ascii_digit() {
            self.push(Kind::Number, number(rest));
        } else {
            self.push(Kind::Mark, first.len_utf8());
        }
    }

    /// The length of the string literal that `rest` starts with.
    fn string(&self, rest: &str) -> Option<usize> {
        let prefix = ["br", "cr", "r", "b", "c", ""].into_iter().find(|p| {
            rest.strip_prefix(p).is_some_and(|after| {
                let after = if p.ends_with('r') { after.trim_start_matches('#') } else { after };
                after.starts_with('"')
            })
        })?;
        let body = &rest[prefix.len()..];
        if prefix.ends_with('r') {
            let hashes = body.len() - body.trim_start_matches('#').len();
            let end = format!("\"{}", &body[..hashes]);
            let open = hashes + 1;
            return Some(
                prefix.len() + body[open..].find(&end).map_or(body.len(), |at| open + at + end.len()),
            );
        }
        if self.language == Language::Blood && body.starts_with("\"\"\"") {
            return Some(prefix.len() + body[3..].find("\"\"\"").map_or(body.len(), |at| at + 6));
        }
        Some(prefix.len() + text(body, self.language))
    }
}

/// The length of a string from its opening quote. In Blood a `${` starts code, which may have strings of its own.
fn text(source: &str, language: Language) -> usize {
    let mut at = 1;
    while let Some(c) = source[at..].chars().next() {
        match c {
            '\\' => at += 1 + source[at + 1..].chars().next().map_or(0, char::len_utf8),
            '"' => return at + 1,
            '$' if language == Language::Blood && source[at..].starts_with("$$") => at += 2,
            '$' if language == Language::Blood && source[at..].starts_with("${") => at += hole(&source[at..]),
            _ => at += c.len_utf8(),
        }
    }
    source.len()
}

/// The length of `${ .. }`.
fn hole(source: &str) -> usize {
    let (mut at, mut depth) = (2, 1);
    while let Some(c) = source[at..].chars().next() {
        match c {
            '"' => {
                at += text(&source[at..], Language::Blood);
                continue;
            }
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        at += c.len_utf8();
        if depth == 0 {
            return at;
        }
    }
    source.len()
}

fn block_comment(source: &str) -> usize {
    let (mut at, mut depth) = (2, 1);
    while depth > 0 && at < source.len() {
        let rest = &source[at..];
        if rest.starts_with("/*") {
            depth += 1;
            at += 2;
        } else if rest.starts_with("*/") {
            depth -= 1;
            at += 2;
        } else {
            at += rest.chars().next().unwrap().len_utf8();
        }
    }
    at
}

/// The length of a character literal, or `None` for a lifetime.
fn quoted_char(source: &str) -> Option<usize> {
    let mut chars = source.char_indices().skip(1);
    let (at, c) = chars.next()?;
    if c == '\\' {
        // `'\''`, `'\\'`, `'\u{1F}'`
        return source[at + 2..].find('\'').map(|end| at + 2 + end + 1);
    }
    let (end, close) = chars.next()?;
    (close == '\'').then_some(end + 1)
}

fn word(source: &str) -> usize {
    source.find(|c: char| c != '_' && !c.is_alphanumeric()).unwrap_or(source.len())
}

/// A number with its suffix. The dots of `0..3` are no part of it.
fn number(source: &str) -> usize {
    let whole = word(source);
    let fraction =
        source[whole..].strip_prefix('.').filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    whole + fraction.map_or(0, |rest| 1 + word(rest))
}

/// The place behind the bracket that closes the one at `open`.
pub fn closing(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        if token.kind == Kind::Mark {
            match token.text {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                _ => {}
            }
        }
        if depth == 0 {
            return i + 1;
        }
    }
    tokens.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(source: &str, language: Language) -> Vec<&str> {
        lex(source, language).iter().map(|t| t.text).collect()
    }

    #[test]
    fn rust_comments_and_literals_hide_what_is_in_them() {
        let source =
            "a /* assert!( /* x */ ) */ b // assert!\n \"assert!(\\\"\" 'x' '\\'' r#\"assert \" \"# c";
        let found = lex(source, Language::Rust);
        assert_eq!(
            found.iter().filter(|t| t.kind == Kind::Word).map(|t| t.text).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(found.last().unwrap().line, 2);
    }

    #[test]
    fn a_lifetime_is_no_character() {
        assert_eq!(texts("&'a str 'b'", Language::Rust), ["&", "'", "a", "str", "'b'"]);
    }

    #[test]
    fn a_range_is_not_a_fraction() {
        assert_eq!(texts("0..3 1.5f64", Language::Rust), ["0", ".", ".", "3", "1.5f64"]);
    }

    #[test]
    fn code_in_a_text_of_blood_may_have_texts() {
        assert_eq!(texts("\"a ${f(\"}\")} b\" c", Language::Blood), ["\"a ${f(\"}\")} b\"", "c"]);
        assert_eq!(texts("\"$$\" c", Language::Blood), ["\"$$\"", "c"]);
        assert_eq!(texts("\"\"\"\n  \"a\" assert\n\"\"\" c", Language::Blood).len(), 2);
    }

    #[test]
    fn brackets_close() {
        let tokens = lex("f(a, [b, { c }]) d", Language::Rust);
        assert!(tokens[closing(&tokens, 1)].is("d"));
        assert_eq!(closing(&lex("( a", Language::Rust), 0), 2);
    }
}
