"""The colours of code: the classes that the page has always had, and that no letter is lost.

Run: python3 -I landing_page/tools/test_colour.py. It builds nothing.
"""
import html
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from colour import piece, rows  # noqa: E402

# The eight pieces of code as they were typed into the page, before they came from files. What a panel lights up itself has no class in them.
TYPED = {
    ("the function", "rust"): """\
<span class="tk-p">#[</span>cfg_attr<span class="tk-p">(</span>blood<span class="tk-p">,</span> blood<span class="tk-p">::</span>visible<span class="tk-p">)]</span>
<span><span class="tk-k">pub fn</span> longer<span class="tk-p">&lt;</span><span class="rust-life">'a</span><span class="tk-p">&gt;(</span>x<span class="tk-p">: &amp;</span><span class="rust-life">'a</span> <span class="tk-t">str</span><span class="tk-p">,</span> y<span class="tk-p">: &amp;</span><span class="rust-life">'a</span> <span class="tk-t">str</span><span class="tk-p">) </span></span><span><span><span class="tk-p">-&gt; &amp;</span><span class="rust-life">'a</span> <span class="tk-t">str</span> <span class="tk-p">{</span></span></span>
    <span class="tk-k">if</span> x<span class="tk-p">.</span><span class="tk-f">len</span><span class="tk-p">() &gt;=</span> y<span class="tk-p">.</span><span class="tk-f">len</span><span class="tk-p">()</span> <span class="loan-returns"><span>{ x }</span><span> <span class="tk-k">else</span> </span><span>{ y }</span></span>
<span class="tk-p">}</span>
""",
    ("the call", "blood"): """\
<span class="tk-k">let</span> name <span class="tk-p">=</span> <span class="tk-s">"orbit"</span><span class="tk-p">.</span><span class="tk-f">clone</span><span class="tk-p">()</span>
<span class="tk-k">let</span> best <span class="tk-p">=</span> words<span class="tk-p">.</span><span class="tk-f">longer</span><span class="tk-p">(</span>name<span class="tk-p">,</span> <span class="tk-s">"sun"</span><span class="tk-p">)</span>
<span class="tk-k">assert</span> best<span class="tk-p">.</span><span class="tk-f">len</span><span class="tk-p">() ==</span> <span class="tk-n">5</span>
""",
    ("moved too soon", "blood"): """\
<span class="tk-k">let</span> name <span class="tk-p">=</span> <span class="tk-s">"orbit"</span><span class="tk-p">.</span><span class="tk-f">clone</span><span class="tk-p">()</span>
<span class="tk-k">let</span> best <span class="tk-p">=</span> words<span class="tk-p">.</span><span class="tk-f">longer</span><span class="tk-p">(</span>name<span class="tk-p">,</span> <span class="tk-s">"sun"</span><span class="tk-p">)</span>
<mark>let _ = move name</mark>
<span class="tk-k">assert</span> best<span class="tk-p">.</span><span class="tk-f">len</span><span class="tk-p">() ==</span> <span class="tk-n">5</span>
""",
    ("moved too soon, swapped", "blood"): """\
<span class="tk-k">let</span> name <span class="tk-p">=</span> <span class="tk-s">"orbit"</span><span class="tk-p">.</span><span class="tk-f">clone</span><span class="tk-p">()</span>
<span class="tk-k">let</span> best <span class="tk-p">=</span> words<span class="tk-p">.</span><span class="tk-f">longer</span><span class="tk-p">(</span><span><span class="tk-s">"sun"</span><span class="tk-p">,</span> name</span><span class="tk-p">)</span>
<mark>let _ = move name</mark>
<span class="tk-k">assert</span> best<span class="tk-p">.</span><span class="tk-f">len</span><span class="tk-p">() ==</span> <span class="tk-n">5</span>
""",
    ("Serde", "blood"): """\
<span><span class="tk-a">@derive</span><span class="tk-p">(</span></span><mark>std.Serde</mark><span><span class="tk-p">)</span></span>
<span><span class="tk-k">struct</span> <span class="tk-t">Observation</span> <span class="tk-p">{</span></span>
<span>    <span class="tk-a">@std</span><span class="tk-p">.</span><span class="tk-t">Json</span><span class="tk-p">(</span>rename<span class="tk-p">:</span> <span class="tk-s">"target"</span><span class="tk-p">)</span></span>
<span>    name<span class="tk-p">:</span> <span class="tk-t">str</span><span class="tk-p">,</span></span>
<span>    <span class="tk-a">@std</span><span class="tk-p">.</span><span class="tk-t">Json</span><span class="tk-p">(</span>omit_empty<span class="tk-p">:</span> <span class="tk-k">true</span><span class="tk-p">)</span></span>
<span>    crater<span class="tk-p">:</span> <span class="tk-t">Option</span><span class="tk-p">&lt;</span><span class="tk-t">str</span><span class="tk-p">&gt;,</span></span>
<span><span class="tk-p">}</span></span>
""",
    ("a command", "blood"): """\
<span><span class="tk-a">@derive</span><span class="tk-p">(</span><span class="tk-t">Copy</span><span class="tk-p">,</span> </span><mark>cli.Command</mark><span><span class="tk-p">)</span></span>
<span><span class="tk-k">struct</span> <span class="tk-t">Orbit</span> <span class="tk-p">{</span></span>
<span>    <span class="tk-a">@cli</span><span class="tk-p">.</span><span class="tk-t">Command</span><span class="tk-p">(</span>short<span class="tk-p">:</span> <span class="tk-s">"n"</span><span class="tk-p">)</span></span>
<span>    moons<span class="tk-p">:</span> <span class="tk-t">u64</span> <span class="tk-p">=</span> <span class="tk-n">1</span><span class="tk-p">,</span></span>
<span>    <span class="tk-a">@cli</span><span class="tk-p">.</span><span class="tk-t">Command</span><span class="tk-p">(</span>short<span class="tk-p">:</span> <span class="tk-s">"r"</span><span class="tk-p">)</span></span>
<span>    rings<span class="tk-p">:</span> <span class="tk-t">bool</span> <span class="tk-p">=</span> <span class="tk-k">false</span><span class="tk-p">,</span></span>
<span><span class="tk-p">}</span></span>
""",
    ("columns", "blood"): """\
<span><span class="tk-a">@derive</span><span class="tk-p">(</span><span class="tk-t">Copy</span><span class="tk-p">,</span> </span><mark>std.SoA</mark><span><span class="tk-p">)</span></span>
<span><span class="tk-k">struct</span> <span class="tk-t">Star</span> <span class="tk-p">{</span> x<span class="tk-p">:</span> <span class="tk-t">u8</span><span class="tk-p">,</span> y<span class="tk-p">:</span> <span class="tk-t">u8</span> <span class="tk-p">}</span></span>
""",
    ("a service", "blood"): """\
<span><span class="tk-a">@derive</span><span class="tk-p">(</span></span><mark>http.Api</mark><span><span class="tk-p">)</span></span>
<span><span class="tk-k">pub service</span> <span class="tk-t">Sky</span> <span class="tk-p">{</span></span>
<span>    <span class="tk-a">@http</span><span class="tk-p">.</span><span class="tk-f">get</span><span class="tk-p">(</span>path<span class="tk-p">:</span> <span class="tk-s">"/charts/{name}"</span><span class="tk-p">)</span></span>
<span>    <span class="tk-k">fn</span> <span class="tk-f">chart</span><span class="tk-p">(</span>name<span class="tk-p">:</span> <span class="tk-t">str</span><span class="tk-p">) -&gt;</span> <span class="tk-t">str</span></span>
<span><span class="tk-p">}</span></span>
""",
}


def letters(row):
    """Each letter of a row with the class it stands in: `*` where a panel lights the code up, and the letters had none."""
    found, inside = [], [""]
    for tag, text in re.findall(r"(<[^>]*>)|([^<]+)", row):
        name = re.search(r'class="([^"]*)"', tag)
        if tag.startswith("</"):
            inside.pop()
        elif name and name[1].startswith(("tk-", "rust-")):
            inside.append(name[1])
        elif tag:
            inside.append("*" if tag == "<mark>" or name else inside[-1])
        found += [(letter, inside[-1]) for letter in html.unescape(text) if letter.strip()]
    return found


def plain(row):
    return html.unescape(re.sub(r"<[^>]*>", "", row))


class Colours(unittest.TestCase):
    def test_the_pieces_that_were_typed(self):
        self.assertEqual(len(TYPED), 8)
        for (name, language), typed in TYPED.items():
            typed = typed.splitlines()
            made = rows([plain(row) for row in typed], language)
            self.assertEqual([plain(row) for row in made], [plain(row) for row in typed])
            for typed_row, made_row in zip(typed, made):
                want = letters(typed_row)
                got = [(letter, "*" if wanted == "*" else name) for (letter, name), (_, wanted) in zip(letters(made_row), want)]
                with self.subTest(name, row=plain(typed_row)):
                    self.assertEqual(got, want)

    def test_a_string_with_code_in_it_is_one_string(self):
        self.assertEqual(rows(['f("${g("x")} a") + 1'], "blood"), ['<span class="tk-f">f</span><span class="tk-p">(</span><span class="tk-s">"${g("x")} a"</span>'
                                                                 '<span class="tk-p">) +</span> <span class="tk-n">1</span>'])

    def test_over_more_than_one_line(self):
        self.assertEqual(rows(["/* a", "b */ 1"], "rust"), ['<span class="tk-c">/* a</span>', '<span class="tk-c">b */</span> <span class="tk-n">1</span>'])
        self.assertEqual(rows(['"""', "a", '"""'], "blood"), ['<span class="tk-s">"""</span>', '<span class="tk-s">a</span>', '<span class="tk-s">"""</span>'])

    def test_letters_and_lifetimes(self):
        self.assertEqual(rows(["&'a '\"' 'x'"], "rust"), ['<span class="tk-p">&amp;</span><span class="rust-life">\'a</span> <span class="tk-s">\'"\' \'x\'</span>'])

    def test_a_shell(self):
        self.assertEqual(rows(["curl 'a b' | sh # c", "x#y"], "sh"), ['curl <span class="tk-s">\'a b\'</span> <span class="tk-p">|</span> sh <span class="tk-c"># c</span>', "x#y"])

    def test_parts(self):
        parts = {"all": (0, 0, 6), "mark": (0, 0, 1), "b": (0, 3, 6), "other": (1, 0, 1)}
        self.assertEqual(rows(["a  b()", "c"], "blood", parts), [
            '<span data-part="all"><mark>a</mark>  <span data-part="b"><span class="tk-f">b</span><span class="tk-p">()</span></span></span>', '<span data-part="other">c</span>'])
        self.assertEqual(piece(["a  b()", "c"], "blood", (0, 3, 5)), '<span class="tk-f">b</span><span class="tk-p">(</span>')

    def test_text_has_no_colour(self):
        self.assertEqual(rows(['let "a" < 1'], "text"), ['let "a" &lt; 1'])


if __name__ == "__main__":
    unittest.main()
