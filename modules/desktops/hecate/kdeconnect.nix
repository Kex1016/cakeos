# The phone link, as on the other two desktops. Its ports (TCP and UDP 1714-1764)
# are open in system.nix already; the phone's remote input goes through the
# Crossroads portal.
{ lib, config, ... }:

lib.mkIf (config.cakeos.desktop == "hecate") {
  programs.kdeconnect.enable = true;

  # An older cakeos-wm put the pairings away with Plasma's state when it switched
  # to hecate. Copy them back, once; the stash itself stays as it was.
  home-manager.sharedModules = [
    (
      { lib, ... }:
      {
        home.activation.kdeconnectFromPlasma = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
          stash="$HOME/.local/state/cakeos/desktops/plasma/home"
          marker="$HOME/.local/state/cakeos/kdeconnect-from-plasma"
          if [ ! -e "$marker" ] && [ -d "$stash/.config/kdeconnect" ] && [ ! -e "$HOME/.config/kdeconnect" ]; then
            run mkdir -p "$HOME/.config" "$HOME/.local/share"
            run cp -a "$stash/.config/kdeconnect" "$HOME/.config/kdeconnect"
            if [ -d "$stash/.local/share/kdeconnect" ] && [ ! -e "$HOME/.local/share/kdeconnect" ]; then
              run cp -a "$stash/.local/share/kdeconnect" "$HOME/.local/share/kdeconnect"
            fi
            run touch "$marker"
          fi
        '';
      }
    )
  ];
}
