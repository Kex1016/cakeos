# P1c: Output mirroring

- **Branch / commits**: `portal/output-mirroring` @ `95ced28` (repo: hecate, from `feat/portal-services` 5fd3a62)
- **PR**: none (merges into `feat/portal-services` after its review)
- **Date**: 2026-12-12

## What it built

An output can show another output's picture instead of a desktop of its own (part 7,
"mirroring is needed"). The contract is in hecate `docs/ipc.md#mirroring` and `docs/config.md`.

- **Config** (`crates/hecate/src/config/`): `[outputs."<name>"] mirror = "<source>"` (or
  `false`: mirrors nothing, over a profile or config that says it does) and
  `mirror_scaling = "fit" | "stretch"` (default `fit`). Validation refuses an output mirroring
  itself, `mirror = true` and a loop of mirrors. In the **output state file** a profile names the
  source by monitor (`make model serial`), so a mirror survives a change of ports: `output_profiles
  save` writes it that way and `lay_over` turns it back into a connector.
- **IPC** (`hecate-ipc`, `crates/hecate/src/ipc/`): `{"mirror": {"output", "source", "scaling"}}`
  sets the runtime overrides `outputs.<output>.mirror` / `mirror_scaling` (without `source` it
  sets `mirror = false`); errors for an unknown output or source, self, a loop. `outputs` and
  `outputs_changed` list a mirror with `"mirror": {"source", "scaling"}` and `logical: null`.
  CLI: `hecate msg mirror HDMI-A-1 DP-1 [--stretch|--fit]`, `hecate msg mirror HDMI-A-1 --off`;
  `hecate msg outputs` prints "mirrors DP-1 (fit)".
- **The mirror** (`crates/hecate/src/backend/mirror.rs`): a lit output that is **not part of the
  layout**: no workspaces, windows or layer surfaces, no wl_output global (so the shell puts no
  bar there and a lock client no lock surface), the pointer never enters it. It is a copy of the
  source's frame, not a second layout: every frame of the source queues one on its mirrors,
  which draws the source's scene again into a texture of the source's size (its own damage
  tracker, buffer age 1, so only what changed is drawn) and puts that texture on the mirror
  scaled to fit with black bars, or stretched. The source is copied as it looks (its rotation
  applied); the mirror's own rotation applies on top. A mirror of a mirror shows the first
  one's source. A mirror whose source goes (unplugged, disabled) is a desktop again until it
  comes back; switching either way never leaves the layout without an output (desktops are
  restored before anything is demoted).
- **Per backend**: it all happens in the element list (`render_elements_for` returns the
  mirror's one element), on the renderer the backend already draws with, so tty, winit and
  headless need no mirror code of their own. tty composites the mirror at its own refresh (the
  texture is never a scanout candidate); the source keeps direct scanout.
- **Follows the source**: power (DPMS, idle off/on, wlr-output-power on the source) and gamma
  (night light: the source's ramp, resampled to the mirror's gamma length). VRR is forced off on
  a mirror and handed back to the config when it is a desktop again.

Paths outside the row, each a small hook the mirror needs (listed for the reviewer):
`backend/mod.rs` (`add_output` split into register + `attach_output`, `detach_output`, power
cascade, `apply_output_config` marks mirrors dirty), `backend/headless.rs` and `backend/tty.rs`
(look outputs up among mirrors too, apply transform to mirrors), `state.rs` (the `mirrors`
field, `refresh_mirrors` in the loop, a source's frame queues its mirrors), `render/mod.rs`
(the `Mirror` element variant and the early return), `protocols/gamma_control.rs` (sets go
through `set_output_gamma`, which copies to mirrors), `docs/config.md`, `docs/ipc.md`.

## How it was checked

- `cargo test -p hecate -p hecate-ipc` in `nix develop`: 439 + 8 passed, 14 of them new in
  `crates/hecate/src/tests/mirror.rs` (pixel tests on headless llvmpipe: fit with bars, stretch,
  rotated source, a change on the source redrawn on the mirror, nothing behind the lock on the
  mirror; not in the layout and no wl_output for new clients; IPC on/off/stretch, `false` over
  the config and `unset` back; bad mirrors refused; a mirror of a mirror; source unplugged;
  power and gamma follow; a saved profile names the source by monitor and keeps `false`), plus
  unit tests for the placement and the gamma resampling.
- `cargo fmt --check` and `cargo clippy --workspace --all-targets -- --deny warnings -A dead_code`
  (CI's flags; hecate-ocr and hecate-lens excluded for bindgen, neither uses the IPC types): clean.
- Nix checks `fmt`, `keybind-docs`, `hm`, `hecate`, `clippy`, `test` at 95ced28: all passed,
  built one at a time with `--max-jobs 1` (six in parallel ran the container out of memory).
  The other checks (`hecate-shell`, `hecate-crossroads`, `hecate-ocr`, `hecate-steam`, the VM
  tests) were not run here (no `/dev/kvm`); CI runs them on the wave's PR.
- Screenshots (headless, llvmpipe, blobs background, two windows) in project files
  `portal/P1c/`: `fit-source/mirror.png` (1280×800 on 1920×1080), `stretch-*.png`,
  `rotated-source-*.png` (a 90° source shown upright with bars); the throwaway test that drew
  them is `mirror_shots.rs.txt` there.

## Left open

- **No real DRM here**: the tty path (a mirror on its own CRTC, flipping at its own refresh,
  a source and mirror on different refresh rates, a mirror on a second GPU) is untested on
  hardware. A quick check on David's PC once it is merged: `hecate msg mirror <second>
  <first>`, move a window, play a video, lock, `--off`. Cost per mirror frame: one extra
  composition of the source's damage plus one scaled blit; not measured on a GPU (T1 can).
- A fullscreen game on the source still scans out directly there; the mirror composites the
  game's buffer (an extra GPU copy, only while mirroring). A 144 Hz source on a 60 Hz mirror
  shows the latest frame at each mirror vblank.
- **For S4 (Orrery)**: use the `mirror` request, then `output_profiles save` as for any other
  setting (or `unset outputs.<name>.mirror` on "revert"). wlr-output-management still lists the
  mirror as an enabled head: its mode can be changed there, its position and scale mean nothing
  while it mirrors. "Drop a tile onto another" = `mirror`; the source must be a desktop output.
- **hecate-greetd** (S4's sync arm): the profile holds `mirror` by monitor, which the greeter's
  hecate turns into a connector like everything else in the profile, once the sync copies it.
- **P3 / the share picker**: a mirror is not a wl_output, so it can't be picked or captured on
  its own (capture the source). A capture already running on an output that becomes a mirror
  carries on and shows the mirror's picture.
- **Touch**: `input.touch.map_to_output` naming a mirror finds no output in the layout (touches
  aren't mapped through the mirror to the source). Nobody asked for it; noted for S4.
