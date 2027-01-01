# The website

The page about this product, and the feature map (`feature-map.html`). Written in Blood with blood-web; one panel runs
the Rust crate `regex` in the browser.

- `./build.sh` builds it into `dist/`, which is not committed. It uses the compiler of `blood-fork/` that the gates use, or
  the one in `BLOOD_COMPILER` and `BLOOD_STD_STORE`.
- `walk.sh`, which the build runs, imports the crate of `example/` as the page tells people to, with the fork and with an
  official Blood, and the page shows what they said.
- GitHub builds the site with the release named in `.github/workflows/pages.yml` and the driver that fits it, and
  publishes it, on a push to `main` that changes either. While that release cannot import crates by name, both pages say so.
- `./test.sh` tests `dist/` in Firefox, served under `/blood.contact/` as on GitHub. It needs Node and a Firefox with
  WebGL; `FIREFOX_GL` names another one than the one in `PATH`.
- `SITE_URL=https://example.org ./build.sh` builds it for another address. The links between the pages are relative; the
  address is only in the canonical links, the sitemap and the 404 page.

The feature map is written from `features.toml` in the root of the repository on each build. Without that file the last
one stays, `app/map_data.blood`.

To switch it on: in the repository's Settings, Pages, set the source to "GitHub Actions". A private repository needs a
paid plan for that, and the website is public either way.

## Not ours

- The design and much of the code come from blood-lang.org, MIT: `LICENSE-blood-lang`. `blood-web/` has its own licence.
- The fonts are under the OFL, its texts beside them in `fonts/`.
- The Rust logo (`tools/rust-logo.svg`) is CC BY 4.0, from rust-lang/rust-artwork. The page draws it changed and says so.
