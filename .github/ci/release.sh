#!/usr/bin/env bash
# The website as a reader has it: installs the release that landing_page/release.toml links, by the command on the page, and with
# that compiler tests every example, and builds and tests the site. Fails if the release was not made from the commit of blood-fork/.
# A pull request that changes the tag runs it, and then pages.yml on `main`, which publishes landing_page/dist.
# Installs into a home of its own. Needs what the action `setup` installs, xvfb and Mesa; no compiler.
set -euo pipefail
cd "$(dirname "$0")/../.."
RELEASE=$(python3 -I landing_page/tools/facts.py release)
export RELEASE
fork=$(git config -f .gitmodules submodule.blood-fork.url)
# Of a tag with a message of its own, the line with ^{} names the commit, and it is the last one.
made=$(git ls-remote "$fork" "refs/tags/$RELEASE" "refs/tags/$RELEASE^{}" | awk 'END { print $1 }')
here=$(git rev-parse HEAD:blood-fork)
if [[ $made != "$here" ]]; then
    echo "release: $RELEASE was made from ${made:-no commit, as there is no such tag}, and blood-fork/ is at $here. Link a release of that commit: landing_page/README.md says how" >&2
    exit 1
fi
home=$(mktemp -d); trap 'rm -rf "$home"' EXIT
(cd "$home" && HOME=$home RELEASE_TEST=1 bash -euo pipefail "$OLDPWD/examples/start/commands.sh" < /dev/null)
export BLOOD_COMPILER=$home/.blood-rust/bin/blood BLOOD_STD_STORE=$home/.blood-rust/$RELEASE/default/std-store
[[ -e $BLOOD_STD_STORE/sysroot.k2 ]] || { echo "release: $RELEASE has no std store in $BLOOD_STD_STORE" >&2; exit 1; }
"$BLOOD_COMPILER" --version
examples=$(just examples)
for name in $examples; do just example "$name"; done
just site
echo "release: $RELEASE has passed"
