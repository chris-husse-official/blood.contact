"""The speeds on the website: what is calculated from speed.toml, and that `just site-speed` reads what the recipes print.

Run: python3 -I landing_page/tools/test_speed.py. It builds and measures nothing. fixtures/ has what one short run of each recipe printed on a
busy machine, with the path of the checkout made `/repo`: real output, and no measurement.
"""
import datetime
import re
import sys
import unittest
from decimal import Decimal
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import lock  # noqa: E402
import speed  # noqa: E402
from sections import SiteError  # noqa: E402
from test_sections import Case  # noqa: E402

HEAD = f'date = 2026-12-31\ncommit = "{"a" * 40}"\n'
ROWS = {
    ("crates", "ropey: insert"): ("68.0", "65.6", "ns", "less"), ("crates", "tiktoken: 20 tokens"): ("3257.7", "3256.9", "ns", "less"),
    ("small calls", "&self -> u64"): ("0.5", "0.5", "ns", "less"), ("small calls", "Point, Point -> Point"): ("2.1", "0.6", "ns", "less"), ("small calls", "Option<object>, None"): ("5.9", "0.8", "ns", "less"),
    ("data", "Vec<u32>, 16"): ("20.9", "11.2", "ns", "less"), ("data", "Vec<u32>, 10,000"): ("353.5", "343.4", "ns", "less"),
    ("HTTP", "GET /, a text"): ("388000", "420000", "requests/s", "more"),
}


def printed(name):
    return (TOOLS / "fixtures" / name).read_text(encoding="utf-8")


class Speeds(Case):
    def write(self, rows, head=HEAD, more=""):
        self.file("landing_page/speed.toml", head + "".join(
            f'\n[[row]]\ntab = "{tab}"\nname = "{name}"\nblood = {blood}\nrust = {rust}\nunit = "{unit}"\nbetter = "{better}"\n{more}'
            for (tab, name), (blood, rust, unit, better) in rows.items()))

    def tabs(self, change={}, **how):
        """The tabs by name, with some rows changed, or taken out with None."""
        self.write({at: row for at, row in (ROWS | change).items() if row}, **how)
        return {tab["label"]: tab for tab in speed.made(self.root)}

    def row(self, tab, name, *row):
        return next(one for one in self.tabs({(tab, name): row})[tab]["rows"] if one["name"] == name)

    def stops(self, *words, **how):
        with self.assertRaises(SiteError) as raised:
            self.tabs(**how)
        for word in ("landing_page/speed.toml", *words):
            self.assertIn(word, str(raised.exception))

    def test_a_share_where_less_is_better(self):
        row = self.row("crates", "ropey: insert", "68.0", "65.6", "ns", "less")
        self.assertEqual(row, {"name": "ropey: insert", "share": "0.964706", "gain": "96% of Rust", "blood": "68.0 ns", "rust": "65.6 ns"})
        self.assertEqual(self.row("crates", "ropey: insert", "50.0", "60.0", "ns", "less")["gain"], "120% of Rust")

    def test_a_share_where_more_is_better(self):
        row = self.row("HTTP", "GET /, a text", "388000", "420000", "requests/s", "more")
        self.assertEqual(row, {"name": "GET /, a text", "share": "0.923810", "gain": "92% of Rust", "blood": "388 k/s", "rust": "420 k/s"})

    def test_rounding(self):
        # A half goes up, in the share and in the numbers.
        self.assertEqual(self.row("crates", "ropey: insert", "200.0", "125.0", "ns", "less")["gain"], "63% of Rust")
        self.assertEqual(self.row("HTTP", "GET /, a text", "388499", "420500", "requests/s", "more")["blood"], "388 k/s")
        self.assertEqual(self.row("HTTP", "GET /, a text", "388499", "420500", "requests/s", "more")["rust"], "421 k/s")
        row = self.row("crates", "tiktoken: 20 tokens", "3257.7", "3256.9", "ns", "less")
        self.assertEqual((row["gain"], row["blood"], row["rust"]), ("100% of Rust", "3.26 µs", "3.26 µs"))
        self.assertEqual(self.row("crates", "tiktoken: 20 tokens", "999.9", "1000.0", "ns", "less")["rust"], "1.00 µs")

    def test_headlines_and_sentences(self):
        tabs = self.tabs()
        self.assertEqual({name: f"{tab['headline']}% {tab['sentence']}" for name, tab in tabs.items()}, {
            "crates": "96% of Rust’s speed at inserting into a ropey text.",
            "small calls": "14% of Rust’s speed in the worst of these small calls. that is 5.1 ns more.",
            "data": "54% of Rust’s speed for a list of 16 numbers. for 10,000 it is 97%.",
            "HTTP": "92% of Rust’s requests per second, with axum and a handler in Blood."})
        self.assertEqual([tab["workload"] for tab in tabs.values()], ["call", "call", "what comes back", "request"])
        # Another call is the worst one.
        worse = self.tabs({("small calls", "&self -> u64"): ("10.0", "1.0", "ns", "less")})["small calls"]
        self.assertEqual((worse["headline"], worse["sentence"]), ("10", "of Rust’s speed in the worst of these small calls. that is 9.0 ns more."))

    def test_a_sentence_that_is_not_true_any_more(self):
        faster = ("0.5", "0.6", "ns", "less")
        self.stops("small calls", "worst small call", change={at: faster for at in ROWS if at[0] == "small calls"})

    def test_the_words_in_the_hero(self):
        """It says that a small call costs a few ns more: not of 10 or more, also if that is not the worst share."""
        at = ("small calls", "&self -> u64")
        self.tabs({at: ("109.9", "100.0", "ns", "less")})
        for blood, rust in [("10.5", "0.5"), ("110.0", "100.0"), ("29.0", "0.8")]:
            with self.subTest(blood):
                self.stops("`&self -> u64`", "a few ns more", "landing_page/app/ex_hero.blood", change={at: (blood, rust, "ns", "less")})
        self.assertIn('"a few ns more than in Rust"', (TOOLS.parent / "app/ex_hero.blood").read_text(encoding="utf-8"))

    def test_a_row_with_0(self):
        for row in [("0.0", "65.6"), ("68.0", "0"), ("-1.0", "65.6"), ("nan", "65.6"), ("inf", "65.6"), ("true", "65.6"), ('"68.0"', "65.6")]:
            with self.subTest(row):
                self.stops("ropey: insert", "above 0", change={("crates", "ropey: insert"): (*row, "ns", "less")})

    def test_a_tab_without_rows(self):
        self.stops("`HTTP`", "no row", change={("HTTP", "GET /, a text"): None})

    def test_a_number_that_a_sentence_needs(self):
        for at in [("crates", "ropey: insert"), ("data", "Vec<u32>, 16"), ("data", "Vec<u32>, 10,000")]:
            with self.subTest(at):
                self.stops(f"`{at[0]}`", f"`{at[1]}`", change={at: None})

    def test_what_is_no_row(self):
        self.stops("`let a = f(x)`", change={("crates", "let a = f(x)"): ("1.0", "1.0", "ns", "less")})
        self.stops("`others`", change={("others", "ropey: insert"): ("1.0", "1.0", "ns", "less")})
        self.stops("`better`", change={("crates", "ropey: insert"): ("1.0", "1.0", "ns", "best")})
        self.stops("`unit`", change={("crates", "ropey: insert"): ("1.0", "1.0", "s", "less")})
        self.stops("`machine`", more='machine = "a"\n')
        self.stops("`machine`", head=HEAD + 'machine = "a"\n')
        for head in ["", HEAD.replace("a" * 40, "main"), HEAD.replace("2026-12-31", '"today"')]:
            self.stops("`date`", "`commit`", head=head)
        self.stops("`commit`", more='commit = "main"\n')
        self.tabs(more=f'commit = "{"b" * 40}"\n')
        self.file("landing_page/speed.toml", "date = ")
        with self.assertRaisesRegex(SiteError, "landing_page/speed.toml"):
            speed.made(self.root)

    def test_the_same_row_twice(self):
        self.write(ROWS)
        path = self.root / "landing_page/speed.toml"
        path.write_text(path.read_text() + '\n[[row]]\ntab = "crates"\nname = "ropey: insert"\nblood = 1.0\nrust = 1.0\nunit = "ns"\nbetter = "less"\n')
        with self.assertRaisesRegex(SiteError, "ropey: insert.*twice"):
            speed.made(self.root)

    def test_what_the_page_gets(self):
        self.tabs()
        said = speed.blood(speed.made(self.root))
        for line in ['0u64 => ("ropey: insert", 0.964706, "96% of Rust", "68.0 ns", "65.6 ns"),', '0u32 => 2u64,', '3u32 => "HTTP",', '1u32 => "14",',
                     '2u32 => "of Rust’s speed for a list of 16 numbers. for 10,000 it is 97%.",']:
            self.assertIn(line, said)


class Measured(Case):
    """What the recipes print."""
    def setUp(self):
        super().setUp()
        (self.root / "landing_page").mkdir()
        self.waited, self.calls = [], []
        # The last line is what blood.sh has chosen: named by the files of blood-fork/.
        self.said = {"_library": "", "bench": printed("bench.txt"), "demo-server": printed("demo-server.txt"), "git status": "", "git rev-parse": "b" * 40 + "\n",
                     "git -C": "c" * 40 + "\n", "bash": f"what a build says\n/logs/blood-{'c' * 12} /logs/std-{'c' * 12}\n"}

    def run_(self, *command, env=None):
        self.calls.append(command)
        if command[0] == "just":
            self.assertEqual(env, {"BLOOD_COMPILER": f"/logs/blood-{'c' * 12}", "BLOOD_STD_STORE": f"/logs/std-{'c' * 12}"})
            return self.said[command[1]]
        return self.said[" ".join(command[:2]) if command[0] == "git" else command[0]]

    def recipes(self):
        return [" ".join(call[1:]) for call in self.calls if call[0] == "just"]

    def measure(self, load=1.9, **env):
        """`load`: a number, or what the machine has each time that it is asked, the last one from then on."""
        loads = [load] if isinstance(load, float) else list(load)
        speed.measure(self.root, ["just"], run=self.run_, load=lambda: loads.pop(0) if len(loads) > 1 else loads[0], wait=self.waited.append,
                      env=env, today=datetime.date(2027, 1, 3))
        return (self.root / "landing_page/speed.toml").read_text(encoding="utf-8")

    def stops(self, *words, load=0.0, **env):
        with self.assertRaises(SiteError) as raised:
            self.measure(load, **env)
        for word in words:
            self.assertIn(word, str(raised.exception))
        self.assertFalse((self.root / "landing_page/speed.toml").exists())

    def test_bench(self):
        found = speed.from_bench(printed("bench.txt"))
        # Rust's number is the first one in what it prints.
        self.assertEqual(found["getter: &self -> u64"], (Decimal("1.6"), Decimal("2.1")))
        self.assertEqual(found["-> Vec<u32>, 10,000"], (Decimal("489.7"), Decimal("738.7")))
        self.assertEqual(found["tiktoken: 83 B -> 20 tokens"], (Decimal("10282.7"), Decimal("13101.9")))
        # Numbers without a space between them, and something behind them.
        self.assertEqual(found["sort_by_key: 100,000"], (Decimal("6966443.0"), Decimal("8485363.0")))
        self.assertEqual(len(found), 32)

    def test_demo_server(self):
        self.assertEqual(speed.from_server(printed("demo-server.txt")), {
            "POST /notes": (Decimal(3704), Decimal(2574)), "GET /": (Decimal(3957), Decimal(7568)), "GET /notes/0": (Decimal(4854), Decimal(4268))})

    def test_what_is_written(self):
        said = self.measure()
        # The first round only builds, so that no compiler runs beside what is measured.
        self.assertEqual(self.recipes(), ["_library speed speed", "bench release 1", "demo-server 1 1 1", "bench release 500", "demo-server"])
        self.assertIn(f'date = 2027-01-03\ncommit = "{"b" * 40}"\n', said)
        self.assertIn('tab = "HTTP"\nname = "GET /notes/0, JSON"\nblood = 4854\nrust = 4268\nunit = "requests/s"\nbetter = "more"\n', said)
        self.assertIn('tab = "data"\nname = "String, 16 B"\nblood = 35.5\nrust = 29.6\nunit = "ns"\nbetter = "less"\n', said)
        self.assertEqual(said.count("[[row]]"), len(speed.SOURCES))
        # Nothing that says which machine it was.
        self.assertNotRegex(said, r"/repo|load: |\d threads")
        self.assertEqual([tab["label"] for tab in speed.made(self.root)], ["crates", "small calls", "data", "HTTP"])

    def test_a_busy_machine(self):
        self.stops("2.1", "load", "above 2", load=2.1)
        self.assertEqual(self.calls, [])

    def test_a_machine_that_gets_busy(self):
        """Its own builds are waited out before each recipe, and what does not end stops it."""
        self.measure([0.5, 7.0, 3.0, 1.0, 1.0])
        self.assertEqual(len(self.waited), 2)
        for quiet, last in [(1, "demo-server 1 1 1"), (2, "bench release 500")]:
            with self.subTest(last):
                self.calls = []
                (self.root / "landing_page/speed.toml").unlink(missing_ok=True)
                self.stops("9.0", "above 2", load=[1.0] * quiet + [9.0])
                self.assertEqual(self.recipes()[-1], last)

    def test_another_compiler(self):
        """What is measured is the compiler of the commit that is written down."""
        self.stops("BLOOD_COMPILER", BLOOD_COMPILER="/a/blood")
        self.assertEqual(self.calls, [])
        # The one of another checkout, which a shell can have for all its commands, is not taken.
        self.said["git status"] = " M blood-fork\n"
        self.stops("blood-fork", "commit", BLOOD_STD_STORE="/a/std")
        self.assertIn("--ignore-submodules=none", self.calls[-1])
        self.assertNotIn("bash", [call[0] for call in self.calls])
        self.said["git status"] = ""
        self.said["bash"] = "/logs/blood-dddddddddddd /logs/std-dddddddddddd\n"
        self.stops("blood-dddddddddddd", "blood-fork", "c" * 12)
        self.assertEqual(self.recipes(), [])

    def test_numbers_that_the_page_cannot_have(self):
        """A file that is good stays when the new numbers would stop the build."""
        before = self.measure()
        for row, other in [(r"ropey: insert +\S+", "ropey: insert 0.0"), (r"(?m)^( *[-&g\S].*?) +\d+\.\d +(\d+\.\d) +-?\d+\.\d$", r"\1 \2 \2 0.0")]:
            with self.subTest(row):
                self.said["bench"] = re.sub(row, other, printed("bench.txt"))
                with self.assertRaises(SiteError):
                    self.measure()
                self.assertEqual((self.root / "landing_page/speed.toml").read_text(encoding="utf-8"), before)

    def test_the_worst_small_call_is_the_worst_of_all(self):
        """Of all that `bench` prints, and not only of those that the page shows."""
        found = speed.from_bench(printed("bench.txt"))
        self.assertEqual(speed.worst_small_call(found), "Option<object> -> u64, None")
        self.said["bench"] = re.sub(r"(-> Option<Point> +1\.7 +)6\.0", r"\g<1>60.0", printed("bench.txt"))
        self.stops("`-> Option<Point>`", "worst small call", "SOURCES")

    def test_changed_files(self):
        self.said["git status"] = " M driver/src/main.rs\n"
        self.stops("driver/src/main.rs", "commit")
        self.assertNotIn("bench", [call[1] for call in self.calls])

    def test_output_without_a_row(self):
        for recipe, row in [("bench", "ropey: insert"), ("demo-server", "GET /notes/0")]:
            with self.subTest(recipe):
                self.said |= {"bench": printed("bench.txt"), "demo-server": printed("demo-server.txt")}
                self.said[recipe] = re.sub(rf"(?m)^ *{re.escape(row)} .*\n", "", self.said[recipe])
                self.stops(f"just {recipe}", f"`{row}`")

    def test_only_one_of_the_two_servers(self):
        self.said["demo-server"] = self.said["demo-server"].partition("/repo/conformance")[0]
        self.stops("just demo-server")


class Real(unittest.TestCase):
    """The repository that this file is in."""
    ROOT = TOOLS.parents[1]

    def test_the_programs_still_print_these_rows(self):
        names = {"bench": "e2e/speed/src/main.blood", "demo-server": "conformance/web/examples/load.rs"}
        for source in speed.SOURCES:
            self.assertIn(f'"{source.printed}"', (self.ROOT / names[source.recipe]).read_text(encoding="utf-8"))

    def test_the_names_on_the_page(self):
        """A name is what the program prints, without what stands before the signature, or the one that SHORTER has for it."""
        self.assertEqual(set(speed.SHORTER) - {source.printed for source in speed.SOURCES}, set())
        for source in speed.SOURCES:
            if source.printed not in speed.SHORTER:
                self.assertTrue(source.printed.endswith(source.name), source)
            # A shorter one says nothing that is not printed, but for these words.
            said = {word for word in re.split(r"[\s:,]+", source.name) if word not in source.printed}
            self.assertLessEqual(said, {"count", "a", "text", "JSON"}, source)

    def test_the_worst_small_call_of_the_docs(self):
        table = (self.ROOT / "docs/performance.md").read_text(encoding="utf-8").partition("\n## ")[0]
        found = {name: (Decimal(ours), Decimal(rusts)) for name, rusts, ours in re.findall(r"^\| `(.+?)` \| ([\d.]+) \| ([\d.]+) \|", table, re.M)}
        self.assertGreater(len(found), 20)
        worst = speed.worst_small_call(found).replace("Option<object> as an argument, None", "Option<object> -> u64, None")
        self.assertIn(worst, [source.printed for source in speed.SOURCES if source.tab == "small calls"])

    def test_the_numbers_of_the_site(self):
        tabs = speed.made(self.ROOT)
        self.assertEqual([tab["label"] for tab in tabs], ["crates", "small calls", "data", "HTTP"])
        self.assertEqual(sum(len(tab["rows"]) for tab in tabs), len(speed.SOURCES))

    def test_no_code_in_the_texts(self):
        """lock.py does not look into what this writes, as the names of the rows read like code."""
        for tab in speed.made(self.ROOT):
            for text in (tab["label"], tab["workload"], tab["sentence"]):
                self.assertIsNone(lock.READS.search(f'"{text}"'), text)


if __name__ == "__main__":
    unittest.main()
