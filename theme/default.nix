# The haiiro look for everything that themes itself outside the hecate shell
# (the installer console, the boot loaders).
#   theme = import ./theme { inherit pkgs; hecate = inputs.hecate; };
#
# `haiiro` is the haiiro design system's Rosé Pine palette, with `blobs` for the
# background and `fonts` for the bitmap faces. The text face, Cantrip, is hecate's,
# so what draws text takes the flake input as `hecate`; the logo and the palette
# need no more than `pkgs`.
{
  pkgs,
  hecate ? throw "theme: pass `hecate = inputs.hecate` to draw text in Cantrip",
}:
let
  haiiro = import ./haiiro.nix;

  python = pkgs.python3.withPackages (ps: [
    ps.fonttools
    ps.numpy
    ps.pillow
  ]);
in
rec {
  inherit haiiro python;

  # haiiro, for the boot menus: the palette as JSON for the drawing scripts.
  haiiroJson = pkgs.writeText "haiiro-palette.json" (builtins.toJSON haiiro);

  # The drawing scripts, in one directory (they import each other).
  art = pkgs.runCommand "haiiro-boot-art" { } ''
    mkdir $out
    cp ${./blobs.py} $out/blobs.py
    cp ${./pixel.py} $out/pixel.py
    cp ${./grub-art.py} $out/grub-art.py
    cp ${./syslinux-art.py} $out/syslinux-art.py
    cp ${./console-font.py} $out/console-font.py
    cp ${./logo.py} $out/logo.py
  '';

  # The CakeOS logo (assets/logo/, The Cake tarot card). The SVGs are the source;
  # logo.py reads them back as pixels.
  logoAssets = ../assets/logo;
  lockupSvg = "${logoAssets}/cakeos-lockup-dark.svg";

  # Everything built from the logo, as one package (see logo.py):
  #   share/icons/hicolor/<n>x<n>/apps/cakeos.png   os-release's LOGO=cakeos
  #   share/pixmaps/cakeos.png
  #   share/cakeos/logo/{card,lockup,lockup@2x}.png  1x pixels, scale by whole multiples
  #   share/cakeos/logo/fastfetch.txt                truecolor half blocks
  #   share/plymouth/themes/cakeos/                  the boot splash
  logo = pkgs.runCommand "cakeos-logo" { } ''
    ${python}/bin/python ${art}/logo.py $out ${logoAssets} ${haiiroJson}
    mkdir -p $out/share/icons/hicolor/scalable/apps
    cp ${logoAssets}/cakeos-icon-dark.svg $out/share/icons/hicolor/scalable/apps/cakeos.svg
    cp ${logoAssets}/*.svg $out/share/cakeos/logo/
    substituteInPlace $out/share/plymouth/themes/cakeos/cakeos.plymouth \
      --replace-fail @out@ $out/share/plymouth/themes/cakeos
  '';

  # The faces (see the design system's README): Cantrip 8x16, haiiro's own, from
  # hecate's font package; Jacquard 24 for titles, and GNU Unifont behind both for
  # any glyph they lack.
  fonts = {
    cantrip = "${
      hecate.packages.${pkgs.stdenv.hostPlatform.system}.haiiro-fonts
    }/share/fonts/truetype/haiiro/Cantrip-Regular.ttf";
    jacquard = "${
      pkgs.google-fonts.override { fonts = [ "Jacquard24" ]; }
    }/share/fonts/truetype/Jacquard24-Regular.ttf";
    unifont = "${pkgs.unifont}/share/fonts/opentype/unifont/unifont.otf";
    # GRUB's own conversion of Unifont, so the theme can ship it as a fallback.
    unifontGrub = "${pkgs.grub2}/share/grub/unicode.pf2";
  };

  # The GRUB theme (see grub-theme.nix), shared by the ISO and installed systems.
  grubTheme = import ./grub-theme.nix {
    inherit pkgs;
    theme = {
      inherit
        python
        art
        haiiroJson
        fonts
        lockupSvg
        ;
    };
  };

  # The Linux console font: Cantrip, with what it lacks of code page 437 from
  # Unifont, as a PSF2 with a Unicode table
  # (`console.font = "${theme.consoleFont}/share/consolefonts/haiiro.psf"`), and
  # its first 256 glyphs as a PSF1 for syslinux, which reads no other kind.
  consoleFont = pkgs.runCommand "haiiro-console-font" { } ''
    mkdir -p $out/share/consolefonts
    ${python}/bin/python ${art}/console-font.py $out/share/consolefonts/haiiro.psf \
      $out/share/consolefonts/haiiro-cp437.psf ${fonts.cantrip} ${fonts.unifont}
  '';

  # One still frame of the live blobs background (see blobs.py), `width` x
  # `height`, scaled in whole pixels only: cells are 6px.
  blobs =
    {
      width,
      height,
      seed ? 7,
    }:
    pkgs.runCommand "haiiro-blobs-${toString width}x${toString height}.png" { } ''
      ${python}/bin/python ${art}/blobs.py $out ${toString width} ${toString height} ${toString seed}
    '';
}
