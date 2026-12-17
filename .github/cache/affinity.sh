#!/usr/bin/env bash
# affinity.sh <lock>: build the redistributable parts of Affinity v3 (cakeos.affinity.enable,
# the affinity-nix input) from HEAD with <lock>, and push them to CakeOS's Attic cache.
# Run from the repository root by .github/workflows/flake-update.yml.
#
# Why: affinity-nix's overlay builds against our nixpkgs (it follows it), so its patched Wine
# (wine-wow64 with an extra merge request) is a different derivation from the one in
# upstream's cache.forall.systems whenever our nixpkgs differs from theirs, which is almost
# always. No preset turns Affinity on, so the desktops job never builds it either, and every
# update compiled Wine on the machine.
#
# What is pushed is an allowlist by derivation name, all free software:
#   wine-wow64-*, wine-symlink                 Wine with the patch (LGPL-2.1+)
#   affinity-wine, -wineserver, -winetricks    affinity-nix's wrappers (GPL-3)
#   affinity-v3-<version>, affinity-nix-deps-* affinity-nix's runner and its crates (GPL-3)
#   AffinityPluginLoader-*, affinity-bootstrap-*, apl-combined-*
#                                              AffinityPluginLoader (MIT, WineFix GPL-2)
# Everything else stays out, so whatever upstream adds later is left out until listed here.
# Never pushed: Affinity itself and its extracted installer (unfree), and every Wine prefix
# layer, which has Microsoft's .NET Framework, VC++ runtime, WebView2 and core fonts
# installed in it (their licences don't allow a public cache to hand them out). Machines
# still build those prefixes, which takes minutes, not the hour Wine does.
#
# Pushing needs ATTIC_TOKEN (and ATTIC_ENDPOINT/ATTIC_CACHE); without it everything is only
# built. Writes `pushed=true|false|cached` to $GITHUB_OUTPUT.
set -euo pipefail

lock=$(realpath "$1")
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../flake-update/workspace.sh"
output() { echo "$1" >> "${GITHUB_OUTPUT:-/dev/null}"; }

ALLOW='^(wine-wow64-[0-9].*|wine-symlink|affinity-(wine|wineserver|winetricks)|affinity-v3-[0-9].*|affinity-nix-deps-.*|AffinityPluginLoader-.*|affinity-bootstrap-.*|apl-combined-.*)$'
# Checked against everything that would be pushed, closures included: none of these may get in.
DENY='-(affinity-prefix-[^/]*|affinity-extracted-sources|Affinity-v3|affinity-v3|winetricks-cache|dependencies)$'

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
ws="$WORK/ws"
# Affinity is a Home Manager package on the shared pkgs, the same whichever desktop or kernel
# is picked; any preset will do.
preset=$(list_presets | grep -qx hecate && echo hecate || list_presets | head -n 1)
make_workspace "$ws" "$preset" "$lock" cachyos
cat > "$ws/gen/affinity.nix" <<'NIX'
{ cakeos.affinity.enable = true; }
NIX
sed -i 's#imports = \[ ./preset.nix \];#imports = [ ./preset.nix ./affinity.nix ];#' "$ws/gen/cakeos.nix"
flake="path:$ws#nixosConfigurations.cakeos"

# The package exactly as a machine with Affinity turned on installs it (Home Manager uses the
# system's pkgs).
installed=$(nix eval --raw --no-write-lock-file "$flake.config.home-manager.users" --apply '
    users: builtins.concatStringsSep "\n" (builtins.concatMap
        (u: map (p: p.drvPath) (builtins.filter (p: (p.pname or "") == "affinity-v3") u.home.packages))
        (builtins.attrValues users))' | sort -u)
if [ -z "$installed" ]; then
    echo "::error title=Affinity not installed::cakeos.affinity.enable = true installs no affinity-v3 package."
    exit 1
fi
echo "Affinity: $installed"

nix-store -qR $installed | grep '\.drv$' | while read -r drv; do
    name=$(basename "$drv" .drv | cut -d- -f2-)
    if [[ "$name" =~ $ALLOW ]]; then echo "$drv"; fi
done | sort -u > "$WORK/drvs"
if ! grep -q -- '-wine-wow64-' "$WORK/drvs"; then
    echo "::error title=No Wine found::affinity-nix no longer builds wine-wow64; update the allowlist in .github/cache/affinity.sh."
    exit 1
fi
echo "To build and push:"
sed 's/^/  /' "$WORK/drvs"
xargs nix-store -q --outputs < "$WORK/drvs" | sort -u > "$WORK/outs"

# Pushed last, so finding it means everything else already went up.
wine=$(grep -- '-wine-wow64-' "$WORK/outs" | grep -v -- '-wine-wow64-[^/]*-' | head -n 1)
cache_url="${ATTIC_ENDPOINT:-}"; cache_url="${cache_url%/}/${ATTIC_CACHE:-}"
if [ -n "${ATTIC_ENDPOINT:-}" ] \
    && curl -fs -o /dev/null -m 30 "$cache_url/$(basename "$wine" | cut -d- -f1).narinfo"; then
    echo "Already in $cache_url; nothing to build."
    output pushed=cached
    exit 0
fi

echo "::group::Building"
sed 's/$/^*/' "$WORK/drvs" | xargs nix build --no-link --print-build-logs
echo "::endgroup::"

nix-store -qR $(cat "$WORK/outs") | sort -u > "$WORK/closure"
if grep -E -- "$DENY" "$WORK/closure"; then
    echo "::error title=Unfree path in the push::the paths above would be pushed; they must not be."
    exit 1
fi
nix path-info -S $(cat "$WORK/outs")

if [ -z "${ATTIC_TOKEN:-}" ]; then
    echo "::warning title=No ATTIC_TOKEN::Affinity's Wine was built but not pushed."
    output pushed=false
    exit 0
fi

attic=$(nix build --no-link --print-out-paths --no-write-lock-file --inputs-from "path:$ws" nixpkgs#attic-client)
export PATH="$attic/bin:$PATH"
attic login --set-default ci "$ATTIC_ENDPOINT" "$ATTIC_TOKEN" > /dev/null
# Other runners push at the same time and large uploads can time out; what went up stays, so a
# retry only sends the rest.
for attempt in 1 2 3; do
    if grep -v -x -- "$wine" "$WORK/closure" | attic push --no-closure --stdin "ci:$ATTIC_CACHE" \
        && attic push --no-closure "ci:$ATTIC_CACHE" "$wine"; then
        output pushed=true
        exit 0
    fi
    echo "Push attempt $attempt failed."
    sleep $((attempt * 60))
done
echo "::error title=Push failed::Affinity's Wine was built but not pushed."
exit 1
