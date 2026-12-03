# Toolchain and libraries for the appliance workspace (appliance/), the way CI runs it:
#
#   nix-shell -I nixpkgs=<the flake's nixpkgs> .github/appliance/shell.nix
#
# CI passes the nixpkgs the flake locks (see .github/workflows/appliance.yml), so the compiler
# is the one the packages are built with. gpui dlopens the libraries at run time and links
# some of them at build time, hence both lists.
{
  pkgs ? import <nixpkgs> { },
}:
let
  runtimeLibs = with pkgs; [
    wayland
    libxkbcommon
    vulkan-loader
    fontconfig
    freetype
  ];
in
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    cargo
    rustc
    clippy
    rustfmt
    pkg-config
    cmake
    perl
    python3
  ];
  buildInputs =
    runtimeLibs
    ++ (with pkgs; [
      libxcb
      libX11
      openssl
      zstd
      alsa-lib
    ]);
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
}
