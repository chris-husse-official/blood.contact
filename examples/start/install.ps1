# What a reader types on Windows to install the release $RELEASE. Nothing runs this file yet: see README.md.
$ErrorActionPreference = 'Stop'
$RELEASE = $env:RELEASE
# site: install
irm https://github.com/chris-husse-official/blood-rustc/releases/download/$RELEASE/install.ps1 | iex # site-part: url "https://github.com/chris-husse-official/blood-rustc/releases/download/$RELEASE/install.ps1"
# site: end
