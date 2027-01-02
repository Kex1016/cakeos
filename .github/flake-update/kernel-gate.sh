#!/usr/bin/env bash
# kernel-gate.sh <old lock>: run after `nix flake update`, from the repository root. When the
# new lock moves a CachyOS kernel (`cachyos` or `cachyos-v3`) to a build that no cache CI
# trusts has yet, put the old nix-cachyos-kernel revision back and update everything else.
#
# xddxdd's `release` branch only promises the kernel is in lantian's cache; mirrors lag behind
# it, and a kernel nobody has is a multi-hour compile on every CakeOS machine (and longer than
# a GitHub runner should spend). Keeping the previous kernel for one run costs nothing: the
# next scheduled or dispatched run picks the new one up once a cache has it.
set -euo pipefail

old_lock=$1
. .github/flake-update/workspace.sh

# Where CI looks for the kernel, in order (the workflow's extra-substituters).
CACHES=(
    https://cache.lantian.pub/lantian
    https://cache.xinux.uz
    "$(jq -r .url modules/cakeos/cakeos-cache.json)"
)
INPUT=nix-cachyos-kernel
# The cakeos.kernel values that come from that input.
KERNELS=(cachyos cachyos-v3)

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
preset=$(list_presets | head -n 1)

# kernel_paths <lock>: the kernel and its modules for every choice, one path per line.
kernel_paths() {
    local kernel
    for kernel in "${KERNELS[@]}"; do
        make_workspace "$WORK/ws" "$preset" "$1" "$kernel"
        nix eval --raw --no-write-lock-file \
            "path:$WORK/ws#nixosConfigurations.cakeos.config.boot.kernelPackages.kernel" \
            --apply 'k: "${k}\n${k.modules}\n"' || return 1
    done
}

cached() {
    local hash cache
    hash=$(basename "$1" | cut -d- -f1)
    for cache in "${CACHES[@]}"; do
        if curl -fs -o /dev/null -m 30 --retry 2 "$cache/$hash.narinfo"; then
            echo "$cache"
            return 0
        fi
    done
    return 1
}

cp flake.lock "$WORK/new.lock"
if ! new=$(kernel_paths "$WORK/new.lock"); then
    # A configuration that doesn't evaluate is update.sh's to report, not this gate's.
    echo "Kernel gate: the new lock doesn't evaluate the CachyOS kernels; leaving it to the preset check."
    exit 0
fi
old=$(kernel_paths "$old_lock" || true)
if [ "$new" = "$old" ]; then
    echo "Kernel gate: the CachyOS kernels are unchanged:"
    echo "$new"
    exit 0
fi
missing=()
for path in $new; do
    if where=$(cached "$path"); then
        echo "Kernel gate: $path is in $where."
    else
        missing+=("$path")
    fi
done
if [ ${#missing[@]} -eq 0 ]; then exit 0; fi

echo "::warning title=CachyOS kernel held back::${missing[*]} in none of ${CACHES[*]}; keeping the previous $INPUT revision this run."
cp "$old_lock" flake.lock
mapfile -t others < <(jq -r --arg skip "$INPUT" \
    '.nodes.root.inputs | keys[] | select(. != $skip)' "$old_lock")
nix flake update "${others[@]}"
