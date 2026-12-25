{
  pkgs,
  lib,
  config,
  inputs,
  ...
}:

# Seance, hecate's terminal, installed beside kitty. It takes nothing over: Mod+Return, "open a
# terminal here", the terminal apps in apps.nix and xdg-terminal-exec all stay with kitty.
#
#   cakeos.hecate.seance.enable = false;   # leave it out
#
# Its settings are the shell's Settings › terminal, or in Nix
# `home-manager.users.<user>.programs.hecate.seance.settings`.

let
  # hecate-seance came to hecate after this module; a lock from before it has nothing to install,
  # and its Home Manager module doesn't know the option.
  has = inputs.hecate.packages.${pkgs.stdenv.hostPlatform.system} ? hecate-seance;
in
{
  options.cakeos.hecate.seance.enable = lib.mkOption {
    type = lib.types.bool;
    default = has;
    defaultText = lib.literalMD "`true` when the locked hecate has Seance";
    description = "Install Seance, the terminal. kitty stays installed and the default.";
  };

  config = lib.mkIf (config.cakeos.desktop == "hecate") {
    assertions = [
      {
        assertion = !config.cakeos.hecate.seance.enable || has;
        message = "cakeos.hecate.seance.enable needs a hecate with Seance: update the hecate input";
      }
    ];

    home-manager.sharedModules = lib.optional has {
      programs.hecate.seance.enable = config.cakeos.hecate.seance.enable;
    };

    # Programs that want "a terminal" (GLib's Terminal=true entries, Satchel, the shell) ask
    # xdg-terminal-exec. Without a list it would take whichever entry it finds first.
    xdg.terminal-exec = {
      enable = lib.mkDefault true;
      settings.default = lib.mkDefault [ "kitty.desktop" ];
    };
  };
}
