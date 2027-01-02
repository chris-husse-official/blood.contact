# Sourced by the gates, at the root of the checkout: brings the Blood compiler they need, when it is missing.
# 1. Blood 0.0.28 in ~/.blood, which compiles the fork: installed by the fork's own installer (150 MB, checksum checked).
# 2. The submodule blood-fork/: checked out. One that is there is left as it is.
# 3. The fork's compiler, built once for each content of blood-fork/, and its std store, built once for each content of
#    it without compiler/rustimport/. Both are in logs/ of the primary checkout, so that worktrees share them and a
#    changed fork never runs with an old compiler.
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
    exec {blood_lock}>&-
    # The tree of the files as they are now, changed and new ones too, without touching the index.
    index=$(mktemp)
    cp "$(git -C blood-fork rev-parse --path-format=absolute --git-path index)" "$index"
    export GIT_INDEX_FILE=$index
    git -C blood-fork add -A
    key=$(git -C blood-fork write-tree)
    # The same without our part, which has nothing to do with what the compiler makes of std. The file of the manifest is
    # about packages with Rust alone, and has the number of the view's schema.
    git -C blood-fork rm -r -q --cached compiler/rustimport compiler/drive_core/workspace/manifest/rust.blood
    std_key=$(git -C blood-fork write-tree)
    unset GIT_INDEX_FILE
    rm -f "$index"
    # The name of the compiler has both, as it only reads the store of its own ID.
    export BLOOD_COMPILER="$logs/blood-id-${key:0:12}-${std_key:0:12}" BLOOD_STD_STORE="$logs/std-id-${std_key:0:12}"
    # Blood takes the build ID of an ELF file for the identity of the compiler, and the bytes of the file if it has none. With
    # an ID of the other files alone, a std store stays valid when only our part has changed. The same then holds for
    # the databases of packages, which our part does matter for: each compiler has its own, see `work` in the justfile.
    mkdir -p "$logs/cc-id"
    if [[ ! -x $logs/cc-id/clang ]]; then
        # One text for all compilers, as it is a part of what Blood caches. The ID is set when the file is there.
        clang=$(command -v clang)
        cat > "$logs/cc-id/clang.$$" <<END
#!/bin/sh
for a in "\$@"; do case \$a in -c|-S|-M|-MM|-E|-shared|--version|-v|-print*|--print*|-dump*|-\#\#\#) exec "$clang" "\$@" ;; esac; done
exec "$clang" "\$@" -Wl,--build-id=0x$(printf 'b100d%.0s' 1 2 3 4 5 6 7 8)
END
        chmod +x "$logs/cc-id/clang.$$"
        mv "$logs/cc-id/clang.$$" "$logs/cc-id/clang"
    fi
    # Two gates may need the same compiler or store. Others are built at the same time.
    if [[ ! -e $BLOOD_COMPILER.done ]]; then
        exec {blood_lock}> "$logs/.blood-lock-${key:0:12}-${std_key:0:12}"
        flock "$blood_lock"
        if [[ ! -e $BLOOD_COMPILER.done ]]; then
            # The database is the worktree's own. Blood keeps those without a name in one cache, which it trims at 10 GB: the
            # databases of a few worktrees do not fit, and a build without one takes minutes instead of seconds.
            mkdir -p target/blood-db
            db=$PWD/target/blood-db/compiler
            (cd blood-fork && BLOOD_CC="$logs/cc-id/clang" ~/.blood/bin/blood build blood.drive.main -o "$BLOOD_COMPILER.new" --db "$db") {blood_lock}>&-
            python3 omc/bin/build_id.py "$BLOOD_COMPILER.new" "$std_key"
            mv "$BLOOD_COMPILER.new" "$BLOOD_COMPILER"
            touch "$BLOOD_COMPILER.done"
        fi
        exec {blood_lock}>&-
    fi
    if [[ ! -e $BLOOD_STD_STORE.done ]]; then
        exec {blood_lock}> "$logs/.blood-lock-std-${std_key:0:12}"
        flock "$blood_lock"
        if [[ ! -e $BLOOD_STD_STORE.done ]]; then
            # What a build that was stopped has left: Blood does not write into a store that exists.
            rm -rf "${BLOOD_STD_STORE:?}"
            (cd blood-fork && "$BLOOD_COMPILER" build --std-store "$BLOOD_STD_STORE") {blood_lock}>&-
            touch "$BLOOD_STD_STORE.done"
        fi
        exec {blood_lock}>&-
    fi
    # Each is 50 to 300 MB, and every edit makes one. What no gate has used for half a day goes, its mark first.
    touch "$BLOOD_COMPILER.done" "$BLOOD_STD_STORE.done"
    find "$logs/" -maxdepth 1 \( -name 'blood-id-*.done' -o -name 'std-id-*.done' \) -mmin +720 -print0 2> /dev/null \
      | while IFS= read -r -d '' old; do rm -f "$old"; rm -rf "${old%.done}"; done || true
fi
