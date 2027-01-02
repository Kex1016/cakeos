{ pkgs, inputs, ... }:
let
  theme = import ../../../theme {
    inherit pkgs;
    inherit (inputs) hecate;
  };
in
{
  # The CakeOS logo (assets/logo/, The Cake tarot card) where the system shows
  # its own mark. Desktop-specific places (GDM's login logo, fastfetch) sit with
  # their desktops/programs; the boot menu gets it through theme.grubTheme.

  # hicolor icons named `cakeos`, the card and lockup PNGs, the Plymouth theme
  environment.systemPackages = [ theme.logo ];

  # LOGO names the icon GNOME's About page, KDE's Info Center and fastfetch's
  # os module look up; NixOS sets nix-snowflake. NixOS only fills in the URLs
  # when distroId is "nixos".
  system.nixos.extraOSReleaseArgs = {
    LOGO = "cakeos";
    HOME_URL = "https://github.com/Kex1016/cakeos";
    BUG_REPORT_URL = "https://github.com/Kex1016/cakeos/issues";
  };

  boot.plymouth = {
    theme = "cakeos";
    themePackages = [ theme.logo ];
    logo = "${theme.logo}/share/icons/hicolor/48x48/apps/cakeos.png";
    # the password prompt's text, in Cantrip like the boot menu
    font = theme.fonts.cantrip;
  };
}
