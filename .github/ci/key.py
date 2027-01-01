"""The key of the cached compiler pair, from all that the pair is made from: the fork's commit, compiler.sh, blood.sh and
the recipe `blood`, without the rest of the justfile, which changes often.

Run from the root: python3 -I .github/ci/key.py. It needs no `just`.
"""
import hashlib
import re
import subprocess
import sys
from pathlib import Path

commit = subprocess.run(["git", "rev-parse", "HEAD:blood-fork"], check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
# Without other recipes that it needs, as their text would be missing here.
recipe = re.search(r"^blood:\n(?:(?:[ \t]*\n)*[ \t]+\S.*\n)+", Path("justfile").read_text() + "\n", re.M)
if not recipe:
    sys.exit("key: the justfile has no recipe `blood` that stands by itself")
made_from = [Path(".github/ci/compiler.sh").read_bytes(), Path("omc/bin/blood.sh").read_bytes(), recipe[0].encode()]
print(f"compiler-{commit}-{hashlib.sha256(b''.join(hashlib.sha256(part).digest() for part in made_from)).hexdigest()}")
