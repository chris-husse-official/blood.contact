"""Code as HTML, in the colours of the page. site_data.py calls it for each section that the site shows.

The classes: `tk-k` a word of the language, `tk-t` a type, `tk-f` a function that is called, `tk-s` a string, `tk-n` a number,
`tk-a` an attribute, `tk-p` a sign, `tk-c` a comment, `rust-life` a lifetime. Names have none.
"""
import html
import re
from collections.abc import Mapping, Sequence
from pathlib import Path

# One line that somebody types into PowerShell has the same signs, strings and comments.
LANGUAGES = {".blood": "blood", ".rs": "rust", ".sh": "sh", ".ps1": "sh"}
WORDS = {
    "blood": """as assert async await break catch comptime const continue defer effect else enum extend fails false fn for if implement in is
        let loop match move mut namespace needs priv provide pub return service struct test trait true try type use while yield""",
    "rust": """as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref
        return self static struct super trait true type unsafe use where while""",
}
WORDS = {language: set(words.split()) for language, words in WORDS.items()}
PRIMITIVE = re.compile(r"(?:[iu](?:8|16|32|64|128|size)|f(?:32|64)|bool|char|str)\Z")
# What begins a token of Blood or Rust, the first that fits. The ends of `string` and `comment` are found by hand.
TOKEN = re.compile(r"""
    (?P<space>\s+) | (?P<comment>//[^\n]*|/\*) | (?P<raw>b?r(?P<hashes>\#*)") | (?P<string>b?\"""|b?")
  | (?P<letter>b?'(?:\\[^\n][^'\n]*|[^\\'\n])') | (?P<life>'[A-Za-z_]\w*) | (?P<attribute>@[A-Za-z_]\w*)
  | (?P<number>\d(?:\w|\.\d)*) | (?P<word>[^\W\d]\w*) | (?P<sign>.)
""", re.X)
SHELL = re.compile(r"""(?P<space>\s+) | (?P<comment>(?<!\S)\#[^\n]*) | (?P<string>'[^']*'|"(?:\\.|[^"\\])*") | (?P<sign>[|&;<>()]) | (?P<word>\\.|[^\s'"|&;<>()\\]+|.)""", re.X | re.S)


def _string_end(text: str, at: int, quote: str) -> int:
    """Where a string ends whose inside begins at `at`. `${` in it begins code, which can have strings of its own."""
    while at < len(text):
        if text.startswith(quote, at):
            return at + len(quote)
        if text[at] == "\\" or text.startswith("$$", at):
            at += 2
        elif text.startswith("${", at):
            at, depth = at + 2, 1
            while at < len(text) and depth:
                kind, _, end = _token(text, at, "blood")
                depth += (text[at] == "{") - (text[at] == "}") if kind == "sign" else 0
                at = end
        else:
            at += 1
    return len(text)


def _token(text: str, at: int, language: str) -> tuple[str, int, int]:
    if language == "text":
        return "word", at, len(text)
    if language == "sh":
        found = SHELL.match(text, at)
        return found.lastgroup, at, found.end()
    found = TOKEN.match(text, at)
    kind, end = found.lastgroup, found.end()
    if kind == "raw":
        close = text.find('"' + found["hashes"], end)
        return "string", at, len(text) if close < 0 else close + 1 + len(found["hashes"])
    if kind == "string":
        quote = found[0].lstrip("b")
        if language == "blood":
            return kind, at, _string_end(text, end, quote)
        found = re.compile(r'(?:\\.|[^"\\])*"?', re.S).match(text, end)
        return kind, at, found.end()
    if found[0] == "/*":
        close = text.find("*/", end)
        return kind, at, len(text) if close < 0 else close + 2
    return "string" if kind == "letter" else kind, at, end


def tokens(text: str, language: str) -> list[tuple[str, int, int]]:
    """The kind, begin and end of each token: comment, string, number, word, attribute, life, sign. No space."""
    found, at = [], 0
    while at < len(text):
        token = _token(text, at, language)
        at = token[2]
        if token[0] != "space":
            found.append(token)
    return found


def _classes(text: str, language: str) -> list[str]:
    """The class of each letter. What is between two tokens of one class on one line has it too."""
    classes, found = [""] * len(text), tokens(text, language)
    fixed = {"comment": "tk-c", "string": "tk-s", "number": "tk-n", "attribute": "tk-a", "sign": "tk-p", "life": "rust-life"}
    said = [text[begin:end] for _, begin, end in found] + [""]
    last, attribute = ("", 0), 0
    for i, (kind, begin, end) in enumerate(found):
        name, before = fixed.get(kind, ""), said[i - 1] if i else ""
        if language == "rust" and said[i] == "[" and (before == "#" or attribute):
            attribute += 1
        elif attribute and said[i] == "]":
            attribute -= 1
        if kind == "word" and language in WORDS:
            if said[i] in WORDS[language] and before != ".":
                name = "tk-k"
            elif said[i][0].isupper() or PRIMITIVE.match(said[i]):
                name = "tk-t"
            # In Rust neither the name that `fn` gives nor what an attribute has is a call.
            elif said[i + 1] == "(" and not (language == "rust" and (attribute or before == "fn")):
                name = "tk-f"
        classes[begin:end] = [name] * (end - begin)
        if name and name == last[0] and "\n" not in text[last[1]:begin]:
            classes[last[1]:begin] = [name] * (begin - last[1])
        last = (name, end)
    return classes


def rows(lines: Sequence[str], language: str, parts: Mapping[str, tuple[int, int, int]] = {}) -> list[str]:
    """The HTML of each line. A part, (line, from, to), is a `<span data-part="its name">`, and one with the name `mark` a `<mark>`."""
    made, start, classes = [], 0, _classes("\n".join(lines), language)
    for number, line in enumerate(lines):
        inside = {name: (begin, end) for name, (at, begin, end) in parts.items() if at == number}
        made.append(_html(line, classes[start:start + len(line)], inside))
        start += len(line) + 1
    return made


def piece(lines: Sequence[str], language: str, part: tuple[int, int, int]) -> str:
    """The HTML of one part alone, in the colours that it has among its lines."""
    at, begin, end = part
    start = sum(len(line) + 1 for line in lines[:at])
    return _html(lines[at][begin:end], _classes("\n".join(lines), language)[start + begin:start + end], {})


def _html(line: str, classes: list[str], parts: Mapping[str, tuple[int, int]]) -> str:
    # The outer one of two that begin together comes first.
    inside = sorted(((begin, -end, name) for name, (begin, end) in parts.items()))
    edges = {0, len(line)} | {edge for part in parts.values() for edge in part}
    edges = sorted(edges | {i for i in range(1, len(line)) if classes[i] != classes[i - 1]})
    out, ends = [], []
    for begin, end in zip(edges, edges[1:]):
        while inside and inside[0][0] == begin:
            _, until, name = inside.pop(0)
            out.append("<mark>" if name == "mark" else f'<span data-part="{name}">')
            ends.append((-until, "</mark>" if name == "mark" else "</span>"))
        text = html.escape(line[begin:end], quote=False)
        out.append(f'<span class="{classes[begin]}">{text}</span>' if classes[begin] else text)
        while ends and ends[-1][0] == end:
            out.append(ends.pop()[1])
    return "".join(out)


def language_of(path: Path) -> str:
    return LANGUAGES.get(path.suffix, "text")
