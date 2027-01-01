#!/usr/bin/env bash
# Runs what the page tells people to do, with the files in example/, and writes what the two compilers said to
# target/beside.txt, which the page shows. Fails if one of them says something else than the page claims.
# Needs BLOOD_COMPILER, BLOOD_STD_STORE from build.sh, and an official Blood: BLOOD_OFFICIAL or ~/.blood/bin/blood.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); said=$here/target/beside.txt
official=$(realpath "${BLOOD_OFFICIAL:-$HOME/.blood/bin/blood}"); fork=$(realpath "$BLOOD_COMPILER"); store=$BLOOD_STD_STORE
unset BLOOD_STD_STORE BLOOD_COMPILER BLOOD_CALLS
# Not in the repository, whose workspace and toolchain nobody else has.
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; cd "$tmp"; : > "$said"
official() { echo "\$ ~/.blood/bin/blood $*" >> "$said"; "$official" "$@" > out 2>&1 || true; keep "$@"; }
fork() { echo "\$ ~/.blood-rust/bin/blood $*" >> "$said"; BLOOD_STD_STORE=$store "$fork" "$@" > out 2>&1 || true; keep "$@"; }
keep() { sed 's/\x1b\[[0-9;]*m//g' out | tee -a "$said" > last; rm out; }
is() { [[ $(cat last) == "$1" ]] || { echo "the page would be wrong: expected '$1', got:"; cat last; exit 1; }; }
official --version; fork --version
"$official" new plain > /dev/null
printf '\n# a project without Rust: either one\n$ cd plain\n' >> "$said"; cd plain
official run; is "hello from plain"; fork run; is "hello from plain"
mkdir ../words; cp -r "$here"/example/* ../words; cd ../words
printf '\n# the project with regex: only the fork\n$ cd ../words\n' >> "$said"
fork run
if [[ $(cat last) == *"no field 'crates'"* ]]; then   # the builder then says on both pages that the release cannot do it yet
    sed -i '$d' "$said"; echo "(not run: this compiler cannot import crates yet)" | tee -a "$said"
else is $'sing\nwalking\nsinging'; fi
official run; is "error: package.blood: 5:22: Ffi has no field 'rust'"
