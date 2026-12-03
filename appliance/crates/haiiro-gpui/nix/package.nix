# The haiiro-gpui gallery (`haiiro-gallery`), and the recipe for any gpui app in this
# workspace: the same source cut, lock file, git hashes, libraries and wrapper apply to the
# setup app and the dashboard.
#
#   gallery = pkgs.callPackage ./appliance/crates/haiiro-gpui/nix/package.nix {
#     haiiro-fonts = inputs.hecate.packages.${system}.haiiro-fonts;
#   };
#
# `haiiro-fonts` is hecate's font package. Its path is compiled in (HAIIRO_FONTS_DIR), so the
# binary finds its faces without any font configuration on the appliance. Without it the
# binary uses the system's fonts, or $HAIIRO_FONTS_DIR at run time.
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
  pname = "haiiro-gallery";
  version = "0.1.0";

  # The workspace plus the palette build.rs generates the colours from.
  src = lib.fileset.toSource {
    root = ../../../..;
    fileset = lib.fileset.unions [
      ../../../Cargo.toml
      ../../../Cargo.lock
      ../../../crates
      ../../../../theme/haiiro.nix
    ];
  };
  sourceRoot = "source/appliance";

  cargoLock = {
    lockFile = ../../../Cargo.lock;
    outputHashes = import ./git-hashes.nix;
  };

  cargoBuildFlags = [
    "--package"
    "haiiro-gpui"
  ];
  cargoTestFlags = [
    "--package"
    "haiiro-gpui"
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
    wrapProgram $out/bin/haiiro-gallery \
      --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibs}
  '';

  meta = {
    description = "Component gallery of haiiro-gpui, the haiiro design system for gpui";
    mainProgram = "haiiro-gallery";
    license = lib.licenses.mit;
    platforms = [ "x86_64-linux" ];
  };
}
