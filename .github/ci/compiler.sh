#!/usr/bin/env bash
# Builds the fork's compiler and its std store, and packs them for the other jobs: logs/compiler.tar.zst.
# Run from the root of a fresh checkout.
set -euo pipefail
commit=$(git rev-parse HEAD:blood-fork)
mkdir -p logs
if ! LC_ALL=C git submodule update --init blood-fork 2>&1 | tee logs/fetch.log; then
    if grep -q 'not our ref' logs/fetch.log; then
        echo "blood-fork is at $commit, which is not on GitHub. Push it to blood-rustc first." >&2
    fi
    exit 1
fi
# The release of Blood that compiles the fork: the one of the gates.
version=$(sed -nE 's/.*install\.sh --version ([0-9.]+).*/\1/p' omc/bin/blood.sh)
sh blood-fork/tools/install/install.sh --version "$version"
export BLOOD_COMPILER=$PWD/logs/blood-ci BLOOD_STD_STORE=$PWD/logs/std-ci
just blood
"$BLOOD_COMPILER" --version
# Only a whole file gets the name that is cached. `posix` keeps the times of the store's files to the nanosecond, as
# Blood's own releases do.
tar -C logs --format=posix --zstd -cf logs/compiler.part blood-ci std-ci
mv logs/compiler.part logs/compiler.tar.zst
