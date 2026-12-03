# Plan: the CakeOS Attic appliance

Status: **draft, under discussion** (2026-12-02). Decided: no GPU on the Proxmox host (the UI
renders on the CPU), a dashboard PIN set during setup. Part of [faster updates](faster-updates.md):
that plan says *why* CakeOS needs its own binary cache. This one says how the machine that
serves it is built, installed and kept up to date, as a set of tasks for agents.

## What David asked for

- A **separate installer ISO**, not a mode of the CakeOS installer.
- Themed with the **haiiro design system**, but drawn with a native Rust UI instead of
  Quickshell/QML, for speed. gpui suggested.
- The installer is a **first-time setup for Attic**: S3 credentials and every other value worth
  editing are entered there.
- Once installed, the OS **runs as a VM** (never LXC or another container) and boots into a
  **very light Wayland session** running a second haiiro app: a **dashboard** for the OS where
  its settings can be changed.
- An **updater**: applying is always manual, but a **Discord webhook** alerts when an update
  is available, so critical fixes aren't missed.

Already decided in the faster-updates plan: Hetzner Object Storage, `attic.haiiro.moe` behind
David's VPS reverse proxy, Proxmox as the hypervisor, Litestream + vzdump for the database.

## Survey

### UI toolkit: gpui, and how it draws in a VM without a GPU

gpui is Zed's UI framework. It is not a native-widget toolkit: it draws its own widgets on the
GPU, like Quickshell does, but with no QML engine or JS in between, so start-up and memory are
much lighter. The facts that matter here:

- **Linux renderer.** Zed replaced gpui's Blade (Vulkan-only) renderer with **wgpu** in
  February 2026 ([zed#46758](https://github.com/zed-industries/zed/pull/46758),
  [runyte#86](https://github.com/runyte/runyte/issues/86)). wgpu has both Vulkan and GL
  backends: Zed 1.9 starts in a VM whose only GPU is VirGL (OpenGL) and picks the GL adapter
  ([gram#364](https://codeberg.org/GramEditor/gram/issues/364)).
- **No GPU at all.** wgpu falls back to Mesa's **lavapipe** (Vulkan on the CPU). It works, but a
  report of Zed in a VirtualBox guest on llvmpipe describes "only a few frames per second"
  ([zed discussion #57066](https://github.com/zed-industries/zed/discussions/57066)). A
  `gpui_software` CPU renderer has been proposed upstream (90%+ less CPU per frame than
  llvmpipe, by its author's numbers) but is not merged
  ([zed#63936](https://github.com/zed-industries/zed/pull/63936)).
- **Which gpui to depend on.** `gpui` on crates.io is still 0.2.2 (October 2025) with the old
  Blade/Vulkan renderer. Current options are a pinned Zed git revision, `gpui-pre` (published
  snapshots of Zed), or **GPUI CE** ([gpui-ce](https://gpui-ce.github.io), Apache-2.0
  community fork, wgpu with a Vulkan-to-GL fallback, published as `gpui-ce`). Widget kits on
  top: `gpui-component` (longbridge) is the most complete, but we draw haiiro ourselves, so we
  only need its text input or our own.
- **CI.** gpui apps can be tested headless on lavapipe (others do it under Xvfb; we do it in a
  headless Wayland compositor the way the haiiro harnesses already do).

What this means for the appliance: the UI is mostly static forms and a status board, so a few
frames per second while something changes is acceptable, *if* the apps only redraw on change
(no idle animation; the haiiro blobs freeze, as `CAKEOS_REDUCED_MOTION=1` already does in the
GUI installer). Proxmox's **VirGL** display (`virtio-gl`) gives the guest a GL GPU and makes it
smooth; Proxmox is reviewing Vulkan (Venus) support on top of it
([pve-devel patches](https://lore.proxmox.com/all/20260831094605.114396-2-m.frank@proxmox.com/t/)).
VirGL needs a GPU on the Proxmox host, and **David's host has none**, so the appliance renders on
the CPU through lavapipe, always. The host CPU is decent, so the VM gets 4 vCPUs (lavapipe
rasterises in parallel) and a fixed, modest resolution. If the upstream `gpui_software`
renderer lands, it is a drop-in improvement worth taking.

Alternatives considered, both pure Rust with a built-in CPU renderer, which a GPU-less VM
would suit better: **Slint** (software renderer, and a LinuxKMS backend that needs no
compositor at all) and **iced** (wgpu with a tiny-skia CPU fallback). gpui stays the
recommendation because it was asked for, it is what hecate's ecosystem is heading towards,
and task A0 below proves it on the real VM before anything else depends on it. If A0 fails
its bar, the fallback is iced (closest programming model, same wgpu stack), decided by David.

### Kiosk compositor

**cage** (wlroots kiosk: one fullscreen app, no shell). The GUI installer already runs in it,
including the pixman software-renderer fallback (`WLR_RENDERER=pixman`) for VMs without virgl.
On the appliance there is never a GPU, so cage always runs with `WLR_RENDERER=pixman`.
It restarts nothing by itself, so a systemd unit restarts it with the app. Alternatives:
hecate (ours, but a full desktop compositor, far heavier than needed), sway in kiosk mode
(needs config to hide everything), Slint's LinuxKMS (only with Slint).

### First-time setup

The setup app must work offline (the VM may not reach anything until networking is set), so:

- The ISO **embeds the finished appliance system closure** (`isoImage.storeContents`). The
  install is `disko` + `nixos-install --system <path>`: no evaluation, no download, minutes.
- The appliance system is **the same for every install**. Everything machine-specific lives in
  `/var/lib/cakeos-attic/` and is read at runtime (below). That lets CI build *the* appliance
  system, push it to the cache, and makes updates a download (see updater).
- Setup offers **restore from backup**: given S3 credentials, it lists Litestream replicas in
  the bucket and restores the database, which brings back the cache's signing key. A new
  install without it means a new key on every CakeOS machine.

### Update alerts and manual updates

- **Discord webhooks** take a `POST` of JSON (`content` and/or `embeds`), with no bot or OAuth;
  the URL is the credential, so it is stored as a secret. Rate limits are far above one message
  per update.
- **Manual-only**: no `system.autoUpgrade`. A timer only *checks*. Applying is a button in the
  dashboard (or `cakeos-attic update apply` over SSH), always confirmed.
- Because the appliance system is identical everywhere, "an update" is just a newer store path
  that CI already built and pushed. Applying is fetch → verify signature → `switch-to-configuration`,
  with the previous generation one click away.

## Design

### Pieces

| Piece | What | Where |
| --- | --- | --- |
| `haiiro-gpui` | Rust crate: haiiro tokens (generated from `theme/haiiro.nix`), fonts (hecate's `haiiro-fonts`), and the kit: window frame, buttons, text/secret inputs, toggles, selects, lists, status badges, toasts, stepper | `appliance/crates/haiiro-gpui` |
| `cakeos-attic-settings` | settings schema (TOML), validation, secrets file handling, renderers for `atticd`/Litestream/networkd/nix configs | `appliance/crates/settings` |
| `cakeos-attic-ctl` | root daemon on a Unix socket (group `cakeos-attic`): apply settings, restart units, make tokens, run update check/apply, roll back. The only thing that runs privileged | `appliance/crates/ctl` |
| `cakeos-attic-setup` | first-time setup app (gpui), on the ISO | `appliance/crates/setup` |
| `cakeos-attic-dash` | dashboard app (gpui), on the installed system | `appliance/crates/dash` |
| `cakeos-attic-update` | update check + Discord notifier + apply (library used by ctl, CLI for SSH) | `appliance/crates/update` |
| appliance NixOS system | `nixosConfigurations.cakeos-attic` | `systems/attic/` |
| appliance ISO | `nixosConfigurations.cakeos-attic-installer` | `systems/attic-installer/` |

One Cargo workspace under `appliance/`, built with crane (new `crane` flake input; the
flake-update workflow locks it, per the project rule of not hand-editing `flake.lock`).
Fonts come from the `hecate` input as the GUI installer's do.

### Runtime state (identical system, per-machine state)

```
/var/lib/cakeos-attic/
  settings.toml     # non-secret, 0644: hostname, network, ssh keys, S3 endpoint/region/bucket,
                    # attic public URL, cache name, retention, allowed proxy address,
                    # update channel, UI options
  secrets.env       # 0600 root: S3 key + secret, atticd JWT secret, Discord webhook URL
  nix.conf          # included by the system's nix.conf (`!include`): our cache + its key
  atticd/           # SQLite DB (Litestream-replicated)
```

At boot (and on "Apply" in the dashboard) `cakeos-attic-ctl render` writes `/run/cakeos-attic/`
configs from these: `atticd`'s `server.toml` (storage `s3`, Hetzner endpoint, `api-endpoint =
https://attic.haiiro.moe/`), Litestream's config, systemd-networkd files, the firewall's
allowed source for port 8080, authorized SSH keys. Units read from `/run`, so changing a
setting never needs a rebuild.

### Setup flow (ISO)

Welcome → **Disk** (the one virtual disk, confirm wipe) → **Network** (DHCP/static, hostname)
→ **Storage** (Hetzner region preset fills the endpoint; bucket; key/secret; *Test* lists the
bucket) → **Restore or new** (Litestream replicas found in the bucket / start fresh) →
**Attic** (public URL, cache name, retention, VPS address allowed to reach 8080) → **Updates**
(Discord webhook, *Send test*) → **Access** (SSH public keys, dashboard PIN: required, 6+ digits, entered twice) →
**Review** → **Install** (progress) → **Done**: shows the cache's public key and a CI push token
(copyable, and as text on the console for Proxmox's noVNC clipboard), then reboot.

A headless mode (`cakeos-attic-setup --answers answers.toml`) runs the same steps for the VM
test and for reinstalls.

### Dashboard (installed system)

Status (atticd, Litestream lag, bucket reachability, disk, cache size and last push, uptime),
**Settings** (every field from setup, same widgets, *Apply* re-renders and restarts what
changed), **Tokens** (make/revoke push and pull tokens), **Backups** (replica status, *restore*
guarded by typing the cache name), **Updates** (current vs available version, what changed,
*Apply* / *Apply at next reboot* / *Roll back*), **Power** (reboot, shut down). Runs as an
unprivileged auto-logged-in user in cage on tty1; everything privileged goes through
`cakeos-attic-ctl`. The Proxmox console would otherwise be admin access, so the dashboard opens on a
**PIN lock screen** and locks again after 5 idle minutes and on every boot. The PIN is stored
as an argon2id hash only `cakeos-attic-ctl` can read (`/var/lib/cakeos-attic/pin.hash`, 0600
root); the dashboard sends the attempt to ctl, which rate-limits (growing delay after 3
misses). Changing it in Settings needs the current PIN; resetting a forgotten one is
`cakeos-attic-ctl pin reset` over SSH.

### Updates

1. CI (`flake-update.yml`, after the lock commit) builds
   `nixosConfigurations.cakeos-attic.config.system.build.toplevel`, pushes it to the cache, and
   publishes `appliance.json` (git rev, store path, date, changed packages from the existing
   `report.py`, and whether the kernel changed) as an asset of a rolling GitHub release
   `attic-appliance`.
2. On the appliance, `cakeos-attic-update.timer` (every 6 h) fetches `appliance.json`. If the
   store path differs from `/run/current-system` and hasn't been announced yet, it posts a
   Discord embed (version, changed packages, "reboot needed" if the kernel changed, link to the
   commit) and the dashboard shows it. Nothing is applied.
3. Apply (dashboard or SSH): `nix-store --realise` the path from our cache / cache.nixos.org
   (signatures checked against trusted keys), `nix-env -p /nix/var/nix/profiles/system --set`,
   `switch-to-configuration switch` (or `boot` + reboot when the kernel changed). The result is
   posted to Discord too. Roll back = previous generation, same way.
4. A reminder posts again if an announced update is still unapplied after 7 days.

### Proxmox VM settings

q35, OVMF, **4 vCPU** (type `host`, so lavapipe can use AVX2), **3 GiB** RAM, one 20 GiB VirtIO
SCSI disk (`discard=on`), VirtIO NIC, QEMU Guest Agent on. Display: **VirtIO-GPU** (2D, no
VirGL), with the apps laid out for **1280x800**, which the kiosk session sets as the output
mode. Boot the ISO, finish setup, detach the ISO.

## Tasks

Agents work in threads like the haiiro plans: one central branch `feat/attic-appliance` in
cakeos, task branches `attic/<short-description>`, merged with `--no-ff` a wave at a time after
`nix flake check` passes. Each task edits only the paths it owns; requests for other paths go
in its hand-back note. UI tasks ship screenshots in project files `attic-appliance/<task>/`.

Agent type is **general-purpose** for every implementation task (they need to edit, build and
run VMs); the review is a fresh general-purpose agent that hasn't seen the code.

| ID | Task | Owns | Needs | Model | Effort | Why this model |
| --- | --- | --- | --- | --- | --- | --- |
| **Wave 0** | | | | | | |
| A0 | **gpui-in-VM spike**: minimal gpui window (Zed rev vs `gpui-ce`) with a text field, a list and a page switch, in cage, in QEMU set up like the Proxmox VM (virtio-gpu 2D, lavapipe, 4 vCPU `host`). Measure against the bar below and pick the gpui source | `appliance/spike/` (deleted after) | — | Opus | high | Unknowns across Mesa, wgpu and QEMU; needs judgment, not volume |
| A1 | **Settings schema + renderers** (`settings`): TOML schema, validation, secrets file, render `server.toml`, Litestream, networkd, nix.conf; unit tests | `appliance/crates/settings`, workspace skeleton | — | Sonnet | high | Well-specified Rust with tests |
| **Wave 1** (after A0 passes) | | | | | | |
| A2 | **haiiro-gpui kit**: tokens generated from `theme/haiiro.nix`, fonts, every component listed above, matching the haiiro design system canvas; component gallery binary + screenshots at 1x/2x | `appliance/crates/haiiro-gpui` | A0 | **Fable** | high | Visual fidelity to the design system is the hard part; the one task where Fable earns its cost |
| A3 | **Appliance NixOS system**: `systems/attic/`, atticd from `/run` config, Litestream, firewall, networkd, SSH, qemu agent, cage + dash kiosk unit, `!include` nix.conf, users/groups; NixOS VM test with a local S3 (MinIO or Garage) | `systems/attic/`, `flake.nix` outputs | A1 | Opus | high | Many moving NixOS parts that must fit together |
| A4 | **ctl daemon**: socket API, apply/render/restart, tokens via `atticd-atticadm`, restore, power; strict input validation | `appliance/crates/ctl` | A1 | Opus | high | Runs as root; security-sensitive |
| A5 | **Updater**: check, Discord embeds (+ test message), dedupe/reminder state, apply/rollback via ctl; CLI | `appliance/crates/update` | A1 | Sonnet | medium | Clear spec, small surface |
| **Wave 2** | | | | | | |
| A6 | **Setup app** + headless `--answers` mode | `appliance/crates/setup` | A2, A4 | Opus | high | Long flow, disk/network/S3 edge cases, offline |
| A7 | **Dashboard app** | `appliance/crates/dash` | A2, A4, A5 | Opus | medium | Reuses the kit and ctl; mostly assembly |
| A8 | **Installer ISO**: `systems/attic-installer/`, embedded closure, disko layout, cage + setup on tty1, fallback to a shell | `systems/attic-installer/` | A3 | Sonnet | high | Mirrors the existing installer's structure |
| A9 | **CI**: release.yml builds the appliance ISO; flake-update builds + pushes the appliance system, publishes `appliance.json`; workspace tests/clippy in CI | `.github/` | A3, A5 | Sonnet | high | Workflow plumbing, needs care with secrets |
| **Wave 3** | | | | | | |
| A10 | **End-to-end VM test**: boot ISO in QEMU, headless setup against local S3, reboot into the dashboard, screenshot every page, fake an update and apply + roll back; `build-vm.sh attic` | `build-vm.sh`, `appliance/tests/` | all | Opus | high | Integration debugging |
| A11 | **Docs**: CLAUDE.md section, `docs/attic-appliance.md` (install on Proxmox, restore, rotate keys) | `CLAUDE.md`, `docs/` | all | Haiku | low | Text only |
| A12 | **Review**: fresh agent reads the diff against this plan; security pass on ctl and secrets handling | none (findings only) | all | Opus | xhigh | Independent read, catches what the authors normalised |

### Screenshot milestones

David reviews the look at major milestones from screenshots, each made in **its own thread**
after the milestone is merged into `feat/attic-appliance` (the coordinator starts it when told
the merge is in). They don't change code: a screenshot thread only builds the central branch
and captures, into project files `attic-appliance/<id>/`, at 1280x800 and the VM's real
renderer (lavapipe, cage with pixman).

| ID | After | What | Model | Effort |
| --- | --- | --- | --- | --- |
| S1 | Wave 1 merged (A2 kit) | the haiiro-gpui component gallery, each part beside its design-system crop | Sonnet | medium |
| S2 | Wave 2 merged (A6, A7) | every setup step, the install progress and Done screen; the PIN lock screen; every dashboard page, with an update available | Sonnet | medium |
| S3 | Wave 3 merged (A10) | the real thing in QEMU set up like the Proxmox VM: ISO boot, setup, reboot, PIN lock, dashboard, an update applied and rolled back; the Discord messages as received by a test webhook | Sonnet | high |

Fable is used once (A2). Haiku only for docs (A11).

### A0's bar

Measured at 1280x800 on lavapipe with 4 vCPUs, release build:

| Measure | Pass | Fail |
| --- | --- | --- |
| Typing in a text field (frame time) | ≤ 33 ms (30 fps or better) | > 50 ms (under 20 fps) |
| Switching dashboard pages | ≤ 100 ms to the new page drawn | > 250 ms |
| Cold start to first frame | ≤ 2 s | > 4 s |
| Idle CPU (nothing changing) | ≈ 0 % (no redraws) | any steady redraw |
| Memory (RSS) | ≤ 250 MB | > 400 MB |

All pass: gpui. Any fail: the same spike in iced (tiny-skia renderer) runs next, and David
picks. In between: the spike reports which measure, and David decides whether it is good enough.

## Open questions

- Is the A0 bar above right? (The thresholds are a recommendation; if A0 lands in between,
  David decides.)

## Checklist

- [x] A0 gpui-in-VM spike, gpui source chosen (Zed gpui, git tag v1.30.2)
- [x] A1 settings schema
- [x] A2 haiiro-gpui kit
- [x] A3 appliance NixOS system
- [x] A4 ctl daemon
- [x] A5 updater + Discord
- [x] A6 setup app
- [x] A7 dashboard
- [x] A8 installer ISO
- [x] A9 CI
- [x] A10 end-to-end VM test (passes under TCG after the wave 3 fix pass)
- [x] A11 docs
- [x] A12 review (findings fixed on attic/wave3-fixes, merged)
- [ ] S1 kit screenshots
- [ ] S2 setup, PIN lock and dashboard screenshots
- [ ] S3 booted VM screenshots
