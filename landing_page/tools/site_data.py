"""Writes app/code_data.blood: what the references in the site's own sources stand for. build.sh calls it first.

    code_rows("examples/borrowing/src/main.blood#call", mut v)               a section
    code_part("examples/borrowing/src/main.blood#call", "arguments", mut v)  a part of it
    code_text("examples/serde/expected/herschel.txt", mut v)                 a whole file: what was printed
    code_str("examples/serde/expected/herschel.txt", "")                     the words of a file, a section or, by its name, a part

Files of `examples/` and `rust/` can be named. The first arguments are literals, as nobody can see here what anything else would be.
"""
import re
import sys
from collections.abc import Iterator
from pathlib import Path, PurePosixPath

sys.path.insert(0, str(Path(__file__).resolve().parent))
from colour import language_of, piece, rows, tokens  # noqa: E402
from sections import SiteError, sections  # noqa: E402

# How many literals each takes.
FUNCTIONS = {"code_rows": 1, "code_part": 2, "code_text": 1, "code_str": 2}
SOURCES = ("app", "builder")
OUT = "app/code_data.blood"


def uses(text: str) -> Iterator[tuple[int, str, list[str] | None]]:
    """The line, the function and its literals, for each use in a Blood source. None: they are no literals."""
    found = tokens(text, "blood")
    said = [text[begin:end] for _, begin, end in found]
    for i, (kind, begin, _) in enumerate(found):
        line = text.count("\n", 0, begin) + 1
        if kind == "string":
            for name in re.findall(rf"\b({'|'.join(FUNCTIONS)})\s*\(", said[i]):
                yield line, name, None
        if kind != "word" or said[i] not in FUNCTIONS or i and said[i - 1] == "fn":
            continue
        # `(`, and then a literal and a sign for each.
        after = said[i + 1:i + 2 + 2 * FUNCTIONS[said[i]]]
        literals, signs = after[1::2], after[::2]
        fits = len(after) == 1 + 2 * FUNCTIONS[said[i]] and signs[0] == "(" and all(sign in (",", ")") for sign in signs[1:])
        plain = all(re.fullmatch(r'"[^"\\$]*"', literal) for literal in literals)
        yield line, said[i], [literal[1:-1] for literal in literals] if fits and plain else None


def source(root: Path, reference: str) -> tuple[Path, str]:
    """The file and the section that a reference names."""
    name, _, section = reference.partition("#")
    path = PurePosixPath(name)
    if str(path) != name or ".." in path.parts or len(path.parts) < 2 or path.parts[0] not in ("examples", "rust"):
        raise SiteError("a reference is `examples/<project>/<file>#<section>`, or a file of `rust/`")
    if not (root / name).is_file():
        raise SiteError("there is no such file")
    return root / name, section


def literal(text: str) -> str:
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("$", "$$").replace("\n", "\\n").replace("\t", "\\t").replace("\r", "\\r") + '"'


def looked_up(root: Path, function: str, reference: str, part: str) -> str:
    """What the function shows."""
    path, name = source(root, reference)
    if function == "code_text" and name:
        raise SiteError("`code_text` shows a whole file. `code_rows` shows a section")
    if not name:
        if function in ("code_rows", "code_part"):
            raise SiteError("the section is missing: `<file>#<section>`")
        if part:
            raise SiteError("only a section has parts")
        return path.read_text(encoding="utf-8").removesuffix("\n")
    found = sections(path)
    if name not in found:
        raise SiteError(f"the file has no section `{name}`. It has: {', '.join(found) or 'none'}")
    section, language = found[name], language_of(path)
    if function == "code_rows":
        return "".join(f'<span class="source-row"><code class="source-text">{row}</code></span>' for row in rows(section.lines, language, section.parts))
    if function == "code_str" and not part:
        return "\n".join(section.lines)
    if part not in section.parts:
        raise SiteError(f"the section has no part `{part}`. It has: {', '.join(section.parts) or 'none'}")
    at, begin, end = section.parts[part]
    return section.lines[at][begin:end] if function == "code_str" else piece(section.lines, language, section.parts[part])


def write(root: Path) -> None:
    site = root / "landing_page"
    (site / OUT).unlink(missing_ok=True)
    wrong, known = [], {name: {} for name in FUNCTIONS}
    for path in sorted(path for folder in SOURCES for path in (site / folder).glob("*.blood")):
        for line, function, literals in uses(path.read_text(encoding="utf-8")):
            where = f"{path.relative_to(root)}:{line}"
            if literals is None:
                wrong.append(f"{where}: `{function}` takes a literal, as the generator cannot see anything else")
                continue
            reference, part = (literals + [""])[:2]
            try:
                known[function][reference, part] = looked_up(root, function, reference, part)
            except SiteError as error:
                wrong.append(f"{str(error).removeprefix(f'{root}/')}\n    used by {where}: {function}(\"{reference}\")")
    if wrong:
        raise SiteError("\n".join(wrong))
    out = ["/// What the references in the site stand for: made from the tested files by tools/site_data.py, on each build.", "namespace bl_app"]
    for function, answers in known.items():
        out += ["", f"pub fn {function.replace('code_', 'code_data_')}(at: str, part: str) -> str {{"]
        out += [f"    if at == {literal(at)} && part == {literal(part)} {{ return {literal(text)} }}" for (at, part), text in sorted(answers.items())]
        out += ['    ""', "}"]
    (site / OUT).write_text("\n".join(out) + "\n", encoding="utf-8")


if __name__ == "__main__":
    try:
        write(Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parents[2]).resolve())
    except SiteError as error:
        sys.exit(f"{error}\nThe website shows code only from sections of tested files: landing_page/tools/sections.py")
