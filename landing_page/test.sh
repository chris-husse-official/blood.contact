#!/usr/bin/env bash
# Tests dist/ in Firefox as GitHub serves it: under /blood.contact/, gzipped or not, with nothing at the root.
# FIREFOX_GL names a Firefox with WebGL, if the one in PATH has none.
set -uo pipefail
cd "$(dirname "$0")"; rm -rf target/pages target/profile-*; mkdir -p target/pages target/shots; cp -r dist target/pages/blood.contact
# Only what this run serves is tested: the port has to be free, and then to answer with the number of this run.
port=${PORT:-8047}; if (exec 3<> "/dev/tcp/127.0.0.1/$port") 2> /dev/null; then echo "port $port is in use. PORT names another one"; exit 1; fi
echo "$$ $RANDOM$RANDOM" > target/pages/run; python3 -I -m http.server "$port" --bind 127.0.0.1 -d target/pages > target/server.log 2>&1 & server=$!; trap 'kill $server 2> /dev/null' EXIT
until [ "$(curl -fsS "http://127.0.0.1:$port/run" 2> /dev/null)" = "$(cat target/pages/run)" ]; do
  kill -0 $server 2> /dev/null || { echo "the server for the test did not start on port $port:"; tail -1 target/server.log; exit 1; }; sleep 0.1
done
bad=0; declare -A run; parts=(live art wide phone nogl map)
for x in "${parts[@]}"; do node test/page.mjs "$x" "http://localhost:$port/blood.contact/" > "target/test-$x.txt" 2>&1 & run[$x]=$!; done
for x in "${parts[@]}"; do wait "${run[$x]}" || bad=1; echo "== $x"; cat "target/test-$x.txt"; done
exit $bad
