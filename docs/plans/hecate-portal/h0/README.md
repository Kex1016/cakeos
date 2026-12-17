# H0: David's PC checks

One script, `run.sh`, about 15 minutes in total (a minute of automatic checks, then four short
things you do by hand). It answers the plan's open facts about your machine:

| Step | Answers | Used by |
| --- | --- | --- |
| `sys`, `gpu` | session type, outputs, amdgpu `gpu_metrics` revision and sysfs, DRM fdinfo keys | M1 (Wisp), P0 |
| `dmabuf` | formats and modifiers of each output's scanout planes, the linux-dmabuf globals | P0, P1a, C1 |
| `va` | which VA-API encoders (H.264, HEVC, AV1) and decoders the GPU has | C2 (Memento), V3 |
| `net` | Wi-Fi and Bluetooth chips, drivers, controller features, paired device types | W1, W2 |
| `hwdec` | `mpv --hwdec=vaapi` on 4K HEVC and AV1: dropped frames, CPU time, GPU load | V0, V3 |
| `usb` | whether polkit lets your session mount a stick without a password | S1, T2 |
| `portals` | every portal call Zen, Discord, OBS and Steam make today | P2 to P4, F3 |
| `btpair` | whether a PIN/passkey device pairs today (expected: no, there is no agent) | W1 |

## Steps

1. Get the script (any terminal, nushell is fine, it starts bash itself):

   ```
   cd ~/cakeos/docs/plans/hecate-portal/h0     # or wherever your checkout is
   git pull                                    # branch plan/hecate-portal
   ```

2. Optional but better: pick two **real** 4K clips, one HEVC and one AV1, ideally 60 fps and 10 bit
   if you have them. Without them the script makes synthetic test patterns, which decode far
   more easily than real footage.

3. Run it in a normal terminal on the hecate desktop (not over SSH: mpv opens a window, and the
   portal step needs your session bus):

   ```
   bash run.sh --hevc ~/Videos/some-4k.hevc.mp4 --av1 ~/Videos/some-4k.av1.mkv
   ```

   Leave the two flags out for the synthetic clips. `--skip btpair` or `--only usb,portals`
   run part of it; `--no-sudo` skips the sudo the Bluetooth step uses.

4. It prints what it is doing. The parts that need you:
   - **hwdec**: three mpv windows per clip open for 10 s each. Just let them play.
   - **usb**: plug a stick in when asked (it mounts it read-only for a second, then unmounts).
   - **portals**: leave the script waiting and use Zen (a file upload, a Save as, a screen
     share), Discord (Go Live), OBS (a PipeWire screen and window source) and Steam (Remote
     Play or a screenshot). Skip what you don't use. Press Enter in the script when done.
   - **btpair**: try to pair a device that needs a PIN or passkey from the quick panel. A phone
     works. It should fail today; the log shows why.
   - A few one-line questions at the end.

5. It ends with `~/h0-results-<time>.tar.gz`. Send that file back in this thread. Home path,
   host name and the last half of every MAC address are masked in the files, but
   `portal-calls.txt` can still hold file names and window titles: skim it first if that
   matters to you. Nothing is uploaded by the script.

Needs: `nix` with flakes for tools that aren't installed (vainfo, drm_info, wayland-info, mpv,
ffmpeg), and network for that. `sudo` only in the Bluetooth step.

The report goes in `../results/H0.md`, written from what you send.
