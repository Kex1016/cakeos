{
  pkgs,
  lib,
  config,
  inputs,
  ...
}:

# The portal and its apps (hecate's Crossroads, Satchel, Scry, Scribe, Wisp, Ley, Lectern), as options.
# The portal and the apps are on, each with its own switch. What they do NOT do is take over:
# `cakeos.hecate.defaultApps` keeps its values and no MIME default moves, so folders, images,
# video, audio, text and PDF files open in the same apps as before until `defaults.enable` is set.
#
#   cakeos.hecate.portal.enable = false;           # Crossroads + the shell's portal panels
#   cakeos.hecate.portal.satchel.enable = false;   # file manager
#   cakeos.hecate.portal.scry.enable = false;      # viewer
#   cakeos.hecate.portal.scribe.enable = false;    # editor
#   cakeos.hecate.portal.wisp.enable = false;      # process monitor
#   cakeos.hecate.portal.lectern.enable = false;   # PDF viewer
#   cakeos.hecate.portal.defaults.enable = true;   # make Satchel, Scry and Lectern the default apps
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
      description = "Install Satchel, the file manager (with its admin helper).";
    };
    scry.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install Scry, the image, video and audio viewer.";
    };
    scribe.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install Scribe, the text editor (with its save-as-root helper).";
    };
    wisp.enable = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Install Wisp, the process monitor (with its helper).";
    };
    lectern.enable = lib.mkOption {
      type = lib.types.bool;
      # hecate-lectern came to hecate after this module; a lock from before it has nothing to install.
      default = hecate ? hecate-lectern;
      defaultText = lib.literalMD "`true` when the locked hecate has Lectern";
      description = "Install Lectern, the PDF viewer. Okular stays installed for everything else.";
    };
    defaults.enable = lib.mkEnableOption ''
      Satchel, Scry and Lectern as the default apps: `cakeos.hecate.defaultApps.fileManager`,
      `imageViewer`, `videoPlayer`, `audioPlayer` and, with `lectern.enable`, `documentViewer`
      (PDF files only; EPUB, comics and the rest stay with Okular), as plain defaults you can
      still override (and the text editor stays `nvim`). Needs `satchel.enable` and `scry.enable`. It only
      moves the defaults; the old apps stay installed until you drop them yourself'';
  };

  config = lib.mkIf (config.cakeos.desktop == "hecate") (
    lib.mkMerge [
      {
        assertions = [
          {
            assertion = !cfg.defaults.enable || (cfg.satchel.enable && cfg.scry.enable);
            message = "cakeos.hecate.portal.defaults.enable needs satchel.enable and scry.enable";
          }
        ];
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

      (lib.mkIf cfg.defaults.enable {
        cakeos.hecate.defaultApps = {
          fileManager = lib.mkDefault "hecate-satchel.desktop";
          imageViewer = lib.mkDefault "hecate-scry.desktop";
          videoPlayer = lib.mkDefault "hecate-scry.desktop";
          audioPlayer = lib.mkDefault "hecate-scry.desktop";
          # mime.nix gives Lectern the PDF files and the next in the list everything else.
          documentViewer = lib.mkIf cfg.lectern.enable (
            lib.mkDefault [
              "hecate-lectern.desktop"
              "org.kde.okular.desktop"
            ]
          );
        };
      })
    ]
  );
}
