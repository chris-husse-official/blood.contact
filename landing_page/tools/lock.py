"""The lock of the references: each piece of code that the site shows was read by somebody together with the text beside it.

    python3 -I landing_page/tools/lock.py check                       build.sh and `just check`: stops if anything is open
    just site-review                                                  shows all that is open, and the command to accept it
    just site-accept '<reference>' "<why the text fits the code>"     writes one entry of references.lock

The text that stands with a reference is marked in the site's source, in each file that uses it. One text can stand with more than one
reference, and a reference can have more than one text:

    // beside: examples/borrowing/src/main.blood#call
    v.text("the view borrows x without copying its five bytes.")
    // beside: end

An entry is open again when the code or the text has changed. Both are compared as they are shown: the code without its markers, and the
text with all white space made equal.

It also looks for code that comes onto the page without a reference. What may do so is in ALLOWED, with the reason.
"""
import difflib
import hashlib
import json
import re
import shlex
import subprocess
import sys
import tempfile
import tomllib
from collections.abc import Iterator
from dataclasses import asdict, dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from colour import tokens  # noqa: E402
from sections import SiteError  # noqa: E402
from site_data import Shown, looked_up, read, site_files  # noqa: E402

LOCK = "landing_page/references.lock"
HEAD = """# Each piece of code that the website shows, and why the text beside it fits. `just site-accept` writes it, one entry at a time, after
# somebody has read both. The build stops when `code` or `text` has another hash: landing_page/tools/lock.py says more.
"""
HASH, COMMIT = re.compile(r"[0-9a-f]{64}"), re.compile(r"[0-9a-f]{40}")


@dataclass(frozen=True)
class Allowed:
    """Pieces of one file that may put something like code onto the page. White space and comments in them do not matter."""
    file: str
    reason: str
    texts: tuple[str, ...]


ALLOWED = (
    # For good.
    Allowed("landing_page/app/code.blood", "the two functions that draw code: what they get is cut out of a tested file by site_data.py", (
        r'v.raw_html(web.SafeHtml.raw_trusted(code_data_rows(at, parts)))',
        r'v.raw_html(web.SafeHtml.raw_trusted(code_data_part(at, part)))',
    )),
    Allowed("landing_page/app/ex_derives.blood", "the name of one crate, in a sentence", (
        r'v.code { v => v.text("serde_json") }',
    )),
    Allowed("landing_page/app/ex_live.blood", "the name of one crate, in a sentence", (
        r'v.code { v => v.text("regex") }',
    )),
    Allowed("landing_page/app/ex_live.blood", "what the crate regex itself says about a wrong pattern, while the page runs: nobody has typed it", (
        r'v.pre { v => v.class("live-error"); v.text(s.answer[6..].clone()) }',
    )),
    Allowed("landing_page/app/ex_map.blood", "the feature map: its names and notes are those of features.toml, which the gates check, and not of the site", (
        r'if code { v.code { v => v.text(part.clone()) } }',
        r'v.code { v => v.class("rust"); v.text(r.rust.clone()) }',
    )),
    Allowed("landing_page/builder/main.blood", "a picture: the filters that make the edges of the ink rough", (
        r'v.raw_html(web.SafeHtml.raw_trusted(SITE_INK_SVG.clone()))',
    )),
    Allowed("landing_page/builder/main.blood", "a picture: the name of the site with its drop", (
        r'v.raw_html(web.SafeHtml.raw_trusted(MAP_LOCKUP.clone()))',
    )),
    Allowed("landing_page/builder/main.blood", "the footer: whose work this is, with links, and a script of one line that sees whether there is WebGL", (
        r'v.raw_html(web.SafeHtml.raw_trusted(SITE_FOOTER_HTML.clone()))',
    )),
    # Typed by hand, until a reference or a file takes its place. The task is one of docs/superpowers/plans/2027-01-02-site-from-tested-code.md.
    Allowed("landing_page/builder/main.blood", "until Task 4: the rows of `types cross` become references to tests", (
        r"""for (from, to, note) in [
    ("Vec<T>, HashMap<K, V>", "Vec<T>, Map<K, V>", "Blood's own"),
    ("&str", "view str", "tied to its source"),
    ("Result<T, E>", "T fails { E }", "? passes it on"),
    ("impl Iterator", "for x in ..", "the loop ends it"),
    ("FnMut(&T) -> bool", "{ x => x > limit }", "a closure of Blood"),
    ("T: Serialize", "@derive(std.Serde)", "any struct of Blood"),
] {
    v.li { v => v.code { v => v.class("from"); v.text(from) }; v.span { v => v.class("wire"); v.aria_hidden() }; v.code { v => v.text(to) }; v.span { v => v.class("note"); v.text(note) } }
}""",
    )),
    Allowed("landing_page/builder/main.blood", "until Task 4: the crates come from the suites that use them", (
        r'v.class("crates"); for name in ["tokio", "axum", "reqwest", "hyper", "serde", "serde_json", "regex", "tantivy", "datafusion", "wasmtime", "typst", "opendal", "crossbeam-channel", "ropey", "tiktoken-rs", "sqlparser", "rayon", "indexmap", "petgraph", "smallvec", "arrayvec", "quick_cache", "lru", "dashmap", "slotmap"] { v.li { v => v.text(name) } }',
    )),
    Allowed("landing_page/app/ex_bench_gpu.blood", "until Task 5: the names of what was measured come from speed.toml", (
        r'10u64 => ("&self -> u64"',
        r'11u64 => ("&mut self, Point"',
        r'12u64 => ("&self -> &str"',
        r'13u64 => ("Point, Point -> Point"',
        r'22u64 => ("Vec<u32>, 16"',
        r'23u64 => ("Vec<u32>, 10,000"',
    )),
    Allowed("landing_page/app/ex_hero.blood", "until Task 5: the install commands come from examples/start/commands.sh", (
        r'hero_install_line("curl -fsSL ", "install.sh", " | sh", mut v)',
        r'hero_install_line("irm ", "install.ps1", " | iex", mut v)',
        r'if tab == 0u32 { "curl -fsSL $files/install.sh | sh" } else { "irm $files/install.ps1 | iex" }',
    )),
)


@dataclass(frozen=True)
class Entry:
    reference: str
    used_in: list[str]
    code: str
    text: str
    commit: str
    why: str


@dataclass(frozen=True)
class Text:
    """What is between `beside: <reference>` and `beside: end`, and the line where it begins."""
    file: str
    first: int
    lines: tuple[str, ...]


# The text beside the code

def besides(file: str, text: str, used: set[str]) -> dict[str, list[Text]]:
    """The texts of each reference in a file of the site. `used`: the references that the file uses."""
    def wrong(line: int, what: str) -> SiteError:
        return SiteError(f"{file}:{line}: {what}")

    lines, found = text.split("\n"), {}
    begun: dict[str, int] = {}
    last = 0
    literals = {text.count("\n", 0, begin) + 1 for kind, begin, end in tokens(text, "blood") if kind == "string" and re.search(r"[^\W\d_]", text[begin:end])}
    for kind, begin, end in tokens(text, "blood"):
        said = text[begin:end].rstrip()
        if kind != "comment" or not re.match(r"[/*!\s]*beside\s*:", said, re.I):
            continue
        number = text.count("\n", 0, begin) + 1
        marker = re.fullmatch(r"// beside: (\S+)", said)
        if not marker or lines[number - 1].strip() != said:
            raise wrong(number, "the text beside a piece of code begins with `// beside: <reference>` and ends with `// beside: end`, each on a line of its own")
        if marker[1] == "end":
            if not begun:
                raise wrong(number, "`// beside: end` ends nothing")
            if not any(last < line < number for line in literals):
                raise wrong(last, "there is no text between this and `// beside: end`")
            for reference in begun:
                found.setdefault(reference, []).append(Text(file, last + 1, tuple(lines[last:number - 1])))
            begun = {}
            continue
        if begun and any(line.strip() for line in lines[last:number - 1]):
            raise wrong(number, f"the text that begins on line {min(begun.values())} has no `// beside: end` yet")
        if marker[1] not in used:
            raise wrong(number, f"this file does not use `{marker[1]}`. Take the comment away, or name the reference that it uses: {', '.join(sorted(used)) or 'there is none'}")
        begun[marker[1]] = last = number
    if begun:
        raise wrong(min(begun.values()), "this has no `// beside: end`")
    return found


def hash_of(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def text_hash(texts: list[Text]) -> str:
    return hash_of("\n".join(" ".join(" ".join(text.lines).split()) for text in texts))


# The file

def entries(root: Path) -> dict[str, Entry]:
    path = root / LOCK
    if not path.is_file():
        return {}
    again = f"`git log -p {LOCK}` shows how it was"
    try:
        loaded = tomllib.loads(path.read_text(encoding="utf-8"))
        made = [Entry(**entry) for entry in loaded.pop("reference")]
    except (tomllib.TOMLDecodeError, UnicodeDecodeError, TypeError, KeyError, AttributeError) as error:
        raise SiteError(f"{LOCK}: this is not what `just site-accept` writes: {error}. {again}") from None
    for entry in made:
        fits = all(isinstance(value, str) for name, value in asdict(entry).items() if name != "used_in") and isinstance(entry.used_in, list) and all(isinstance(file, str) for file in entry.used_in)
        if not (fits and HASH.fullmatch(entry.code) and HASH.fullmatch(entry.text) and COMMIT.fullmatch(entry.commit) and entry.why.strip()):
            raise SiteError(f"{LOCK}: the entry of `{entry.reference}` is not what `just site-accept` writes. {again}")
    names = [entry.reference for entry in made]
    if loaded or names != sorted(set(names)):
        raise SiteError(f"{LOCK}: it has each reference once, sorted, and nothing else. {again}")
    return {entry.reference: entry for entry in made}


def write(root: Path, made: dict[str, Entry]) -> None:
    out = [HEAD]
    for _, entry in sorted(made.items()):
        out.append("\n[[reference]]\n" + "".join(f"{name} = {json.dumps(value, ensure_ascii=False)}\n" for name, value in asdict(entry).items()))
    (root / LOCK).write_text("".join(out), encoding="utf-8")


# The code in git

def git(root: Path, *words: str) -> bytes | None:
    ran = subprocess.run(["git", "-C", root, *words], capture_output=True)
    return None if ran.returncode else ran.stdout


def code_at(root: Path, commit: str, reference: str) -> str | None:
    """What the reference stood for in a commit, or None."""
    name = reference.partition("#")[0]
    there = git(root, "show", f"{commit}:{name}")
    if there is None:
        return None
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / name
        path.parent.mkdir(parents=True)
        path.write_bytes(there)
        try:
            return looked_up(Path(folder), "code_str", reference, "")[0]
        except (SiteError, UnicodeDecodeError):
            return None


# What is open

def _code(root: Path, now: str, entry: Entry | None) -> list[str]:
    """The code as a person reads it, with its changes since the accepted version where that can be found."""
    plain = ["    The code:", *(f"        {line}".rstrip() for line in now.split("\n"))]
    if not entry or entry.code == hash_of(now):
        return plain
    before = code_at(root, entry.commit, entry.reference)
    if before is not None and hash_of(before) == entry.code:
        both = before.split("\n"), now.split("\n")
        changes = list(difflib.unified_diff(*both, lineterm="", n=max(map(len, both))))[3:]
        return [f"    The code, `-` as it was accepted (commit {entry.commit}), `+` as it is now:", *(f"      {line[0]} {line[1:]}".rstrip() for line in changes)]
    if git(root, "cat-file", "-e", f"{entry.commit}^{{commit}}") is None:
        return [f"    What has changed cannot be shown: the accepted version is in commit {entry.commit}, which is not in this clone.",
                f"    `git fetch --depth 1 origin {entry.commit}` may bring it.", *plain]
    return [f"    What has changed cannot be shown: the commit {entry.commit} does not have the accepted code.", *plain]


def _open(root: Path, reference: str, one: Shown, texts: list[Text], entry: Entry | None) -> str | None:
    """What a person has to know to accept this, or None: it is accepted as it is."""
    files = sorted({file for file, _, _ in one.uses})
    if entry:
        code, text, moved = entry.code != hash_of(one.code), entry.text != text_hash(texts), entry.used_in != files
        if not (code or text or moved):
            return None
        reasons = [f"it is used in other files than when it was accepted, which were {', '.join(entry.used_in)}"] if moved else []
        if code and text and not moved:
            reasons = ["the code and the text beside it have changed since they were accepted"]
        elif code:
            reasons.insert(0, "the code has changed since it was accepted with the text beside it")
        elif text and not moved:
            reasons = ["the text beside it has changed since it was accepted with the code"]
        reason = ", and ".join(reasons)
    else:
        code, reason = True, "nobody has accepted it yet with the text beside it"
    out = [f"{reference}: {reason}.", "", *_code(root, one.code, entry)]
    for text in texts:
        out += ["", f"    The text beside it, {text.file}:{text.first}:", *(f"        {line}" for line in _dedented(text.lines))]
    if entry:
        out += ["", f"    It was accepted because: {entry.why}"]
    out += ["", "    What to do: read the code and the text. If the text does not fit the code, correct it there."
            + (" Commit the code, if it is not committed yet." if code else "") + " Then accept this one:",
            f"        just site-accept {shlex.quote(reference)} \"<why the text fits the code>\""]
    return "\n".join(out)


def _dedented(lines: tuple[str, ...]) -> list[str]:
    shared = min((len(line) - len(line.lstrip()) for line in lines if line.strip()), default=0)
    return [line[shared:].rstrip() for line in lines]


def locked(root: Path) -> tuple[dict[str, Shown], dict[str, list[Text]], dict[str, str]]:
    """What the site shows, the texts beside it, and what is wrong, by reference or by file of the site."""
    _, shown = read(root)
    texts, wrong = {reference: [] for reference in shown}, {}
    for path in site_files(root):
        file = str(path.relative_to(root))
        here = {reference: next(line for at, line, _ in one.uses if at == file) for reference, one in shown.items() if any(at == file for at, _, _ in one.uses)}
        try:
            found = besides(file, path.read_text(encoding="utf-8"), set(here))
        except SiteError as error:
            wrong[file] = str(error)
            wrong |= {reference: "" for reference in here}
            continue
        for reference, line in here.items():
            texts[reference] += found.get(reference, [])
            if reference not in found:
                wrong[reference] = (f"{file}:{line}: this shows `{reference}`, and no text of this file is marked as the one beside it.\n"
                                    f"    Put these around what the page says about the code, and then `just site-review` shows both:\n"
                                    f"        // beside: {reference}\n        v.text(\"...\")\n        // beside: end")
    return shown, texts, wrong


def problems(root: Path) -> list[str]:
    """All that stops the build, each with what to do."""
    found = list(around(root))
    try:
        shown, texts, wrong = locked(root)
        made = entries(root)
    except SiteError as error:
        return [*found, str(error)]
    found += [what for what in wrong.values() if what]
    found += [what for reference, one in sorted(shown.items()) if reference not in wrong and (what := _open(root, reference, one, texts[reference], made.get(reference)))]
    for reference in sorted(made.keys() - shown.keys()):
        found.append(f"{LOCK}: this is the entry of `{reference}`, and nothing on the site uses it. Take its entry out, from `[[reference]]` to `why`.\n"
                     "    If the code has only moved, accept it under its new name.")
    return found


def accept(root: Path, words: list[str]) -> str:
    how = 'just site-accept \'<reference>\' "<why the text fits the code>"'
    if len(words) != 2:
        raise SiteError(f"this takes one reference and one sentence, and there is no way to accept more at once:\n    {how}")
    reference, why = words[0], words[1].strip()
    shown, texts, wrong = locked(root)
    if reference not in shown:
        raise SiteError(f"`{reference}` is not one reference that the site uses. It uses:\n    " + "\n    ".join(sorted(shown)))
    if len(why.split()) < 3 or not why.isprintable():
        raise SiteError(f"the reason is one sentence on one line: why the text fits the code, so that a reader can check it.\n    {how}")
    if reference in wrong:
        raise SiteError(wrong[reference] or "\n".join(what for what in wrong.values() if what))
    one, name = shown[reference], reference.partition("#")[0]
    if code_at(root, "HEAD", reference) != one.code:
        raise SiteError(f"`{reference}` is not committed yet as it is now, and the entry names the commit where the accepted code can be read. First:\n"
                        f"    git add {shlex.quote(name)} && git commit")
    commit = git(root, "log", "-1", "--format=%H", "HEAD", "--", name).decode().strip()
    made = entries(root)
    made[reference] = Entry(reference, sorted({file for file, _, _ in one.uses}), hash_of(one.code), text_hash(texts[reference]), commit, why)
    write(root, made)
    left = len(problems(root))
    return f"{LOCK}: accepted `{reference}`. " + (f"{left} more open: just site-review" if left else "Nothing is open.")


# Code that comes onto the page without a reference

RAW = {"raw_html", "SafeHtml", "RawHtml", "set_html_trusted"}
ELEMENTS = {"code", "pre", "kbd", "samp"}
# What only code has. It finds what somebody types without a thought, not everything.
READS = re.compile(r"""
    \blet\ (?:mut\ )?\w+\ ?[:=] | \bfn\ \w+ | \bimpl\ [A-Z] | \b(?:struct|enum|trait)\ [A-Z]\w*\ ?[{<(] | \bassert\b
  | :: | => | -> | \b[A-Z]\w*<[\w&] | \A"\s*&\w | @\w[\w.]*\( | \.\w+\(\)
  | \|\s*(?:sh|bash|iex)\b | \A"\s*(?:\$\ )?(?:curl|irm|cargo|git|npm|sudo)\ [^\s]
""", re.X)
IN_TEXT = [
    (re.compile(rf"\b(?:{'|'.join(RAW)})\b"), "raw HTML"),
    (re.compile(r"\btk-|\bsource-(?:text|row)\b"), "a class that makes text look like code"),
    (re.compile(rf'\A"(?:{"|".join(ELEMENTS)})"\Z|<(?:{"|".join(ELEMENTS)})\b'), "an element for code"),
]


def _ways(said: list[tuple[str, str]]) -> Iterator[tuple[int, str]]:
    """The place among the tokens, and the way."""
    for i, (kind, word) in enumerate(said):
        if kind == "string":
            yield from ((i, what) for pattern, what in IN_TEXT if pattern.search(word))
            if READS.search(re.sub(r"\$\{[^{}]*\}", "", word)):
                yield i, "text that reads like code"
            if word == '"crates"' and i > 1 and said[i - 2][1] == "class":
                yield i, "the list of crates"
        elif kind == "word" and word in RAW:
            yield i, "raw HTML"
        elif kind == "word" and word in ELEMENTS and i and said[i - 1][1] == ".":
            yield i, "an element for code"


def around(root: Path) -> Iterator[str]:
    used: set[tuple[Allowed, str]] = set()
    for path in site_files(root):
        file, text = str(path.relative_to(root)), path.read_text(encoding="utf-8")
        # The feature map is made from features.toml on each build.
        if file == "landing_page/app/map_data.blood":
            continue
        found = [token for token in tokens(text, "blood") if token[0] != "comment"]
        said = [(kind, text[begin:end]) for kind, begin, end in found]
        ways, free = list(_ways(said)), set()
        for allowed in ALLOWED:
            for piece in allowed.texts if allowed.file == file else ():
                words = [(kind, piece[begin:end]) for kind, begin, end in tokens(piece, "blood") if kind != "comment"]
                for at in range(len(said) - len(words) + 1):
                    if said[at:at + len(words)] == words:
                        inside = {i for i, _ in ways if at <= i < at + len(words)}
                        free |= inside
                        used.add((allowed, piece))
                        if not inside:
                            yield f"landing_page/tools/lock.py: ALLOWED has a piece of {file} that needs no permission. Take it out:\n    {piece}"
        seen = set()
        for i, what in ways:
            line = text.count("\n", 0, found[i][1]) + 1
            if i not in free and (line, what) not in seen:
                seen.add((line, what))
                yield (f"{file}:{line}: {what}, without a reference to a tested file: `{_short(said[i][1])}`\n"
                       "    If it is code: mark it as a section in a file of `examples/` or `rust/` that is tested (landing_page/tools/sections.py), and show it with a function of\n"
                       "    landing_page/app/code.blood. If it is none: ALLOWED in landing_page/tools/lock.py takes this piece with the reason.")
    for allowed in ALLOWED:
        for piece in allowed.texts:
            if (allowed, piece) not in used:
                yield (f"landing_page/tools/lock.py: ALLOWED has a piece of {allowed.file} that is not there any more ({allowed.reason}).\n"
                       f"    Take it out, or if it was changed on purpose, read it and write it anew:\n        {_short(piece)}")


def _short(text: str) -> str:
    text = " ".join(text.split())
    return text if len(text) <= 160 else f"{text[:157]}..."


def main(root: Path, words: list[str]) -> None:
    if words[:1] == ["accept"]:
        print(accept(root, words[1:]))
    elif words == ["check"]:
        if found := problems(root):
            raise SiteError("\n\n".join([*found, f"The website cannot be built until this is done, {len(found)} in all. landing_page/tools/lock.py says how it works."]))
        print(f"{LOCK}: all code of the website is accepted with its text")
    elif words == ["review"]:
        found = problems(root)
        print("\n\n".join([*found, f"{len(found)} open"]) if found else "nothing is open")
    else:
        raise SiteError("lock.py check | review | accept <reference> <why>")


if __name__ == "__main__":
    try:
        main(Path(__file__).resolve().parents[2], sys.argv[1:])
    except SiteError as error:
        sys.exit(str(error))
