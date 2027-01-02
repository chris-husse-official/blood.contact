#!/usr/bin/env bash
# Tests dist/ in Firefox as GitHub serves it: under /blood.contact/, gzipped or not, with nothing at the root.
# It needs WebGL2. Where Firefox has none by itself it gets Mesa's software renderer, and if that does not help the run fails.
# Firefox shows no window, but finds the renderer only through an X display. On GitHub, which has none, this starts one.
# FIREFOX_GL names another Firefox than the one in PATH for all parts but `nogl`.
set -uo pipefail
cd "$(dirname "$0")"; rm -rf target/pages target/profile-* target/display; mkdir -p target/pages target/shots; cp -r dist target/pages/blood.contact
# Only what this run serves is tested: the port has to be free, and then to answer with the number of this run.
port=${PORT:-8047}; if (exec 3<> "/dev/tcp/127.0.0.1/$port") 2> /dev/null; then echo "port $port is in use. PORT names another one"; exit 1; fi
echo "$$ $RANDOM$RANDOM" > target/pages/run; python3 -I -m http.server "$port" --bind 127.0.0.1 -d target/pages > target/server.log 2>&1 & server=$!; trap 'kill $server ${screen:-} 2> /dev/null' EXIT
until [ "$(curl -fsS "http://127.0.0.1:$port/run" 2> /dev/null)" = "$(cat target/pages/run)" ]; do
  kill -0 $server 2> /dev/null || { echo "the server for the test did not start on port $port:"; tail -1 target/server.log; exit 1; }; sleep 0.1
done
# All parts, and the only list of them. One that page.mjs has and this has not would be left out in silence.
parts=(live art wide phone nogl map)
known=$(grep -oE "part[!=]==[\"'][a-z0-9]+" test/page.mjs | grep -oE '[a-z0-9]+$' | grep -vx webgl2 | sort -u)
if [ "$known" != "$(printf '%s\n' "${parts[@]}" | sort)" ]; then echo "the parts here are not those of test/page.mjs:" $known; exit 1; fi

webgl2() { node test/page.mjs webgl2 about:blank > target/test-webgl2.txt 2>&1; }
if ! webgl2; then
  cat target/test-webgl2.txt; echo "Once more with Mesa's software renderer"
  export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=llvmpipe __GLX_VENDOR_LIBRARY_NAME=mesa
  if [ "${GITHUB_ACTIONS:-}" = true ]; then
    # It takes a number that is free, and says which when it is ready.
    mkfifo target/display; Xvfb -displayfd 3 -screen 0 1440x900x24 -nolisten tcp 3> target/display 2> target/xvfb.log & screen=$!
    read -r number < target/display || { echo "FAILED: Xvfb gives no X display:"; cat target/xvfb.log; exit 1; }
    export DISPLAY=:$number
  fi
  if ! webgl2; then
    cat target/test-webgl2.txt
    echo "FAILED: Firefox draws no WebGL2. It needs an X display (DISPLAY is ${DISPLAY:-not set}) and Mesa: on Ubuntu the package libgl1-mesa-dri"; exit 1
  fi
fi
cat target/test-webgl2.txt

passed=0; declare -A run
for x in "${parts[@]}"; do node test/page.mjs "$x" "http://localhost:$port/blood.contact/" > "target/test-$x.txt" 2>&1 & run[$x]=$!; done
for x in "${parts[@]}"; do
  wait "${run[$x]}" && [ "$(tail -1 "target/test-$x.txt")" = "all passed" ] && passed=$((passed + 1)); echo "== $x"; cat "target/test-$x.txt"
done
echo "$passed of ${#parts[@]} parts passed"; [ "$passed" = ${#parts[@]} ]
