# The cakeos-attic-settings crate: the `cakeos-attic-settings` binary the appliance runs at
# boot to render /run/cakeos-attic from /var/lib/cakeos-attic.
#
#   settings = pkgs.callPackage ./appliance/nix/settings.nix { };
#
# Built with rustPlatform so it needs no flake input; Cargo.lock is the only pin. The
# source is the workspace (the crate depends on nothing else in it), cut down to what the
# build reads so unrelated edits do not rebuild it.
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "cakeos-attic-settings";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../crates/settings
    ];
  };

  cargoLock = {
    lockFile = ../Cargo.lock;
    outputHashes = import ../crates/haiiro-gpui/nix/git-hashes.nix;
  };

  # The workspace will grow; build and test just this crate.
  cargoBuildFlags = [
    "--package"
    "cakeos-attic-settings"
  ];
  cargoTestFlags = [
    "--package"
    "cakeos-attic-settings"
  ];

  meta = {
    description = "Settings, secrets and config renderers for the CakeOS Attic appliance";
    mainProgram = "cakeos-attic-settings";
    license = lib.licenses.mit;
  };
}
