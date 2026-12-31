# `just rust` after a change in Rust, `just test` after a change in Blood, `just full` before a commit.

set positional-arguments

root := justfile_directory()

# The Blood compiler of `blood-fork/`, and the std store that this very binary has built.
blood := absolute_path(env("BLOOD_COMPILER", root / "logs/blood-m4"))
export BLOOD_STD_STORE := absolute_path(env("BLOOD_STD_STORE", root / "logs/std-m4"))

# Blood's databases of the test packages, and what is known about their last runs.
work := root / "target/e2e"

_default:
    @just --list --unsorted

# Build the Rust libraries and views that the test packages import
rust: _tools (_library "geom" "geom") (_library "geom" "refused") (_library "rope" "rope") (_library "rope" "refused-rope") (_library "shapes" "shapes") (_library "tokenize" "tokenize") (_library "speed" "speed") (_library "threads" "threads") (_library "threads" "refused-threads") (_library "net" "net") (_library "net" "refused-net") (_library "rx" "regex") (_library "rx" "refused-regex") (_library "lend" "lend") (_library "lend" "refused-lend") (_library "maps" "maps") (_library "maps" "refused-maps")

_tools:
    cargo build --release

_library crate package:
    cd conformance && "{{root}}/target/release/cargo-blood" blood build -p {{crate}} --out "{{root}}/e2e/{{package}}/rust-out"

# All suites with `--dev`, every function compiled by the x64 backend
[parallel]
test: (_suite "geom" "x64") (_suite "rope" "x64") (_suite "shapes" "x64") (_suite "tokenize" "x64") (_suite "regex" "x64") (_suite "lend" "x64") (_suite "maps" "x64") (_suite "speed" "x64") (_suite "threads" "x64") (_suite "net" "x64") refused

# `test`, and all suites compiled by LLVM, without and with optimization
[parallel]
full: test (_suite "geom" "debug") (_suite "rope" "debug") (_suite "shapes" "debug") (_suite "tokenize" "debug") (_suite "regex" "debug") (_suite "lend" "debug") (_suite "maps" "debug") (_suite "speed" "debug") (_suite "threads" "debug") (_suite "net" "debug") (_suite "geom" "release") (_suite "rope" "release") (_suite "shapes" "release") (_suite "tokenize" "release") (_suite "regex" "release") (_suite "lend" "release") (_suite "maps" "release") (_suite "speed" "release") (_suite "threads" "release") (_suite "net" "release")

# Runs one package's tests. Each package and mode has a database of its own, so they can run at the same time.
_suite package mode:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{work}}"
    db="{{work}}/$1-$2" stats="{{work}}/$1-$2.stats"
    unset BLOOD_DEV_STRICT BLOOD_DEV_STATS
    export BLOOD_DEV_BACKEND=llvm
    flag=--dev
    case $2 in
        x64) export BLOOD_DEV_BACKEND=x64 BLOOD_DEV_STRICT=1 BLOOD_DEV_STATS="$stats"; : > "$stats" ;;
        release) flag=--release ;;
    esac
    cd "{{root}}/e2e/$1"
    start=$(date +%s%N)
    status=0
    said=$("{{blood}}" test $flag --db "$db" < /dev/null 2>&1) || status=$?
    ms=$((($(date +%s%N) - start) / 1000000))
    if ((status)); then
        printf '%s %s: FAILED (exit %s)\n%s\n' "$1" "$2" "$status" "$said"
        exit 1
    fi
    ran=$(sed -nE 's/^ok .*executed=([0-9]+) .*/\1/p' <<< "$said")
    if [[ $2 == x64 ]]; then
        # Strict mode refuses a run without x64, but not single functions that LLVM has compiled.
        used=$(< "$stats")
        if [[ $used != "backend=x64 "*" direct_roots=$ran roots=$ran "*" companion=0 "* ]]; then
            printf '%s x64: FAILED: the %s tests pass, but not everything was compiled by the x64 backend\n%s\n' "$1" "$ran" "${used:-no statistics: another backend was used}"
            exit 1
        fi
    fi
    printf '%s %s: %s tests passed in %s ms\n' "$1" "$2" "$ran" "$ms"

# Compare what `e2e/refused*/` expect Blood to refuse with what it refuses, by line and error code
refused: (_refused "refused") (_refused "refused-rope") (_refused "refused-threads") (_refused "refused-net") (_refused "refused-regex") (_refused "refused-lend") (_refused "refused-maps")

_refused package:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{work}}"
    cd "{{root}}/e2e/$1"
    said=$("{{blood}}" check --db "{{work}}/$1" < /dev/null 2>&1) || true
    want=$(sed -nE '/\/\/ refused: /{=;s/.*refused: //p}' src/refused.blood | paste -d ' ' - -)
    got=$(sed -nE 's/^\[[a-z]+\] rejected ([a-z_]+): .* at src\/refused\.blood:([0-9]+):.*$/\2 \1/p' <<< "$said" | sort -n)
    if [[ -z $want || $want != "$got" ]]; then
        printf '%s: FAILED: expected (<) and actual (>) refusals differ\n' "$1"
        diff <(echo "$want") <(echo "$got") || true
        printf '%s\n' "$said"
        exit 1
    fi
    printf '%s: %s uses refused as expected\n' "$1" "$(wc -l <<< "$want")"

# A small grep in Blood around the crate `regex`, against the same program in Rust: same output, and the time of each
demo pattern='fn \w+_ty\b' file='': _tools
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{work}}"
    (cd "{{root}}/conformance" && "{{root}}/target/release/cargo-blood" blood build -p rx --out "{{root}}/demo/grep/rust-out" && cargo build --release -p rx --example grep)
    (cd "{{root}}/demo/grep" && "{{blood}}" build --release grep.main -o "{{work}}/grep" --db "{{work}}/grep-db" < /dev/null)
    text=$2
    if [[ -z $text ]]; then
        text="{{work}}/grep.txt"
        find "{{root}}" -name '*.rs' -not -path '*/target/*' -exec cat {} + > "$text"
    fi
    declare -A said
    for program in "{{work}}/grep" "{{root}}/conformance/target/release/examples/grep"; do
        start=$(date +%s%N)
        said[$program]=$("$program" "$1" "$text" | sha256sum)
        printf '%s: %s us\n' "$program" $((($(date +%s%N) - start) / 1000))
    done
    [[ $(printf '%s\n' "${said[@]}" | sort -u | wc -l) == 1 ]] || { echo "demo: the outputs differ"; exit 1; }

# Time calls into Rust next to the same calls made by Rust: `just bench` with optimization, `just bench x64` with `--dev`
bench mode="release" runs="100":
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{work}}"
    unset BLOOD_DEV_STRICT
    export BLOOD_DEV_BACKEND=x64
    flag=--release
    if [[ $1 != release ]]; then flag=--dev; fi
    cd "{{root}}/e2e/speed"
    "{{blood}}" build $flag --db "{{work}}/speed-build-$1" speedapp.main -o "{{work}}/speed-$1.exe" < /dev/null
    echo "load: $(cut -d ' ' -f 1-3 /proc/loadavg), $(nproc) threads"
    "{{work}}/speed-$1.exe" "$2"

# Time calls that wait and started operations of `e2e/net` next to the same in Rust
bench-net mode="release":
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p "{{work}}"
    unset BLOOD_DEV_STRICT
    export BLOOD_DEV_BACKEND=x64
    flag=--release
    if [[ $1 != release ]]; then flag=--dev; fi
    cd "{{root}}/e2e/net"
    "{{blood}}" build $flag --db "{{work}}/net-build-$1" netapp.main -o "{{work}}/net-$1.exe" < /dev/null
    echo "load: $(cut -d ' ' -f 1-3 /proc/loadavg), $(nproc) threads"
    "{{work}}/net-$1.exe"

# Change one line of a Blood test and time `test` for its package. Fails above 5 s
loop-time:
    #!/usr/bin/env bash
    set -euo pipefail
    file="{{root}}/e2e/geom/src/geom_tests.blood" saved="{{work}}/geom_tests.blood.saved"
    line='assert geom.midpoint(at(1.0, -2.0), at(2.0, 4.0)) == at(1.5, 1.0)'
    # The first run is not timed: it makes the database if there is none.
    "{{just_executable()}}" blood="{{blood}}" work="{{work}}" _suite geom x64
    cp -p "$file" "$saved"
    trap 'cp -p "$saved" "$file"' EXIT
    # A number that no earlier run has seen, so that nothing about this version is stored.
    n=$(date +%s)
    sed -i "s/$line/assert geom.midpoint(at($n.0, -2.0), at($n.0, 4.0)) == at($n.0, 1.0)/" "$file"
    if cmp -s "$file" "$saved"; then echo "loop-time: the line to change is not in $file"; exit 1; fi
    start=$(date +%s%N)
    "{{just_executable()}}" blood="{{blood}}" work="{{work}}" _suite geom x64
    ms=$((($(date +%s%N) - start) / 1000000))
    echo "loop-time: $ms ms from the edit to the verdict (limit: 5000 ms)"
    ((ms <= 5000))

# Tests on wasm32: not there yet
wasm:
    @echo "just wasm: not implemented. Tests on wasm32 come with the WASM milestone (M3, Task 11 of the plan)." >&2
    @exit 1

# Build the compiler and its std store from `blood-fork/`, under a minute. Never replaces a pair that exists
blood:
    #!/usr/bin/env bash
    set -euo pipefail
    # Blood does not write into a store that exists, and the old store would not fit the new compiler.
    for path in "{{blood}}" "$BLOOD_STD_STORE"; do
        if [[ -e $path ]]; then
            printf 'just blood: %s exists. Choose new names, for this and for later commands:\n  export BLOOD_COMPILER=%s BLOOD_STD_STORE=%s\n' "$path" "{{root}}/logs/blood-NAME" "{{root}}/logs/std-NAME"
            exit 1
        fi
    done
    cd "{{root}}/blood-fork"
    ~/.blood/bin/blood build blood.drive.main -o "{{blood}}"
    "{{blood}}" build --std-store "$BLOOD_STD_STORE"
