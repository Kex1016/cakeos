# G9 run 3: after `65845ed`, David's PC (2026-12-10)

hecate `native/steam-gamescope` @ `65845ed`, system activated with `nixos-rebuild test
--override-input hecate ...` (FHS helpers and gamescope's WSI layer in), `hecate-steam` from
`nix shell`. David's report: "All works."

| Step | Result | Evidence |
| --- | --- | --- |
| 2 Window look | Pass: Steam's UI fills DP-1 and is sharp (no upscaling, no margin) | David |
| 3 Frame limit | Pass: the overlay's FPS follows the limit | David |
| Session | DP-1 2560x1080@200, `--mangoapp`, only the overlay variables plus `ENABLE_GAMESCOPE_WSI=1` (no `STEAM_GAMESCOPE_DYNAMIC_FPSLIMITER`, no scaling/NIS/tearing switches), direct scanout on | `start-211433.txt` |

`xinfo` was not run (nothing left to explain). Since dropping the scaling, NIS, tearing and VRR
switches fixed the window, one of them made Steam draw its UI below gamescope's size; which one
is not known. They stay off; adding any back needs its own PC check.
