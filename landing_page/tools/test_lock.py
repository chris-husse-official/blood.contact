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
    """A small site, with one reference that is accepted. There is no git."""
    def setUp(self):
        super().setUp()
        self.file("examples/one/src/main.blood", CODE)
        self.file(PRINTED, "1\n")
        self.file(PAGE, USE)
        for name, none in [("ALLOWED", ()), ("COPIED", {})]:
            patched = mock.patch.object(lock, name, none)
            patched.start()
            self.addCleanup(patched.stop)
        self.accept(CALL, WHY)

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
        self.assertEqual(list(entry), ["reference", "used_in", "code", "text", "why"])
        self.assertEqual((entry["reference"], entry["used_in"], entry["why"]), (CALL, [PAGE], WHY))
        self.assertEqual((entry["code"], entry["text"]), ("let a = f(x)\nlet b = a\n", 'v.text("a is what f says.")\n'))

    def test_every_byte_is_kept(self):
        for line in ["'" * 3, '"""', "a\\nb \\", "a\tb ", 'say "x" \\"', "é < & ${a} 🦀", "a\x7fb", "'", ""]:
            with self.subTest(line):
                self.file("examples/one/src/main.blood", f"// site: call\nb\n    // {line}\nb\n// site: end\n")
                self.file(PAGE, USE.replace("a is what", line.replace("\\", "").replace('"', "") + "a is what"))
                self.accept(CALL, f"Another reason for the code {line!r}.")
                self.run_("check")

    def test_changed_code(self):
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        said = ["the code has changed", CALL, "- let a = f(x)", "+ let a = g(x)", "  let b = a", f"{PAGE}:2:", '"a is what f says."', WHY, f"just site-accept '{CALL}' \"<why the text fits the code>\""]
        self.fails(*said)
        review = self.run_("review")
        for word in said:
            self.assertIn(word, review)

    def test_changed_text(self):
        self.file(PAGE, USE.replace("what f says", "what g says"))
        said = self.fails("the text beside it has changed", CALL, '- v.text("a is what f says.")', '+ v.text("a is what g says.")', f"{PAGE}:2", "let a = f(x)", "just site-accept", no=["the code has changed"])
        self.assertNotIn("+ let", said)

    def test_both_have_changed(self):
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        self.file(PAGE, USE.replace("what f says", "what g says"))
        self.fails("the code and the text beside it have changed", "- let a = f(x)", "+ let a = g(x)", '- v.text("a is what f says.")', '+ v.text("a is what g says.")')

    def test_what_changes_nothing_that_is_shown(self):
        self.file("examples/one/src/main.blood", "\n" + CODE.replace("\nlet", "\n    let").replace("f(x)", 'f(x) // refused: type'))
        self.file(PAGE, "\n" + USE.replace("v.text", "  v.text").replace('")\n', '")  \n\n'))
        self.run_("check")

    def test_a_reference_to_nothing(self):
        self.file(PAGE, USE.replace("#call", "#gone"))
        self.fails("has no section `gone`", f"{PAGE}:4")

    def test_an_entry_without_a_use(self):
        self.file(PAGE, "")
        self.fails(f"{lock.LOCK}:", CALL, "nothing on the site uses it", f"just site-drop '{CALL}'")

    def test_dropping_an_entry(self):
        before = (self.root / lock.LOCK).read_text()
        self.fails("the site uses it", f"{PAGE}:4", command=("drop", CALL))
        for words in [(), (CALL, PRINTED), (PRINTED,), ("*",)]:
            with self.subTest(words):
                self.fails("one reference", command=("drop", *words))
        self.assertEqual((self.root / lock.LOCK).read_text(), before)
        self.file(PAGE, "")
        self.assertIn(CALL, self.run_("drop", CALL))
        self.run_("check")
        self.assertNotIn(CALL, (self.root / lock.LOCK).read_text())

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
        self.fails("it is used in other files", "landing_page/app/other.blood:2", f"{PAGE}:2")
        self.accept(CALL, "Both files say that a comes from f.")
        self.assertEqual(self.entries()[0]["used_in"], ["landing_page/app/other.blood", PAGE])
        self.run_("check")

    def test_comments_that_are_wrong(self):
        for text, *words in [
            (f"// beside: {CALL}\nv.text(\"a\")\n", ":5:", "no `// beside: end`"),
            ("// beside: end\n", ":5:", "ends nothing"),
            (f"// beside: {PRINTED}\nv.text(\"a\")\n// beside: end\n", ":5:", "this file does not use"),
            (f"// beside: {CALL}\n\n// beside: end\n", ":5:", "no text"),
            (f"// beside: {CALL}\nv.class(\"foo\"); v.attr(\"data-a\", if b {{ \"c\" }} else {{ \"d\" }})\n// beside: end\n", ":5:", "no text"),
            (f"// beside: {CALL}\nv.text(\"1 + 2\")\ncode_rows(\"{CALL}\", \"\", mut v)\n// beside: end\n", ":5:", "no text"),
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
                        f'code_rows("{CALL}", "", mut v)\ncode_str("{PRINTED}", "")\n')
        said = self.fails("first", "second")
        self.assertEqual((said.count('"first"'), said.count('"second"')), (2, 1))
        self.accept(CALL, "The first text and the second are both about f.")
        self.accept(PRINTED, "The text says first, and 1 is first.")
        self.run_("check")
        self.assertEqual([entry["reference"] for entry in self.entries()], [PRINTED, CALL])
        self.file(PAGE, (self.root / PAGE).read_text().replace("second", "third"))
        self.fails(CALL, no=[PRINTED + ":"])

    def test_a_file_that_is_no_lock(self):
        path = self.root / lock.LOCK
        good = path.read_text()
        for text in ["<<<<<<< HEAD\n" + good, good + good[good.index("[["):], good.replace("why =", "because ="), good.replace(WHY, " "), good.replace(WHY, "<why the text fits the code>"), good.replace("code = ", "commit = 1\ncode = "), good.replace(f'["{PAGE}"]', '"a"'), good.replace(f'["{PAGE}"]', "[1]"), "reference = 1\n"]:
            with self.subTest(text):
                path.write_text(text)
                self.fails(lock.LOCK)
        path.write_text(good.replace(WHY, "<why the text fits the code>"))
        self.fails(lock.LOCK, "stands for what you write")


class Accept(Site):
    def test_what_it_writes(self):
        self.file("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)"))
        why = 'It says "g", and \\ line 1 has it: é.'
        self.assertIn(CALL, self.accept(CALL, why))
        self.assertEqual((self.entries()[0]["code"], self.entries()[0]["why"]), ("let a = g(x)\nlet b = a\n", why))
        self.run_("check")

    def test_no_reason(self):
        for why in ["", "  ", "ok", "a\nb c d", PRINTED, "<why the text fits the code>", "<why it fits>", "It fits: <Why the text fits>"]:
            with self.subTest(why):
                self.fails("one sentence", "why the text fits the code", command=("accept", CALL, why))

    def test_two_references(self):
        before = (self.root / lock.LOCK).read_text()
        for words in [(CALL, PRINTED, WHY), (CALL,), (), (f"{CALL} {PRINTED}", WHY), ("*", WHY), ("--all", WHY)]:
            with self.subTest(words):
                self.fails("one reference", command=("accept", *words))
        self.assertEqual((self.root / lock.LOCK).read_text(), before)

    def test_one_reason_for_what_one_text_says(self):
        """One text can stand beside several references and fit them for one reason. Each is accepted by itself all the same."""
        self.file(PAGE, f'// beside: {CALL}\n// beside: {PRINTED}\nv.text("a is what f says.")\n// beside: end\ncode_rows("{CALL}", "", mut v)\ncode_str("{PRINTED}", "")\n')
        self.fails(PRINTED, "nobody has accepted it yet", no=[CALL + ":"])
        self.accept(PRINTED, WHY)
        self.assertEqual([entry["why"] for entry in self.entries()], [WHY, WHY])
        self.run_("check")

    def test_the_old_reason_for_something_new(self):
        self.file(PAGE, USE)
        for name, text in [("examples/one/src/main.blood", CODE.replace("f(x)", "g(x)")), (PAGE, (self.root / PAGE).read_text().replace("what f says", "what g says", 1))]:
            with self.subTest(name):
                self.file("examples/one/src/main.blood", CODE)
                self.file(name, text)
                self.fails("the reason that it had before", command=("accept", CALL, WHY))

    def test_a_reason_can_be_written_better(self):
        self.accept(CALL, WHY)
        self.accept(CALL, "A better reason than the first.")
        self.run_("check")

    def test_the_command(self):
        ran = subprocess.run([sys.executable, "-I", TOOLS / "lock.py", "accept", "a"], capture_output=True, text=True)
        self.assertEqual((ran.returncode, ran.stdout), (1, ""))
        self.assertIn("one reference", ran.stderr)
        self.assertNotIn("Traceback", ran.stderr)
        self.fails("check", "review", "accept", "drop", command=("all",))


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
        for line in ['v.class("tk-k")', 'v.class("a tk-s")', 'v.class("source-text")', 'v.attr("class", "source-row")', 'let a = "<span class=\'tk-k\'>"', 'let a = "tk-${kind}"', 'v.class("home-source")', 'v.class("a rust-example")']:
            self.refused(line, "class")

    def test_elements(self):
        for line in ["v.code { v => v.text(a) }", "v.pre { v => }", "v.kbd { v => }", "w . code { w => }", "let f = web.View.code"]:
            self.refused(line, "element")
        for line in ['v.el("pre") { v => }', 'v.custom("code", body)', 'let a = "<code>b</code>"', 'let a = "<pre class=\'b\'>"']:
            self.refused(line, "element")

    def test_text_that_reads_like_code(self):
        for text in ["let a = 1", "fn a()", "assert best.len() == 5", "Vec<T>", "&str", "x => x", "a -> b", "@derive(Serialize)", "std::io", "curl -fsSL a", " | sh", "irm a", "cargo build", "impl Iterator", "words.longer(name, x)",
                     "blood new start", "then type blood run", "first blood check, then more", "blood build", "a blood test --dev", "$ blood", "$ ls", "rustup toolchain install nightly", "with rustup update", "first cargo add regex",
                     "just check", "just example start", "then type just site-review", "get it by curl https://a.b", "or irm https://a.b",
                     "use regex;", "write use rx.Regex; first", "use std.rust as r;", "if x > 3 { return y }", "if ready {", "then if a.b == c { it ends }", "return y", "and return a + b;", "while x { }", "for x in xs {", "match x {"]:
            self.refused(f'v.text("{text}")', "reads like code", text)

    def test_the_list_of_crates(self):
        self.refused('v.class("crates"); for name in ["regex"] { v.text(name) }', "the list of crates")

    def test_what_is_no_code(self):
        for line in ['v.id("crates")', 'v.text("${a.len()} bytes")', "// v.raw_html(a) <pre>", "let code = true", "if code { a }", 'v.text("the source of it, a struct of Blood. use it, or let it be.")', 'v.text("blood runs over it. new blood, just new. just a test, and in return more.")', 'v.text("if you forget, the compiler refuses. return to the top. a match for it, for a while.")', 'let glsl = "if (a>0.) {\\n"', 'let glsl = "float sq(float x) { return x*x; }\\n"',
                     'v.text("the crates of cargo. a curl of ink. blood is checked, just as before.")', 'v.text("return")', 'v.text("it is ${if a { 1 } else { 2 }} ns")', 'v.style_attr("transform:translate3d(0,${y}%,0)")', 'v.class("source-wordset")']:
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

    def test_a_constant_is_allowed_with_its_value(self):
        line, use = 'const LOGO: str = "<svg>a.b(c)</svg>"\n', "v.raw_html(web.SafeHtml.raw_trusted(LOGO.clone()))"
        allowed = lock.Allowed(PAGE, "the logo", (use,), (("LOGO", lock.hash_of('"<svg>a.b(c)</svg>"')),))
        with mock.patch.object(lock, "ALLOWED", (allowed,)):
            self.file(PAGE, USE + use + "\n" + line)
            self.run_("check")
            self.file(PAGE, USE + line.replace("a.b(c)", "abc") + use)
            self.fails(f"{PAGE}:5:", "`LOGO`", lock.hash_of('"<svg>abc</svg>"'))
            # What is put behind the literal would be on the page too.
            for more in [' + "let a = f(x)"', ' + CODE', '.replace("a", "b")', '; + "a"']:
                self.file(PAGE, USE + line.rstrip("\n") + more + "\n" + use)
                self.fails(f"{PAGE}:5:", "`LOGO`", "nothing behind it")
            for after in ["", "\n/// A comment.\npriv const A: u32 = 1u32", "\n@test\nfn a() {}"]:
                self.file(PAGE, USE + use + "\n" + line.rstrip("\n") + after)
                self.run_("check")
            for wrong in [use, "const LOGO: str = other()\n" + use, line + line + use]:
                self.file(PAGE, USE + wrong)
                self.fails("`LOGO`", "once")

    def test_files_that_are_copied(self):
        for name in ["public/demo.html", "public/deep/a.svg", "fonts/a.html"]:
            with self.subTest(name):
                path = self.file(f"landing_page/{name}", "a")
                self.fails(f"landing_page/{name}: ", "COPIED")
                with mock.patch.object(lock, "COPIED", {name: ("a font", None)}):
                    self.run_("check")
                with mock.patch.object(lock, "COPIED", {name: ("a picture", lock.hash_of("a"))}):
                    self.run_("check")
                    path.write_text("b")
                    self.fails(f"landing_page/{name}: ", "COPIED", lock.hash_of("b"))
                    path.unlink()
                    self.fails("COPIED", name, "is not there any more")

    def test_the_list_of_what_is_not_there_yet(self):
        """Its lines are in a file of their own, and come onto the page from there."""
        self.file("landing_page/not-yet.toml", '[[line]]\ntext = "there are known bugs."\n')
        self.run_("check")
        self.file("landing_page/not-yet.toml", '[[line]]\ntext = "blood test does not run."\n')
        self.fails("landing_page/not-yet.toml: ", "reads like code", "blood test")

    def test_css_that_writes_text(self):
        for value in ['"let a = f(x)"', "'a'", 'counter(a) "b;}c"', '"\\61 "', "attr(data-a)", "var(--a)"]:
            with self.subTest(value):
                self.file("landing_page/css/a.css", f"/* content: 'a' */\na::before {{ color:red; content : {value} }}\n")
                self.fails("landing_page/css/a.css:2:", "content")
        self.file("landing_page/css/a.css", 'a { justify-content:center; font-family:"A" } b::before { content:"" } c::before { content: "0" counter(step) } d::after { content:"\\2014 ·" }')
        self.run_("check")

    def test_what_needs_no_permission(self):
        with mock.patch.object(lock, "ALLOWED", (lock.Allowed(PAGE, "nothing", ("code_rows",)),)):
            self.fails("ALLOWED", "needs no permission")


class TheSite(unittest.TestCase):
    def test_each_permission_has_a_reason(self):
        for allowed in lock.ALLOWED:
            self.assertTrue(allowed.reason.strip() and allowed.texts)
        for file, (reason, value) in lock.COPIED.items():
            self.assertTrue(reason.strip())
            # Only the fonts and their licences, which are no pictures with text in them, are allowed by their names.
            if value is None:
                self.assertRegex(file, r"\Afonts/.+(?:\.woff2|-OFL\.txt)\Z")
            else:
                self.assertRegex(value, r"\A[0-9a-f]{64}\Z", file)


if __name__ == "__main__":
    unittest.main()
