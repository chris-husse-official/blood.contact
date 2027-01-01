"""The sections of a tested file that the website shows, and the parts of them that a panel lights up or moves.

    // site: call                                         a line of its own begins a section
    let best = words.longer(name, "sun") // site-part: arguments "name, "sun""
    let _ = move name // site-part: mark "let _ = move name" // refused: live_view
    // site: end                                          and one ends it

- Names have small letters, digits and `-`. Sections do not overlap. In a shell file the comment sign is `#`.
- The text of a part goes from the first quote to the last one, so quotes in it need no escape. It is on its line exactly once.
  A line can have more than one part, and a part can have others in it.
- Not shown: the markers, the parts, and `// refused: ...`, which tells `just example` what the compiler refuses there.
- A marker with a mistake in it is an error: `// site:` with no name, an end without a beginning. In a section so is what only looks like a
  marker, as it would be shown: `// site part: ...`, a marker in a string or in a heredoc.
- The indentation that all lines of a section have is taken off.
"""
import os
import re
from dataclasses import dataclass
from pathlib import Path

from colour import language_of, tokens

NAME = r"[a-z0-9]+(?:-[a-z0-9]+)*"
SIGNS = {"blood": "//", "rust": "//", "sh": "#"}


class SiteError(Exception):
    """What is wrong, with the file and the line."""


@dataclass(frozen=True)
class Section:
    file: str
    name: str
    first: int
    lines: tuple[str, ...]
    parts: dict[str, tuple[int, int, int]]  # line, from, to


def sections(path: Path) -> dict[str, Section]:
    def wrong(line: int, what: str) -> SiteError:
        return SiteError(f"{path}:{line}: {what}")

    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise SiteError(f"{path}: {getattr(error, 'strerror', None) or error}") from None
    language = language_of(path)
    if language not in SIGNS:
        return {}
    sign = SIGNS[language]
    # The last comment of each line, if it ends there.
    comments = {text.count("\n", 0, begin): begin - text.rfind("\n", 0, begin) - 1 for kind, begin, _ in tokens(text, language) if kind == "comment"}
    tool = re.compile(rf"{sign} (?=site-part\b|refused: )")
    # Written wrong, or where no comment is. An address has `://`.
    alike = re.compile(rf"(?<!:)(?:{sign}+|/\*)[!*\s]*(?:site(?:\b|[\s_]*part)|refused\s*:)|\bsite-part\b", re.I)
    found, begun, name, lines, parts = {}, 0, "", [], {}
    for number, line in enumerate(text.split("\n"), 1):
        at = comments.get(number - 1)
        code, said = (line, "") if at is None else (line[:at], line[at:])
        if re.match(rf"{sign}\s*site:", said):
            marker = re.fullmatch(rf"{sign} site: ({NAME})", said.rstrip())
            if code.strip() or not marker:
                raise wrong(number, f"a marker is a line of its own: `{sign} site: <name>` or `{sign} site: end`")
            if marker[1] == "end":
                if not begun:
                    raise wrong(number, "`site: end` ends no section")
                if not any(line.strip() for line in lines):
                    raise wrong(begun, f"the section `{name}` is empty")
                found[name] = _section(path, name, begun + 1, lines, parts)
                begun = 0
            elif begun:
                raise wrong(number, f"the section `{marker[1]}` begins in `{name}`, from line {begun}, which has no `site: end` yet")
            elif marker[1] in found:
                raise wrong(number, f"there is a section `{marker[1]}` already, on line {found[marker[1]].first - 1}")
            else:
                begun, name, lines, parts = number, marker[1], [], {}
            continue
        notes = tool.search(said)
        if notes:
            code = (code + said[:notes.start()]).rstrip()
        else:
            code += said
        for note in tool.split(said[notes.start():])[1:] if notes else []:
            if re.fullmatch(r"refused: [a-z_]+\s*", note):
                continue
            part = re.fullmatch(rf'site-part: ({NAME}) "(.+)"\s*', note)
            if not part:
                raise wrong(number, f'a part is written `{sign} site-part: <name> "<text>"`, and a refusal `{sign} refused: <kind>`')
            if not begun:
                raise wrong(number, f"the part `{part[1]}` is in no section")
            if part[1] in parts:
                raise wrong(number, f"the section `{name}` has a part `{part[1]}` already")
            if (times := len(re.findall(f"(?={re.escape(part[2])})", code))) != 1:
                raise wrong(number, f"the text of the part `{part[1]}` is {times} times on its line, not once: `{part[2]}`")
            begin = code.index(part[2])
            end = begin + len(part[2])
            for other, (at, from_, to) in parts.items():
                if at == len(lines) and (begin < from_ < end < to or from_ < begin < to < end):
                    raise wrong(number, f"the parts `{other}` and `{part[1]}` overlap, and neither is in the other")
            parts[part[1]] = (len(lines), begin, end)
        if begun and (looks := alike.search(code)):
            raise wrong(number, f"this looks like a marker and is none, so it would be shown: `{code[looks.start():].strip()}`")
        if begun:
            lines.append(code)
    if begun:
        raise wrong(begun, f"the section `{name}` has no `site: end`")
    return found


def _section(path: Path, name: str, first: int, lines: list[str], parts: dict[str, tuple[int, int, int]]) -> Section:
    shared = len(os.path.commonprefix([re.match(r"[ \t]*", line)[0] for line in lines if line.strip()]))
    return Section(str(path), name, first, tuple(line[shared:] if line.strip() else "" for line in lines),
                   {part: (at, max(begin - shared, 0), end - shared) for part, (at, begin, end) in parts.items()})
