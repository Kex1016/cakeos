# The dashboard (`bin/cakeos-attic-dash`), which the appliance's kiosk runs in cage on tty1.
# systems/attic/options.nix picks this file up by itself:
#
#   dash = pkgs.callPackage ./appliance/crates/dash/package.nix {
#     haiiro-fonts = inputs.hecate.packages.${system}.haiiro-fonts;
#   };
#
# Built like haiiro-gpui's gallery (its nix/package.nix): the workspace source plus
# theme/haiiro.nix for the palette, the git hashes of gpui's dependencies, and a wrapper that
# puts the libraries gpui dlopens on LD_LIBRARY_PATH. `haiiro-fonts` is hecate's font package;
# its path is compiled in, so the appliance needs no font configuration. Without it the
# dashboard falls back to the system's fonts.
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
  pname = "cakeos-attic-dash";
  version = "0.1.0";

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
    "cakeos-attic-dash"
  ];
  cargoTestFlags = [
    "--package"
    "cakeos-attic-dash"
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
    wrapProgram $out/bin/cakeos-attic-dash \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibs}
  '';

  meta = {
    description = "Dashboard of the CakeOS Attic appliance";
    mainProgram = "cakeos-attic-dash";
    license = lib.licenses.mit;
    platforms = [ "x86_64-linux" ];
  };
}
