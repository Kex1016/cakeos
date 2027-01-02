#!/usr/bin/env bash
# build.sh <preset> <lock>: build one desktop preset's system with the CachyOS kernel, from
# HEAD with <lock>, and push what machines would otherwise build to CakeOS's Attic cache.
# Run from the repository root by .github/workflows/flake-update.yml.
#
# Pushing needs ATTIC_TOKEN (and ATTIC_ENDPOINT/ATTIC_CACHE); without it the system is only
# built. A failed push fails the script unless PUSH_OPTIONAL is set. Writes
# `pushed=true|false|cached` to $GITHUB_OUTPUT.
#
# Only the normal CachyOS kernel is built here. `latest` and `lts` come from cache.nixos.org, and
# kernel.sh pushes `cachyos-v3`, which machines find in no other cache they ask. Everything else in
# the system is the same whichever kernel is picked, so this one build covers it for all of them,
# apart from a few seconds of per-machine kernel-modules and initrd linking.
set -euo pipefail

preset=$1
lock=$(realpath "$2")
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../flake-update/workspace.sh"
output() { echo "$1" >> "${GITHUB_OUTPUT:-/dev/null}"; }

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
ws="$WORK/ws"
make_workspace "$ws" "$preset" "$lock" cachyos
flake="path:$ws#nixosConfigurations.cakeos"

toplevel=$(nix eval --raw --no-write-lock-file "$flake.config.system.build.toplevel.outPath")
echo "$preset (cachyos): $toplevel"

# The system is pushed last, after its closure, so finding it means the push already happened
# (an earlier run, or main moving without changing this preset).
cache_url="${ATTIC_ENDPOINT%/}/${ATTIC_CACHE}"
if [ -n "${ATTIC_ENDPOINT:-}" ] \
    && curl -fs -o /dev/null -m 30 "$cache_url/$(basename "$toplevel" | cut -d- -f1).narinfo"; then
    echo "Already in $cache_url; nothing to build."
    output pushed=cached
    exit 0
fi

echo "::group::Building $preset"
nix build --no-link --print-build-logs --no-write-lock-file "$flake.config.system.build.toplevel"
echo "::endgroup::"
nix path-info -S "$toplevel"

if [ -z "${ATTIC_TOKEN:-}" ]; then
    echo "::warning title=No ATTIC_TOKEN::$preset was built but not pushed."
    output pushed=false
    exit 0
fi

# The cache is public: leave out packages whose licence forbids redistributing them, with
# everything only they bring in (they are repacked downloads; machines lose nothing).
nix eval --impure --json --no-write-lock-file "$flake" --apply "import $HERE/unfree.nix" \
    | jq -r '.[]' > "$WORK/unfree"
echo "Not pushed (not redistributable):"
sed 's/^/  /' "$WORK/unfree"
python3 "$HERE/push-list.py" "$toplevel" "$WORK/unfree" > "$WORK/push"
# crane's dependency builds (`<crate>-deps-<version>`: hecate, the native shell) are build-time
# only, so no closure holds them; with them cached, a hecate commit that leaves Cargo.lock
# alone compiles only hecate's own crates, here and in a local `./hecate-vm.sh`. Pushed with
# their closure (redistributable: crates.io sources and the Rust toolchain).
drv=$(nix eval --raw --no-write-lock-file "$flake.config.system.build.toplevel.drvPath")
{ nix-store -qR "$drv" | grep -E -- '-deps-[0-9][^/]*\.drv$' | grep -v -- '-cargo-' || true; } \
    | xargs -r nix-store -q --outputs \
    | while read -r path; do
        if nix-store --check-validity "$path" 2> /dev/null; then echo "$path"; fi
    done > "$WORK/deps"
echo "Dependency builds:"
sed 's/^/  /' "$WORK/deps"

attic=$(nix build --no-link --print-out-paths --no-write-lock-file --inputs-from "path:$ws" nixpkgs#attic-client)
export PATH="$attic/bin:$PATH"
# The token only lives in this environment and the client's config on the runner.
push() {
    attic login --set-default ci "$ATTIC_ENDPOINT" "$ATTIC_TOKEN" > /dev/null \
        && attic push --no-closure --stdin "ci:$ATTIC_CACHE" < "$WORK/push" \
        && { [ ! -s "$WORK/deps" ] || attic push --stdin "ci:$ATTIC_CACHE" < "$WORK/deps"; } \
        && attic push --no-closure "ci:$ATTIC_CACHE" "$toplevel"
}
if push; then
    output pushed=true
elif [ -n "${PUSH_OPTIONAL:-}" ]; then
    # Dispatched with commit_without_cache: the build is what has to succeed.
    echo "::warning title=Push failed::$preset was built but not pushed; committing anyway as asked."
    output pushed=false
else
    echo "::error title=Push failed::$preset was built but not pushed, so the new lock is held back."
    exit 1
fi
