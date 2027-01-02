#!/usr/bin/env bash
# A stand-in for cake-install-backend.sh, for screenshots and trying the installer anywhere:
#   CAKEOS_INSTALLER_BACKEND=harness/fake-backend.sh CAKEOS_INSTALLER_RUN=$(mktemp -d) cakeos-installer
# FAKE_ONLINE=1 probes online; FAKE_INSTALL=fail makes the install stop in the build stage,
# FAKE_INSTALL=hold keeps it running in the build stage; FAKE_STEP_S paces the stages (default 1).
set -euo pipefail
case "${1:-}" in
probe)
    cat <<JSON
{ "online": ${FAKE_ONLINE:-false}, "wifi": true, "ramGb": 32, "swapDefault": "24G",
  "disks": [ { "path": "/dev/nvme0n1", "size": "953.9G", "model": "Samsung SSD 980 PRO 1TB" } ],
  "desktops": [
    { "name": "gnome", "description": "GNOME - GNOME with the CakeOS extensions and theme" },
    { "name": "hecate", "description": "hecate - the haiiro desktop: hecate compositor and the native shell" },
    { "name": "plasma", "description": "Plasma - KDE Plasma 6 with the CakeOS look" } ] }
JSON
    ;;
timezones)
    printf '%s\n' Africa/Cairo America/New_York America/Sao_Paulo Asia/Tokyo Europe/Berlin \
        Europe/Budapest Europe/London Europe/Paris Europe/Vienna Pacific/Auckland
    ;;
mainframe) [ "${2:-}" = majo ] && echo /dev/sda1 || true ;;
kernel) [ "${2:-}" = majo ] && echo cachyos-v3 || true ;;
wifi-scan) sleep 1; printf '%s\n' "cakes-5g" "cakes-guest" "neighbours" ;;
wifi-connect) IFS= read -r _; sleep 1; echo "Could not connect to $2." >&2; exit 1 ;;
install)
    rm -f "$2"
    pace=${FAKE_STEP_S:-1}
    stage() { echo "::stage $1 $2"; sleep "$pace"; }
    stage partition "wiping /dev/nvme0n1"
    echo "[12:00:01] disko: creating the ESP, the BIOS boot partition and swap"
    stage copy "copying the flake to /mnt/etc/cakeos"
    stage hardware "nixos-generate-config --root /mnt"
    stage config "writing gen/cakeos.nix"
    echo "::stage build nixos-install --flake /mnt/etc/cakeos#cakeos"
    for i in $(seq 1 30); do echo "copying path '/nix/store/$(printf %032d "$i")-pkg-$i' from 'https://attic.haiiro.moe/cakeos'"; done
    echo "[12:03:10] building the system configuration"
    case "${FAKE_INSTALL:-}" in
    fail)
        echo "error: builder for '/nix/store/abc-linux-6.18.drv' failed with exit code 1"
        echo "::crash /mnt/var/log/cakeos-install-crash.log"
        echo "::error nixos-install failed. The crash report has the last lines of the build."
        exit 1 ;;
    hold) sleep 20 ;;
    esac
    sleep "$pace"
    ;;
*) echo "fake-backend: unknown command ${1:-}" >&2; exit 2 ;;
esac
