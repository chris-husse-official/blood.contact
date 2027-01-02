"""What the website says in numbers, made from the repository on each build: crates, tests, the feature map, speed, and the linked release.

    python3 -I landing_page/tools/facts.py      writes app/{facts,map,speed}_data.blood, and target/facts.json for test/page.mjs
    python3 -I landing_page/tools/facts.py release   prints the tag of landing_page/release.toml

- The crates are those from crates.io that the suites name as direct dependencies: in `<crate>/bridge/Cargo.toml`, in the Cargo.toml of
  the suites that the justfile has in `own` and `others`, and in `tests/imports/*/package.blood`. Each once, under its real name.
- The tests are the sums of the table in docs/coverage.md. A test of `port` fails when that file is not what `just coverage` writes.
- The feature map is features.toml: map_data.py.
- The speeds are calculated from landing_page/speed.toml: speed.py.
- The release that the page links is the tag in landing_page/release.toml.
"""
import json
import re
import sys
import tomllib
from collections.abc import Iterator
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import map_data  # noqa: E402
import speed  # noqa: E402
from colour import tokens  # noqa: E402
from sections import SiteError  # noqa: E402

COVERAGE = "docs/coverage.md"
RELEASE = "landing_page/release.toml"
OUT = ("app/facts_data.blood", "app/map_data.blood", "app/speed_data.blood", "target/facts.json")


def _toml(root: Path, path: Path) -> dict:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        raise SiteError(f"{path.relative_to(root)}: {getattr(error, 'strerror', None) or error}") from None


def _text(root: Path, name: str) -> str:
    try:
        return (root / name).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise SiteError(f"{name}: {getattr(error, 'strerror', None) or error}") from None


def _suites(root: Path) -> list[Path]:
    """The Cargo.toml of each suite."""
    found = {path for path in root.glob("*/bridge/Cargo.toml") if not path.relative_to(root).parts[0].startswith(".")}
    # A suite is listed by the name of its crate, which its folder need not have.
    named = {_toml(root, path).get("package", {}).get("name"): path for path in root.glob("conformance/*/Cargo.toml")}
    justfile = _text(root, "justfile")
    for name in ("own", "others"):
        listed = re.search(rf'^{name} := "\n(.*?)^"$', justfile, re.M | re.S)
        if not listed:
            raise SiteError(f"justfile: it has no list `{name}` of suites any more, and the crates on the website are those that the suites use")
        for line in listed[1].splitlines():
            suite = (line.split() or [""])[0]
            if not suite or (root / suite / "bridge/Cargo.toml").is_file():
                continue
            if suite not in named:
                raise SiteError(f"justfile: `{name}` has the suite `{suite}`, and no Cargo.toml in {suite}/bridge/ or conformance/ is of a crate with this name")
            found.add(named[suite])
    return sorted(found)


def _dependencies(root: Path, path: Path) -> Iterator[str]:
    """The real names of those from crates.io. Those of tests and build scripts are not what Blood uses."""
    manifest = _toml(root, path)
    for table in (manifest, *manifest.get("target", {}).values()):
        for name, what in table.get("dependencies", {}).items():
            if isinstance(what, str):
                yield name
            elif "workspace" in what:
                raise SiteError(f"{path.relative_to(root)}: `{name}` is a dependency of the workspace, which landing_page/tools/facts.py cannot look up")
            elif not what.keys() & {"path", "git", "registry"}:
                yield what.get("package", name)


def _imported(root: Path, path: Path) -> Iterator[str]:
    """The names in `Crate { name: "regex", version: "1" }`, where a package of Blood imports a crate by its name."""
    text = _text(root, str(path.relative_to(root)))
    said = [text[begin:end] for kind, begin, end in tokens(text, "blood") if kind != "comment"]
    found = []
    for at, word in enumerate(said):
        if word == "Crate" and said[at + 1:at + 2] == ["{"]:
            inside = said[at + 2:said.index("}", at)]
            found += [inside[i + 2][1:-1] for i in range(len(inside) - 2) if inside[i:i + 2] == ["name", ":"]]
    if not found:
        raise SiteError(f"{path.relative_to(root)}: this names no crate, as `Crate {{ name: \"regex\", version: \"1\" }}`")
    yield from found


def crates(root: Path) -> list[str]:
    found = {name for path in _suites(root) for name in _dependencies(root, path)}
    found |= {name for path in root.glob("tests/imports/*/package.blood") for name in _imported(root, path)}
    if not found:
        raise SiteError("no suite uses a crate from crates.io, so the website has no list of crates")
    return sorted(found)


def ported(root: Path) -> tuple[int, int, int]:
    """How many of the crates' own tests pass from Blood, of how many, and in how many crates."""
    table = [[cell.strip() for cell in line.strip("|").split("|")] for line in _text(root, COVERAGE).partition("\n## ")[0].splitlines() if line.startswith("|")]
    try:
        head, _, *rows = table
        tests, passing = head.index("Tests"), head.index("Pass")
        counts = [(int(row[passing]), int(row[tests])) for row in rows]
    except (ValueError, IndexError):
        counts = []
    if not counts:
        raise SiteError(f"{COVERAGE}: it does not begin with a table that has `Tests` and `Pass` for each crate, as `just coverage` writes it")
    return sum(one for one, _ in counts), sum(all_ for _, all_ in counts), len(counts)


def release(root: Path) -> str:
    """The tag of the release that the website links. It goes into addresses and into a shell."""
    found = _toml(root, root / RELEASE)
    tag = found.get("tag")
    if found.keys() != {"tag"} or not isinstance(tag, str) or not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[A-Za-z0-9.]+)?", tag):
        raise SiteError(f'{RELEASE}: it has one key, the tag of a release, as `tag = "v0.0.28-rust.1"`')
    return tag


def write(root: Path) -> None:
    site = root / "landing_page"
    for name in OUT:
        (site / name).unlink(missing_ok=True)
    names, (passing, all_, translated), tag, speeds = crates(root), ported(root), release(root), speed.made(root)
    table, numbers = map_data.made(root / "features.toml")
    counts = {"crate_count": len(names), "tests_pass": passing, "tests_all": all_, "ported": translated}
    (site / OUT[0]).write_text("\n".join([
        "/// What the website counts: made from the repository by tools/facts.py, on each build.", "namespace bl_app", "",
        f"pub const RELEASE: str = {json.dumps(tag)}", f"pub const CRATES: [str; {len(names)}] = {json.dumps(names)}", *(f"pub const {name.upper()}: u32 = {count}u32" for name, count in counts.items())]) + "\n", encoding="utf-8")
    (site / OUT[1]).write_text(table, encoding="utf-8")
    (site / OUT[2]).write_text(speed.blood(speeds), encoding="utf-8")
    (site / OUT[3]).parent.mkdir(exist_ok=True)
    (site / OUT[3]).write_text(json.dumps({"release": tag, "crates": names, **counts, "map": numbers, "speed": speeds}, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["release"]:
            print(release(Path(__file__).resolve().parents[2]))
        else:
            write(Path(__file__).resolve().parents[2])
    except SiteError as error:
        sys.exit(f"{error}\nThe website says what is in the repository: landing_page/tools/facts.py")
