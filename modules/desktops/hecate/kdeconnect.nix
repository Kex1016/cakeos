# The phone link, as on the other two desktops. Its ports (TCP and UDP 1714-1764)
# are open in system.nix already; the phone's remote input goes through the
# Crossroads portal.
{ lib, config, ... }:

lib.mkIf (config.cakeos.desktop == "hecate") {
  programs.kdeconnect.enable = true;

  # An older cakeos-wm put the pairings away with Plasma's state when it switched
  # to hecate. Bring them here, and take them out of the stash, or going back to
  # Plasma would undo what was paired or unpaired since. The stash's own copy is
  # kept under desktops/.displaced/, which nothing restores from.
  home-manager.sharedModules = [
    (
      { lib, ... }:
      {
        home.activation.kdeconnectFromPlasma = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
          kcStash="$HOME/.local/state/cakeos/desktops/plasma/home"
          kcAside="$HOME/.local/state/cakeos/desktops/.displaced/kdeconnect-$(date +%Y%m%d-%H%M%S)"
          kcFresh=
          if [ ! -e "$HOME/.config/kdeconnect" ]; then kcFresh=1; fi
          for kcDir in .config/kdeconnect .local/share/kdeconnect; do
            if [ -d "$kcStash/$kcDir" ]; then
              if [ -n "$kcFresh" ] && [ ! -e "$HOME/$kcDir" ]; then
                # by way of another name, so a copy cut short is never taken for the pairings
                run mkdir -p "$HOME/$kcDir.from-plasma"
                run cp -a "$kcStash/$kcDir/." "$HOME/$kcDir.from-plasma/"
                run mv -T "$HOME/$kcDir.from-plasma" "$HOME/$kcDir"
              fi
              run mkdir -p "$(dirname "$kcAside/$kcDir")"
              run mv "$kcStash/$kcDir" "$kcAside/$kcDir"
            fi
          done
        '';
      }
    )
  ];
}
