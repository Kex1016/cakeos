# cakeos-attic-setup

First-time setup of the CakeOS Attic appliance. On the installer ISO it runs fullscreen in
cage as root, drawn with the haiiro-gpui kit, and walks through eleven steps:

| step     | what it asks                                                                      |
| -------- | --------------------------------------------------------------------------------- |
| welcome  | what to have ready                                                                |
| disk     | the disk to erase, and a confirmation that everything on it goes                  |
| network  | DHCP or a static address, and the hostname                                        |
| storage  | the bucket (Hetzner preset or any S3 endpoint), its keys, and a test that lists it |
| restore  | a new cache, or a restore of the database from the Litestream backup in the bucket |
| attic    | the public URL, the cache name, retention, and the VPS proxy allowed on port 8080 |
| updates  | the Discord webhook for update alerts, with a test message                        |
| access   | SSH keys, and the dashboard PIN (6 to 32 digits, twice)                           |
| review   | everything at once; install opens a confirmation that names the disk              |
| install  | the stages as they run, with the last lines of output under them                  |
| done     | the substituter, the cache's public key and the CI push token, then reboot        |

Every step checks its own fields with the same validation the dashboard and `ctl` use
(`Settings::validate`, `Secrets::validate_for_attic`, `pin::check_format`), so a problem is
shown under the field it belongs to and the step will not go on until it is fixed.

## Running it

```text
cakeos-attic-setup                               the window (the ISO's cage session)
cakeos-attic-setup --answers answers.toml        the same install with no window
cakeos-attic-setup --demo [--step storage]       a pretend machine: nothing is read or written
cakeos-attic-setup --list-steps                  the step names
```

`--system <store path>` (or `$CAKEOS_ATTIC_SYSTEM`, or `system` in the answers) names the
appliance system to install. `--root` is where the target is mounted (default `/mnt`).

### Exit status

| status | window                                                              | `--answers`               |
| ------ | ------------------------------------------------------------------- | ------------------------- |
| 0      | reboot was asked for                                                | installed                 |
| 1      |                                                                     | the install failed        |
| 3      |                                                                     | the answers have problems |
| 10     | the person wants a shell                                            |                           |
| 11     | the Done values were written to `/run/cakeos-attic-setup/done.txt` (0600) for the console |  |

## Headless answers

```toml
disk = "/dev/vda"        # the disk to erase and install to
erase = true             # must be true: everything on the disk is erased
pin = "246810"           # dashboard PIN, 6 to 32 digits
restore = false          # true: restore the database from the Litestream backup
# restore_timestamp = "2026-12-01T04:00:00Z"
ci_token_days = 365      # 0: no CI push token
# system = "/nix/store/…-nixos-system-cakeos-attic-26.05"

[settings]               # settings.toml, the same schema (only what differs from the defaults)
storage = { endpoint = "https://fsn1.your-objectstorage.com", region = "fsn1", bucket = "attic" }
attic = { allowed_proxy = "10.0.0.2" }

[secrets]
s3_access_key_id = "…"
s3_secret_access_key = "…"
# discord_webhook_url = "https://discord.com/api/webhooks/…"
```

Progress goes to stderr, one line per stage and per line of output. The result goes to
stdout as `key = value` lines (`substituter`, `public_key`, `ci_token`), or as JSON with
`--json`. Problems with the answers print as `field: message`, one per line.

## What it does

1. **partition**: `umount -R <root>`, then `cakeos-attic-partition <disk>` (or
   `$CAKEOS_ATTIC_PARTITION`), which erases the disk and mounts it at `<root>` and
   `<root>/boot`.
2. **settings**: writes `settings.toml`, `secrets.env`, the token signing key and
   `pin.hash` under `<root>/var/lib/cakeos-attic/`.
3. **restore** (only when asked): `litestream restore -integrity-check quick` of atticd's
   database from the replica under `backup.prefix`.
4. **system**: `nixos-install --system <path> --root <root> --no-root-passwd
   --no-channel-copy`, with `TMPDIR=<root>/tmp` so Nix's scratch is on the target disk and
   not in the ISO's RAM.
5. **cache**: starts atticd on the target's state for a moment (loopback only), makes the
   cache (or finds the restored one), reads its public key and makes the CI push token.
   A failure here does not fail the install: the Done screen says first boot will do it.

After `system` and after `cache`, everything under `var/lib/cakeos-attic/atticd` is handed to
the `atticd` user, whose ids come from the installed system's `/etc/passwd` (setup writes the
database as root; the appliance runs atticd and Litestream as `atticd`).

Scratch files (the backup probe's Litestream config, atticd's config while the cache is
made) live in `/run/cakeos-attic-setup`, on the ISO's tmpfs.

The ISO has to provide, on `PATH`: `cakeos-attic-partition`, `nixos-install`, `lsblk`, `ip`,
`resolvectl`, `umount`, `systemctl`, `sync`, `openssl`, `curl`, `litestream`, and `atticd`
and `atticadm` (attic-server).

## Screenshots

`harness/shot.sh <binary> <out> [scales]` takes a picture of every step from `--demo`, in
headless cage on pixman, inside `../haiiro-gpui/harness/shell.nix`. `--demo-hold <stage>`
holds the install still at a stage and `--demo-fail <stage>` fails it there.

## Building

`package.nix` builds it from the appliance workspace; gpui's git dependencies take their
hashes from `../haiiro-gpui/nix/git-hashes.nix`.
