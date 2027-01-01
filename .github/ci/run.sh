#!/usr/bin/env bash
# Runs the command of a job, then refuses a changed tree: `port ratchet` writes new tests into ratchet.tests, and here
# nobody would see that they were not committed.
# Usage: run.sh <command>, one that needs no quotes.
set -euo pipefail
read -ra words <<< "$*"
status=0
"${words[@]}" || status=$?
if ((!status)); then
    changed=$(git status --porcelain --ignore-submodules)
    if [[ -n $changed ]]; then
        printf 'The command has changed files that are in git, or has made new ones. Run it and commit them:\n%s\n' "$changed"
        git --no-pager diff --ignore-submodules HEAD
        status=1
    fi
fi
if ((status)); then echo "To repeat it: $*"; fi
exit "$status"
