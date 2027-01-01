"""The lock of the references, what a person reads when it is open, and that no code comes onto the page past it.

Run: python3 -I landing_page/tools/test_lock.py. It builds nothing.
"""
import io
import subprocess
import sys
import tomllib
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import lock  # noqa: E402
from sections import SiteError  # noqa: E402
from test_sections import Case  # noqa: E402

CALL = "examples/one/src/main.blood#call"
PRINTED = "examples/one/expected/main.txt"
PAGE = "landing_page/app/page.blood"
CODE = '// site: call\nlet a = f(x)\nlet b = a\n// site: end\n'
USE = f'''// beside: {CALL}
v.text("a is what f says.")
// beside: end
code_rows("{CALL}", "", mut v)
'''
WHY = "The text says that `a` comes from f, and line 1 calls f."


class Site(Case):
    """A small site in a repository, with one reference that is accepted."""
    def setUp(self):
        super().setUp()
        self.git("init", "-q")
        self.file("examples/one/src/main.blood", CODE)
        self.file(PRINTED, "1\n")
        self.file(PAGE, USE)
        allowed = mock.patch.object(lock, "ALLOWED", ())
        allowed.start()
        self.addCleanup(allowed.stop)
        self.first = self.commit()
        self.accept(CALL, WHY)

    def git(self, *words, root=None):
        ran = subprocess.run(["git", "-C", root or self.root, "-c", "user.name=a", "-c", "user.email=a@b", "-c", "commit.gpgsign=false", *words], capture_output=True, text=True)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        return ran.stdout.strip()

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-qm", "a")
        return self.git("rev-parse", "HEAD")

    def run_(self, *words):
        out = io.StringIO()
        with redirect_stdout(out):
            lock.main(self.root, list(words))
        return out.getvalue()

    def accept(self, *words):
        return self.run_("accept", *words)

    def entries(self):
        return tomllib.loads((self.root / lock.LOCK).read_text(encoding="utf-8"))["reference"]

    def fails(self, *words, command=("check",), no=()):
        """The command stops, and says all of this."""
        with self.assertRaises(SiteError) as raised:
            self.run_(*command)
        said = str(raised.exception)
        for word in words:
            self.assertIn(word, said)
        for word in no:
            self.assertNotIn(word, said)
        return said


class Lock(Site):
    def test_what_is_accepted_passes(self):
        self.run_("check")
        self.assertIn("nothing is open", self.run_("review"))
        entry, = self.entries()
        self.assertEqual(list(entry), ["reference", "used_in", "code", "text", "commit", "why"])
        self.assertEqual((entry["reference"], entry["used_in"], entry["commit"], entry["why"]), (CALL, [PAGE], self.first, WHY))
        self.assertRegex(entry["code"] + entry["text"], r"\A[0-9a-f]{128}\Z")

    def test_changed_code(self):
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        said = ["the code has changed", CALL, "- let a = f(x)", "+ let a = g(x)", "  let b = a", self.first, f"{PAGE}:2:", '"a is what f says."', WHY, f"just site-accept '{CALL}' \"<why the text fits the code>\""]
        self.fails(*said)
        review = self.run_("review")
        for word in said:
            self.assertIn(word, review)

    def test_changed_text(self):
        self.file(PAGE, USE.replace("what f says", "what g says"))
        said = self.fails("the text beside it has changed", CALL, '"a is what g says."', "let a = f(x)", "just site-accept", no=["the code has changed"])
        self.assertNotIn("+ let", said)

    def test_both_have_changed(self):
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        self.file(PAGE, USE.replace("what f says", "what g says"))
        self.fails("the code and the text beside it have changed")

    def test_what_changes_nothing_that_is_shown(self):
        self.file("examples/one/src/main.blood", "\n" + CODE.replace("\nlet", "\n    let").replace("f(x)", 'f(x) // refused: type'))
        self.file(PAGE, "\n" + USE.replace("v.text", "  v.text").replace('")\n', '")  \n\n'))
        self.run_("check")

    def test_a_shallow_clone(self):
        """It needs the history only for the old code, and says so where that is missing."""
        self.commit()
        self.file("other", "")
        self.commit()
        clone = self.root / "clone"
        self.git("clone", "-q", "--depth", "1", f"file://{self.root}", clone)
        with redirect_stdout(io.StringIO()):
            lock.main(clone, ["check"])
        (clone / "examples/one/src/main.blood").write_text(CODE.replace("f(x)", "g(x)"))
        with self.assertRaises(SiteError) as raised:
            lock.main(clone, ["check"])
        for word in ["the code has changed", f"{self.first}, which is not in this clone", f"git fetch --depth 1 origin {self.first}", "  let a = g(x)"]:
            self.assertIn(word, str(raised.exception))
        self.assertNotIn("f(x)", str(raised.exception))

    def test_an_entry_that_names_another_commit(self):
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        other = self.commit()
        path = self.root / lock.LOCK
        path.write_text(path.read_text().replace(self.first, other))
        self.fails("the code has changed", f"{other} does not have the accepted code", "let a = g(x)")

    def test_a_reference_to_nothing(self):
        self.file(PAGE, USE.replace("#call", "#gone"))
        self.fails("has no section `gone`", f"{PAGE}:4")

    def test_an_entry_without_a_use(self):
        self.file(PAGE, "")
        self.fails(f"{lock.LOCK}:", CALL, "nothing on the site uses it", "Take its entry out")

    def test_a_use_without_an_entry(self):
        (self.root / lock.LOCK).unlink()
        self.fails("nobody has accepted it yet", CALL, "let a = f(x)", '"a is what f says."', "just site-accept")

    def test_a_use_without_text(self):
        self.file(PAGE, f'code_rows("{CALL}", "", mut v)\n')
        said = self.fails(f"{PAGE}:1: ", CALL, f"// beside: {CALL}", "// beside: end")
        self.assertNotIn("just site-accept", said)
        self.fails("// beside: end", command=("accept", CALL, WHY))

    def test_each_file_with_a_use_needs_its_text(self):
        self.file("landing_page/app/other.blood", f'code_rows("{CALL}", "", mut v)\n')
        self.fails("landing_page/app/other.blood:1: ", "// beside: end")
        self.file("landing_page/app/other.blood", USE)
        self.fails("it is used in other files", "landing_page/app/other.blood:2:", f"{PAGE}:2:")
        self.accept(CALL, WHY)
        self.assertEqual(self.entries()[0]["used_in"], ["landing_page/app/other.blood", PAGE])
        self.run_("check")

    def test_comments_that_are_wrong(self):
        for text, *words in [
            (f"// beside: {CALL}\nv.text(\"a\")\n", ":5:", "no `// beside: end`"),
            ("// beside: end\n", ":5:", "ends nothing"),
            (f"// beside: {PRINTED}\nv.text(\"a\")\n// beside: end\n", ":5:", "this file does not use"),
            (f"// beside: {CALL}\n\n// beside: end\n", ":5:", "no text"),
            (f"// beside: {CALL}\nv.text(\"a\")\n// beside: {CALL}\nb\n// beside: end\n", ":7:", "line 5"),
            (f"//beside: {CALL}\n", ":5:", "`// beside: <reference>`"),
            (f"a // beside: {CALL}\n", ":5:", "a line of its own"),
            ("// Beside : end\n", ":5:", "`// beside: <reference>`"),
        ]:
            with self.subTest(text):
                self.file(PAGE, USE + text)
                self.fails(PAGE + words[0], *words[1:])

    def test_one_text_for_two_references_and_two_texts_for_one(self):
        self.file(PAGE, f'// beside: {CALL}\n// beside: {PRINTED}\nv.text("first")\n// beside: end\n// beside: {CALL}\nv.text("second")\n// beside: end\n'
                        f'code_rows("{CALL}", "", mut v)\ncode_text("{PRINTED}", mut v)\n')
        said = self.fails("first", "second")
        self.assertEqual((said.count('"first"'), said.count('"second"')), (2, 1))
        self.accept(CALL, WHY)
        self.accept(PRINTED, "The text says first, and 1 is first.")
        self.run_("check")
        self.assertEqual([entry["reference"] for entry in self.entries()], [PRINTED, CALL])
        self.file(PAGE, (self.root / PAGE).read_text().replace("second", "third"))
        self.fails(CALL, no=[PRINTED + ":"])

    def test_a_file_that_is_no_lock(self):
        path = self.root / lock.LOCK
        good = path.read_text()
        for text in ["<<<<<<< HEAD\n" + good, good + good[good.index("[["):], good.replace("why =", "because ="), good.replace(WHY, " "), good.replace(self.first, "--output=a"), good.replace(f'["{PAGE}"]', '"a"'), good.replace(f'["{PAGE}"]', "[1]"), "reference = 1\n"]:
            with self.subTest(text):
                path.write_text(text)
                self.fails(lock.LOCK)


class Accept(Site):
    def test_what_it_writes(self):
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        new = self.commit()
        self.file("examples/one/README.md", "later\n")
        self.commit()
        why = 'It says "g", and \\ line 1 has it: é.'
        self.assertIn(CALL, self.accept(CALL, why))
        self.assertEqual((self.entries()[0]["commit"], self.entries()[0]["why"]), (new, why))
        self.run_("check")

    def test_no_reason(self):
        for why in ["", "  ", "ok", "a\nb c d", PRINTED]:
            with self.subTest(why):
                self.fails("one sentence", "why the text fits the code", command=("accept", CALL, why))

    def test_two_references(self):
        before = (self.root / lock.LOCK).read_text()
        for words in [(CALL, PRINTED, WHY), (CALL,), (), (f"{CALL} {PRINTED}", WHY), ("*", WHY), ("--all", WHY)]:
            with self.subTest(words):
                self.fails("one reference", command=("accept", *words))
        self.assertEqual((self.root / lock.LOCK).read_text(), before)

    def test_code_that_is_not_committed(self):
        before = (self.root / lock.LOCK).read_text()
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        self.fails("not committed yet", "git commit", "examples/one/src/main.blood", command=("accept", CALL, WHY))
        self.file("examples/one/src/new.blood", CODE)
        self.file(PAGE, USE.replace("main.blood", "new.blood"))
        self.fails("not committed yet", command=("accept", CALL.replace("main", "new"), WHY))
        self.assertEqual((self.root / lock.LOCK).read_text(), before)

    def test_another_change_of_the_file_does_not_matter(self):
        self.file("examples/one/src/main.blood", CODE + "// more\n")
        self.accept(CALL, WHY)
        self.assertEqual(self.entries()[0]["commit"], self.first)

    def test_the_command(self):
        ran = subprocess.run([sys.executable, "-I", TOOLS / "lock.py", "accept", "a"], capture_output=True, text=True)
        self.assertEqual((ran.returncode, ran.stdout), (1, ""))
        self.assertIn("one reference", ran.stderr)
        self.assertNotIn("Traceback", ran.stderr)
        self.fails("check", "review", "accept", command=("all",))


class AroundIt(Site):
    """Code that comes onto the page without a reference."""
    def refused(self, line, *words):
        with self.subTest(line):
            self.file(PAGE, USE + line + "\n")
            self.fails(f"{PAGE}:5:", "landing_page/app/code.blood", "ALLOWED", *words)

    def test_raw_html(self):
        for line in ["v.raw_html(web.SafeHtml.raw_trusted(PICTURE.clone()))", "v.raw_html(html)", "let a = web.SafeHtml.escaped(b)", "let f = web.View.raw_html",
                     "let n = v.open_kind(.RawHtml, t)", 'let a = "${v.raw_html(b)}"']:
            self.refused(line, "raw HTML")

    def test_the_look_of_code(self):
        for line in ['v.class("tk-k")', 'v.class("a tk-s")', 'v.class("source-text")', 'v.attr("class", "source-row")', 'let a = "<span class=\'tk-k\'>"', 'let a = "tk-${kind}"']:
            self.refused(line, "class")

    def test_elements(self):
        for line in ["v.code { v => v.text(a) }", "v.pre { v => }", "v.kbd { v => }", "w . code { w => }", "let f = web.View.code"]:
            self.refused(line, "element")
        for line in ['v.el("pre") { v => }', 'v.custom("code", body)', 'let a = "<code>b</code>"', 'let a = "<pre class=\'b\'>"']:
            self.refused(line, "element")

    def test_text_that_reads_like_code(self):
        for text in ["let a = 1", "fn a()", "assert best.len() == 5", "Vec<T>", "&str", "x => x", "a -> b", "@derive(Serialize)", "std::io", "curl -fsSL a", " | sh", "irm a", "cargo build", "impl Iterator"]:
            self.refused(f'v.text("{text}")', "reads like code", text)

    def test_the_list_of_crates(self):
        self.refused('v.class("crates"); for name in ["regex"] { v.text(name) }', "the list of crates")

    def test_what_is_no_code(self):
        for line in ['v.id("crates")', 'v.text("${a.len()} bytes")', "// v.raw_html(a) <pre>", "let code = true", "if code { a }", 'v.text("the source of it, a struct of Blood. use it, or let it be.")', 'v.style_attr("transform:translate3d(0,${y}%,0)")', 'v.class("home-source source-wordset")']:
            with self.subTest(line):
                self.file(PAGE, USE + line + "\n")
                self.run_("check")

    def test_the_builder_and_folders_are_read_too(self):
        for name in ["landing_page/builder/main.blood", "landing_page/app/deep/a.blood"]:
            with self.subTest(name):
                path = self.file(name, "v.code { v => }\n")
                self.fails(f"{name}:1:")
                path.unlink()

    def test_what_is_allowed(self):
        """A piece of one file, whatever its white space is. What is around it is not."""
        allowed = 'v.p { v => v.code { v => v.text("regex") } }'
        with mock.patch.object(lock, "ALLOWED", (lock.Allowed("landing_page/app/page.blood", "the name of a crate", (allowed,)),)):
            self.file(PAGE, USE + allowed.replace(" { ", " {\n  "))
            self.run_("check")
            self.file(PAGE, USE + allowed + "\nv.code { v => v.text(a) }\n")
            self.fails(f"{PAGE}:6:", no=[f"{PAGE}:5:"])
            self.file(PAGE, USE + allowed.replace("regex", "fn"))
            self.fails(f"{PAGE}:5:")
            self.file(PAGE, USE)
            self.fails("ALLOWED", "lock.py", "is not there any more", "the name of a crate", allowed)
            self.file("landing_page/app/other.blood", allowed)
            self.fails("landing_page/app/other.blood:1:")

    def test_what_needs_no_permission(self):
        with mock.patch.object(lock, "ALLOWED", (lock.Allowed(PAGE, "nothing", ("code_rows",)),)):
            self.fails("ALLOWED", "needs no permission")


class TheSite(unittest.TestCase):
    def test_each_permission_has_a_reason(self):
        for allowed in lock.ALLOWED:
            self.assertTrue(allowed.reason.strip() and allowed.texts)


if __name__ == "__main__":
    unittest.main()
