#!/usr/bin/env bash
# Builds the site into dist/. GitHub runs this too (.github/workflows/pages.yml).
# Every address in it is relative, so it works under /blood.contact/ and at the root of a domain.
# SITE_URL is where it will stand: for the canonical links, the sitemap and the way home from the 404 page.
set -euo pipefail
cd "$(dirname "$0")"; root=$(cd .. && pwd)
SITE_URL=${SITE_URL:-https://blood.contact}; SITE_URL=${SITE_URL%/}
# The fork's compiler and its std store, as the gates have them: BLOOD_COMPILER and BLOOD_STD_STORE, or built here once.
cd "$root"; source omc/bin/blood.sh; cd - > /dev/null
blood=$BLOOD_COMPILER; export BLOOD_CALLS=off
mkdir -p target

# The code on the pages is cut out of files that are tested. What is not there stops the build.
python3 -I tools/site_data.py "$root"
# Nor is anything built with code that nobody has read with the text beside it, or that came onto the page another way.
python3 -I tools/lock.py check
# The feature map follows features.toml of the product.
if [ -f "$root/features.toml" ]; then python3 -I tools/map_data.py "$root/features.toml" app/map_data.blood; fi
cat css/*.css > target/site.css

(cd "$root" && cargo build --release --quiet)
(cd live-bridge && "$root/target/release/cargo-blood" blood build --target wasm32-unknown-unknown --out ../app/rust-web)

# The program that writes the pages uses the app, and only the package that is built may have a Rust library. It never
# asks the crate, so it gets a copy of the app without it.
rm -rf target/host; mkdir target/host; cp -r app builder blood-web workspace.blood target/host/; rm -rf target/host/app/rust-web
sed -i 's/, rust: Rust {.*} }$/ }/' target/host/app/package.blood
sed -i 's/ needs { rx\.Rust }//; s/provide { rx\.Rust } { \(app_event(.*)\) }/\1/' target/host/app/main.blood
printf 'namespace bl_app\n\npub fn live_ask(_pattern: str, _text: str) -> str { "" }\n' > target/host/app/ask.blood
if grep -rn 'rx\.Rust' target/host/app; then echo "the copy without the crate still asks it"; exit 1; fi

"$blood" --db "$PWD/target/db-page" build bl_app.root -o target/page.wasm --emit cdylib --target wasm32-unknown-unknown --opt z > target/page.log 2>&1 & page=$!
(cd target/host && "$blood" --db "$PWD/../db-host" build bl_site.main -o ../site-build) > target/host.log 2>&1 & host=$!
ok=1; wait $page || { ok=0; cat target/page.log; }; wait $host || { ok=0; cat target/host.log; }; ((ok))

rm -rf target/dist; target/site-build target/dist "$SITE_URL"
sed -i -E 's#(href|src|data-bw-src)="/([^/"][^"]*)?"#\1="./\2"#g' target/dist/index.html target/dist/feature-map.html
sed -i -E "s#(href|src)=\"/([^/\"][^\"]*)?\"#\1=\"$SITE_URL/\2\"#g; s#(href|src)=\"\./#\1=\"$SITE_URL/#g" target/dist/404.html   # shown at any depth
rm -f target/dist/_headers target/dist/build-manifest.json; touch target/dist/.nojekyll
cp LICENSE-blood-lang target/dist/LICENSE-blood-lang.txt
if grep -nE '(href|src)="/' target/dist/*.html; then echo "an address that only works at the root of a domain"; exit 1; fi
rm -rf dist; mv target/dist dist
