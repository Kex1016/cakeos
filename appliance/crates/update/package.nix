# The cakeos-attic-update crate: the updater CLI the appliance runs from a timer and over
# SSH, and the library ctl calls to apply or roll back.
#
#   update = pkgs.callPackage ./appliance/crates/update/package.nix { };
#
# Built like appliance/nix/settings.nix (rustPlatform, Cargo.lock is the only pin). The
# updater depends on the settings crate, so both are in the source. Tests run in the build.
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "cakeos-attic-update";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ../../.;
    fileset = lib.fileset.unions [
      ../../Cargo.toml
      ../../Cargo.lock
      ../settings
      ./.
    ];
  };

  cargoLock = {
    lockFile = ../../Cargo.lock;
    outputHashes = import ../haiiro-gpui/nix/git-hashes.nix;
  };

  cargoBuildFlags = [
    "--package"
    "cakeos-attic-update"
  ];
  cargoTestFlags = [
    "--package"
    "cakeos-attic-update"
  ];

  meta = {
    description = "Update alerts and manual updates for the CakeOS Attic appliance";
    mainProgram = "cakeos-attic-update";
    license = lib.licenses.mit;
  };
}
