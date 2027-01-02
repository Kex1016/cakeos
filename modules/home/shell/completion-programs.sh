# The other programs Tab completion asks: cargo, rustc, rustup, npm, nix and nix-instantiate.
# Each takes settings from the folder it runs in, and a folder's settings can name programs to
# run, builds to start or addresses to send things to: an unpacked archive could do that the
# moment Tab is pressed in it. So each is run where those settings don't reach it. One script
# for all of them, going by the name it is run under. Never put it in front of the shell's own
# programs.
# UNSHARE and GITDIR are set by the Nix file that wraps it.

name=${0##*/}

refuse() {
    echo "$name: not run for Tab: $1" >&2
    exit 1
}

# The program behind this one. Its own children get the same PATH: none of these stand-ins, and
# no entry that depends on the folder.
IFS=: read -ra entries <<<"$PATH"
path=
for entry in "${entries[@]}"; do
    [[ $entry == /* && $entry != */cakeos-tab-shims/* ]] && path+=${path:+:}$entry
done
PATH=$path
real=$(command -v "$name") || exit 127
export PATH

# A path that was meant from the folder, before leaving it.
absolute() {
    if [[ $1 == /* ]]; then printf '%s' "$1"; else printf '%s/%s' "$PWD" "$1"; fi
}

# From / there is no .cargo/config.toml, rust-toolchain file or .npmrc to obey.
leave() {
    cd / || refuse "no /"
}

case $name in
    cargo)
        # A folder's config has aliases, which carapace completes by running what they say.
        if [[ $* == "--list" || $* == "-Z help" || $* == "install --list" ]]; then
            :
        elif (($# == 6)) && [[ "${*:1:5}" == "metadata --no-deps --format-version 1 --manifest-path" ]]; then
            set -- "${@:1:5}" "$(absolute "$6")"
        elif (($# >= 2)) && [[ ${*: -2:1} == --root ]]; then
            # With --root, carapace puts the typed words in front, not "install --list".
            root=$(absolute "${*: -1}")
            set -- install --list --root "$root"
        elif (($# == 4)) && [[ "${*:1:3}" == "search --limit 100" && $4 != -* ]]; then
            :
        else
            refuse "a command Tab has no use for"
        fi
        leave
        ;;
    rustc)
        [[ $* == "--print target-list" ]] || refuse "a command Tab has no use for"
        leave
        ;;
    rustup)
        # A folder's rust-toolchain file can name a folder of programs as the toolchain.
        case $* in
            "toolchain list" | "override list" | "target list" | "target list --installed" | \
                "component list" | "component list --installed") ;;
            *) refuse "a command Tab has no use for" ;;
        esac
        leave
        ;;
    npm)
        case "${1-} ${2-}" in
            # These ask a registry. A folder's .npmrc names it, and can put the values of
            # environment variables into its address.
            "search "* | "view "* | "owner ls") leave ;;
            # These read the folder's packages, and need no network.
            "ls --json" | "config list") set -- "$@" --offline --update-notifier=false --logs-max=0 ;;
            *) refuse "a command Tab has no use for" ;;
        esac
        ;;
    nix | nix-instantiate)
        # Completing an attribute evaluates the folder's Nix files, and evaluation can fetch
        # any address and read any file, or build. So no network, and no build from evaluation.
        if [[ $name == nix-instantiate ]]; then
            [[ ${1-} == --eval ]] || refuse "anything but an evaluation"
        elif [[ ${1-} == build ]]; then
            [[ -n ${NIX_GET_COMPLETIONS-} ]] || refuse "a build"
        fi
        # Nor is flake.lock written on Tab, which would also run git in the folder. At the end,
        # as NIX_GET_COMPLETIONS counts to the argument to be completed.
        if [[ ${1-} == build || "${1-} ${2-}" == "flake show" ]]; then
            set -- "$@" --no-write-lock-file
        fi
        export NIX_CONFIG="${NIX_CONFIG-}
allow-import-from-derivation = false
accept-flake-config = false"
        # Evaluation starts programs by name, with words the folder chose: ssh for a Git LFS
        # remote (whose "host" can be an option naming a command), hg for a Mercurial one. No
        # network stops those. So only git is there to be found, the one that starts nothing.
        export PATH=$GITDIR
        exec "$UNSHARE" --user --map-current-user --net -- "$real" "$@"
        ;;
    *) refuse "an unknown program" ;;
esac
exec "$real" "$@"
