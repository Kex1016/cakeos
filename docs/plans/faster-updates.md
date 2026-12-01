# Plan: faster updates

Status: **draft, under discussion.** Update this file by PR as decisions are made.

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
   - Attic (self-hosted) or a plain S3/R2 bucket: no quota, but a server to run.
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

Do 2, then 1 + 5, in that order:

1. **Kernel gate in `flake-update`** (option 2). Small change to `.github/flake-update/update.sh`;
   ends the multi-hour kernel builds on its own.
2. **CakeOS Cachix cache** (option 1), filled by `flake-update` for every `gen-presets/`
   desktop with all groups on, and the `cachyos` kernel variant. Add it to `substituters.nix`
   (installer and installed systems; `update-cakeos` already passes the target config's
   caches to `nixos-rebuild`).
3. **Commit only after the push** (option 5), so a machine never sees an uncached update.
4. Decide on lantian's cache (option 3) separately.

Expected result: a normal update downloads instead of compiling. Remaining local builds are
per-machine config files and anything a machine's own `gen/` adds (e.g. NVIDIA modules for a
CachyOS kernel).

## Open questions

- Which kernel and GPU does the machine that hits this run? If it is `cachyos` with NVIDIA,
  the NVIDIA module is a local build on every kernel bump even with all of the above; CI could
  build it too if a preset carries that hardware.
- Cachix (needs a `CACHIX_AUTH_TOKEN` repo secret and a cache name) or self-hosted Attic?
- Trust `cache.lantian.pub` again, or stay on the xinux mirror behind the gate?

## Checklist

- [ ] Kernel narinfo gate in `update.sh`
- [ ] Create the cache and add its secret
- [ ] Build + push step in `flake-update.yml`
- [ ] Add the cache to `modules/cakeos/substituters.nix`
- [ ] Commit the lock only after the push
- [ ] Decide on lantian's cache
- [ ] Measure an update with Steam + kernel changes before/after
