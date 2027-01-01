"""features.toml of the product as the table of the feature map: map_data.py features.toml map_data.blood"""
import collections, re, sys, tomllib
data = tomllib.load(open(sys.argv[1], "rb"))
GROUPS = [
    ("type", "types", "what a parameter, a result or a field can be."), ("std", "types of std", "options, maps, paths and the rest of the standard library."),
    ("generics", "generics", "any type of Blood can go where Rust has a T."), ("closure", "closures", "Rust can call Blood, during a call or long after it."),
    ("trait", "traits", "what a type gets because it implements something."), ("fn", "functions", "plain, const and async."),
    ("method", "methods", "self by value, by reference, and behind a pointer."), ("lifetime", "lifetimes", "a borrow of Rust is a view in Blood."),
    ("impl", "impl trait", "as a parameter and as a result."), ("dyn", "dyn trait", "objects behind a table of functions."),
    ("async", "async", "runtimes, streams and futures."), ("result", "errors", "Result<T, E> is T fails { E }."),
    ("serde", "serde", "structs of Blood in the formats of Rust."), ("operator", "operators", "signs that are methods in Rust."),
    ("alias", "aliases and bounds", "a pub type names what crosses."), ("module", "modules, consts, statics", "the items around the functions."),
    ("macro", "macros", "what is left of them after they expand."), ("panic", "panics", "what happens when Rust gives up."),
    ("thread", "threads", "Send and Sync hold in Blood."), ("crate", "crates", "how a crate is built."), ("target", "targets", "where it has run."),
]
JOIN = {"impl_arg": "impl", "impl_result": "impl", "where": "alias", "const": "module", "static": "module"}
# Notes are written for whoever works on the bridge. A sentence about its files, functions or tests says nothing here.
INSIDE = re.compile(r"\.(md|toml|rs|blood)\b|\bby_hand\b|\b[Gg]aps?\b|\bbug \d|\b[Nn]o arm|\barm\b|\b[a-z_]+\(\)|[A-Z]+_[A-Z_]+|HOLDS|STAYS|COPIED|\b[Nn]o test|\btests?\b|\bRead from code\b|\bseen in the view\b|\bits rows\b|\b[Ss]tream\b.*\bcross|\bno kinds?\b|\bthe table\b|\btable of\b|\bThe owner\b|\bconformance\b|e2e|^As `?[a-z_.]+`?\.$|^See |\bskipped\b|\brenderer\b|^The mark\b.*\bgrammar|nobody has tried|docs/|\bhere needs\b|\bwas not looked at|not looked at|\b[Dd]river\b|\b[Ww]rapper\b|[Mm]arks? (?:takes?|names?|looks?|would)\b|\bNeither mark|\bpicked by\b|^Refused by marks|^It is not even\b|Leave it out|Code for|No code")


def note(text):
    parts = [p for p in re.split(r"(?<=[.;])\s+(?=[A-Z`])", text) if not INSIDE.search(p)]
    out = " ".join(parts).strip()
    return out[:1].upper() + out[1:] + ("" if not out or out[-1] in ".!?" else ".") if out else ""


rows = collections.defaultdict(list)


def walk(path, item):
    if "rust" in item:
        top = path.split(".")[0]
        group = "std" if path.startswith("type.std.") else JOIN.get(top, top)
        status = item.get("status") or ("out" if "out" in item else "head")
        text = note(item.get("why") or item.get("out") or "")
        needs = item.get("needs")
        if needs and "block_on" in needs: needs = ""
        if needs and len(needs) < 60: text = (text + " " if text else "") + "Needs the mark `%s`." % needs.replace("blood::", "")
        rows[group].append((path, {"yes": "y", "no": "n", "never": "x", "unknown": "u", "out": "o", "head": "h"}[status], item["rust"], text, ", ".join(item.get("crates", [])), "1" if "part_of" in item else "0"))
    for key, value in item.items():
        if isinstance(value, dict): walk(path + "." + key if path else key, value)


walk("", data)
assert set(rows) == {g[0] for g in GROUPS}, set(rows) ^ {g[0] for g in GROUPS}
lines = []
for key, title, says in GROUPS:
    lines.append("¶".join(["g", key, title, says]))
    lines += ["¶".join(r) for r in rows[key]]
text = "¦".join(lines)
assert "¨" not in text and "\n" not in text
n = collections.Counter(r[1] for g in rows.values() for r in g)
open(sys.argv[2], "w").write('/// Every feature of Rust and what Blood can do with it: made from features.toml by map_data.py.\nnamespace bl_app\n\npriv const MAP_DATA: str = r"%s"\npub const MAP_WORKS: u32 = %du32\npub const MAP_ALL: u32 = %du32\n' % (text.replace('"', "¨"), n["y"], n["y"] + n["n"] + n["x"] + n["u"]))
print(dict(n), len(text), "bytes")
if len(sys.argv) > 3:
    for g in rows.values():
        for r in g: print(r[0], r[1], "|", r[3])
