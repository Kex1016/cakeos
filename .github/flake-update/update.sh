#!/usr/bin/env bash
# update.sh <out dir>: update every flake input; when at least one changed, write the new
# flake.lock and its commit message (a report of the packages and options that changed,
# report.py) into <out dir>. Run from the repository root by
# .github/workflows/flake-update.yml, which builds and pushes every preset with that lock
# before commit.sh commits it. Writes `changed=true|false` to $GITHUB_OUTPUT.
set -euo pipefail

ROOT=$(pwd)
HERE="$ROOT/.github/flake-update"
OUT=$(realpath -m "${1:?usage: update.sh <out dir>}")
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
output() { echo "$1" >> "${GITHUB_OUTPUT:-/dev/null}"; }
. "$HERE/workspace.sh"

cp flake.lock "$WORK/old.lock"
nix flake update
# Never lock a CachyOS kernel no cache has: that is a multi-hour build on every machine.
bash "$HERE/kernel-gate.sh" "$WORK/old.lock"
if cmp -s flake.lock "$WORK/old.lock"; then
    echo "No flake input changed; nothing to commit."
    output changed=false
    exit 0
fi
cp flake.lock "$WORK/new.lock"

# nixosConfigurations.cakeos needs gen/, which only exists on an installed machine: evaluate it
# once per desktop preset, the way build-vm.sh does, from a copy of the tree (gen/ is
# gitignored, so it has to be a path: flake rather than a git one).
mapfile -t PRESETS < <(list_presets)
for side in old new; do
    mkdir -p "$WORK/$side"
    for preset in "${PRESETS[@]}"; do
        ws="$WORK/ws-$side-$preset"
        make_workspace "$ws" "$preset" "$WORK/$side.lock"
        echo "::group::Evaluating $preset ($side inputs)"
        out="$WORK/$side/$preset"
        if nix eval --impure --json --no-write-lock-file \
            "path:$ws#nixosConfigurations.cakeos" \
            --apply "import $HERE/inspect.nix" > "$out.json" 2> "$out.log"; then
            echo "ok"
        else
            rm -f "$out.json"
            cat "$out.log"
            # The inspector reads more than a build does; whether the configuration itself
            # still evaluates is what decides if the update is safe.
            if nix eval --raw --no-write-lock-file \
                "path:$ws#nixosConfigurations.cakeos.config.system.build.toplevel.drvPath" \
                > /dev/null 2> "$out.build.log"; then
                { echo "report unavailable (the configuration itself evaluates):"; grep -v '^\s*$' "$out.log" | tail -n 3; } > "$out.error"
            else
                cat "$out.build.log"
                grep -v '^\s*$' "$out.build.log" | tail -n 20 > "$out.broken"
            fi
        fi
        echo "::endgroup::"
        rm -rf "$ws"
    done
done

# Never commit an update that breaks a configuration that evaluated before it.
broken=()
for preset in "${PRESETS[@]}"; do
    if [ ! -e "$WORK/old/$preset.broken" ] && [ -e "$WORK/new/$preset.broken" ]; then
        broken+=("$preset")
    fi
done
if [ ${#broken[@]} -gt 0 ]; then
    for preset in "${broken[@]}"; do
        echo "::error title=$preset no longer evaluates::$(tail -n 3 "$WORK/new/$preset.broken" | tr '\n' ' ')"
    done
    echo "The updated inputs break ${broken[*]}; flake.lock is not committed."
    exit 1
fi

python3 "$HERE/report.py" "$WORK/old.lock" "$WORK/new.lock" "$WORK/old" "$WORK/new" > "$WORK/message"
cat "$WORK/message"
{
    echo '```'
    cat "$WORK/message"
    echo '```'
} >> "${GITHUB_STEP_SUMMARY:-/dev/null}"

mkdir -p "$OUT"
cp flake.lock "$OUT/flake.lock"
cp "$WORK/message" "$OUT/message"
output changed=true
