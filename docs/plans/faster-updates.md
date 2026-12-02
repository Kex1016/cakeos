# Plan: faster updates

Status: **draft, under discussion.** Decided so far: the cache is a self-hosted Attic on
S3-compatible storage, running as a Proxmox VM installed from its own ISO (2026-12-02); the machine that hits this runs the CachyOS kernel on an
AMD RX 7600 (in-tree `amdgpu`, so no out-of-tree GPU module to build); lantian's cache is used
by CI only (see below). Update this file by PR as decisions are made.

Updates that touch Steam or the kernel take from 30 minutes to several hours on a CakeOS
machine. This plan records why, and what we intend to do about it.

## What gets built today

Measured on 2026-12-01 with a dry run of the `hecate` preset (every package group on) with
`cakeos.kernel = "cachyos"`, at cakeos `a71c419`:

- 3,166 paths come from binary caches (11.2 GiB download).
- 777 derivations are built on the machine. Most are config files, unit files and wrappers
  that take seconds. The ones that compile real code are:

| What | Why it isn't cached | Rebuilt when |
| --- | --- | --- |
| Millennium (`millennium-32`, `millennium-64`, the bun frontend deps, an i686 `minizip-ng`) | `pkgs.millennium-steam` comes from the Millennium overlay and is built against *our* nixpkgs; no cache carries that | every nixpkgs bump, i.e. almost every `chore(flake)` commit |
| Steam's FHS env (`steam-*-fhsenv-rootfs`, `steam-run`, `steam-gamescope`) | it wraps Millennium | same as Millennium; cheap on its own |
| hecate, hecate-shell, hecate-greetd | our own code, `follows` our nixpkgs, no cache | every hecate/greetd or nixpkgs bump |
| XIVLauncher and its NuGet deps, OBS wrapper, unfree repacks (IntelliJ, GitKraken, Plexamp, Synology Drive) | unfree or NuGet-fetched, Hydra doesn't build them | nixpkgs bumps |
| CachyOS kernel modules tree, initrd | per-system aggregation | kernel bumps; cheap |

Timings on a 4-core, 16 GiB cloud VM: hecate + hecate-greetd from a warm nixpkgs took 6 min.
Millennium couldn't be timed there (its bun dependency fetch fails behind that VM's TLS proxy).

The CachyOS kernel itself (`linux-cachyos-latest`) was **fetched**, not built: at this lock
`cache.xinux.uz` has it. The `latest` and `lts` kernels always come from `cache.nixos.org`
(nixos-unstable only advances once Hydra has built them).

### Why a kernel update can take hours

- `nix-cachyos-kernel` is locked to its `release` branch with `overlays.pinned`. Good: the
  kernel derivation depends on that repo's own nixpkgs pin, not ours, so our nixpkgs bumps
  never rebuild it.
- The `release` branch only promises the kernel is in **lantian's** cache
  (`cache.lantian.pub/lantian`). CakeOS uses `cache.xinux.uz`, a third-party mirror of it.
  When the mirror lags behind `release`, the kernel is a cache miss and gets compiled from
  source on the machine: that is the multi-hour case.
- `flake-update.yml` runs on every push to main and on every hecate/greetd dispatch, so it
  regularly locks a kernel minutes after it reached `release`, which is exactly when the
  mirror is most likely to lag.
- The mirror is also slow when it does hit: ~3 s per narinfo lookup and uncompressed NARs at
  ~5 MB/s (the modules NAR is 160 MB). lantian's own cache answered in 0.7 s and served the
  same NAR zstd-compressed at ~30 MB/s.
- Out-of-tree modules (NVIDIA, ZFS, v4l2loopback) built for the CachyOS kernel are never
  cached by anyone we use. CakeOS itself adds none, but a machine's `gen/` hardware config can.

### Why a Steam update is slow

Millennium compiles a 32-bit and a 64-bit C++ library plus a TypeScript frontend, and it
recompiles whenever stdenv changes, which is every nixpkgs bump. Nothing caches it. Its
input is pinned (`e5b6833`, see `flake.nix`), so the Millennium *source* rarely changes; it is
nixpkgs that keeps invalidating it.

## Options considered

1. **A CakeOS binary cache filled by CI.** After `flake-update` locks new inputs, CI builds
   what every machine would otherwise build locally and pushes it to a cache that
   `modules/cakeos/substituters.nix` lists. Covers Millennium, hecate, greetd and the
   unfree/NuGet packages in one go.
   - Cachix: free for public caches (5 GiB, LRU), a `cachix/cachix-action` step and one
     secret. Only our own builds need pushing (paths already on cache.nixos.org can be
     filtered out), so the quota should hold.
   - Attic (self-hosted) on an S3-compatible bucket: no quota, deduplicated, but a server to
     run. **Chosen** (see Attic design).
   - garnix: builds flake outputs automatically, but `nixosConfigurations.cakeos` can't
     evaluate without `gen/`, so it would need a dedicated output; less control.
   - hecate's own CI already builds hecate on every master push, but against hecate's
     nixpkgs lock, which differs from cakeos's (`follows`), so those store paths would never
     match. The cache has to be filled from cakeos's lock.
2. **Only lock a kernel the cache already has.** Before committing a new lock, `update.sh`
   evaluates the CachyOS kernel's out path and checks its narinfo on the caches CakeOS uses.
   If it's missing, keep the previous `nix-cachyos-kernel` revision this round (the next
   scheduled or dispatched run picks it up). No infrastructure; removes the multi-hour case.
3. **Switch back to (or add) lantian's own cache.** It is the cache `release` is defined
   against, faster, and compressed. CakeOS dropped it after it was compromised (see the
   comment in `scripts/update-cakeos`); upstream's README now lists `cache.lantian.pub` with key
   `lantian:WVGO7vsRMSEN+h7Lp7kv6SAmrkEXgUGbbXm7jMDjBuQ=`. Whether to trust it again is a
   judgment call.
4. **Build the kernel in CI and push it to our cache.** A CachyOS kernel on a 4-core GitHub
   runner is an estimated 1 to 2 hours (not measured): within the 6 hour job limit, but option 2 makes it
   unnecessary in the normal case.
5. **Commit the lock only after CI has built and pushed.** Fold 1 into `update.sh`: update,
   build every preset, push, then commit. Every commit on main is then already cached, so
   `update-cakeos check` never offers an update the machine would have to compile.
6. **Default to the stock kernel.** `latest` is always cached. It is already the installer
   default; this only matters for machines that chose `cachyos`.
7. **Remote builder / `--build-host`.** Offload builds to a faster machine. Helps one person
   with a spare box, not CakeOS in general; not pursued.
8. **Decouple Millennium from our nixpkgs** (build it from the Millennium flake's own
   nixpkgs). Stops nixpkgs bumps from rebuilding it but adds a second glibc closure to Steam,
   and the cache in option 1 solves the same thing without that cost. Not pursued.

## Recommendation

1. **Kernel gate in `flake-update`** (option 2). Small change to `.github/flake-update/update.sh`;
   ends the multi-hour kernel builds on its own, before any infrastructure exists.
2. **A CakeOS Attic cache on S3-compatible storage** (option 1, design below), filled by
   `flake-update` for every `gen-presets/` desktop with all groups on, with both the `latest`
   and `cachyos` kernels. Once the CachyOS kernel is in our own cache, machines no longer need
   the slow xinux mirror at all: only CI talks to the upstream kernel caches.
3. **Commit only after the push** (option 5), so a machine never sees an uncached update.
4. **lantian's cache in CI only** (option 3), see below.

Expected result: a normal update downloads instead of compiling. Remaining local builds are
per-machine config files and anything a machine's own `gen/` adds (e.g. NVIDIA modules for a
CachyOS kernel).

## Attic design

[Attic](https://github.com/zhaofengli/attic) is a self-hosted Nix binary cache server
(`atticd`) with a client (`attic`). It splits NARs into content-defined chunks, deduplicates
them across store paths and compresses them with zstd, so consecutive builds of the same
package (each nixpkgs bump's Millennium, each kernel's modules tree) mostly share chunks and
cost little extra storage. It signs paths with a per-cache key held by the server.

### Pieces

```
GitHub Actions (flake-update)          atticd (small NixOS host)          S3-compatible bucket
  build presets + kernels  ── push ──▶  metadata DB (SQLite/Postgres) ──▶  NAR chunks
                                        signing key per cache
CakeOS machines / installer ISO  ◀── pull (public, signed narinfo + NARs) ──
```

- **Storage**: the `[storage]` section of `atticd`'s config with `type = "s3"`, `bucket`,
  `region` and `endpoint`; credentials come from `AWS_ACCESS_KEY_ID` /
  `AWS_SECRET_ACCESS_KEY` in the service's environment file, never from Nix.
- **Database**: holds which chunks make up which NAR, plus each cache's signing key. Without
  it the bucket is unusable, so it needs a backup. SQLite on the host is enough at this size,
  replicated to the same bucket (e.g. Litestream) or snapshotted daily; Postgres only if the
  host is meant to be disposable.
- **Server**: nixpkgs has a `services.atticd` NixOS module. The host needs a public HTTPS
  name (e.g. `cache.haiiro.moe`) behind a reverse proxy, and the server's JWT secret
  (`ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64`) in its environment file. Downloads go through
  `atticd` (it reassembles chunks), so the host's bandwidth is what machines see.

### Where the bucket lives

| Option | Fit | Notes |
| --- | --- | --- |
| Cloudflare R2 | **recommended** | No egress fees, which matters because every machine update reads from it; 10 GB free, then cheap per GB. Endpoint `https://<account>.r2.cloudflarestorage.com`, region `auto`. |
| Backblaze B2 | good | 10 GB free, cheapest per GB; free egress up to a multiple of what's stored. Endpoint `https://s3.<region>.backblazeb2.com`. |
| Garage (self-hosted) | good if there are spare disks | Lightweight S3-compatible store built for a few nodes in different places; a real "pool" across your own machines, no third party. More to run. |
| MinIO (self-hosted) | not recommended | Works with Attic, but its community edition has been scaled back; Garage is the lighter self-hosted choice. |

Expected size: the paths that are ours to cache (Millennium, hecate, greetd, XIVLauncher,
kernel + modules, config) are a few hundred MB per update before deduplication. A 30-day
retention (`attic cache configure cakeos --retention-period 30d`, with `atticd`'s garbage
collection on) should keep it well under 10 GB.

### Where `atticd` runs: a Proxmox VM from its own ISO

Decided 2026-12-02: `atticd` runs as a VM on David's Proxmox host, installed from a
separate cache-server ISO that this repo builds, by hand and in GitHub Actions.

**Flake outputs** (new, beside `installer`; nothing in `modules/desktops/` changes, so the
desktop installer's menu is unaffected):

- `nixosConfigurations.cache-server`: headless NixOS with `services.atticd`, a reverse proxy
  and SSH. No desktop, no `gen/`: everything machine-specific is either in this repo or a
  secret on the VM's disk (below), so it evaluates from a fresh clone and CI can check it.
  It reuses `modules/system/core/vm-guest.nix` with `cakeos.virtualMachine = "qemu"`
  (qemu-guest-agent).
- `nixosConfigurations.cache-server-installer`: a minimal ISO
  (`installation-cd-minimal.nix`) whose tty1 runs a short install script: confirm, partition
  the one disk with a small disko layout, `nixos-install --flake /etc/cakeos#cache-server`
  (the flake is embedded like the desktop ISO's), reboot. No TUI, no questions beyond the
  confirmation.
- Built with `nix build .#nixosConfigurations.cache-server-installer.config.system.build.isoImage`;
  `build-installer.sh` and `build-vm.sh` get a `cache-server` target for a local QEMU test.

**Actions**: `release.yml` builds both ISOs and attaches both to the release
(`cakeos-*.iso` and `cakeos-cache-server-*.iso`). `flake-update`'s evaluation step also
evaluates `cache-server`, so a lock bump that breaks it isn't committed.

**The ISO is public, so it carries no secrets.** After the first boot, over SSH (David's
public key is in the config; public keys are fine in the repo):

| Secret | Where | How it gets there |
| --- | --- | --- |
| S3 access key + secret | `/var/lib/atticd/env` (root-only), `EnvironmentFile` of atticd | pasted once over SSH |
| atticd JWT secret (`ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64`) | same file | generated on first boot by a oneshot unit if missing |
| Cache signing key | atticd's SQLite DB | created by `attic cache create`; backed up with the DB |
| CI push token | GitHub repo secret `ATTIC_TOKEN` | made once with `atticd-atticadm make-token` |

Everything that must survive is under `/var/lib/atticd`: the env file and the SQLite DB.
Losing the DB loses the signing key (machines would need a new public key) and makes the
bucket's chunks unreadable, so it is backed up twice:

- **Litestream** replicates the SQLite DB continuously to a prefix of the same bucket; restore
  is `litestream restore` on a fresh VM.
- **Proxmox's own backups** (`vzdump`, scheduled in the Proxmox UI) of the whole VM.

**Proxmox VM settings** (written into the plan so the install is repeatable):

- OVMF (UEFI) or SeaBIOS both work; q35 machine type.
- 2 vCPU, 2 GiB RAM, one 20 GiB disk on VirtIO SCSI (`discard=on`). SQLite and the env file
  are small; NAR chunks live in the bucket, not on this disk.
- VirtIO network; QEMU Guest Agent enabled in the VM's Options (the config runs the agent),
  so Proxmox can show the IP and shut it down cleanly.
- Boot the cache-server ISO once, let it install, remove the ISO.

**Getting HTTPS to it from the internet**: machines anywhere must reach the cache. Two ways,
to pick when building it:

- **Cloudflare Tunnel** (`cloudflared` on the VM): no open ports at home, TLS at Cloudflare.
  Fits R2 well. Large NAR downloads through a tunnel are subject to Cloudflare's terms for
  non-web content; fine at this scale but worth knowing.
- **Port forward 443 + Caddy with ACME** on the VM: direct, needs a stable public IP or
  dynamic DNS.

Either way, downloads come out of the home connection's upload bandwidth, since atticd
streams NARs through itself. That's the trade-off of hosting at home; a cheap VPS running the
same `cache-server` config is the escape hatch if it turns out too slow.

**Updates**: `system.autoUpgrade` pointed at `github:Kex1016/cakeos#cache-server`, weekly,
`allowReboot` at night. It builds little (atticd, Litestream and the proxy are on
cache.nixos.org).

### How CI pushes

In `flake-update.yml`, after `update.sh` has updated the lock and evaluated the presets:

1. Build each `gen-presets/` desktop's `config.system.build.toplevel`, plus
   `boot.kernelPackages.kernel` for `latest` and `cachyos`. The CachyOS kernel is fetched from
   upstream's caches when they have it; if none has it, the kernel gate keeps the old revision.
2. `attic login cakeos https://cache.haiiro.moe "$ATTIC_TOKEN"` and
   `attic push cakeos <result paths>`. Attic skips paths an upstream cache already has
   (cache.nixos.org by default), so only our own builds are uploaded.
3. Commit `flake.lock` only after the push has succeeded.

`ATTIC_TOKEN` is a repository secret: a token from `atticd-atticadm make-token` scoped to
push and pull on the `cakeos` cache only, with an expiry (a year, say) noted in this file.
Disk on the GitHub runner is tight with all presets built; the job frees space the way
hecate's CI does, and can build presets one at a time and push in between.

**Licensing**: the cache is public, so it must not redistribute unfree packages whose
licences forbid it (IntelliJ IDEA, GitKraken, Plexamp, Synology Drive). They are
downloads, not compiles, so excluding them from the push costs machines nothing.
The push step filters out paths whose package isn't redistributable.

### Can the whole build be cached?

Yes, everything except the last few seconds of it:

- Every store path a machine would compile comes from a cache: cache.nixos.org for what
  Hydra builds, ours for the rest (Millennium, hecate, greetd, XIVLauncher, the CachyOS
  kernel and its modules tree). CI builds the full system closure of each preset, so all of
  it is either already upstream or pushed by the step above.
- What stays local is what depends on the machine's own `gen/`: the hostname, user, hashed
  passwords and hardware config end up in `/etc` files, unit files, the activation script
  and the final `nixos-system-*` derivation. These are text files and symlink farms; they
  take seconds. They can't be cached because `gen/` never leaves the machine.
- A machine only hits the cache for packages its options share with a preset. Presets turn
  on every package group, so any group choice is covered. Hardware that pulls in its own
  kernel modules would miss (NVIDIA, ZFS); the RX 7600 uses in-tree `amdgpu` and firmware
  from cache.nixos.org, so it needs nothing extra.

### Do we still need lantian's cache?

Machines don't: once our cache has the CachyOS kernel, they only trust our key and
cache.nixos.org, and the xinux mirror can go from their config too.

CI does still need *a* source for each new kernel, because building it on a GitHub runner
takes an estimated 1 to 2 hours and may not fit the runner's disk. The order for CI:

1. `cache.lantian.pub/lantian`: what the `release` branch is defined against, so it always has
   the locked kernel; fast and compressed.
2. `cache.xinux.uz`: the mirror, as a fallback.
3. Neither has it: the kernel gate keeps the previous revision for this run.

Trusting lantian in CI adds no trust we don't already place: xinux mirrors lantian's builds,
so a bad kernel there would reach us through xinux too. What changes is only who signs for it
towards machines (our Attic key after the push). Recommendation: **use lantian in CI only,
xinux as fallback, neither on machines.** If lantian's key is ever reported compromised
again, removing it from the workflow is a one-line change.

### How machines pull and verify

- The cache is created public (`attic cache create cakeos --public`), so machines pull
  without a token. `attic cache info cakeos` prints its substituter URL and public key.
- `modules/cakeos/substituters.nix` adds `https://cache.haiiro.moe/cakeos` and its key
  (`cakeos:...`) to `substituters`, `trusted-substituters` and `trusted-public-keys`. That
  file is shared with the installer ISO, so installs use it too, and `update-cakeos` already
  passes the target config's caches to `nixos-rebuild`, so the first update after the change
  pulls from it.
- Nix only accepts a path from the cache if its narinfo is signed by a key in
  `trusted-public-keys`; an unsigned or wrongly signed path is refused. The private key never
  leaves `atticd`'s database.
- Once the CachyOS kernel is served from our cache, the `cache.xinux.uz` entries in
  `systems/cakeos/configuration.nix` and `backend.sh` can go (machines keep a fallback in
  cache.nixos.org for everything else).
- If the cache is down, Nix falls back to building (the existing short
  `connect-timeout` keeps that from hanging).

## Open questions

- R2, B2 or a self-hosted Garage pool for the bucket?
- Hostname for the cache (`cache.haiiro.moe` is a placeholder).
- Cloudflare Tunnel or a port forward?

## Checklist

- [ ] Kernel narinfo gate in `update.sh`
- [ ] Pick the bucket provider and create the bucket + access keys
- [ ] `cache-server` NixOS config (atticd, proxy, Litestream, first-boot JWT secret)
- [ ] `cache-server-installer` ISO + `build-installer.sh`/`build-vm.sh` targets
- [ ] Both ISOs in `release.yml`; `cache-server` in flake-update's evaluation
- [ ] Install the VM on Proxmox, add the S3 env file, set up vzdump
- [ ] Tunnel or port forward + hostname
- [ ] Create the `cakeos` cache (public, 30-day retention) and a CI push token
- [ ] Build + push step in `flake-update.yml`, with the unfree filter
- [ ] Add the cache to `modules/cakeos/substituters.nix`
- [ ] Commit the lock only after the push
- [ ] Drop `cache.xinux.uz` from machines once the kernel comes from our cache
- [x] Decide on lantian's cache: CI only, xinux as fallback
- [ ] Add lantian + xinux to the CI job's substituters
- [ ] Measure an update with Steam + kernel changes before/after
