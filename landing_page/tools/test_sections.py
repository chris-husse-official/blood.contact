"""Sections and parts, what is written for the site, and that the build stops when one is broken.

Run: python3 -I landing_page/tools/test_sections.py. It builds nothing.
"""
import html
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import site_data  # noqa: E402
from sections import SiteError, sections  # noqa: E402


class Case(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def file(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def of(self, text, name="a.blood"):
        return sections(self.file(name, text))

    def fails(self, text, *words, name="a.blood"):
        with self.assertRaises(SiteError) as raised:
            self.of(text, name)
        for word in words:
            self.assertIn(word, str(raised.exception))


class Sections(Case):
    def test_a_section(self):
        found = self.of("before\n// site: one\nlet a = 1\n// site: end\nafter\n")["one"]
        self.assertEqual((found.name, found.first, found.lines, found.parts), ("one", 3, ("let a = 1",), {}))
        self.assertTrue(found.file.endswith("a.blood"))

    def test_two_sections(self):
        found = self.of("// site: one\na\n// site: end\nb\n// site: two\nc\n\nd\n// site: end\n")
        self.assertEqual({name: section.lines for name, section in found.items()}, {"one": ("a",), "two": ("c", "", "d")})

    def test_the_comment_sign_of_the_language(self):
        self.assertEqual(self.of("# site: one\nls\n# site: end\n", "a.sh")["one"].lines, ("ls",))
        self.assertEqual(self.of("// site: one\nfn a() {}\n// site: end\n", "a.rs")["one"].lines, ("fn a() {}",))
        self.assertEqual(self.of("// site: one\nls\n", "a.sh"), {})

    def test_a_section_in_another(self):
        self.fails("// site: one\na\n// site: two\nb\n// site: end\n", "a.blood:3:", "`two`", "`one`", "line 1")

    def test_no_end(self):
        self.fails("a\n// site: one\nb\n", "a.blood:2:", "`one`", "site: end")

    def test_an_end_of_nothing(self):
        self.fails("a\n// site: end\n", "a.blood:2:")

    def test_the_same_name_twice(self):
        self.fails("// site: one\na\n// site: end\n// site: one\nb\n// site: end\n", "a.blood:4:", "`one`", "line 1")

    def test_markers_that_would_be_shown(self):
        for line in ["let a = 1 // site: end", "// site: Two Words", "// site:end", "//site: end", "// site:"]:
            self.fails(f"// site: one\na\n{line}\n// site: end\n", "a.blood:3:")

    def test_an_empty_section(self):
        self.fails("// site: one\n\n// site: end\n", "a.blood:1:", "`one`")

    def test_indentation(self):
        found = self.of("  {\n    // site: one\n    a {\n\n        b\n    }\n    // site: end\n")["one"]
        self.assertEqual(found.lines, ("a {", "", "    b", "}"))

    def test_what_only_looks_like_a_marker(self):
        for line in ['a // site part: x "a"', 'a // sitepart: x', "a // site", "a // Site: x", "a //site-part: x", "a //refused: x", '"// refused: x"', '"// site: end"', '"site-part"',
                     '/* site: end */', "/// site: end", 'a // site part: x "a" // refused: type', 'a // refused: type // site part: x "a"']:
            with self.subTest(line):
                self.fails(f"// site: one\na\n{line}\n// site: end\n", "a.blood:3:")
        self.assertEqual(self.of('// site: one\n"http://site.org" // the site: a\n// site: end\n')["one"].lines, ('"http://site.org" // the site: a',))

    def test_what_is_outside_of_a_section_is_not_shown(self):
        for line in ["// site of the crash", "/// Site: of the crash", 'let a = "// site: end"', "// sitepart"]:
            with self.subTest(line):
                self.assertEqual(self.of(f"{line}\n// site: one\na\n// site: end\n{line}\n")["one"].lines, ("a",))
        for line in ["// site:", "// site: Two Words", "//site: two", "// site: end", 'a // site: two']:
            with self.subTest(line):
                self.fails(f"// site: one\na\n// site: end\n{line}\n", "a.blood:4:")

    def test_a_marker_in_a_heredoc(self):
        for inside in ["# site: two", "don't\n# site-part: a \"x\"\nit's", "x # site-part"]:
            with self.subTest(inside):
                self.fails(f"# site: one\ncat << E\n{inside}\nE\n# site: end\n", "a.sh:", name="a.sh")


class Parts(Case):
    def test_a_part(self):
        found = self.of('    // site: one\n    a\n    f(x, y) // site-part: both "x, y"\n    // site: end\n')["one"]
        self.assertEqual((found.lines, found.parts), (("a", "f(x, y)"), {"both": (1, 2, 6)}))

    def test_quotes_need_no_escape(self):
        found = self.of('// site: one\nf(.Some("x")) // site-part: value ".Some("x")"\n// site: end\n')["one"]
        self.assertEqual(found.parts, {"value": (0, 2, 12)})

    def test_parts_in_a_part(self):
        found = self.of('// site: one\n{ x } { y } // site-part: all "{ x } { y }" // site-part: x "{ x }"\n// site: end\n')["one"]
        self.assertEqual((found.lines, found.parts), (("{ x } { y }",), {"all": (0, 0, 11), "x": (0, 0, 5)}))

    def test_a_shell_file(self):
        found = self.of('# site: one\nls -l # site-part: how "-l"\n# site: end\n', "a.sh")["one"]
        self.assertEqual((found.lines, found.parts), (("ls -l",), {"how": (0, 3, 5)}))

    def test_what_is_wrong(self):
        for line, word in [('f(x, x) // site-part: a "x"', "2 times"), ('f(y) // site-part: a "x"', "0 times"), ("f(x) // site-part: a x", "site-part"), ('f(aaa) // site-part: a "aa"', "2 times"),
                           ('f(x) // site-part: a ""', "site-part"), ('f(x, y) // site-part: a "x," // site-part: b ", y"', "`b`"),
                           ('f(x, y) // site-part: a "x" // site-part: a "y"', "`a`")]:
            with self.subTest(line):
                self.fails(f"// site: one\n{line}\n// site: end\n", "a.blood:2:", word)
        self.fails('f(x) // site-part: a "x"\n', "a.blood:1:")

    def test_the_note_of_a_refusal_is_not_shown(self):
        found = self.of('// site: one\nmove a // site-part: mark "move a" // refused: live_view\nb // refused: type\n// site: end\n')["one"]
        self.assertEqual((found.lines, found.parts), (("move a", "b"), {"mark": (0, 0, 6)}))

    def test_other_comments_are_shown(self):
        self.assertEqual(self.of("// site: one\na // why\n// site: end\n")["one"].lines, ("a // why",))


HARD = ['let a = "${f("x")} <b> & \\"q\\" \\\\ $$5" // </span> & "', "r\"\\\" < '&' `${`", "    &lt; \\n ${ \t é 🦀 }"]


CALL = "// site: call\nlet a = f(x)\n// site: end\n"


class Site(Case):
    """site_data.py on a small site."""
    def setUp(self):
        super().setUp()
        self.file("examples/one/src/main.blood", '// site: call\nlet a = f(x) // site-part: mark "f(x)"\n// site: end\n')
        self.file("examples/one/expected/main.txt", "1 < 2\n")

    def page(self, text):
        self.file("landing_page/app/page.blood", f"namespace bl_app\n{text}\n")

    def data(self):
        site_data.write(self.root)
        return (self.root / "landing_page/app/code_data.blood").read_text(encoding="utf-8")

    def refused(self, *words):
        with self.assertRaises(SiteError) as raised:
            self.data()
        for word in words:
            self.assertIn(word, str(raised.exception))
        self.assertFalse((self.root / "landing_page/app/code_data.blood").exists())

    def test_what_is_written(self):
        self.page('code_rows("examples/one/src/main.blood#call", "mark", mut v)\ncode_part("examples/one/src/main.blood#call", "mark", mut v)\n'
                  'code_str("examples/one/expected/main.txt", "")\ncode_str("examples/one/src/main.blood#call", "mark")\ncode_word("examples/one/src/main.blood#call", "mark", "from", mut v)')
        data = self.data()
        self.assertEqual(data.count('return "f(x)"'), 2)
        self.assertIn('<mark>', data)
        self.assertIn('return "1 < 2"', data)
        self.assertIn('return "<span class=\\"tk-f\\">f</span><span class=\\"tk-p\\">(</span>x<span class=\\"tk-p\\">)</span>"', data)
        self.assertNotIn("site-part", data)
        self.assertEqual(data, self.data())

    def test_the_linked_release(self):
        """The page has the tag where the file has `$RELEASE`. What is accepted is the file's own words."""
        at = "examples/one/commands.sh#install"
        self.file("examples/one/commands.sh", '# site: install\ncurl "https://a/$RELEASE/b" $RELEASES | sh # site-part: url "https://a/$RELEASE/b"\n# site: end\n')
        self.page(f'code_str("{at}", "")\ncode_str("{at}", "url")\ncode_rows("{at}", "url", mut v)')
        self.refused("landing_page/release.toml", "landing_page/app/page.blood:2")
        self.file("landing_page/release.toml", 'tag = "v1.2.3-rust.4"\n')
        data = self.data()
        self.assertIn('return "https://a/v1.2.3-rust.4/b"', data)
        self.assertEqual(data.count("v1.2.3-rust.4"), 3)
        self.assertEqual(data.count("$$RELEASES"), 2)
        self.assertNotIn("$$RELEASE/", data)
        self.assertEqual(site_data.read(self.root)[1][at].code, 'curl "https://a/$RELEASE/b" $RELEASES | sh')
        # In other languages it is code like any other.
        self.file("examples/one/src/main.blood", '// site: call\nlet a = "$RELEASE"\n// site: end\n')
        self.page('code_str("examples/one/src/main.blood#call", "")')
        self.assertIn('$$RELEASE', self.data())

    def test_every_byte_comes_back(self):
        self.file("examples/one/src/hard.blood", "// site: hard\n" + "\n".join(HARD) + "\n// site: end\n")
        self.page('code_rows("examples/one/src/hard.blood#hard", "", mut v)\ncode_str("examples/one/src/hard.blood#hard", "")')
        rows, plain = re.findall(r'return "(.*)" \}$', self.data(), re.M)
        self.assertNotRegex(rows, r"(?<!\$)(\$\$)*\$(?!\$)")
        self.assertEqual(unquoted(plain), "\n".join(HARD))
        shown = unquoted(rows).split('<span class="source-row">')[1:]
        self.assertEqual([html.unescape(re.sub(r"<[^>]*>", "", row)) for row in shown], HARD)

    def test_a_lost_end_names_the_file_the_line_and_the_use(self):
        self.file("examples/one/src/main.blood", "\n// site: call\nlet a = 1\n")
        self.page('code_rows("examples/one/src/main.blood#call", "mark", mut v)')
        self.refused("examples/one/src/main.blood:2:", "landing_page/app/page.blood:2")

    def test_a_part_that_is_lost(self):
        use = 'code_rows("examples/one/src/main.blood#call", "mark other", mut v)'
        self.page(use)
        self.refused("examples/one/src/main.blood:1:", "no part `other`", "landing_page/app/page.blood:2", use[:-len(", mut v)")])
        for line in ["let a = f(x)", 'let a = f(x) // site-part: marked "f(x)"']:
            with self.subTest(line):
                self.file("examples/one/src/main.blood", f"// site: call\n{line}\n// site: end\n")
                self.page('code_rows("examples/one/src/main.blood#call", "mark", mut v)')
                self.refused("examples/one/src/main.blood:1:", "no part `mark`", "landing_page/app/page.blood:2")

    def test_a_part_that_no_use_names(self):
        self.page('code_rows("examples/one/src/main.blood#call", "", mut v)')
        self.refused("examples/one/src/main.blood:2:", "`mark`", "landing_page/app/page.blood:2")
        self.page('code_rows("examples/one/src/main.blood#call", "", mut v)\ncode_str("examples/one/src/main.blood#call", "mark")')
        self.assertNotIn("<mark>", self.data())

    def test_a_whole_file_is_one_that_is_compared(self):
        for name in ["examples/one/src/main.blood", "examples/one/README.md", "rust/expected/a.txt"]:
            with self.subTest(name):
                self.file(name, CALL)
                self.page(f'code_str("{name}", "")')
                self.refused("`examples/<project>/", "expected/`", name, "landing_page/app/page.blood:2")

    def test_a_file_that_a_job_uses(self):
        for name in ["examples/one/src/deep/a.blood", "examples/one/bridge/src/deep/a.rs", "examples/one/refused/src/a.blood", "examples/one/expected/a.rs", "examples/one/commands.sh",
                     "examples/one/package.blood", "examples/one/main.blood", "rust/src/a.blood", "rust/bridge/src/deep/a.rs", "rust/refused/src/a.blood"]:
            with self.subTest(name):
                self.file(name, CALL.replace("//", "#") if name.endswith(".sh") else CALL)
                self.page(f'code_str("{name}#call", "")')
                self.assertIn("let a = f(x)", self.data())

    def test_a_file_that_no_job_uses(self):
        for name in ["examples/serde/notes/x.blood", "examples/one/README.md", "examples/one/other.sh", "examples/one/install.ps1", "examples/one/src/notes.md", "examples/one/src/a.rs", "examples/one/bridge/a.rs",
                     "examples/one/bridge/src/a.blood", "examples/one/refused/a.blood", "examples/one/refused/src/deep/a.blood", "examples/one/notes/src/a.blood", "examples/src/a.blood", "examples/a.blood",
                     "rust/a.blood", "rust/missing/a.rs", "rust/notes/src/a.blood", "rust/expected/a.txt", "e2e/one/src/a.blood"]:
            with self.subTest(name):
                self.file(name, CALL)
                self.page(f'code_str("{name}#call", "")')
                self.refused("no job compiles, runs or compares", name, "landing_page/app/page.blood:2")

    def test_a_file_beside_a_package_with_a_folder_for_its_sources(self):
        """Blood reads the files beside package.blood only if that names no `src`."""
        self.file("examples/one/other.blood", CALL)
        self.page('code_str("examples/one/other.blood#call", "")')
        self.file("examples/one/package.blood", 'Package { name: "one" } // src: "src"')
        self.data()
        self.file("examples/one/package.blood", 'Package { name: "one", src: "src" }')
        self.refused("no job compiles, runs or compares", "examples/one/other.blood")

    def test_the_exceptions(self):
        """Each is a file that is there, and has a reason."""
        self.assertEqual(list(site_data.UNTESTED), ["examples/start/install.ps1"])
        for name, reason in site_data.UNTESTED.items():
            self.assertTrue((TOOLS.parents[1] / name).is_file() and reason.strip())
            self.file(name, CALL.replace("//", "#"))
            self.page(f'code_str("{name}#call", "")')
            self.assertIn("let a = f(x)", self.data())

    def test_what_the_browser_test_gets(self):
        """The texts as they are on the page, so that it cuts nothing itself."""
        self.file("landing_page/release.toml", 'tag = "v1.2.3"\n')
        self.file("examples/one/commands.sh", "# site: install\n  a $RELEASE\n# site: end\n")
        self.page('code_str("examples/one/commands.sh#install", "")\ncode_word("examples/one/src/main.blood#call", "mark", "to", mut v)\ncode_word("examples/one/src/main.blood#call", "", "from", mut v)\n'
                  'code_str("examples/one/expected/main.txt", "")')
        self.data()
        self.assertEqual(json.loads((self.root / "landing_page/target/code.json").read_text(encoding="utf-8")), {
            "shown": {"examples/one/commands.sh#install": "a v1.2.3", "examples/one/src/main.blood#call": "let a = f(x)", "examples/one/expected/main.txt": "1 < 2"},
            "words": ["f(x)", "let a = f(x)"]})
        self.page("code_str(at)")
        self.refused("literal")
        self.assertFalse((self.root / "landing_page/target/code.json").exists())

    def test_references_to_nothing(self):
        for use in ['code_rows("examples/one/src/main.blood#gone", "", mut v)', 'code_rows("examples/one/src/gone.blood#call", "", mut v)',
                    'code_part("examples/one/src/main.blood#call", "gone", mut v)', 'code_rows("examples/one/src/main.blood", "", mut v)',
                    'code_str("README.md", "")', 'code_str("examples/../README.md", "")', 'code_str("examples/one/expected/gone.txt", "")',
                    'code_str("examples/one/expected/main.txt", "gone")']:
            with self.subTest(use):
                self.file("README.md", "a\n")
                self.page(use)
                self.refused("landing_page/app/page.blood:2", re.search(r'"([^"]*)"', use)[1])

    def test_an_argument_that_cannot_be_seen(self):
        for use in ['code_rows(at, "", mut v)', 'code_rows("examples/$name#a", "", mut v)', 'code_rows("a" + b, "", mut v)', "let f = code_rows", 'v.text("${code_str(at, "")}")',
                    'code_part("examples/one/src/main.blood#call", which, mut v)', 'code_rows("a\\n", "", mut v)', 'code_rows("examples/one/src/main.blood#call", mut v)', 'code_rows("examples/one/src/main.blood#call", parts, mut v)', 'code_rows(if a { "b" } else { "c" }, "", mut v)']:
            with self.subTest(use):
                self.page(use)
                self.refused("landing_page/app/page.blood:2", "literal")

    def test_what_is_no_use(self):
        self.page('// code_rows(at)\npub fn code_rows<M>(at: str, mut v: web.View<M>) {}\nlet a = "code_rows"')
        self.data()

    def test_the_builder_is_read_too(self):
        self.page("")
        self.file("landing_page/builder/main.blood", 'code_rows(at, "", mut v)\n')
        self.refused("landing_page/builder/main.blood:1", "literal")

    def test_the_command(self):
        self.page('code_rows(at, "", mut v)')
        ran = subprocess.run([sys.executable, "-I", TOOLS / "site_data.py", self.root], capture_output=True, text=True)
        self.assertEqual(ran.returncode, 1)
        self.assertIn("landing_page/app/page.blood:2", ran.stderr)
        self.assertNotIn("Traceback", ran.stderr)


def unquoted(text):
    """What Blood makes of a literal that the generator has written."""
    return re.sub(r'\\n|\\t|\\r|\\"|\\\\|\$\$', lambda found: {"\\n": "\n", "\\t": "\t", "\\r": "\r", "$$": "$"}.get(found[0], found[0][1:]), text)


if __name__ == "__main__":
    unittest.main()
