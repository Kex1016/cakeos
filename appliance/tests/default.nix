# The appliance's end-to-end test (e2e.py) and what it runs against, from the cakeos flake:
#
#   nix build --impure --expr '(import ./appliance/tests { flake = builtins.getFlake (toString ./.); }).e2e'
#   result/bin/cakeos-attic-e2e --out attic-e2e-out
#
# build-vm.sh does this for you: `./build-vm.sh attic` (the ISO in a window, with a local S3)
# and `./build-vm.sh attic-e2e` (the whole test, headless).
{
    flake,
    system ? "x86_64-linux",
}:
let
    pkgs = flake.inputs.nixpkgs.legacyPackages.${system};
    inherit (pkgs) lib;
    appliance = flake.nixosConfigurations.cakeos-attic;
in
rec {
    # What the ISO installs, and the same system with one file more as the fake update.
    appliance-system = appliance.config.system.build.toplevel;
    update-system = (appliance.extendModules { modules = [ ./update-variant.nix ]; }).config.system.build.toplevel;
    iso = flake.nixosConfigurations.cakeos-attic-installer.config.system.build.isoImage;

    e2e = pkgs.writeShellApplication {
        name = "cakeos-attic-e2e";
        runtimeInputs = [
            pkgs.qemu_kvm
            pkgs.socat
            pkgs.garage_2
            pkgs.attic-client
            pkgs.openssh
            pkgs.python3
        ];
        text = ''
            iso=$(find ${iso}/iso -name '*.iso' | head -n1)
            exec python3 ${./e2e.py} \
                --iso "$iso" \
                --system ${appliance-system} \
                --update ${update-system} \
                --ovmf ${pkgs.OVMF.fd}/FV \
                "$@"
        '';
    };
}
