"""The speeds that the website shows, next to Rust: landing_page/speed.toml has what was measured, and all else is calculated here on each build.

    just site-speed      measures anew on a quiet machine and writes speed.toml

A share is how much of Rust's speed Blood has. Headlines and sentences have their numbers from the rows, so a new measurement changes them too.
A row is one of SOURCES: its name on the page, and which line of which recipe it is. facts.py calls `made` and `blood`.
"""
import datetime
import json
import os
import re
import subprocess
import sys
import tomllib
from collections.abc import Callable
from dataclasses import dataclass
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from sections import SiteError  # noqa: E402

FILE = "landing_page/speed.toml"
HEAD = """# What the website says about speed: Blood next to the same call in Rust. `just site-speed` writes this file, on a quiet machine.
# Shares, headlines and sentences are not here: landing_page/tools/speed.py calculates them from these rows.
"""


@dataclass(frozen=True)
class Source:
    """A row of the page, and the name that the recipe prints for it."""
    tab: str
    name: str
    recipe: str
    printed: str


SOURCES = (
    Source("crates", "ropey: insert", "bench", "ropey: insert"),
    Source("crates", "ropey: slice, count", "bench", "ropey: slice, len_chars"),
    Source("crates", "ropey: count chars", "bench", "ropey: len_chars"),
    Source("crates", "tiktoken: 20 tokens", "bench", "tiktoken: 83 B -> 20 tokens"),
    Source("small calls", "&self -> u64", "bench", "getter: &self -> u64"),
    Source("small calls", "&mut self, Point", "bench", "&mut self, Point -> ()"),
    Source("small calls", "&self -> &str", "bench", "&self -> &str"),
    Source("small calls", "Point, Point -> Point", "bench", "Point, Point -> Point"),
    Source("data", "String, 16 B", "bench", "-> String, 16 B"),
    Source("data", "String, 10,000 B", "bench", "-> String, 10,000 B"),
    Source("data", "Vec<u32>, 16", "bench", "-> Vec<u32>, 16"),
    Source("data", "Vec<u32>, 10,000", "bench", "-> Vec<u32>, 10,000"),
    Source("HTTP", "GET /, a text", "demo-server", "GET /"),
    Source("HTTP", "GET /notes/0, JSON", "demo-server", "GET /notes/0"),
)
# What each recipe gives.
UNITS = {"bench": ("ns", "less"), "demo-server": ("requests/s", "more")}


@dataclass(frozen=True)
class Row:
    name: str
    blood: Decimal
    rust: Decimal
    unit: str
    better: str

    @property
    def share(self) -> Decimal:
        return self.rust / self.blood if self.better == "less" else self.blood / self.rust

    @property
    def percent(self) -> str:
        return _rounded(self.share * 100, "1")


def _rounded(value: Decimal, to: str) -> str:
    return str(value.quantize(Decimal(to), ROUND_HALF_UP))


def _shown(value: Decimal, unit: str) -> str:
    if unit == "requests/s":
        return f"{_rounded(value / 1000, '1')} k/s"
    return f"{_rounded(value, '0.1')} ns" if value < 1000 else f"{_rounded(value / 1000, '0.01')} µs"


# The tabs: what the first column has, and the headline with its sentence, from the rows by name.

Rows = Callable[[str], Row]


def _crates(row: Rows, _: list[Row]) -> tuple[Row, str]:
    return row("ropey: insert"), "of Rust’s speed at inserting into a ropey text."


def _small_calls(_: Rows, rows: list[Row]) -> tuple[Row, str]:
    worst = min(rows, key=lambda row: row.share)
    if worst.blood <= worst.rust:
        raise SiteError("the sentence about the worst small call says how much more it takes, and none takes more than in Rust. Write another one in landing_page/tools/speed.py")
    return worst, f"of Rust’s speed in the worst small call. that is {_shown(worst.blood - worst.rust, worst.unit)} more."


def _data(row: Rows, _: list[Row]) -> tuple[Row, str]:
    return row("Vec<u32>, 16"), f"of Rust’s speed for a list of 16 numbers. for 10,000 it is {row('Vec<u32>, 10,000').percent}%."


def _http(row: Rows, _: list[Row]) -> tuple[Row, str]:
    return row("GET /, a text"), "of Rust’s requests per second, with axum and a handler in Blood."


TABS = {"crates": ("call", _crates), "small calls": ("call", _small_calls), "data": ("what comes back", _data), "HTTP": ("request", _http)}


def _rows(root: Path) -> dict[str, list[Row]]:
    """The rows of each tab, in the order of the file."""
    try:
        loaded = tomllib.loads((root / FILE).read_text(encoding="utf-8"), parse_float=Decimal)
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        raise SiteError(f"{FILE}: {getattr(error, 'strerror', None) or error}") from None
    rows, known = {tab: [] for tab in TABS}, {(source.tab, source.name) for source in SOURCES}
    listed = loaded.pop("row", [])
    if type(loaded.pop("date", None)) is not datetime.date or not _is_commit(loaded.pop("commit", None)):
        raise SiteError(f"{FILE}: it begins with the `date` and the `commit` of the measurement")
    for name in loaded:
        raise SiteError(f"{FILE}: `{name}` is not known here")
    for one in listed:
        tab, name, unit, better = (one.pop(key, None) for key in ("tab", "name", "unit", "better"))
        if (tab, name) not in known:
            raise SiteError(f"{FILE}: `{tab}` has no row `{name}`. SOURCES in landing_page/tools/speed.py has all, each with what measures it")
        at = f"{FILE}: `{name}` in `{tab}`:"
        if any(row.name == name for row in rows[tab]):
            raise SiteError(f"{at} it is there twice")
        if unit not in ("ns", "requests/s"):
            raise SiteError(f"{at} its `unit` is neither `ns` nor `requests/s`")
        if better not in ("less", "more"):
            raise SiteError(f"{at} its `better` is neither `less` nor `more`")
        numbers = one.pop("blood", None), one.pop("rust", None)
        if not all(type(number) in (int, Decimal) and Decimal(number).is_finite() and number > 0 for number in numbers):
            raise SiteError(f"{at} `blood` and `rust` are numbers above 0")
        # Of a row that was measured at another commit than the others.
        if "commit" in one and not _is_commit(one.pop("commit")):
            raise SiteError(f"{at} its `commit` is none")
        for key in one:
            raise SiteError(f"{at} `{key}` is not known here")
        rows[tab].append(Row(name, *map(Decimal, numbers), unit, better))
    return rows


def _is_commit(value: object) -> bool:
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{40}", value) is not None


def made(root: Path) -> list[dict]:
    """What each tab says, as the page has it."""
    tabs = []
    for (label, (workload, says)), rows in zip(TABS.items(), _rows(root).values()):
        if not rows:
            raise SiteError(f"{FILE}: the tab `{label}` has no row")

        def row(name: str) -> Row:
            for one in rows:
                if one.name == name:
                    return one
            raise SiteError(f"its sentence needs the row `{name}`, which is not there")

        try:
            lead, sentence = says(row, rows)
        except SiteError as error:
            raise SiteError(f"{FILE}: `{label}`: {error}") from None
        tabs.append({"label": label, "workload": workload, "headline": lead.percent, "sentence": sentence, "rows": [
            {"name": one.name, "share": _rounded(one.share, "0.000001"), "gain": f"{one.percent}% of Rust", "blood": _shown(one.blood, one.unit), "rust": _shown(one.rust, one.unit)}
            for one in rows]})
    return tabs


def blood(tabs: list[dict]) -> str:
    """app/speed_data.blood, which app/ex_bench.blood draws."""
    def text(value: str) -> str:
        return json.dumps(value, ensure_ascii=False).replace("$", "$$")

    out = ["/// What the website says about speed: made from speed.toml by tools/speed.py, on each build.", "namespace bl_app"]
    for name, key in [("bench_tab_label", "label"), ("bench_workload", "workload"), ("bench_headline", "headline"), ("bench_suite_text", "sentence")]:
        out += ["", f"pub fn {name}(tab: u32) -> str {{", "    match tab {", *(f"        {i}u32 => {text(tab[key])}," for i, tab in enumerate(tabs)), '        _ => "",', "    }", "}"]
    out += ["", "pub fn bench_rows(tab: u32) -> u64 {", "    match tab {", *(f"        {i}u32 => {len(tab['rows'])}u64," for i, tab in enumerate(tabs)), "        _ => 0u64,", "    }", "}"]
    out += ["", "/// The name, the share of Rust's speed, the same in words, and what Blood and Rust take.", "pub fn bench_row(tab: u32, row: u64) -> (str, f32, str, str, str) {",
            "    match tab.to_u64() * 10u64 + row {"]
    for i, tab in enumerate(tabs):
        out += [f"        {i * 10 + j}u64 => ({text(row['name'])}, {row['share']}, {text(row['gain'])}, {text(row['blood'])}, {text(row['rust'])})," for j, row in enumerate(tab["rows"])]
    return "\n".join([*out, '        _ => ("", 0.0, "", "", ""),', "    }", "}"]) + "\n"


# Measuring

Pair = tuple[Decimal, Decimal]  # Blood, Rust


def from_bench(said: str) -> dict[str, Pair]:
    """What `just bench` prints: the name, Rust's nanoseconds and Blood's, each with one digit after the point."""
    return {found[1]: (Decimal(found[3]), Decimal(found[2])) for found in re.finditer(r"^ *(\S.*?) +(\d+\.\d) *(\d+\.\d) *-?\d+\.\d(?:,.*)?$", said, re.M)}


def from_server(said: str) -> dict[str, Pair]:
    """What `just demo-server` prints: the path of Blood's server and its lines, and then those of Rust's."""
    servers = {}
    for line in said.splitlines():
        if re.fullmatch(r"/.*/server", line):
            lines = servers.setdefault("rust" if line.endswith("/target/release/examples/server") else "blood", {})
        elif servers and (found := re.match(r"  ([A-Z]+ \S+) +(\d+) requests/s", line)):
            lines[found[1]] = Decimal(found[2])
    blood, rust = servers.get("blood", {}), servers.get("rust", {})
    return {name: (blood[name], rust[name]) for name in blood if name in rust}


def _run(*command: str) -> str:
    print("site-speed:", *command[:1], *command[-4:], file=sys.stderr)
    ran = subprocess.run(command, stdout=subprocess.PIPE, text=True)
    if ran.returncode:
        raise SiteError(f"this failed, and nothing is written: {' '.join(command)}\n{ran.stdout}")
    return ran.stdout


def measure(root: Path, just: list[str], run: Callable[..., str] = _run, load: float | None = None, today: datetime.date | None = None) -> None:
    """Runs the recipes behind the tabs and writes speed.toml. `just` is the command, with what it was called with."""
    load = os.getloadavg()[0] if load is None else load
    if load > 2:
        raise SiteError(f"the load of this machine is {load:.1f}, and above 2 the numbers would say how busy it is. Try again when it is quiet. Nothing was measured")
    if changed := run("git", "status", "--porcelain", "--untracked-files=no", "--ignore-submodules=all").strip():
        raise SiteError(f"{FILE} names the commit that was measured, and these files are other ones than in it:\n{changed}")
    commit = run("git", "rev-parse", "HEAD").strip()
    # `bench` does not build the library that it calls.
    run(*just, "_library", "speed", "speed")
    found = {"bench": from_bench(run(*just, "bench", "release", "500")), "demo-server": from_server(run(*just, "demo-server"))}
    out = [HEAD, f'date = {today or datetime.datetime.now(datetime.timezone.utc).date()}\ncommit = "{commit}"\n']
    for source in SOURCES:
        if source.printed not in found[source.recipe]:
            raise SiteError(f"`just {source.recipe}` has printed no `{source.printed}` with a number for both, or landing_page/tools/speed.py cannot read it any more. Nothing is written")
        ours, rusts = found[source.recipe][source.printed]
        unit, better = UNITS[source.recipe]
        out.append(f'\n[[row]]\ntab = "{source.tab}"\nname = "{source.name}"\nblood = {ours}\nrust = {rusts}\nunit = "{unit}"\nbetter = "{better}"\n')
    (root / FILE).write_text("".join(out), encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1:2] != ["measure"] or len(sys.argv) < 3:
        sys.exit("speed.py measure <just> [<its arguments>..]: `just site-speed` calls it")
    try:
        measure(Path(__file__).resolve().parents[2], sys.argv[2:])
    except SiteError as error:
        sys.exit(f"site-speed: {error}")
    print(f"{FILE} is written. Read the sentences on the page with the new numbers before you commit it")
