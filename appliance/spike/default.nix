# nix-build appliance/spike -A zed | ce | vm --arg nixpkgs <path to the flake's nixpkgs>
# Standalone on purpose: the spike is evidence for A0, not part of the cakeos flake.
{ nixpkgs ? <nixpkgs> }:
let
  pkgs = import nixpkgs { system = "x86_64-linux"; };
  zed = pkgs.callPackage ./package.nix { flavour = "zed"; };
  ce = pkgs.callPackage ./package.nix { flavour = "ce"; };
  vmSystem = import "${nixpkgs}/nixos/lib/eval-config.nix" {
    system = "x86_64-linux";
    modules = [
      ./vm/configuration.nix
      { _module.args.spikes = { inherit zed ce; }; }
    ];
  };
in
{
  inherit zed ce;
  vm = vmSystem.config.system.build.vm;
}
