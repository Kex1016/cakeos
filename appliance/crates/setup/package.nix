# cakeos-attic-setup: the Attic installer ISO's first-time setup app (and its headless
# --answers mode). Built like the haiiro-gpui gallery (crates/haiiro-gpui/nix/package.nix):
# the workspace source, theme/haiiro.nix for the palette, the git hashes of gpui's
# dependencies, and a wrapper with the libraries gpui dlopens.
#
#   setup = pkgs.callPackage ./appliance/crates/setup/package.nix {
#     haiiro-fonts = inputs.hecate.packages.${system}.haiiro-fonts;
#   };
#
# At run time, on the ISO's PATH (not wrapped in, so the ISO decides the versions and the
# store paths match the appliance closure it carries): cakeos-attic-partition, nixos-install,
# lsblk, ip, resolvectl, umount, systemctl, openssl, curl, litestream, atticd, atticadm.
{
  lib,
  rustPlatform,
  pkg-config,
  makeWrapper,
  wayland,
  libxkbcommon,
  vulkan-loader,
  fontconfig,
  freetype,
  haiiro-fonts ? null,
}:
let
  # gpui dlopens these.
  runtimeLibs = [
    wayland
    libxkbcommon
    vulkan-loader
    fontconfig
    freetype
  ];
in
rustPlatform.buildRustPackage {
  pname = "cakeos-attic-setup";
  version = "0.1.0";

  # The workspace plus the palette the kit's build.rs generates its colours from.
  src = lib.fileset.toSource {
    root = ../../..;
    fileset = lib.fileset.unions [
      ../../Cargo.toml
      ../../Cargo.lock
      ../../crates
      ../../../theme/haiiro.nix
    ];
  };
  sourceRoot = "source/appliance";

  cargoLock = {
    lockFile = ../../Cargo.lock;
    outputHashes = import ../haiiro-gpui/nix/git-hashes.nix;
  };

  cargoBuildFlags = [
    "--package"
    "cakeos-attic-setup"
  ];
  cargoTestFlags = [
    "--package"
    "cakeos-attic-setup"
  ];

  nativeBuildInputs = [
    pkg-config
    makeWrapper
  ];
  buildInputs = runtimeLibs;

  env = lib.optionalAttrs (haiiro-fonts != null) {
    HAIIRO_FONTS_DIR = "${haiiro-fonts}/share/fonts";
  };

  postFixup = ''
    wrapProgram $out/bin/cakeos-attic-setup \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibs}
  '';

  meta = {
    description = "First-time setup of the CakeOS Attic appliance";
    mainProgram = "cakeos-attic-setup";
    license = lib.licenses.mit;
    platforms = [ "x86_64-linux" ];
  };
}
