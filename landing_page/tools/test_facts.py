"""The crates, the counts and the feature map on the website, and that a source which cannot be read stops the build.

Run: python3 -I landing_page/tools/test_facts.py. It builds nothing.
"""
import json
import os
import re
import subprocess
import sys
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import facts  # noqa: E402
from sections import SiteError  # noqa: E402
from test_sections import Case  # noqa: E402

JUSTFILE = 'own := "\nrust rust rust/refused\nkept e2e/kept e2e/refused-kept\n"\n\nothers := "\nrx regex refused-regex\n"\n'
COVERAGE = """# Coverage

| Crate | Version | Tests | Pass | Gap |
|---|---|---:|---:|---:|
| one | 0.7.9 | 1113 | 1098 | 6 |
| two | 1.0.0 | 20 | 7 | 13 |

## Gaps

| Gap | Tests | By hand | What is missing |
|---|---:|---:|---|
| `a` | 20 | 0 | b |
"""
FEATURES = "".join(f'[{group}.a]\nrust = "a"\nstatus = "yes"\n' for group in
                   "type generics closure trait fn method lifetime impl dyn async result serde operator alias module macro panic thread crate target".split())
FEATURES += '[type.std.b]\nrust = "b"\nstatus = "no"\n[type.std.c]\nrust = "c"\nstatus = "never"\n[type.std.d]\nrust = "d"\nstatus = "unknown"\n[type.std.e]\nrust = "e"\nout = "x"\n'


NOT_YET = r"""
[[line]]
text = "no b, and no c."
features = ["type.std.b", "type.std.c", "type.std.d"]

[[line]]
text = "there are bugs."
says = [{ file = "docs/status.md", pattern = '^\| \d+ \|' }]
"""


class Repository(Case):
    def setUp(self):
        super().setUp()
        self.file("justfile", JUSTFILE)
        self.bridge("rust", 'serde = "1"')
        self.suite("kept", "kept", 'rayon = "1"')
        # The folder of a suite can have another name than its crate.
        self.suite("regex", "rx", 'regex = "=1.13.2"')
        self.file("docs/coverage.md", COVERAGE)
        self.file("features.toml", FEATURES)
        self.file("tests/imports/url/ratchet.tests", "# Each test.\na\tpasses\nb (line 1)\tmissing\ttype.std.b\nc\tfails\n")
        self.file("landing_page/release.toml", 'tag = "v1.2.3-rust.4"\n')
        self.file("docs/status.md", "## Known bugs\n\n| 1 | a |\n")
        self.file("landing_page/not-yet.toml", NOT_YET)
        self.file("landing_page/speed.toml", (TOOLS.parent / "speed.toml").read_text(encoding="utf-8"))

    def bridge(self, name, dependencies):
        self.file(f"{name}/bridge/Cargo.toml", f'[package]\nname = "{name}-bridge"\n\n[dependencies]\n{dependencies}\n')

    def suite(self, folder, name, dependencies):
        self.file(f"conformance/{folder}/Cargo.toml", f'[package]\nname = "{name}"\n\n{f"[dependencies]{chr(10)}{dependencies}" if dependencies else ""}\n')

    def stops(self, call, *words):
        with self.assertRaises(SiteError) as raised:
            call(self.root)
        for word in words:
            self.assertIn(word, str(raised.exception))


class Crates(Repository):
    def test_sorted(self):
        self.assertEqual(facts.crates(self.root), ["rayon", "regex", "serde"])

    def test_a_renamed_dependency(self):
        self.bridge("lru", 'upstream = { package = "lru", version = "=0.18.5" }')
        self.assertEqual(facts.crates(self.root), ["lru", "rayon", "regex", "serde"])

    def test_what_is_not_from_crates_io(self):
        self.bridge("lru", 'heap = { path = "../heap", version = "1" }\na = { git = "https://example.org/a" }\nb = { version = "1", registry = "ours" }')
        self.assertEqual(facts.crates(self.root), ["rayon", "regex", "serde"])

    def test_the_same_in_two_suites(self):
        self.bridge("lru", 'upstream = { package = "regex", version = "1" }\nserde = "1"')
        self.assertEqual(facts.crates(self.root), ["rayon", "regex", "serde"])

    def test_a_suite_without_one(self):
        self.suite("kept", "kept", "")
        self.assertEqual(facts.crates(self.root), ["regex", "serde"])

    def test_dependencies_of_one_target(self):
        self.bridge("lru", '[target."cfg(unix)".dependencies]\ntokio = "1"')
        self.assertIn("tokio", facts.crates(self.root))

    def test_those_of_tests_and_build_scripts_do_not_count(self):
        self.bridge("lru", '[dev-dependencies]\na = "1"\n[build-dependencies]\nb = "1"')
        self.assertEqual(facts.crates(self.root), ["rayon", "regex", "serde"])

    def test_a_crate_that_no_suite_uses(self):
        self.suite("plainlib", "plainlib", 'a = "1"')
        self.file("examples/one/bridge/Cargo.toml", '[dependencies]\nb = "1"\n')
        self.assertEqual(facts.crates(self.root), ["rayon", "regex", "serde"])

    def test_imported_by_name(self):
        self.file("tests/imports/jiff/package.blood", 'Package {\n    name: "jiff_tests"\n    // Crate { name: "no" }\n'
                  '    ffi: Ffi { rust: Rust { crates: [\n        Crate { name: "jiff", version: "1", features: ["serde"] }\n        Crate { version: "1", name: "regex" }\n    ] } }\n}\n')
        self.file("tests/imports/README.md", "")
        self.assertEqual(facts.crates(self.root), ["jiff", "rayon", "regex", "serde"])

    def test_an_import_that_names_none(self):
        self.file("tests/imports/jiff/package.blood", 'Package { name: "jiff_tests" }')
        self.stops(facts.crates, "tests/imports/jiff/package.blood", "names no crate")

    def test_an_empty_list(self):
        for folder, name in (("kept", "kept"), ("regex", "rx")):
            self.suite(folder, name, "")
        self.bridge("rust", "")
        self.stops(facts.crates, "no suite uses a crate")

    def test_a_suite_that_is_not_there(self):
        self.file("justfile", JUSTFILE.replace("rx regex", "ry regex"))
        self.stops(facts.crates, "justfile", "`ry`", "conformance/")

    def test_lists_that_are_gone(self):
        self.file("justfile", JUSTFILE.replace("others :=", "suites :="))
        self.stops(facts.crates, "justfile", "`others`")

    def test_a_dependency_that_says_where_it_is_elsewhere(self):
        self.bridge("lru", "a = { workspace = true }")
        self.stops(facts.crates, "lru/bridge/Cargo.toml", "`a`", "workspace")

    def test_a_file_that_is_no_toml(self):
        self.file("rust/bridge/Cargo.toml", "[dependencies\n")
        self.stops(facts.crates, "rust/bridge/Cargo.toml")


class Counts(Repository):
    def test_the_sums(self):
        self.assertEqual(facts.ported(self.root), (1105, 1133, 2))

    def test_a_table_that_is_not_there(self):
        self.file("docs/coverage.md", "# Coverage\n")
        self.stops(facts.ported, "docs/coverage.md", "just coverage")
        self.file("docs/coverage.md", COVERAGE.replace("| Pass |", "| Good |"))
        self.stops(facts.ported, "docs/coverage.md", "just coverage")

    def test_no_file(self):
        (self.root / "docs/coverage.md").unlink()
        self.stops(facts.ported, "docs/coverage.md")


class Release(Repository):
    def test_the_tag(self):
        self.assertEqual(facts.release(self.root), "v1.2.3-rust.4")
        self.assertTrue(facts.release(TOOLS.parents[1]))

    def test_what_is_no_tag(self):
        for text in ['', 'tag = "latest"', 'tag = 1', 'tag = "v1.2.3; rm a"', 'tag = "v1.2.3\\n"', 'tag = "v1.2.3"\nbridge = "a"', "tag = "]:
            with self.subTest(text):
                self.file("landing_page/release.toml", text)
                self.stops(facts.release, "landing_page/release.toml")
        (self.root / "landing_page/release.toml").unlink()
        self.stops(facts.release, "landing_page/release.toml")

    def test_the_tag_that_is_given(self):
        with mock.patch.dict(os.environ, RELEASE="v1.2.3-rust.5"):
            self.assertEqual(facts.release(self.root), "v1.2.3-rust.5")
        for tag in ["latest", "v1.2.3; rm a", "v1.2.3\n"]:
            with self.subTest(tag), mock.patch.dict(os.environ, RELEASE=tag):
                self.stops(facts.release, "RELEASE")

    def test_the_command(self):
        ran = subprocess.run([sys.executable, "-I", TOOLS / "facts.py", "release"], capture_output=True, text=True)
        self.assertEqual((ran.returncode, ran.stdout), (0, facts.release(TOOLS.parents[1]) + "\n"))


class NotYet(Repository):
    """The list of what is not there yet."""
    FILE = "landing_page/not-yet.toml"

    def test_the_lines(self):
        self.assertEqual(facts.not_yet(self.root), ["no b, and no c.", "there are bugs."])

    def test_a_feature_that_works_now(self):
        for status in ["no", "never", "unknown"]:
            with self.subTest(status):
                self.file("features.toml", FEATURES.replace(f'status = "{status}"', 'status = "yes"'))
                self.stops(facts.not_yet, self.FILE, "no b, and no c.", "features.toml", "`yes`", "type.std." + {"no": "b", "never": "c", "unknown": "d"}[status])
                self.stops(facts.write, self.FILE)

    def test_a_feature_that_says_nothing(self):
        """It is not there, it is a group, or it is left out."""
        for name in ["type.std.z", "type.std", "type.std.b.c", "type.std.b.rust", "type.std.e", ""]:
            with self.subTest(name):
                self.file(self.FILE, NOT_YET.replace("type.std.b", name))
                self.stops(facts.not_yet, self.FILE, "no b, and no c.", f"`{name}`", "features.toml")

    def test_a_file_that_does_not_say_it_any_more(self):
        self.file("docs/status.md", "## Known bugs\n")
        self.stops(facts.not_yet, self.FILE, "there are bugs.", "docs/status.md")
        (self.root / "docs/status.md").unlink()
        self.stops(facts.not_yet, "docs/status.md")

    def test_what_is_no_list(self):
        line = '[[line]]\ntext = "a"\n'
        for text, *words in [("", "no line"), (line, "`a`", "bears it out"), (line + "features = []\n", "`a`", "bears it out"), (line + 'features = "a"\n', "`a`"), ("[[line]]\nfeatures = [\"type.std.b\"]\n", "text"),
                             (line + 'why = "b"\n', "`a`"), ("a = 1\n" + NOT_YET, "`a`"), (line + 'says = [{ file = "docs/status.md" }]\n', "`a`"), (line + "says = [{ file = 'docs/status.md', pattern = '(' }]\n", "`a`"), ("[[line", "")]:
            with self.subTest(text):
                self.file(self.FILE, text)
                self.stops(facts.not_yet, self.FILE, *words)


class Written(Repository):
    def setUp(self):
        super().setUp()
        (self.root / "landing_page/app").mkdir(parents=True)

    def test_the_speeds(self):
        facts.write(self.root)
        self.assertIn('pub fn bench_row(tab: u32, row: u64) -> (str, f32, str, str, str) {', self.read("app/speed_data.blood"))
        self.assertEqual([tab["label"] for tab in json.loads(self.read("target/facts.json"))["speed"]], ["crates", "small calls", "data", "HTTP"])
        (self.root / "landing_page/speed.toml").unlink()
        self.stops(facts.write, "landing_page/speed.toml")
        self.assertFalse((self.root / "landing_page/app/speed_data.blood").exists())

    def read(self, name):
        return (self.root / "landing_page" / name).read_text(encoding="utf-8")

    def test_what_is_written(self):
        facts.write(self.root)
        said = self.read("app/facts_data.blood")
        for line in ('pub const CRATES: [str; 3] = ["rayon", "regex", "serde"]', "pub const CRATE_COUNT: u32 = 3u32", "pub const TESTS_PASS: u32 = 1105u32",
                     "pub const TESTS_ALL: u32 = 1133u32", "pub const PORTED: u32 = 2u32", "pub const IMPORT_PASS: u32 = 1u32", "pub const IMPORT_ALL: u32 = 3u32", "pub const IMPORTED: u32 = 1u32", 'pub const RELEASE: str = "v1.2.3-rust.4"', 'pub const NOT_YET: [str; 2] = ["no b, and no c.", "there are bugs."]'):
            self.assertIn(line + "\n", said)
        said = self.read("app/map_data.blood")
        self.assertIn("pub const MAP_WORKS: u32 = 20u32\n", said)
        self.assertIn("pub const MAP_ALL: u32 = 23u32\n", said)
        said = json.loads(self.read("target/facts.json"))
        del said["speed"]
        self.assertEqual(said, {
            "release": "v1.2.3-rust.4",
            "crates": ["rayon", "regex", "serde"], "crate_count": 3, "tests_pass": 1105, "tests_all": 1133, "ported": 2, "import_pass": 1, "import_all": 3, "imported": 1, "not_yet": ["no b, and no c.", "there are bugs."],
            "map": {"all": 23, "works": 20, "not yet": 1, "never": 1, "not tried": 1, "left out": 1, "bridge": 0}})

    def test_what_only_a_bridge_has(self):
        self.file("features.toml", FEATURES.replace('[fn.a]\nrust = "a"\n', '[fn.a]\nrust = "a"\nneeds = "blood::block_on"\n').replace('[dyn.a]\nrust = "a"\n', '[dyn.a]\nrust = "a"\nneeds = "expose(with = [..])"\n')
                  .replace('[impl.a]\nrust = "a"\n', '[impl.a]\nrust = "a"\nimport = "It makes up no names."\n'))
        facts.write(self.root)
        said = self.read("app/map_data.blood")
        self.assertIn("pub const MAP_BRIDGE: u32 = 3u32\n", said)
        for row in ("fn.a¶y¶a¶Only with a bridge.¶", "dyn.a¶y¶a¶Only with a bridge, and there with the mark `expose(with = [..])`.¶", "impl.a¶y¶a¶Only with a bridge: It makes up no names.¶"):
            self.assertIn(row, said)

    def test_the_tests_of_what_is_imported(self):
        self.file("tests/imports/url/ratchet.tests", "a\tpassed\n")
        self.stops(facts.write, "tests/imports/url/ratchet.tests", "`a\tpassed`")
        self.file("tests/imports/url/ratchet.tests", "# Each test.\n")
        self.stops(facts.write, "ratchet.tests")

    def test_without_features(self):
        facts.write(self.root)
        (self.root / "features.toml").unlink()
        self.stops(facts.write, "features.toml")
        # What an older build has left is not taken for this one.
        for name in ("app/facts_data.blood", "app/map_data.blood", "target/facts.json"):
            self.assertFalse((self.root / "landing_page" / name).exists(), name)

    def test_a_group_of_features_without_a_title(self):
        self.file("features.toml", FEATURES + '[new.a]\nrust = "a"\nstatus = "yes"\n')
        self.stops(facts.write, "map_data.py", "new")


class Real(unittest.TestCase):
    """The repository that this file is in."""
    ROOT = TOOLS.parents[1]

    def test_the_crates_that_the_page_had(self):
        found = facts.crates(self.ROOT)
        had = """tokio axum reqwest hyper serde serde_json regex tantivy datafusion wasmtime typst opendal crossbeam-channel ropey tiktoken-rs sqlparser
            rayon indexmap petgraph smallvec arrayvec quick_cache lru dashmap slotmap"""
        self.assertEqual(set(had.split()) - set(found), set())
        self.assertEqual(found, sorted(set(found)))
        # The names of the bridges, and our own crates.
        self.assertEqual({"upstream", "heap", "plainlib"} & set(found), set())

    def test_the_counts(self):
        passing, all_, ported = facts.ported(self.ROOT)
        self.assertTrue(0 < passing <= all_)
        self.assertEqual(ported, len(list(self.ROOT.glob("*/port.toml"))))

    def test_what_is_not_there_yet(self):
        found = facts.not_yet(self.ROOT)
        self.assertGreater(len(found), 3)
        # With the bridge they cross.
        self.assertFalse([line for line in found if "async" in line])

    def test_the_map(self):
        _, numbers = facts.map_data.made(self.ROOT / "features.toml")
        statuses = re.findall(r'^status = "(\w+)"$', (self.ROOT / "features.toml").read_text(encoding="utf-8"), re.M)
        self.assertEqual(numbers["all"], len(statuses))
        self.assertEqual(numbers["works"], statuses.count("yes"))
        self.assertTrue(0 < numbers["bridge"] < numbers["works"])


if __name__ == "__main__":
    unittest.main()
