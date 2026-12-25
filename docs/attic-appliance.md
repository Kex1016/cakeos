# The Attic appliance

The Attic appliance is a small NixOS machine that runs David's binary cache (Attic, backed by an
S3 bucket) on a Proxmox VM. It serves the `cakeos` cache to CakeOS machines and receives the
pushes from CI. It has one NixOS system for every install, a setup app on the installer ISO, a
dashboard on its own console, and an updater that alerts Discord.

This page is the operator's guide: install, first-time setup, PIN reset, updates, rollback,
restore, key rotation and the CI secret. It describes only what is built and tested in the
repository. Items marked **not verified** have not been run on real hardware or against real
services yet (see the last section).

Terms used below:

- **ctl**: `cakeos-attic-ctl`, the root daemon. Everything privileged goes through it.
- **Settings**: `/var/lib/cakeos-attic/settings.toml`, the non-secret configuration.
- **Secrets**: `/var/lib/cakeos-attic/secrets.env`, 0600 root.
- **Cache**: the Attic cache, default name `cakeos`, public URL `https://attic.haiiro.moe/`.

## 1. Install on Proxmox

### VM settings

| Setting | Value |
| --- | --- |
| Machine | q35 |
| BIOS | OVMF (UEFI). The appliance is UEFI-only: the systemd-boot loader and the installer ISO have no BIOS path |
| CPU | 4 vCPU, type `host` (lavapipe needs AVX2 for the dashboard to render on the CPU) |
| Memory | 3 GiB |
| Disk | one 20 GiB VirtIO SCSI disk, `discard=on` |
| Network | VirtIO NIC |
| Display | VirtIO-GPU (2D). Do not add VirGL: the host has no GPU, and the dashboard renders on the CPU |
| Guest agent | QEMU Guest Agent on |

The dashboard lays itself out for 1280x800, which the kiosk session sets as the output mode.

### Boot the installer

1. Build or download the installer ISO, `cakeos-attic-installer.iso`. It is built from
   `nixosConfigurations.cakeos-attic-installer`:

   ```bash
   nix build .#nixosConfigurations.cakeos-attic-installer.config.system.build.isoImage
   ```

   The ISO embeds the appliance system, so it is large (about 1.8 GB). The release workflow is set
   up to build it too; that path has not run yet.
2. Upload the ISO to Proxmox, attach it as the CD-ROM, and boot the VM.
3. The ISO logs in as root on tty1 and starts the graphical setup app (cage, haiiro look). If the
   graphics do not start, the app falls back to a shell with a message. From the shell, run
   `cake-install-attic` to start it again.

### First-time setup

The setup app walks through these steps. Each step checks its own fields and shows the problem
beside the field.

| Step | What to enter | Defaults and notes |
| --- | --- | --- |
| Welcome | | |
| Disk | the one virtual disk; confirm the wipe | Partitions: `ATTIC-ESP` (vfat, `/boot`, 1 GiB) and `attic-root` (ext4, `/`). No swap: the appliance uses zram |
| Network | DHCP or static; hostname | Default hostname `cakeos-attic`. Static needs address, prefix, DNS and optionally a gateway |
| Storage | S3 endpoint, region, bucket, access key ID, secret key | A Hetzner region picker fills the endpoint and region. **Test** lists the bucket with the values typed in the form |
| Restore or new | restore from an existing backup, or start fresh | Looks for Litestream replicas in the bucket. See section 6 |
| Attic | public URL, cache name, retention, allowed proxy address | URL `https://attic.haiiro.moe/`, cache `cakeos`, retention 30 days (0 keeps everything), listen port 8080. The allowed proxy is the one address (IP or CIDR) allowed to reach port 8080: the VPS reverse proxy |
| Updates | Discord webhook (optional), **Send test** | Webhook must be a discord.com URL. Checks run hourly; the update check interval is 6 hours by default |
| Access | SSH public keys; dashboard PIN | Keys must be `type base64 [comment]`. The PIN is 6 or more digits, entered twice |
| Review | | Installing needs a confirmation that names the disk |
| Install | | Partitions, writes the settings and secrets, creates the cache, runs `nixos-install` |
| Done | | Shows the cache's public key, the `nix.conf` lines and the CI push token |

On the Done screen, copy the values or choose "show as text". The text is written to a 0600 file
on tmpfs and printed on the console, which is easier to copy through the Proxmox noVNC console.
Save the push token somewhere safe: it is the value for the `ATTIC_TOKEN` secret (section 8).
Then detach the ISO and reboot.

Setup writes these files before the reboot:

- `/var/lib/cakeos-attic/settings.toml` (0644)
- `/var/lib/cakeos-attic/secrets.env` (0600)
- `/var/lib/cakeos-attic/pin.hash` (0600, argon2id)
- the RS256 token signing key, inside `secrets.env`

Setup can also run headless from an answers file, `cakeos-attic-setup --answers answers.toml`
(or `cake-install-attic --answers answers.toml` on the ISO). The example is
`attic-appliance/A6/examples/answers.toml` in the project files. This is what the VM test uses.

### After the reboot

- The console shows the dashboard's PIN lock screen. Enter the PIN you set.
- The appliance's own `cakeos-attic-bootstrap` service creates the cache if setup did not already
  do so, writes `attic.public_key` into the settings, and re-renders `nix.conf`. It is idempotent.
- SSH is root only, keys only. Passwords are never accepted, and there is no console password.

## 2. The dashboard

The dashboard is `cakeos-attic-dash`, started by cage on tty1 as the unprivileged `attic-kiosk`
user. It locks after 5 idle minutes (`ui.idle_lock_minutes`) and on every boot. Its pages:

- **Status**: serving state, bucket size and paths, last push, uptime, units, disk, the
  substituter and public key, and ctl's problem list.
- **Settings**: every setup field, in seven sections. **Apply** calls `settings.apply`, which
  re-renders the config and restarts only what changed. **Check** is a dry run. Secret fields are
  never shown: an empty secret field keeps the saved value.
- **Tokens**: list tokens, make a pull token (7 days to 2 years), and rotate the signing key
  (section 7). Push tokens are made over SSH only (section 8).
- **Backups**: Litestream status and lag, and **restore**, which asks you to type the cache name.
- **Updates**: the available build, what changed, and the actions in section 4 and 5.
- **Power**: restart, shut down, lock.

Every page has an activity log and the update widget.

## 3. PIN reset over SSH

The PIN is only a guard on the console, so SSH root is full admin and does not need the PIN.

To change the PIN, use the dashboard's Settings → Access → **change the pin** (it needs the current
PIN). To reset a forgotten PIN, log in over SSH as root and run:

```bash
cakeos-attic-ctl pin reset
```

On a terminal it asks for the new PIN twice. From stdin it reads one line. A reset clears the
failure counter and closes every open dashboard session.

Failed PIN attempts back off: the first two are free, then the delay grows from 5 s, 10 s and 20 s
up to 15 minutes. The counter is stored in `/var/lib/cakeos-attic/ctl/pin-guard.json`, so a reboot
does not clear it. A damaged counter counts as three misses.

## 4. Updates and Discord alerts

Updates are manual. Nothing is applied automatically, and the appliance has no `autoUpgrade`.

1. CI builds the appliance system and publishes `appliance.json` (the commit, the store path, the
   date, the changed packages and whether the kernel changed) to the rolling `attic-appliance`
   release. That job pushes the build to the cache, and it needs the `ATTIC_TOKEN` secret
   (section 8).
2. On the appliance, `cakeos-attic-update.timer` runs hourly and the updater checks the manifest
   every `updates.check_interval_hours` (6 by default). A new store path posts one Discord embed:
   version, changed packages, "reboot needed" when the kernel changed, and a link to the commit.
   The embed is posted once per store path. If Discord is down, the path is retried on the next run.
3. A reminder is posted again every `updates.reminder_after_days` (7 by default) while the update is
   still not applied.

The updater alerts only with a webhook set. Adding a webhook later still alerts for an update that
is already pending.

To test the webhook, use Settings → Updates → **Send test**, or:

```bash
cakeos-attic-ctl update test-discord
```

### Applying an update

Apply it from the dashboard's Updates page (**apply now**, or **apply at next reboot**) or over SSH:

```bash
cakeos-attic-ctl update status
cakeos-attic-ctl update check                 # look now; the dashboard's "check now" does the same
cakeos-attic-ctl update apply --mode auto     # or --mode switch | boot
```

- `auto` uses `boot` when the kernel, initrd or kernel modules differ from the running system, and
  `switch` otherwise. A kernel change is applied at the next reboot.
- `boot` means "apply at next reboot". Reboot with `cakeos-attic-ctl reboot` or the dashboard.
- Apply realises the path from the state file, checks its signature, sets the system profile and
  switches. The result is posted to Discord and recorded in the state file.
- ctl refuses to apply until the cache bootstrap has run: there is no public key to check against.
  It also refuses a system that lacks the appliance marker.

## 5. Rollback

```bash
cakeos-attic-ctl generations                   # or the dashboard's Updates page
cakeos-attic-ctl update rollback --mode auto   # or --mode switch | boot
```

Rollback goes back to the previous system generation, the same way apply does. A rollback leaves
the manifest unchanged, so the same update shows as available again. It is not announced a second
time, but the reminder still applies.

Garbage collection keeps the last five system generations, so the previous generation that
rollback needs is kept.

### Going back to an older system

`cakeos-attic-update apply` refuses a system that is older than the one running, because the
nixpkgs it was built from is older. To install it anyway, run `cakeos-attic-update apply --allow-downgrade`.
Rollback is a separate path; this check is not part of it.

## 6. Restore from the S3 backup

The database is replicated to the bucket by Litestream, under `backup.prefix`
(default `litestream/atticd`). A restore brings back the cache, including the cache's signing key,
which lives in the database.

Two ways to restore:

- **During setup**: choose "Restore" on the Restore or new step. Setup lists the replicas, restores
  the newest one with an integrity check, and then reports that it found the cache.
- **On an installed appliance**: from the dashboard's Backups page, or over SSH:

  ```bash
  cakeos-attic-ctl backup status
  cakeos-attic-ctl backup restore --confirm cakeos
  cakeos-attic-ctl backup restore --confirm cakeos --timestamp <T>
  ```

  `--confirm` must be the cache name, typed. The old database is kept in
  `/var/lib/cakeos-attic/atticd/pre-restore-<time>/` and is never deleted. ctl re-reads the public
  key and reports `public_key_changed` if it differs.

**The RS256 token key is not in the backup.** It is in `secrets.env`, and Litestream only
replicates the database. After a restore onto a new install, the existing CI tokens stop working
unless the key is the same. Make a new push token after a restore, and update `ATTIC_TOKEN`
(section 8).

Litestream lag is the age of the newest file in the bucket. With no writes, the lag grows even
though nothing is missing. Compare `local_txid` with `remote_txid` in `backup status` to see whether
the replica is current.

## 7. Rotate keys and tokens

Tokens cannot be revoked one at a time: atticd keeps no list of issued tokens. Revoking means
rotating the RS256 signing key, which revokes every token.

```bash
cakeos-attic-ctl token list
cakeos-attic-ctl token rotate-key --confirm cakeos     # revokes every token
cakeos-attic-ctl token make --subject ci --push --days 365
```

After a rotation, make a new CI push token and update the `ATTIC_TOKEN` secret (section 8).

The cache's own signing key (its public key) is not rotated by these commands, and no command for
that is in the repository. Rotating it would change the public key that every CakeOS machine trusts
through `nix.conf`.

## 8. The `ATTIC_TOKEN` repository secret

CI pushes the appliance to the cache with a push token. It must be a repository secret named
`ATTIC_TOKEN` on `Kex1016/cakeos` (Settings → Secrets and variables → Actions).

- Use the push token from the setup Done screen, or make one with
  `cakeos-attic-ctl token make --subject ci --push` over SSH as root. The dashboard only makes
  pull tokens; ctl refuses a push token to anyone but root.
- **A push token is root on the appliance.** The appliance installs an update because the cache
  signed it, and the cache signs whatever a push token uploads. Keep it in the repository secret
  only, never on a desktop, and rotate the signing key (section 7) if it may have leaked.
- Without the secret, `flake-update.yml` still builds the appliance, but it neither pushes nor
  publishes `appliance.json`. It prints a warning instead.
- Set it again after a key rotation (section 7) or a restore onto a new install (section 6).

This secret is not set yet. David has to add it.

## 9. Where things are on the appliance

| Path | What |
| --- | --- |
| `/var/lib/cakeos-attic/settings.toml` | settings (0644) |
| `/var/lib/cakeos-attic/secrets.env` | S3 keys, RS256 token secret, Discord webhook (0600) |
| `/var/lib/cakeos-attic/pin.hash` | the dashboard PIN hash (0600) |
| `/var/lib/cakeos-attic/atticd/` | the SQLite database (atticd's user owns it) |
| `/var/lib/cakeos-attic/update-state.json` | what the last update check found (0644, no secrets) |
| `/run/cakeos-attic/` | rendered configs, rebuilt on every boot and on Apply |
| the journal | `journalctl -u cakeos-attic-ctl`, `journalctl -u atticd`, `journalctl -u litestream` |

The cage log is in the user's session, so read it with `journalctl -t cage`, not `-u cage-tty1`.

Slow uploads or `Connection pool timed out` in atticd's journal mean a slow database query, since
atticd has a single database connection. Each start of atticd adds the two indexes that keep
uploads fast (`systems/attic/atticd.nix`); a failure there shows in `journalctl -u atticd`.

Firewall: port 8080 accepts only the allowed proxy address. SSH on port 22 is open to everyone,
since keys are the only way in. The NixOS firewall is off, because the rendered nftables table
replaces it.

## 10. Not verified yet

These parts are built and tested in the repository, but have not been run as described here:

- **A real Proxmox install.** The installer ISO was booted in QEMU under OVMF (TCG, no KVM), and the
  installed disk booted to a login. The Proxmox VM itself has not been created from these settings.
- **The graphical setup app on the ISO.** The app was tested headless with fake partitioning and
  `nixos-install`, and screenshots were taken from a headless cage session. The app on the real
  ISO has not been run.
- **Hetzner Object Storage** and **a real Discord webhook.** Only local MinIO/Garage and the URL
  shape were tested.
- **Apply and rollback against a booted system with a real cache.** The unit tests used a fake
  system, and the VM test covers part of the path.
- **Mouse input** in the dashboard and setup app. Only keyboard input was driven headless.
- **The release workflow building the ISO and the appliance.** Set up, not yet run.
- **The `ATTIC_TOKEN` secret** (section 8). Not added yet.
