# A0 spike: gpui on a GPU-less VM

Evidence for the Attic appliance plan's task A0 (`docs/plans/attic-appliance.md`), not product.
Delete it once `appliance/crates/` exists.

- `zed/`: the spike against Zed's gpui from git (v1.30.2), with gpui's own text input example.
- `ce/`: the same window against `gpui-ce` 0.3.0 from crates.io, with `gpui_ce_elements`' text input.
- `common/`: the haiiro palette (generated from `theme/haiiro.nix`), sample rows, the timing log.
- `package.nix`, `default.nix`: Nix builds (`buildRustPackage`), standalone from the cakeos flake.
- `vm/configuration.nix`: a guest set up like the Proxmox VM, which runs the bench and powers off.
- `harness/`: `bench.sh` (runs inside cage), `parse.py` (numbers), `run-vm.sh`, `shell.nix`.

```sh
NIXPKGS=$(nix eval --raw --impure --expr '(builtins.getFlake (toString ./.)).inputs.nixpkgs.outPath')
nix-build appliance/spike -A zed --arg nixpkgs "$NIXPKGS"
NIXPKGS=$NIXPKGS appliance/spike/harness/run-vm.sh /tmp/a0-vm     # boots, benches, prints the table

# Outside a VM: a headless cage at 1280x800 on pixman, lavapipe for Vulkan.
nix-shell appliance/spike/harness/shell.nix --arg pkgs "import $NIXPKGS {}" --run '
  WLR_BACKENDS=headless WLR_RENDERER=pixman SPIKE_MODE=1280x800 SPIKE_RESULTS=/tmp/a0-host \
  SPIKE_BINS="zed=$(nix-build appliance/spike -A zed --arg nixpkgs $NIXPKGS)/bin/spike-zed" \
  cage -- bash appliance/spike/harness/bench.sh'
python3 appliance/spike/harness/parse.py /tmp/a0-host
```
