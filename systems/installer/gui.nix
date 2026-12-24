# The graphical installer: gui/ (an iced app, cakeos-installer) in cage, in haiiro. Its parts
# are hecate's haiiro-iced kit, copied in from the hecate input at build time rather than kept
# twice, and it is set in that input's haiiro fonts. It drives the same backend as
# install-tui.sh, which is still there as the fallback and behind "text installer".
{ pkgs, inputs, ... }:
let
  installer = import ./gui-package.nix {
    inherit pkgs;
    hecate = inputs.hecate;
  };
  haiiroFonts = installer.haiiroFonts;

  launcher = pkgs.writeShellApplication {
    name = "cake-install-gui";
    runtimeInputs = [
      pkgs.cage
      installer
      pkgs.coreutils
    ];
    text = ''
      rm -f /run/cakeos-installer-stopped
      run=/run/cakeos-installer
      mkdir -p "$run"
      chmod 700 "$run"
      rm -f "$run/next"
      export XDG_RUNTIME_DIR="''${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
      mkdir -p "$XDG_RUNTIME_DIR"
      chmod 700 "$XDG_RUNTIME_DIR"

      gui() {
        cage -s -d -m last -- cakeos-installer >> /var/log/cake-installer-gui.log 2>&1
      }

      # tty1 can log in before the GPU driver has loaded.
      has_drm() {
        local card
        for card in /dev/dri/card*; do
          [ -e "$card" ] && return 0
        done
        return 1
      }
      for _ in $(seq 1 10); do
        has_drm && break
        sleep 1
      done

      status=0
      if has_drm; then
        start=$(date +%s)
        gui || status=$?
        # No usable GPU (a VM without virgl, an unsupported card): draw in software.
        if [ "$status" -ne 0 ] && [ ! -e "$run/next" ] && [ $(( $(date +%s) - start )) -lt 15 ]; then
          status=0
          WLR_RENDERER=pixman ICED_BACKEND=tiny-skia gui || status=$?
        fi
      else
        status=1
      fi

      case "$(cat "$run/next" 2>/dev/null)" in
        shell)
          touch /run/cakeos-installer-stopped
          printf '\nStart the installer again with:  cake-install-gui  (or cake-install for the text one)\n\n'
          ;;
        tui)
          exec /etc/cake-install.sh
          ;;
        *)
          if [ "$status" -ne 0 ]; then
            echo "The graphical installer could not start (see /var/log/cake-installer-gui.log)."
            echo "Starting the text installer instead."
            sleep 2
            exec /etc/cake-install.sh
          fi
          ;;
      esac
    '';
  };
in
{
  environment.systemPackages = [ launcher ];

  hardware.graphics.enable = true;

  fonts.packages = [ haiiroFonts ];
  fonts.fontconfig.confPackages = [ haiiroFonts ];
}
