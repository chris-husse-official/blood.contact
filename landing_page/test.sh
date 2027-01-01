#!/usr/bin/env bash
# Tests dist/ in Firefox as GitHub serves it: under /blood.contact/, gzipped or not, with nothing at the root.
# FIREFOX_GL names a Firefox with WebGL, if the one in PATH has none.
set -uo pipefail
cd "$(dirname "$0")"; rm -rf target/pages target/profile-*; mkdir -p target/pages target/shots; cp -r dist target/pages/blood.contact
port=${PORT:-8047}; python3 -I -m http.server "$port" --bind 127.0.0.1 -d target/pages > target/server.log 2>&1 & server=$!; trap 'kill $server' EXIT; sleep 1
bad=0; declare -A run; parts=(live art wide phone nogl map)
for x in "${parts[@]}"; do node test/page.mjs "$x" "http://localhost:$port/blood.contact/" > "target/test-$x.txt" 2>&1 & run[$x]=$!; done
for x in "${parts[@]}"; do wait "${run[$x]}" || bad=1; echo "== $x"; cat "target/test-$x.txt"; done
exit $bad
