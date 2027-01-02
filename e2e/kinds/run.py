#!/usr/bin/env python3
"""Runs all combinations of kinds of value, or a part of them: each one works or is refused with a reason.

    run.py --driver CARGO_BLOOD --blood BLOOD --work DIR [--depth N] [--shards A,B/N] [--modes x64,debug,release,asan] [--lanes N] [--only REGEX]
    run.py --driver CARGO_BLOOD --blood BLOOD --work DIR --quick [--refused FILE]

`--quick` writes the suite `kinds` anew, after a change of `generate.py` or of what is refused. With the
`refused.tsv` of a run of the matrix (`just kinds`) it has less to try.

The driver refuses some functions, and the import leaves some out. Both say why, and the reasons are in `DIR/refused.tsv`:
read them after a change. Each shard has a directory of its own, `DIR/shard-I-N`, and `--lanes` of them run at once. Whatever else goes wrong is a fault, and the run ends with it.
`--only` takes the cases alone whose name it finds, as `error_` or `^result_vec`.
"""

import argparse
import copy
import json
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import generate

FLAGS = {"x64": "--dev", "debug": "", "release": "--release", "asan": "--asan"}
BATCH = 1000
MANIFEST = """[package]
name = "kinds"
version = "0.0.0"
edition = "2024"

[workspace]

[lints.rust]
unexpected_cfgs = "allow"
"""

class Run:
    def __init__(self, args):
        self.args, self.refused, self.faults = args, {}, 0
        self.crate, self.package = f"{args.work}/crate", f"{args.work}/package"
        for dir in (f"{self.crate}/src", f"{self.package}/src"): os.makedirs(dir, exist_ok=True)
        self.write(f"{self.crate}/Cargo.toml", MANIFEST)
        self.write(f"{self.package}/package.blood", 'Package { name: "kindsapp", src: "src", ffi: Ffi { rust: Rust { dir: "rust-out" } } }\n')

    def write(self, path, text):
        with open(path, "w") as file: file.write(text)

    def said(self, dir, *command, **more):
        done = subprocess.run(command, cwd=dir, env=os.environ | more, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        return done.returncode, done.stdout.decode(errors="replace")

    def generate(self, cases, is_draft):
        """Writes the crate and the test without what is refused, and builds the crate. A draft is not optimized: a quarter of the time."""
        left = [c for c in cases if c.name not in self.refused]
        krate, source = generate.program(left)
        self.write(f"{self.crate}/src/lib.rs", krate)
        self.write(f"{self.package}/src/kinds_tests.blood", source)
        return left, self.said(self.crate, self.args.driver, "blood", "build", "--out", f"{self.package}/rust-out", **({"CARGO_PROFILE_RELEASE_OPT_LEVEL": "0"} if is_draft else {}))

    def fault(self, what, text):
        self.faults += 1
        path = f"{self.args.work}/fault-{self.faults}.txt"
        self.write(path, text)
        lines = [line for line in text.splitlines() if re.match(r"error|\[\w+\] rejected|kindsapp|blood trap|==", line)]
        print(f"FAULT: {what}: {path}", *(line[:300] for line in lines[:20]), sep="\n    ", flush=True)

    def refuse(self, found):
        """Notes who is refused with a reason, and says whether that is new."""
        new = {name: why for name, why in found if name not in self.refused}
        self.refused |= new
        return bool(new)

    def shard(self, number, of):
        cases = [c for c in generate.cases_of(self.args.depth, (number, of)) if re.search(self.args.only, c.name)]
        left = self.prepare(lambda: cases)
        if left is None: return
        print(f"shard {number}/{of}: {len(left)} cases, {len(cases) - len(left)} refused", flush=True)
        for mode in self.args.modes.split(","):
            backend = "x64" if mode == "x64" else "llvm"
            command = [self.args.blood, "test", "--db", f"{self.args.work}/{mode}", *filter(None, [FLAGS[mode]])]
            status, text = self.said(self.package, *command, BLOOD_DEV_BACKEND=backend, **({"BLOOD_DEV_STRICT": "1"} if mode == "x64" else {}))
            if status or f"executed={len(left)} passed={len(left)}" not in text: self.fault(f"{mode}", text)
            else: print(f"    {mode}: {len(left)} tests passed", flush=True)

    def quick(self):
        """Tries more and more cases for what is not shown yet, and chooses among those that work."""
        works, many = set(), 2
        while cases := generate.candidates(self.refused, works, many):
            # The driver needs much more than twice the time for twice as many.
            for first in range(0, len(cases), BATCH):
                left = self.prepare(lambda: cases[first:first + BATCH], runs=False)
                if left is None: return
                works |= {c.name for c in left}
            print(f"{len(cases)} cases tried, {len(works)} work so far", flush=True)
            many *= 4
        left = self.prepare(lambda: generate.quick(works), runs=False)
        if left is None: return
        here = os.path.dirname(os.path.abspath(__file__))
        for dir, file, text in zip(("../../conformance/kinds/src", "src"), ("lib.rs", "kinds_tests.blood"), generate.program(left)):
            os.makedirs(f"{here}/{dir}", exist_ok=True)
            self.write(f"{here}/{dir}/{file}", text)
        print(f"{len(left)} cases, {len(self.refused)} refused")

    def prepare(self, cases, runs=True):
        """Builds the crate and checks the test for `cases()` without what is refused, and gives what is left. If nobody `runs` it, a draft is enough."""
        # What the import leaves out is known once there is a view, whose library nobody runs: so the first one is a draft.
        is_draft = True
        while True:
            left, (status, text) = self.generate(cases(), is_draft)
            if status:
                if self.refuse(re.findall(r"^error: `(\w+?)(?:::\w+)?` (.*)$", text, re.M)): continue
                return self.fault("the crate", text)
            if self.refuse(self.errors_as_text()): continue
            status, text = self.said(self.package, self.args.blood, "check", "--db", f"{self.args.work}/check")
            was_draft, is_draft = is_draft, not runs
            if status == 0:
                if was_draft and runs: continue
                return left
            missing = re.findall(r"`kinds::(\w+?)(?:::\w+)?` is not imported: (.*?) \(src", text)
            # `start_f` starts what `f` awaits.
            if self.refuse((name.removeprefix("start_"), why) for name, why in missing): continue
            self.fault("the import or the test", text)
            broken = set(re.findall(r"kinds:kinds\.(\w+?)(?:_with_end)?\)", text))
            if not self.refuse((name, "FAULT") for name in broken): return

    def errors_as_text(self):
        """The errors that Blood cannot have as they are, so that only their text is there, with no parts to compare."""
        with open(f"{self.package}/rust-out/view.bview.json") as file: view = json.load(file)
        texts = {t["name"] for t in view["types"] if t["kind"] == "message"}
        for f in view["functions"]:
            if f["name"].startswith("error_") and (f.get("error") or {}).get("name") in texts: yield f["name"], "crosses as its text"

def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("driver", "blood", "work"): args.add_argument(f"--{name}", required=True, type=os.path.abspath)
    args.add_argument("--depth", type=int, default=1)
    args.add_argument("--shards", default="0/1")
    args.add_argument("--modes", default="x64")
    args.add_argument("--lanes", type=int, default=8)
    args.add_argument("--only", default="")
    args.add_argument("--quick", action="store_true")
    args.add_argument("--refused", type=os.path.abspath)
    run = Run(args.parse_args())
    if run.args.refused:
        with open(run.args.refused) as file: run.refuse(line.rstrip("\n").split("\t", 1) for line in file)
    if run.args.quick:
        run.quick()
        return 1 if run.faults else 0
    numbers, of = run.args.shards.split("/")
    def shard(number):
        # A case is in one shard only, so no shard has to know what another one has found.
        args = copy.copy(run.args)
        args.work = f"{args.work}/shard-{number}-{of}"
        one = Run(args)
        one.shard(number, int(of))
        return one
    with ThreadPoolExecutor(run.args.lanes) as lanes:
        for one in lanes.map(shard, range(int(of)) if numbers == "all" else map(int, numbers.split(","))):
            run.refused |= one.refused
            run.faults += one.faults
    run.write(f"{run.args.work}/refused.tsv", "".join(f"{name}\t{why}\n" for name, why in sorted(run.refused.items())))
    reasons = {re.sub("`[^`]*`", "`..`", why) for why in run.refused.values()}
    print(f"{len(run.refused)} refused, for {len(reasons)} reasons")
    return 1 if run.faults else 0

if __name__ == "__main__": sys.exit(main())
