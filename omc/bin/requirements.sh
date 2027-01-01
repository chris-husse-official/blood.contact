# Sourced by the gates, at the root of the checkout, before anything else: what this machine has to have. Fails with the
# list of everything that is missing. It installs nothing and works around nothing.
# Usage: requirements <command>...
requirements() {
    local missing=() tool lib dir found
    for tool in "$@"; do
        command -v "$tool" > /dev/null || missing+=("the command \`$tool\`")
    done
    if [[ $(uname -sm) == "Linux x86_64" ]]; then
        # Rust's std names these, and the x64 backend of Blood accepts them from here only (`lp_resolve_search_dirs`).
        for lib in util rt; do
            found=
            for dir in /usr/local/lib /usr/lib/x86_64-linux-gnu /usr/lib64 /usr/lib /lib/x86_64-linux-gnu /lib64 /lib; do
                if [[ -e $dir/lib$lib.so || -e $dir/lib$lib.a ]]; then found=1; fi
            done
            [[ -n $found ]] || missing+=("lib$lib.so or lib$lib.a of glibc in /usr/lib or another standard directory")
        done
    fi
    if ((${#missing[@]})); then
        printf 'This machine lacks what the gate needs:\n' >&2
        printf '  - %s\n' "${missing[@]}" >&2
        printf 'Install it, or with nix enter the environment that has it all: nix run .\n' >&2
        exit 1
    fi
}
