# G9 run 2: after the first fixes, David's PC (2026-12-10)

hecate `native/steam-gamescope` @ `089f571`, system activated with `nixos-rebuild test
--override-input hecate ...` (so the FHS helpers were in), `hecate-steam` from `nix shell`.
Screenshot of the Steam window: project files `native-shell/G9/run2-steam-upscaled.png`.

| Step | Result | Evidence |
| --- | --- | --- |
| 2 Helpers in Steam's FHS | Pass: all nine at `/usr/bin/steamos-polkit-helpers/`, both firmware helpers exit 0 | `fhs.txt` |
| 3 Output choice | Pass: focus on DP-2 opened on DP-2 at 1080x1920; focus on DP-1 opened on DP-1 at 2560x1080 | `start-*.txt` |
| 4 Performance overlay | Pass: mangoapp runs (started by gamescope), Steam wrote `preset=2`, the overlay shows | `overlay-194840.txt`, David |
| 4 Frame limit | **Fail**: 30 or half rate does not change the game's FPS | David |
| 5 Check for updates | Pass: no popup; Steam ran `jupiter-biosupdate check` and `jupiter-dock-updater --check`, both "nothing to update" | `shims.txt` |
| Window look | **Fail**: Steam's UI looks upscaled (pixelated) and does not fill the window, black margin on every side (about 4%) | screenshot, David |

hecate scans the gamescope buffer out directly (`direct_scanout: true`, window 2560x1080
fullscreen), so the scaling and the margin are inside gamescope's own image, not hecate's.

Analysis and fixes: [`../../../handbacks/G9.md`](../../../handbacks/G9.md), "Run 2".
