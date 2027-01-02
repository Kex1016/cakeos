{ pkgs, theme }:

# The GRUB menu in haiiro, on the ISO and on installed systems: live-blobs
# night sky, the CakeOS lockup (card and Jacquard 24 wordmark) as the title,
# and the entries in a haiiro Window (5px double pine frame), each selected
# row a band with a rose » in front.
# theme/grub-art.py draws the pictures and writes theme.txt; the fonts are
# Cantrip 8x16 converted at 16px and 32px, with GNU Unifont loaded behind them
# (GRUB falls back across loaded fonts glyph by glyph).
pkgs.runCommand "cakeos-grub-theme"
  {
    nativeBuildInputs = [
      pkgs.grub2
      theme.python
    ];
  }
  ''
    mkdir -p $out
    python ${theme.art}/grub-art.py $out ${theme.haiiroJson} \
      ${theme.fonts.cantrip} ${theme.fonts.jacquard} ${theme.fonts.unifont} ${theme.lockupSvg}

    # Unhinted: the autohinter moves pixels of a few of Cantrip's letters.
    grub-mkfont --no-hinting -n Cantrip -s 16 -o $out/cantrip.pf2 ${theme.fonts.cantrip}
    grub-mkfont --no-hinting -n Cantrip2x -s 32 -o $out/cantrip2x.pf2 ${theme.fonts.cantrip}
    cp ${theme.fonts.unifontGrub} $out/unifont.pf2
  ''
