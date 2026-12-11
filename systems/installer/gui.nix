# The graphical installer: gui/ (an iced app, cakeos-installer) in cage, in haiiro. Its parts
# are hecate's haiiro-iced kit, copied in from the hecate input at build time rather than kept
# twice, and it is set in that input's haiiro fonts. It drives the same backend as
# install-tui.sh, which is still there as the fallback and behind "text installer".
{ pkgs, inputs, ... }:
let
  inherit (pkgs) lib;
  hecate = inputs.hecate;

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
    cp -r ${hecate}/crates/haiiro-iced $out/kit/haiiro-iced
  '';

  # Loaded with dlopen at run time: wgpu's Vulkan and EGL backends, the Wayland client and
  # xkbcommon. Kept in the RPATH, as hecate-shell does.
  dlopenLibs = with pkgs; [
    wayland
    libxkbcommon
    libGL
    vulkan-loader
  ];

  installer = pkgs.rustPlatform.buildRustPackage {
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
    meta = {
      description = "The graphical CakeOS installer, in haiiro";
      license = lib.licenses.gpl3Plus;
      mainProgram = "cakeos-installer";
      platforms = lib.platforms.linux;
    };
  };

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
