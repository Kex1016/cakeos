# shellcheck shell=bash
# Sourced by update.sh and .github/cache/build.sh.
#
# make_workspace <dir> <preset> <lock> [kernel]: a copy of HEAD at <dir> with <lock> as its
# flake.lock and gen-presets/<preset>.nix as gen/cakeos.nix, so nixosConfigurations.cakeos
# evaluates the way build-vm.sh's does. gen/ is gitignored, so use it as a path: flake.
# With a kernel, gen/cakeos.nix wraps the preset and forces cakeos.kernel to it.
make_workspace() {
    local ws=$1 preset=$2 lock=$3 kernel=${4:-}
    rm -rf "$ws"
    mkdir -p "$ws/gen"
    git archive HEAD | tar -x -C "$ws"
    cp "$lock" "$ws/flake.lock"
    cp gen-presets/cakeos-hardware.nix "$ws/gen/cakeos-hardware.nix"
    if [ -z "$kernel" ]; then
        cp "gen-presets/$preset.nix" "$ws/gen/cakeos.nix"
    else
        cp "gen-presets/$preset.nix" "$ws/gen/preset.nix"
        cat > "$ws/gen/cakeos.nix" <<NIX
{ lib, ... }:
{
    imports = [ ./preset.nix ];
    cakeos.kernel = lib.mkForce "$kernel";
}
NIX
    fi
}

# Every desktop preset, one name per line.
list_presets() {
    find gen-presets -name '*.nix' ! -name '*-hardware.nix' -printf '%f\n' | sed 's/\.nix$//' | sort
}
