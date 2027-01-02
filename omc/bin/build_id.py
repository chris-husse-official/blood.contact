"""build_id.py FILE HEX: writes another build ID of the same length into an ELF file, over the one of `cc-id/clang`."""

import sys

OLD = bytes.fromhex("b100d" * 8)

path, new = sys.argv[1], bytes.fromhex(sys.argv[2])
data = open(path, "rb").read()
note = b"GNU\0" + OLD
if len(new) != len(OLD) or data.count(note) != 1:
    sys.exit(f"build_id: {path} has no build ID to replace, or more than one")
with open(path, "r+b") as file:
    file.seek(data.index(note) + 4)
    file.write(new)
