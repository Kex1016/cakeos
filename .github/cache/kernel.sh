#!/usr/bin/env bash
# kernel.sh <cakeos.kernel value> <lock>: push a kernel that no desktop preset picks to
# CakeOS's Attic cache, from HEAD with <lock>. Run from the repository root by
# .github/workflows/flake-update.yml.
#
# What goes up is what a system with that kernel needs and the presets' systems don't have: the
# kernel, its modules, and every out-of-tree module package built for it, apart from unfree ones
# (the cache is public). Upstream's cache has the kernel, so this is normally a download and an
# upload.
#
# Pushing needs ATTIC_TOKEN (and ATTIC_ENDPOINT/ATTIC_CACHE); without it everything is only
# built. A failed push fails the script unless PUSH_OPTIONAL is set. Writes
# `pushed=true|false|cached` to $GITHUB_OUTPUT.
set -euo pipefail

kernel=$1
lock=$(realpath "$2")
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../flake-update/workspace.sh"
output() { echo "$1" >> "${GITHUB_OUTPUT:-/dev/null}"; }

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
ws="$WORK/ws"
# The kernel is the same under every desktop; any preset will do.
preset=$(list_presets | grep -qx hecate && echo hecate || list_presets | head -n 1)
make_workspace "$ws" "$preset" "$lock" "$kernel"
flake="path:$ws#nixosConfigurations.cakeos"

# The whole system has to evaluate with this kernel, not only the kernel.
nix eval --raw --no-write-lock-file "$flake.config.system.build.toplevel.drvPath" > /dev/null
nix eval --json --no-write-lock-file "$flake.config.boot" --apply '
    b: let k = b.kernelPackages.kernel; in
    map (p: { drv = p.drvPath; out = p.outPath; name = p.outputName; })
        ([ k k.modules ] ++ builtins.filter (p: !(p.meta.unfree or false)) b.extraModulePackages)' \
    > "$WORK/parts.json"
jq -r '.[].out' "$WORK/parts.json" | sort -u > "$WORK/outs"
echo "$kernel:"
sed 's/^/  /' "$WORK/outs"

cache_url="${ATTIC_ENDPOINT:-}"; cache_url="${cache_url%/}/${ATTIC_CACHE:-}"
# missing: the paths the cache doesn't have.
missing() {
    local path
    while read -r path; do
        curl -fs -o /dev/null -m 30 --retry 2 "$cache_url/$(basename "$path" | cut -d- -f1).narinfo" \
            || echo "$path"
    done < "$WORK/outs"
}
if [ -n "${ATTIC_ENDPOINT:-}" ] && [ -z "$(missing)" ]; then
    echo "Already in $cache_url; nothing to build."
    output pushed=cached
    exit 0
fi

echo "::group::Fetching"
jq -r '.[] | "\(.drv)^\(.name)"' "$WORK/parts.json" | sort -u \
    | xargs nix build --no-link --print-build-logs
echo "::endgroup::"
xargs nix path-info -S < "$WORK/outs"

if [ -z "${ATTIC_TOKEN:-}" ]; then
    echo "::warning title=No ATTIC_TOKEN::the $kernel kernel was built but not pushed."
    output pushed=false
    exit 0
fi

attic=$(nix build --no-link --print-out-paths --no-write-lock-file --inputs-from "path:$ws" nixpkgs#attic-client)
export PATH="$attic/bin:$PATH"
push() {
    attic login --set-default ci "$ATTIC_ENDPOINT" "$ATTIC_TOKEN" > /dev/null \
        && attic push --stdin "ci:$ATTIC_CACHE" < "$WORK/outs"
}
# Other runners push at the same time and large uploads can time out; what went up stays, so a
# retry only sends the rest. Ask the cache afterwards: a machine compiles whatever isn't there.
for attempt in 1 2 3; do
    if push && left=$(missing) && [ -z "$left" ]; then
        output pushed=true
        exit 0
    fi
    echo "Push attempt $attempt failed.${left:+ Not in the cache: $left}"
    if [ "$attempt" -lt 3 ]; then sleep $((attempt * 60)); fi
done
if [ -n "${PUSH_OPTIONAL:-}" ]; then
    # Dispatched with commit_without_cache: the build is what has to succeed.
    echo "::warning title=Push failed::the $kernel kernel was not pushed; committing anyway as asked."
    output pushed=false
else
    echo "::error title=Push failed::the $kernel kernel was not pushed, so the new lock is held back."
    exit 1
fi
