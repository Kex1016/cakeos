#!/usr/bin/env bash
# cakeos-attic-partition <device>
#
# Wipes <device>, lays the appliance's disk out with disko's script (disko-config.nix: ESP labelled
# ATTIC-ESP, root labelled attic-root) and mounts it at $TARGET_ROOT (/mnt) and
# $TARGET_ROOT/boot, ready for nixos-install. Progress goes to stderr; a non-zero exit means
# the disk is not usable. It touches nothing but <device>.
set -euo pipefail

TARGET_ROOT=/mnt
# disko's destroy+format+mount script for disko-config.nix, built into the ISO (see
# configuration.nix). It names the disk /dev/@ATTIC_DISK@.
SCRIPT="${CAKEOS_ATTIC_DISKO_SCRIPT:-@diskoScript@}"
LOG_FILE="${LOG_FILE:-/var/log/cakeos-attic-installer.log}"

say() { printf '%s\n' "$*" >&2; }
die() { say "error: $*"; exit 1; }

disk="${1:-}"
[ -n "$disk" ] || { say "usage: cakeos-attic-partition <device>"; exit 2; }
[ -b "$disk" ] || die "$disk is not a block device"
# A partition would be formatted as if it were a disk, and a mounted device is in use.
# (A loop device is accepted so the layout can be tried on an image file.)
case "$(lsblk -dno TYPE "$disk")" in
    disk | loop) ;;
    *) die "$disk is not a whole disk" ;;
esac
if lsblk -no MOUNTPOINTS "$disk" | grep -q .; then
    die "$disk, or one of its partitions, is mounted"
fi
[ "$(id -u)" -eq 0 ] || die "must run as root"

mkdir -p "$(dirname "$LOG_FILE")"
say "Wiping and partitioning $disk"
run=$(mktemp)
trap 'rm -f "$run"' EXIT
sed "s|/dev/@ATTIC_DISK@|$disk|g" "$SCRIPT" >"$run"
if ! bash "$run" --yes-wipe-all-disks >>"$LOG_FILE" 2>&1; then
    tail -n 20 "$LOG_FILE" >&2
    die "partitioning $disk failed (log: $LOG_FILE)"
fi

# What nixos-install and the appliance's fstab depend on.
say "Checking the layout"
for want in "ATTIC-ESP:$TARGET_ROOT/boot:vfat" "attic-root:$TARGET_ROOT:ext4"; do
    IFS=: read -r label mnt fstype <<<"$want"
    udevadm settle || true
    dev=$(findmnt -no SOURCE "$mnt") || die "nothing is mounted at $mnt"
    [ "$(lsblk -no LABEL "$dev")" = "$label" ] || die "$dev should be labelled $label"
    [ "$(lsblk -no FSTYPE "$dev")" = "$fstype" ] || die "$dev should be $fstype"
done
say "Disk ready: $TARGET_ROOT and $TARGET_ROOT/boot are mounted"
