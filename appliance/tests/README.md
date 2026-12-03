# Attic appliance end-to-end test

`e2e.py` installs the appliance the way a person would and checks the result, in QEMU shaped like
the Proxmox VM from the plan (q35, OVMF, 4 vCPUs, 3 GiB, one 20 GiB VirtIO SCSI disk, VirtIO-GPU
2D at 1280x800, no GPU):

1. a Garage S3 on the host (the bucket the setup asks for)
2. the installer ISO boots; tty1 shows the setup app (screenshot)
3. `cake-install-attic --answers` on the serial console: partition, install, cache, CI token
4. power off, detach the ISO, boot the disk
5. the appliance comes up configured: units, host name, nix.conf with its own cache
6. the dashboard (cakeos-attic-dash in cage on tty1) on its PIN lock: RSS and idle CPU measured,
   a wrong PIN, then the right one, then every page and every settings section (screenshots)
7. a fake update: `update-variant.nix` (the appliance plus one file) is pushed to the appliance's
   own cache with the CI token, as CI does, and announced by an `appliance.json` on the host;
   `cakeos-attic-ctl update check` finds it, the Updates page shows it
8. "apply now" on the Updates page: realised from the cache, signature checked against the
   cache's key, switched to; then "roll back…"; screenshots after each. If the apply took the
   dashboard away, the rollback goes through `cakeos-attic-ctl update rollback` over SSH, so the
   report still says whether rollback works
9. a reboot lands on the PIN lock again

The guest network is QEMU user mode with `restrict=on`: the guest reaches only the host's
Garage and file server (forwarded to 10.0.2.100:3900 and :8000), and the host reaches the
guest's SSH and atticd on forwarded ports. The host is 10.0.2.2 in the guest, the proxy allowed
on 8080. atticd's public URL is `http://127.0.0.1:8080/` for both sides, so host port 8080 must
be free.

## Running it

```bash
./build-vm.sh attic-e2e          # builds everything, runs the test; results in ./attic-e2e-out
./build-vm.sh attic              # the ISO in a window, with a Garage on the host, for a person
```

or by hand:

```bash
nix build --impure -o result-attic --expr \
  '(import ./appliance/tests { flake = builtins.getFlake (toString ./.); }).e2e'
result-attic/bin/cakeos-attic-e2e --out attic-e2e-out [--keep-work] [--hold]
```

`--hold` keeps the VM running at the end, or at the first failure, until `<work>/release`
exists (the SSH command is printed). The output directory gets `report.json` (every step, its
time and result, product bugs worked around under `issues`), `e2e.log`, the serial consoles,
the guest journal after each failed step (`journal-failed-*.txt`) and
`screens/*.png`.

Without `/dev/kvm` QEMU emulates the CPU (`-cpu max`): about 35 minutes for the whole run, most
of it the install and lavapipe drawing on emulated cores. With KVM it is a few minutes.
