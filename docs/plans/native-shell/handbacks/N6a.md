# N6a: Image helpers to Rust

- **Branch / commits**: `native/image-helpers` @ `8fa072a` (repo: hecate), built on `native/shell-core` @ `3675052`
- **PR**: not merged; merge into `feat/native-shell` after N3
- **Date**: 2026-12-08

## What it built

- `crates/hecate-shell/src/services/images/` (new, plus `pub mod images;` in `services/mod.rs`):
  - `thumbs.rs`: `thumbgen.py`. Writes the freedesktop thumbnail cache (`~/.cache/thumbnails/<normal|large|x-large|xx-large>/<md5 of uri>.png`, `Thumb::URI` and `Thumb::MTime` chunks, 0600 files in a 0700 dir, written by rename). A thumbnail with the matching mtime is left alone. Never enlarges. Threaded with ordered progress.
  - `regions.rs`: `find_regions.py`. Selective search (Felzenszwalb in HSV and Lab at two values of `k`, greedy colour/size/fill grouping), then the script's size filters and NMS at 0.7.
  - `color.rs`: `text_color.py`, same maths (corner median, 95th percentile with numpy's interpolation, truncating medians).
  - `cli.rs`: the three scripts' command lines and output (`PROGRESS i/total FILE path`, JSON arrays, `--hyprctl`, `--debug-output`, errors as JSON for colour). `cli::run(tool, args, stdin, out, err)`.
- Dependencies added: `image` 0.25 (png, jpeg, gif, webp, bmp only), `png` 0.17 (text chunks), `md5`. `Cargo.lock` changed accordingly.

## How it was checked

- `cargo test -p hecate-shell images`: 15 pass. `cargo clippy -p hecate-shell --all-targets -- --deny warnings -A dead_code`: clean. `cargo fmt`.
- Release timing on a synthetic 2560x1440 image: regions 60 ms (default 0.1 resize), thumbnail (large) 104 ms, colour on the full frame 248 ms (a crop is far smaller). No Python start-up on any of them.
- Not run: `nix flake check`, and nothing compares against the Python output on real screenshots (needs opencv, which the cloud box lacks).

## Left open

- **Not wired.** `main.rs` is not N6a's, so `hecate-shell images <thumbgen|regions|color> ...` doesn't exist yet: N5 (or whoever owns `main.rs`) calls `services::images::cli::run`. The QML call sites to switch are `Wallpapers.qml` (`thumbgen-venv.sh`), `RegionSelection.qml` (`find-regions-venv.sh`) and `ScreenTextOverlay.qml` (`text-color-venv.sh`). Then `nix/shell-package.nix` can drop numpy, opencv, click, loguru, tqdm and pygobject3 (keep `requests` and `google-auth`; check `pycairo`) and the three `*-venv.sh` wrappers and scripts can go.
- **Regions differ slightly from opencv's.** Same algorithm family, not its exact similarity weights, so boxes are close but not identical. The region selector only uses them as snap guesses.
- **Videos and PDFs get no thumbnail.** GnomeDesktop ran external thumbnailers for them; this only reads raster images (jpg, png, gif, webp, bmp). The wallpaper picker's `|| generate-thumbnails-magick.sh` fallback only runs on a non-zero exit, and unsupported files don't set one. If video wallpapers matter, N5 should call that fallback for them.
- G4 (games art) reuses `thumbs::make_thumbnail` and needs its own dither step on top; the dither pipeline itself isn't here.
