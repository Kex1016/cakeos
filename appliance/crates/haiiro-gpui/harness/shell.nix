# Dev shell for building the kit and running its gallery headless (cage on pixman, lavapipe).
#   nix-shell appliance/crates/haiiro-gpui/harness/shell.nix --arg pkgs 'import <the flake's nixpkgs> {}'
{ pkgs ? import <nixpkgs> { } }:
let
  libs = with pkgs; [ wayland libxkbcommon vulkan-loader fontconfig freetype ];
in
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [ cargo rustc clippy rustfmt pkg-config cmake perl python3 ];
  buildInputs = libs ++ (with pkgs; [ libxcb libX11 openssl zstd alsa-lib ]);
  packages = with pkgs; [ cage wtype grim wlr-randr mesa imagemagick ];
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libs;
  # lavapipe only, as on the appliance
  VK_ICD_FILENAMES = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json";
}
