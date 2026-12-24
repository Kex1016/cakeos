# cakeos-installer, the program gui.nix runs: gui/ (an iced app) built with hecate's haiiro-iced
# kit and haiiro fonts. Also the flake package `cakeos-installer`, which flake-update.yml builds
# with every new lock, so a kit change that breaks it shows there and not at the next ISO release.
{ pkgs, hecate }:
let
  inherit (pkgs) lib;
  # IBM VGA 8x16, Jacquard 24 and the Unifont fallback, with their fontconfig order.
  haiiroFonts =
    hecate.packages.${pkgs.stdenv.hostPlatform.system}.haiiro-fonts
      or (pkgs.callPackage "${hecate}/nix/fonts.nix" { });

  # gui/Cargo.toml finds the kit at kit/haiiro-iced, inside its own workspace (the kit takes
  # its version and edition from there). A local kit/ or target/ is left out.
  src = pkgs.runCommand "cakeos-installer-src" { } ''
    cp -r ${
      builtins.path {
        name = "cakeos-installer-gui";
        path = ./gui;
        filter =
          path: _:
          !builtins.elem (baseNameOf path) [
            "kit"
            "target"
          ];
      }
    } $out
    chmod -R u+w $out
    mkdir -p $out/kit
    # The kit alone, so a hecate commit that leaves it alone rebuilds nothing.
    cp -r ${
      builtins.path {
        name = "haiiro-iced";
        path = "${hecate}/crates/haiiro-iced";
      }
    } $out/kit/haiiro-iced
  '';

  # Loaded with dlopen at run time: wgpu's Vulkan and EGL backends, the Wayland client and
  # xkbcommon. Kept in the RPATH, as hecate-shell does.
  dlopenLibs = with pkgs; [
    wayland
    libxkbcommon
    libGL
    vulkan-loader
  ];

in
pkgs.rustPlatform.buildRustPackage {
  pname = "cakeos-installer";
  version = "1.0.0";
  inherit src;
  cargoLock.lockFile = ./gui/Cargo.lock;
  buildInputs = dlopenLibs;
  # Where the kit finds its faces when nothing in the environment says.
  HAIIRO_FONTS_DIR = "${haiiroFonts}";
  # The fixup phase shrinks RPATHs to what's linked; the dlopen libraries must stay.
  dontPatchELF = true;
  postInstall = ''
    patchelf --add-rpath ${lib.makeLibraryPath dlopenLibs} $out/bin/cakeos-installer
  '';
  # The fonts it is set in, for the ISO to install too.
  passthru = { inherit haiiroFonts; };
  meta = {
    description = "The graphical CakeOS installer, in haiiro";
    license = lib.licenses.gpl3Plus;
    mainProgram = "cakeos-installer";
    platforms = lib.platforms.linux;
  };
}
