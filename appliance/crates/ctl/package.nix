# The cakeos-attic-ctl crate: `bin/cakeos-attic-ctl`, the appliance's root daemon and its
# command line.
#
#   ctl = pkgs.callPackage ./appliance/crates/ctl/package.nix { };
#
# Built with rustPlatform like the settings crate (no flake input; Cargo.lock is the pin).
# At run time it calls, from its unit's PATH: systemctl, systemd-run, nix, nix-store,
# openssl, sqlite3, curl, litestream, atticd-atticadm and cakeos-attic-update.
{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage {
  pname = "cakeos-attic-ctl";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ../..;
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

  # Build and test only this crate (and what it depends on).
  cargoBuildFlags = [
    "--package"
    "cakeos-attic-ctl"
  ];
  cargoTestFlags = [
    "--package"
    "cakeos-attic-ctl"
  ];

  meta = {
    description = "Control daemon of the CakeOS Attic appliance";
    mainProgram = "cakeos-attic-ctl";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
  };
}
