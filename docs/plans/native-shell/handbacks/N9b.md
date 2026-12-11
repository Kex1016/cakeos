# N9b: cava visualiser in the media panel

- **Branch / commits**: hecate `native/cava-visualiser` @ `e5649a1` (on `feat/native-shell` `d8f003c`)
- **PR**: merged into hecate `feat/native-shell` as `5554b59`; locked in hecate-greetd `df39924` and cakeos `4437573`
- **Date**: 2026-12-11

## What it built

N9 left the visualiser in QML; N18 #3 asked for a decision and David asked for the port
(`decisions.md`, 2026-12-11).

- `crates/hecate-shell/src/services/cava.rs`: `cava::frames(bars)`, a subscription that writes
  `$XDG_RUNTIME_DIR/hecate-shell/cava-<bars>.conf` (the QML `raw_output_config.txt`, with the bar
  count, a 0..1000 ascii range, 30 fps and `sleep_timer = 1`), runs `cava -p` on the services'
  runtime and sends each frame as 0..1 values. A frame equal to the last one is not sent; a
  full channel drops the frame. Dropping the subscription kills cava (`kill_on_drop`). A missing
  or crashed cava is retried after 2 s, doubling to 60 s. `HECATE_SHELL_CAVA` overrides the
  program.
- Media panel (`panels/media/`): a 75-bar iris Spark across the window, between the track and the
  transport row (the window is 50 px taller). Pad layout: 60 bars under the track, beside the art.
  `Media::cava_on`: open, the shown player playing, and not `common::reduced_motion` (reduced
  motion or Game Mode). Otherwise the strip lies flat. It starts flat on each open.
- Bar media hover (`panels/bar/`), where QML drew it: 40 bars between the track and the transport,
  only while cava runs.
- `nix/shell-package.nix`: `cava` on the shell's PATH. `docs/shell.md`, `docs/nix.md` mention it.

## How it was checked

- `cargo test -p hecate-shell --lib`: 622 passed. New: `services::cava::tests` (config, parsing,
  a fake cava whose repeated frames and bad lines are not sent and which dies once the listener
  goes, a missing cava not retried in a tight loop), `media::tests` (`cava_runs_only_while_open_and_playing`,
  `reduced_motion_keeps_the_bars_still`, `frames_show_while_cava_runs_and_reset_on_open`),
  `bar::tests::the_media_hover_runs_cava_only_while_playing`. `cargo clippy --all-targets` clean,
  `cargo fmt --check` clean.
- Real cava 1.0.0 (nixpkgs) with this config, fed a 440 Hz + 3 kHz tone through a fifo: those bars
  rise, and output stops about a second after the sound ends (sleep timer).
- Headless patched hecate with PipeWire (null sink), the real cava, a fake MPRIS player and pink
  noise played into the sink. Shell CPU over 10 s, llvmpipe software rendering on a 4-core
  container (1 tick = 10 ms):

  | State | shell | cava |
  | --- | --- | --- |
  | panel closed | 77 | not running |
  | open, playing, silence | 87 | 5 (asleep) |
  | open, playing, sound | 402 | 13 |
  | closed again, sound | 70 | not running |
  | open, paused, sound | 24 | not running |

  The cost with sound is software rendering of the window 30 times a second; on a GPU it is the
  same redraw count, much cheaper. At 60 fps it was 489.
- Screenshots in project files `native-shell/cava/`: `media-playing.png`, `media-playing-2.png`,
  `media-silence.png`, `media-paused.png`, `bar-hover-playing.png`, `full-media-playing.png`; the
  harness (`run.sh`, `mpris.py`, `tools.nix`) in `harness/`.
- hecate `nix flake check --no-build` passes; the `fmt` and `keybind-docs` checks build. The other checks (shell, clippy, tests, VM tests) were left to hecate CI on the push, which passed (`check` and `cakeos-build`, runs 48749515698 and 48749523272): a cache-less local Nix build of the deps took over an hour on 4 cores. cakeos `nixosConfigurations.cakeos` evaluates for the gnome, plasma and hecate presets with the new lock.

## Left open

- Game Mode is read from the compositor (`animations.enable = false`), so turning hecate's
  animations off by hand also keeps the bars still. A harness that disables animations sees no cava.
- Not run on a real GPU or with real music; the VM tests don't cover it (no audio in them).
