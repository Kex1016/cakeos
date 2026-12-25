{
  pkgs,
  lib,
  config,
  inputs,
  ...
}:

# The portal and its apps (hecate's Crossroads, Satchel, Scry, Scribe, Wisp, Ley, Lectern), as options.
# The portal and the apps are on, each with its own switch, and the apps are the defaults for what
# they open (`cakeos.hecate.defaultApps`). The apps they replace are gone; switching one of ours
# off brings back what it replaced (apps.nix).
#
#   cakeos.hecate.portal.enable = false;           # Crossroads + the shell's portal panels
#   cakeos.hecate.portal.satchel.enable = false;   # file manager
#   cakeos.hecate.portal.scry.enable = false;      # viewer
#   cakeos.hecate.portal.scribe.enable = false;    # editor
#   cakeos.hecate.portal.wisp.enable = false;      # process monitor
#   cakeos.hecate.portal.lectern.enable = false;   # PDF viewer
#
# Set them in gen/<config>.nix. Plan: docs/plans/hecate-portal.md.

let
  cfg = config.cakeos.hecate.portal;
  hecate = inputs.hecate.packages.${pkgs.stdenv.hostPlatform.system};
in
{
  options.cakeos.hecate.portal = {
    enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
      Crossroads, hecate's xdg-desktop-portal backend (file chooser through Satchel, screen
      cast and screenshots through Lens, settings, shortcuts, remote input), the shell's
      panels for it (portal dialogs, Bluetooth pairing, removable drives, on-screen keyboard,
      Wisp's overlay), the VPN plugins and Tailscale's operator for Ley. Off, portals stay GTK
      and wlr as before
      '';
    };
    satchel.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install Satchel, the file manager (with its admin helper). Off, Dolphin and Ark are back.";
    };
    scry.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install Scry, the image, video and audio viewer. Off, Gwenview is back and mpv plays.";
    };
    scribe.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install Scribe, the text editor (with its save-as-root helper). Off, Neovim opens text.";
    };
    wisp.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install Wisp, the process monitor (with its helper). Off, btop and Plasma's monitor are back.";
    };
    lectern.enable = lib.mkOption {
      type = lib.types.bool;
      # hecate-lectern came to hecate after this module; a lock from before it has nothing to install.
      default = hecate ? hecate-lectern;
      defaultText = lib.literalMD "`true` when the locked hecate has Lectern";
      description = "Install Lectern, the PDF viewer. Okular has the other documents, and PDF too when this is off.";
    };
    # What moved the defaults to these apps before they were the defaults. Kept so that a
    # gen/<config>.nix that sets it still evaluates.
    defaults.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      visible = false;
    };
  };

  config = lib.mkIf (config.cakeos.desktop == "hecate") (
    lib.mkMerge [
      {
        warnings = lib.optional (!cfg.defaults.enable) (
          "cakeos.hecate.portal.defaults.enable does nothing any more: hecate's apps are the defaults. "
          + "Set cakeos.hecate.defaultApps, or switch an app off to get back the one it replaced."
        );
        programs.hecate = {
          crossroads.enable = cfg.enable;
          satchel.enable = cfg.satchel.enable;
          scribe.enable = cfg.scribe.enable;
          wisp.enable = cfg.wisp.enable;
        };
        environment.systemPackages =
          lib.optional cfg.scry.enable hecate.hecate-scry
          ++ lib.optional cfg.lectern.enable hecate.hecate-lectern;
      }

      (lib.mkIf cfg.enable {
        # Ley: the OpenVPN plugin for NetworkManager, and Tailscale's operator so the page
        # can switch exit nodes without root.
        networking.networkmanager.plugins = [ pkgs.networkmanager-openvpn ];
        services.tailscale.extraSetFlags = lib.mkIf config.services.tailscale.enable [
          "--operator=${config.cakeos.primaryUser}"
        ];
      })
    ]
  );
}
