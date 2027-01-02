#!/usr/bin/env bash
# run.sh [lock]: the tests no desktop preset runs, with <lock> (flake.lock) deciding the
# versions. Remote mode, streaming, the wake server, cakeos-wm and the installers are only
# built on the machines that turn them on, so an update could break them unseen.
set -euo pipefail
cd "$(dirname "$0")/../.."
lock=${1:-flake.lock}
rev=$(jq -r '.nodes[.nodes.root.inputs.nixpkgs].locked.rev' "$lock")
nixpkgs="github:NixOS/nixpkgs/$rev"
nixpkgs=${NIXPKGS_REF:-$nixpkgs}
nix() { command nix --extra-experimental-features "nix-command flakes" "$@"; }

echo "::group::Script tests"
nix shell "$nixpkgs"#{nushell,git,rsync,python3} -c bash -euc '
    python3 tests/test_update_cakeos.py
    python3 tests/test_cakeos_wm.py
    python3 tests/test_installer.py
    python3 -I -m unittest discover -s modules/cakeos/remote -p test_root.py
    nu modules/cakeos/remote/test_remote.nu
'
echo "::endgroup::"

# shellcheck source=../flake-update/workspace.sh
. .github/flake-update/workspace.sh
ws=$(mktemp -d)
trap 'rm -rf "$ws"' EXIT
make_workspace "$ws" hecate "$lock"
# Every opt-in part of the Mainframe PC on top of the hecate preset.
mv "$ws/gen/cakeos.nix" "$ws/gen/preset.nix"
cat > "$ws/gen/cakeos.nix" <<'NIX'
{ ... }:
{
    imports = [ ./preset.nix ];
    cakeos.mainframe.enable = true;
    cakeos.inputMethod.fcitx5.enable = true;
}
NIX

echo "::group::Wake server and cakeos-wm"
nix build -L --no-link --no-write-lock-file "path:$ws#wake-mainframe.tests.script" "path:$ws#cakeos-wm"
echo "::endgroup::"

echo "::group::Tab completion"
# The carapace the system installs, against folders with traps in them.
user=$(nix eval --raw --no-write-lock-file "path:$ws#nixosConfigurations.cakeos.config.cakeos.primaryUser")
ours=$(nix build --print-out-paths --no-link --no-write-lock-file \
    "path:$ws#nixosConfigurations.cakeos.config.home-manager.users.$user.programs.carapace.finalPackage")
plain=$(nix build --print-out-paths --no-link "$nixpkgs#carapace")
nix shell "$nixpkgs"#{git,gnumake,python3} -c env CARAPACE="$ours/bin/carapace" \
    PLAIN_CARAPACE="$plain/bin/carapace" python3 tests/test_completion.py
# The other programs Tab runs are shut in with namespaces. GitHub's Ubuntu refuses those to
# programs it has no profile for; CakeOS doesn't.
if [[ -n ${GITHUB_ACTIONS-} ]]; then
    sudo sysctl -q -w kernel.apparmor_restrict_unprivileged_userns=0 || true
fi
cargo=$(nix build --print-out-paths --no-link "$nixpkgs#cargo^out")
rustc=$(nix build --print-out-paths --no-link "$nixpkgs#rustc^out")
nix shell "$nixpkgs"#{git,gcc,nodejs,python3,rustup} -c env CARAPACE="$ours/bin/carapace" \
    PLAIN_CARAPACE="$plain/bin/carapace" REAL_CARGO="$cargo/bin/cargo" REAL_RUSTC="$rustc/bin/rustc" \
    python3 tests/test_tab_programs.py
echo "::endgroup::"

echo "::group::Wake server module"
module() {
    nix eval --impure --raw --expr "
        let flake = builtins.getFlake \"path:$ws\"; in
        (import $ws/modules/server/tests/module.nix { nixpkgs = flake.inputs.nixpkgs.outPath; case = \"$1\"; })
            .system.build.toplevel.drvPath"
}
for case in remote minimal disabled; do
    module "$case" > /dev/null
done
for case in no-ssh-user bad-mac no-tailscale; do
    if module "$case" > /dev/null 2>&1; then
        echo "::error::wake-mainframe's module took the broken case $case"
        exit 1
    fi
done
echo "::endgroup::"

echo "::group::Personal settings"
# On unless switched off (installs from before the switch keep them), gone when it is off.
# The KDE Connect ports stay either way.
personal() {
    nix eval --json --no-write-lock-file "path:$ws#nixosConfigurations.cakeos" --apply "h:
        let c = (h.extendModules { modules = [ {
            cakeos.personal.enable = $1;
            # The tablet choice blocks the wacom module by itself.
            cakeos.hardware = h.pkgs.lib.mkForce [ ];
        } ]; }).config; in
        [
            (builtins.any (f: baseNameOf (toString f) == \"home_root.crt\") c.security.pki.certificateFiles)
            (builtins.elem 22 c.networking.firewall.allowedTCPPorts)
            (builtins.elem \"wacom\" c.boot.blacklistedKernelModules)
            (builtins.any (r: r.from == 1714) c.networking.firewall.allowedTCPPortRanges)
        ]"
}
[ "$(personal true)" = "[true,true,true,true]" ]
[ "$(personal false)" = "[false,false,false,true]" ]
[ "$(nix eval --json --no-write-lock-file "path:$ws#nixosConfigurations.cakeos.config.cakeos.personal.enable")" = true ]
echo "::endgroup::"

echo "::group::Mainframe, remote mode and streaming"
# The whole system evaluates, and the parts with build-time checks (nu-check, flake8) build.
nix eval --raw --no-write-lock-file "path:$ws#nixosConfigurations.cakeos.config.system.build.toplevel.drvPath"
echo
nix build -L --no-link --impure --expr "
    let
        flake = builtins.getFlake \"path:$ws\";
        host = flake.nixosConfigurations.cakeos;
        lib = host.pkgs.lib;
        tools = lib.filter (p: lib.elem (lib.getName p) [ \"cakeos-remote\" \"cakeos-remote-root\" ])
            host.config.environment.systemPackages;
    in
    assert lib.assertMsg (lib.length tools == 2) \"remote mode's tools are not in the system\";
    tools"
echo "::endgroup::"

echo "::group::Prompt"
# The prompt as this machine has it, against folders that would start programs through git. The
# plain starship shows that each planted folder does start one.
user=$(nix eval --raw --no-write-lock-file "path:$ws#nixosConfigurations.cakeos.config.cakeos.primaryUser")
home="path:$ws#nixosConfigurations.cakeos.config.home-manager.users.$user"
starship=$(nix build --no-link --print-out-paths --no-write-lock-file "$home.programs.starship.package")
toml=$(nix build --no-link --print-out-paths --impure --expr "
    let
        flake = builtins.getFlake \"path:$ws\";
        files = flake.nixosConfigurations.cakeos.config.home-manager.users.\"$user\".home.file;
        name = builtins.head (builtins.filter (n: builtins.match \".*starship.toml\" n != null) (builtins.attrNames files));
    in files.\${name}.source")
plain=$(nix build --no-link --print-out-paths "$nixpkgs#starship")
nix shell "$nixpkgs"#{git,python3} -c env \
    STARSHIP="$starship/bin/starship" STARSHIP_TOML="$toml" PLAIN_STARSHIP="$plain/bin/starship" \
    python3 tests/test_prompt.py
echo "::endgroup::"
