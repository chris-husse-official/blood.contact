# Start

What `blood new start` makes, and what one types to get there: `commands.sh`. `just example start` runs it in an empty home directory with the compiler under test.

With `RELEASE_TEST=1` it then runs once more in another one, where it first installs the release that the website links (`landing_page/release.toml`) by the command on the page. Each pull request does that.
`install.ps1` has the command for Windows, which each pull request runs on a Windows machine.
