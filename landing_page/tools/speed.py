"""The speeds that the website shows, next to Rust: landing_page/speed.toml has what was measured, and all else is calculated here on each build.

    just site-speed      measures anew on a quiet machine and writes speed.toml

A share is how much of Rust's speed Blood has. Headlines and sentences have their numbers from the rows, so a new measurement changes them too.
A row is one of SOURCES: which line of which recipe it is, and by SHORTER its name on the page. facts.py calls `made` and `blood`.
"""
import datetime
import json
import os
import re
import subprocess
import sys
import time
import tomllib
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from decimal import ROUND_HALF_UP, Decimal
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from sections import SiteError  # noqa: E402

FILE = "landing_page/speed.toml"
HEAD = """# What the website says about speed: Blood next to the same call in Rust. `just site-speed` writes this file, on a quiet machine.
# Shares, headlines and sentences are not here: landing_page/tools/speed.py calculates them from these rows.
"""


# What the page calls a row whose printed name is too long or too bare for it. All others have the printed name.
SHORTER = {
    "ropey: slice, len_chars": "ropey: slice, count",
    "ropey: len_chars": "ropey: count chars",
    "tiktoken: 83 B -> 20 tokens": "tiktoken: 20 tokens",
    "Option<object> -> u64, None": "Option<object>, None",
    "GET /": "GET /, a text",
    "GET /notes/0": "GET /notes/0, JSON",
}


@dataclass(frozen=True)
class Source:
    """A row of the page: the recipe that measures it, and the name that it prints."""
    tab: str
    recipe: str
    printed: str

    @property
    def name(self) -> str:
        return SHORTER.get(self.printed) or self.printed.removeprefix("getter: ").removeprefix("-> ")


# The chart has room for four in a tab. Among the small calls is the worst of all that `bench` prints, as the sentence says so: `measure` looks.
SOURCES = (
    Source("crates", "bench", "ropey: insert"),
    Source("crates", "bench", "ropey: slice, len_chars"),
    Source("crates", "bench", "ropey: len_chars"),
    Source("crates", "bench", "tiktoken: 83 B -> 20 tokens"),
    Source("small calls", "bench", "getter: &self -> u64"),
    Source("small calls", "bench", "&self -> &str"),
    Source("small calls", "bench", "Point, Point -> Point"),
    Source("small calls", "bench", "Option<object> -> u64, None"),
    Source("data", "bench", "-> String, 16 B"),
    Source("data", "bench", "-> String, 10,000 B"),
    Source("data", "bench", "-> Vec<u32>, 16"),
    Source("data", "bench", "-> Vec<u32>, 10,000"),
    Source("HTTP", "demo-server", "GET /"),
    Source("HTTP", "demo-server", "GET /notes/0"),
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
    dearest = max(rows, key=lambda row: row.blood - row.rust)
    if dearest.blood - dearest.rust >= 10:
        raise SiteError(f"{FILE}: `{dearest.name}` takes {_shown(dearest.blood - dearest.rust, dearest.unit)} more than in Rust, and the page begins with \"a small call costs a few ns more\". "
                        "That is no longer so: write it anew in landing_page/app/ex_hero.blood, and then this limit")
    worst = min(rows, key=lambda row: row.share)
    if worst.blood <= worst.rust:
        raise SiteError("the sentence about the worst small call says how much more it takes, and none takes more than in Rust. Write another one in landing_page/tools/speed.py")
    return worst, f"of Rust’s speed in the worst of these small calls. that is {_shown(worst.blood - worst.rust, worst.unit)} more."


def _data(row: Rows, _: list[Row]) -> tuple[Row, str]:
    return row("Vec<u32>, 16"), f"of Rust’s speed for a list of 16 numbers. for 10,000 it is {row('Vec<u32>, 10,000').percent}%."


def _http(row: Rows, _: list[Row]) -> tuple[Row, str]:
    return row("GET /, a text"), "of Rust’s requests per second, with axum and a handler in Blood."


TABS = {"crates": ("call", _crates), "small calls": ("call", _small_calls), "data": ("what comes back", _data), "HTTP": ("request", _http)}


def _rows(text: str) -> dict[str, list[Row]]:
    """The rows of each tab, in the order of the file."""
    try:
        loaded = tomllib.loads(text, parse_float=Decimal)
    except tomllib.TOMLDecodeError as error:
        raise SiteError(f"{FILE}: {error}") from None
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
    try:
        text = (root / FILE).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise SiteError(f"{FILE}: {getattr(error, 'strerror', None) or error}") from None
    return _tabs(text)


def _tabs(text: str) -> list[dict]:
    tabs = []
    for (label, (workload, says)), rows in zip(TABS.items(), _rows(text).values()):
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
    def literal(value: str) -> str:
        return json.dumps(value, ensure_ascii=False).replace("$", "$$")

    out = ["/// What the website says about speed: made from speed.toml by tools/speed.py, on each build.", "namespace bl_app"]
    for name, key in [("bench_tab_label", "label"), ("bench_workload", "workload"), ("bench_headline", "headline"), ("bench_suite_text", "sentence")]:
        out += ["", f"pub fn {name}(tab: u32) -> str {{", "    match tab {", *(f"        {i}u32 => {literal(tab[key])}," for i, tab in enumerate(tabs)), '        _ => "",', "    }", "}"]
    out += ["", "pub fn bench_rows(tab: u32) -> u64 {", "    match tab {", *(f"        {i}u32 => {len(tab['rows'])}u64," for i, tab in enumerate(tabs)), "        _ => 0u64,", "    }", "}"]
    out += ["", "/// The name, the share of Rust's speed, the same in words, and what Blood and Rust take.", "pub fn bench_row(tab: u32, row: u64) -> (str, f32, str, str, str) {",
            "    match tab.to_u64() * 10u64 + row {"]
    for i, tab in enumerate(tabs):
        out += [f"        {i * 10 + j}u64 => ({literal(row['name'])}, {row['share']}, {literal(row['gain'])}, {literal(row['blood'])}, {literal(row['rust'])})," for j, row in enumerate(tab["rows"])]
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


def worst_small_call(found: dict[str, Pair]) -> str:
    """The name of the call that has the least of Rust's speed, of those that take Rust less than 10 ns."""
    return min((rust / blood, name) for name, (blood, rust) in found.items() if blood and rust < 10)[1]


def _run(*command: str, env: dict[str, str] | None = None) -> str:
    print("site-speed:", *command[:1], *command[1:][-4:], file=sys.stderr)
    ran = subprocess.run(command, stdout=subprocess.PIPE, text=True, env=os.environ | (env or {}))
    if ran.returncode:
        raise SiteError(f"this failed, and nothing is written: {' '.join(command)}\n{ran.stdout}")
    return ran.stdout


def _compiler(run: Callable[..., str]) -> dict[str, str]:
    """The pair that omc/bin/blood.sh chooses, or builds, for the files of blood-fork/: it has their tree in its name."""
    said = run("bash", "-euc", 'unset BLOOD_COMPILER BLOOD_STD_STORE; source omc/bin/blood.sh; echo "$BLOOD_COMPILER $BLOOD_STD_STORE"')
    compiler, store = said.splitlines()[-1].split(" ")
    tree = run("git", "-C", "blood-fork", "rev-parse", "HEAD^{tree}").strip()[:12]
    if Path(compiler).name != f"blood-{tree}":
        raise SiteError(f"the compiler {compiler} was not built from the commit of blood-fork/ that this repository has, whose files are {tree}. Are there new files in blood-fork/?")
    return {"BLOOD_COMPILER": compiler, "BLOOD_STD_STORE": store}


def measure(root: Path, just: list[str], run: Callable[..., str] = _run, load: Callable[[], float] = lambda: os.getloadavg()[0],
            wait: Callable[[float], None] = time.sleep, env: Mapping[str, str] = os.environ, today: datetime.date | None = None) -> None:
    """Runs the recipes behind the tabs and writes speed.toml. `just` is the command, with what it was called with."""
    def quiet(tries: int) -> None:
        for left in reversed(range(tries)):
            if (now := load()) <= 2:
                return
            if left:
                wait(10)
        raise SiteError(f"the load of this machine is {now:.1f}, and above 2 the numbers would say how busy it is. Try again when it is quiet. Nothing is written")

    quiet(1)
    if env.get("BLOOD_COMPILER"):
        raise SiteError("BLOOD_COMPILER is set, and nobody can see from which commit that compiler is. Without it the one of blood-fork/ is measured: env -u BLOOD_COMPILER just site-speed")
    if changed := run("git", "status", "--porcelain", "--untracked-files=no", "--ignore-submodules=none").strip():
        raise SiteError(f"{FILE} names the commit that was measured, and these are not as they are in it. For blood-fork, the compiler: git submodule update blood-fork\n{changed}")
    commit = run("git", "rev-parse", "HEAD").strip()
    compiler = _compiler(run)
    # All is built first, as `bench` does not build the library that it calls. Then each waits up to ten minutes for the load of that to go.
    for words in (("_library", "speed", "speed"), ("bench", "release", "1"), ("demo-server", "1", "1", "1")):
        run(*just, *words, env=compiler)
    quiet(60)
    found = {"bench": from_bench(run(*just, "bench", "release", "500", env=compiler))}
    quiet(60)
    found["demo-server"] = from_server(run(*just, "demo-server", env=compiler))
    out = [HEAD, f'date = {today or datetime.datetime.now(datetime.timezone.utc).date()}\ncommit = "{commit}"\n']
    for source in SOURCES:
        if source.printed not in found[source.recipe]:
            raise SiteError(f"`just {source.recipe}` has printed no `{source.printed}` with a number for both, or landing_page/tools/speed.py cannot read it any more. Nothing is written")
        ours, rusts = found[source.recipe][source.printed]
        unit, better = UNITS[source.recipe]
        out.append(f'\n[[row]]\ntab = "{source.tab}"\nname = "{source.name}"\nblood = {ours}\nrust = {rusts}\nunit = "{unit}"\nbetter = "{better}"\n')
    worst = worst_small_call(found["bench"])
    if worst not in [source.printed for source in SOURCES if source.tab == "small calls"]:
        raise SiteError(f"`{worst}` is the worst small call now, and the page does not show it. Put it into SOURCES in landing_page/tools/speed.py, in place of another. Nothing is written")
    # What the page cannot have does not take the place of what it has.
    _tabs("".join(out))
    (root / FILE).write_text("".join(out), encoding="utf-8")


if __name__ == "__main__":
    if sys.argv[1:2] != ["measure"] or len(sys.argv) < 3:
        sys.exit("speed.py measure <just> [<its arguments>..]: `just site-speed` calls it")
    try:
        measure(Path(__file__).resolve().parents[2], sys.argv[2:])
    except SiteError as error:
        sys.exit(f"site-speed: {error}")
    print(f"{FILE} is written. Read the sentences on the page with the new numbers before you commit it")
