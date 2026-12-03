# The first-time setup app on the ISO: cakeos-attic-setup (appliance/crates/setup) fullscreen
# in cage on tty1, as root (it partitions, installs and writes the machine's state).
#
# The app is picked up like A3's crates: appliance/nix/setup.nix, else
# appliance/crates/setup/package.nix. Until one exists the ISO still builds, and tty1 lands on
# a shell with the installer's pieces on PATH.
#
# Contract with the app:
#   run as root, no arguments, in cage (pixman + lavapipe, there is never a GPU)
#   exit 0   installed (the app has asked for the reboot itself)
#   exit 10  the person chose "open a shell"
#   exit 11  the person chose "show as text" on the Done screen: the app has written
#            /run/cakeos-attic-setup/done.txt (0600: substituter, public key, CI push token);
#            the console prints it, waits for Enter, then offers the reboot
#   other    crashed: a shell is left, `cake-install-attic` starts the app again
#   $CAKEOS_ATTIC_SYSTEM     the embedded appliance system, for `nixos-install --system`
#   $CAKEOS_ATTIC_PARTITION  the command that lays the disk out (cakeos-attic-partition <disk>)
# `cake-install-attic --answers answers.toml` runs the app headless, without cage.
{
    config,
    lib,
    pkgs,
    inputs,
    ...
}:
let
    cfg = config.cakeos.atticInstaller;

    # hecate's bundled faces, the way the CakeOS installer takes them (systems/installer/gui.nix).
    hecate = inputs.hecate;
    haiiroFonts =
        hecate.packages.${pkgs.stdenv.hostPlatform.system}.haiiro-fonts
            or (pkgs.callPackage "${hecate}/nix/fonts.nix" { });

    setupFile =
        let
            shared = ../../appliance/nix/setup.nix;
            own = ../../appliance/crates/setup/package.nix;
        in
        if builtins.pathExists shared then
            shared
        else if builtins.pathExists own then
            own
        else
            null;

    # Pass the fonts only to a package that asks for them.
    setupPackage =
        if setupFile == null then
            null
        else
            pkgs.callPackage setupFile (
                lib.optionalAttrs (lib.hasAttr "haiiro-fonts" (lib.functionArgs (import setupFile))) {
                    haiiro-fonts = haiiroFonts;
                }
            );

    launcher = pkgs.writeShellApplication {
        name = "cake-install-attic";
        runtimeInputs = [
            pkgs.cage
            pkgs.coreutils
            pkgs.gnugrep
            pkgs.util-linux
            pkgs.systemd
        ];
        text = ''
            setup=${if cfg.setup == null then "" else lib.getExe' cfg.setup "cakeos-attic-setup"}
            stopped=/run/cakeos-attic-installer-stopped
            log=/var/log/cakeos-attic-installer.log
            status_file=/run/cakeos-attic-installer.status

            rm -f "$stopped" "$status_file"
            export CAKEOS_ATTIC_SYSTEM=${cfg.system}
            export CAKEOS_ATTIC_PARTITION=cakeos-attic-partition

            to_shell() {
                touch "$stopped"
                printf '\n%s\n' "$1"
                printf 'Start the installer again with:  cake-install-attic\n'
                printf 'Partition by hand with:         cakeos-attic-partition /dev/<disk>\n\n'
            }

            if [ -z "$setup" ]; then
                to_shell "This ISO was built without the setup app."
                exit 0
            fi

            # The appliance boots with systemd-boot, which needs EFI variables to install.
            if [ ! -d /sys/firmware/efi ]; then
                to_shell "This machine started in BIOS mode. The appliance is UEFI only: set the VM's BIOS to OVMF (UEFI) and boot the ISO again."
                exit 0
            fi

            # Headless (the VM test, reinstalls): no screen needed.
            if [ "''${1:-}" = "--answers" ]; then
                status=0
                # stdout carries the CI push token: to the terminal only, never the log.
                "$setup" "$@" 2> >(tee -a "$log" >&2) || status=$?
                [ "$status" -eq 0 ] || to_shell "The setup app exited with status $status (log: $log)."
                exit "$status"
            fi

            export XDG_RUNTIME_DIR="''${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
            mkdir -p "$XDG_RUNTIME_DIR"
            chmod 700 "$XDG_RUNTIME_DIR"
            export WLR_RENDERER=pixman
            export WLR_NO_HARDWARE_CURSORS=1
            export VK_ICD_FILENAMES=/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json

            # tty1 can log in before the GPU driver has loaded.
            # (A glob test: compgen is not in writeShellApplication's non-interactive bash.)
            has_card() {
                local c
                for c in /dev/dri/card*; do
                    [ -e "$c" ] && return 0
                done
                return 1
            }
            for _ in $(seq 1 15); do
                has_card && break
                sleep 1
            done
            if ! has_card; then
                to_shell "No display device appeared, so the setup screen cannot start."
                exit 0
            fi

            # cage's own exit code is not relied on: the app's goes through a file.
            cage -s -d -- sh -c "\"\$0\" \"\$@\"; echo \$? > $status_file" "$setup" "$@" >>"$log" 2>&1 || true
            status=$(cat "$status_file" 2>/dev/null || echo "")

            case "$status" in
                0)
                    touch "$stopped"
                    printf '\nInstalled. If the machine did not restart by itself, run: reboot\n\n'
                    ;;
                10)
                    to_shell "Opened a shell, as asked."
                    ;;
                11)
                    # The Done screen's values as plain text, for Proxmox's noVNC clipboard.
                    # It holds the CI push token, so it is gone once it has been shown.
                    done_txt=/run/cakeos-attic-setup/done.txt
                    printf '\033c'
                    if [ -r "$done_txt" ]; then
                        cat "$done_txt"
                        rm -f "$done_txt"
                    else
                        echo "The setup app wrote no summary."
                    fi
                    printf '\nPress Enter to continue. '
                    read -r _ || true
                    touch "$stopped"
                    printf 'Reboot now (detach the ISO first)? [Y/n] '
                    read -r answer || answer=n
                    case "$answer" in
                        "" | y | Y | yes) systemctl reboot ;;
                        *) printf '\nNot rebooting. Run: reboot\n\n' ;;
                    esac
                    ;;
                *)
                    to_shell "The setup app did not finish (status ''${status:-none}; log: $log)."
                    ;;
            esac
        '';
    };

    partition = pkgs.writeShellApplication {
        name = "cakeos-attic-partition";
        runtimeInputs = [
            pkgs.util-linux
            pkgs.coreutils
            pkgs.gnugrep
            pkgs.systemd
            # What disko's scripts call.
            pkgs.gnused
            pkgs.findutils
        ];
        # disko's destroy+format+mount script for the layout, with a placeholder for the disk.
        text =
            builtins.replaceStrings [ "@diskoScript@" ] [
                "${config.system.build.destroyFormatMount}/bin/disko-destroy-format-mount"
            ] (builtins.readFile ./partition.sh);
    };
in
{
    options.cakeos.atticInstaller = {
        system = lib.mkOption {
            type = lib.types.package;
            default = inputs.self.nixosConfigurations.cakeos-attic.config.system.build.toplevel;
            defaultText = lib.literalExpression "inputs.self.nixosConfigurations.cakeos-attic.config.system.build.toplevel";
            description = "The appliance system the ISO embeds and nixos-install --system puts on the disk.";
        };

        setup = lib.mkOption {
            type = lib.types.nullOr lib.types.package;
            default = setupPackage;
            defaultText = lib.literalMD "the setup crate, once it has a Nix file";
            description = "cakeos-attic-setup, the app tty1 runs. null builds an ISO that lands on a shell.";
        };
    };

    config = {
        environment.systemPackages = [
            launcher
            partition
        ]
        ++ lib.optional (cfg.setup != null) cfg.setup;
    };
}
