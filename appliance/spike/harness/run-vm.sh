#!/usr/bin/env bash
# Builds the A0 guest (vm/configuration.nix), boots it until its bench powers it off, and
# prints the numbers. Usage: NIXPKGS=<the cakeos flake's nixpkgs> harness/run-vm.sh [results dir]
#
# With /dev/kvm the guest gets `-cpu host`, as on Proxmox. Without it QEMU falls back to TCG with
# `-cpu max` (every guest instruction emulated, lavapipe's JIT code included), so the numbers
# are a pessimistic bound, not a forecast.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
nixpkgs=${NIXPKGS:?set NIXPKGS to the path of the cakeos flake nixpkgs}
out=$(realpath -m "${1:-$PWD/spike-vm-results}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

vm=$(nix-build --no-out-link -A vm --arg nixpkgs "$nixpkgs" "$here")
mkdir -p "$out"
chmod 777 "$out" # the guest's bench user writes here over 9p
if [[ -e /dev/kvm ]]; then
  export QEMU_OPTS="-cpu host ${QEMU_OPTS:-}"
else
  echo "no /dev/kvm: TCG emulation, -cpu max; expect pessimistic numbers" | tee "$out/accel.txt"
fi
cd "$work"
SPIKE_OUT=$out SPIKE_QMP=$work/qmp.sock timeout "${SPIKE_VM_TIMEOUT:-10800}" \
  "$vm"/bin/run-*-vm >"$out/serial.log" 2>&1 || echo "VM exited with $?"
python3 "$here/harness/parse.py" "$out" "VM ($( [[ -e /dev/kvm ]] && echo KVM || echo TCG))"
