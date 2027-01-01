# Sourced by the gates, at the root of the checkout: brings the Blood compiler they need, when it is missing.
# 1. Blood 0.0.28 in ~/.blood, which compiles the fork: installed by the fork's own installer (150 MB, checksum checked).
# 2. The submodule blood-fork/: checked out. One that is there is left as it is.
# 3. The fork's compiler and its std store: built once for each content of blood-fork/, into logs/ of the primary
#    checkout, so that worktrees share a pair and a changed fork never runs with an old one.
# With BLOOD_COMPILER and BLOOD_STD_STORE set, that pair is used and nothing is installed or built.
if [[ -z ${BLOOD_COMPILER:-} || -z ${BLOOD_STD_STORE:-} ]]; then
    logs=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/logs
    mkdir -p "$logs"
    # One gate at a time: two would install or build the same thing.
    exec {blood_lock}> "$logs/.blood-lock"
    flock "$blood_lock"
    if [[ ! -e blood-fork/package.blood ]]; then 
        # A worktree takes it from the primary checkout, which can have commits that nobody has pushed.
        primary=$(dirname "$logs")/blood-fork from=()
        if [[ -e $primary/package.blood && ! $primary -ef blood-fork ]]; then
            git -C "$primary" config uploadpack.allowAnySHA1InWant true
            from=(-c protocol.file.allow=always -c "submodule.blood-fork.url=$primary")
        fi
        git "${from[@]}" submodule update --init --no-recommend-shallow blood-fork {blood_lock}>&-
    fi
    if [[ ! -x ~/.blood/bin/blood ]]; then sh blood-fork/tools/install/install.sh --version 0.0.28 {blood_lock}>&-; fi
    # The tree of the files as they are now, changed and new ones too, without touching the index.
    index=$(mktemp)
    cp "$(git -C blood-fork rev-parse --path-format=absolute --git-path index)" "$index"
    GIT_INDEX_FILE=$index git -C blood-fork add -A
    key=$(GIT_INDEX_FILE=$index git -C blood-fork write-tree)
    rm -f "$index"
    export BLOOD_COMPILER="$logs/blood-${key:0:12}" BLOOD_STD_STORE="$logs/std-${key:0:12}"
    if [[ ! -e $BLOOD_COMPILER.done ]]; then
        # What a build that was stopped has left, which `just blood` would not replace.
        rm -rf "$BLOOD_COMPILER" "$BLOOD_STD_STORE"
        just blood {blood_lock}>&-
        touch "$BLOOD_COMPILER.done"
    fi
    exec {blood_lock}>&-
fi
