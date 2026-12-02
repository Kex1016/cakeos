# Dev shell for building and running the spike outside the VM.
# nix-shell harness/shell.nix --arg pkgs 'import <nixpkgs-at-the-flake-rev> {}'
{ pkgs ? import <nixpkgs> { } }:
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [ cargo rustc pkg-config cmake perl python3 ];
  buildInputs = with pkgs; [
    wayland libxkbcommon vulkan-loader fontconfig freetype libxcb libX11 libXcursor libXi libXrandr openssl zstd alsa-lib
  ];
  packages = with pkgs; [ cage wtype grim wlr-randr sysstat procps mesa vulkan-tools ];
  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [ wayland libxkbcommon vulkan-loader fontconfig freetype libxcb libX11 ]);
  VK_ICD_FILENAMES = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json";
}
