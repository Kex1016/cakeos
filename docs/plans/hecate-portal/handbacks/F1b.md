# F1b: Satchel model

- **Branch / commits**: hecate `portal/satchel-model` @ `2e3bd2d` (9 commits off `feat/portal-services` @ d422e99)
- **PR**: none yet (Wave 1 merge into `feat/portal-services` after X1)
- **Date**: 2026-12-12

## What it built

Two crates, no UI. `crates/hecate-satchel` here is a library skeleton with only the `core/` modules F1b owns; F1a adds its own modules to `core/mod.rs` and `Cargo.toml`, so the merge is a union of lines.

- **`crates/hecate-keys`**: yazi's `keymap.toml` format. `Key` parsing and printing (`<C-S-z>` is `<C-Z>`), `Action` (quote-aware words, flags), `Loader`/`Keymap` with `keymap`, `prepend_keymap`, `append_keymap`, `for`, first chord wins, multi-key sequences (`Outcome::{Run, Pending, None}`, `resolve_pending`), `keys_for` and `help` for the which-key and help lists. Commands the app doesn't have are `Support::{Unknown, Unsupported, Invalid}` and become diagnostics, never errors. The app supplies a `CommandSet`.
- **`core/config`**: `hecate-satchel.toml` (`mgr`, `ui`, `preview`, `session`, `keys`, `[[action]]`, `[plugin]`), read tolerantly into `Loaded { config, warnings }`; `Dirs` finds the XDG dirs and has `under(root)` for tests.
- **`core/keys`**: `default.toml` (yazi's defaults plus Satchel's desktop chords: Ctrl+C/X/V/Z, F2, Delete, Ctrl+L/T/W, Alt+arrows, F5, `z`/`Z` jump, `u`/`U` undo/redo), the typed `Command` enum with `Command::parse(section, &Action)`, and `load_keymap(dirs, use_yazi_keymap)`: defaults, then David's yazi `keymap.toml`, then `hecate-satchel`'s own.
- **`core/open`**: `Opener` turns a selection into a `Decision` (navigate, launch, run, desktop entry, choose); the XDG mimeapps cascade including `hecate-mimeapps.list`, which is the only file it writes; desktop entries with Exec field codes; terminal detection; user actions with `%f %F %d` and `terminal = true`; detached launch.
- **`core/places`**: `user-places.xbel` (own tiny XML tree, byte-for-byte round trip, KDE's layout), GTK bookmarks, XDG user dirs, `recently-used`, and zoxide's `db.zo` read directly (frecency, no `zoxide` process).
- **`core/state`**: per-folder view settings and cursor memory (LRU, 2000), session with tabs, marks, all JSON in `$XDG_STATE_HOME/hecate-satchel/`, written atomically, a corrupt file moved to `.bad`, a newer version opened read-only.
- **`core/search`**: names with fd's rules and contents with ripgrep's (`ignore` + `grep-*` crates), parallel and cancellable, streaming through a bounded queue, `Progress` counters, a hit cap, GVfs skipped; `f` filter, `n`/`N` jumping, fuzzy match with highlight positions for `Z`.
- **`core/meta`**: tags, comment and rating in KDE's xattrs (`user.xdg.tags`, `user.xdg.comment`, `user.baloo.rating`, two per star), symlinks followed, "no xattr support" reported as `ErrorKind::Unsupported`; file digests (MD5, SHA-1, SHA-256, SHA-512) streamed with a cancel flag and a byte counter.
- **`core/git`**: `gix` status (index vs work tree, `HEAD` vs index, untracked, optionally ignored) as one badge per file and folder (`M D A R ? ! U`), the branch (named, detached, unborn); `status()` blocks, `spawn()` runs it on a thread.
- **`core/plugin`**: the stub: a `Plugin` trait (`entry`, `fetch`), a `Registry`, and `UNSUPPORTED = "plugins aren't supported yet"`.

## How it was checked

- `cargo test -p hecate-keys -p hecate-satchel`: 31 + 195 tests pass (temp dirs and repos built with `gix`, no `git` binary needed; the xattr tests skip on a file system without user xattrs).
- `cargo clippy -p hecate-keys -p hecate-satchel --all-targets -- --deny warnings` and `cargo fmt`: clean.
- `nix build .#checks.x86_64-linux.clippy` (crane, whole workspace, `--deny warnings`) on the branch tip `8752176`: passes. It ran with `--option substituters https://cache.nixos.org/` because the Attic cache hung; the cold dependency build took about 25 minutes.

## Left open

- **Deviations from yazi**: in the `spot` section chmod is `C` and chown `O` (`c c` stays "copy cell"); `<C-c>` and `<C-z>` mean copy and undo, not close and suspend; yazi's `plugin zoxide|fzf` map to the builtin jump and every other plugin is `Unsupported`; an unknown flag is `Invalid`; the `input` section has no vi insert/visual modes yet; sections that are Satchel's own are checked, other applications' sections (for example `editor`) are passed through untouched.
- **Name clash to settle in F2a**: `core::config::SortBy` (natural, alphabetical, size, mtime, btime, extension, mime) and F1a's `vfs::sort::SortBy`. F2a should map one to the other; they are not the same type.
- **Wiring owed to F2a**: the `Opener` needs the `Mimes` lookup from F1a; chmod/chown must go through F1a's `Job::Chmod/Chown` (so undo works), F1b only reads. Run `git::spawn` and `meta::read_many` off the UI thread, and pass `search::Options::default()` (it skips `$XDG_RUNTIME_DIR/gvfs`).
- Zoxide has no writer: Satchel jumps through zoxide's database but doesn't add visits to it. Say so if David wants `zoxide add` parity.
- The plan's F1b row still says "KDE service menus"; decision 22 says they are not read. The row is corrected in the commit that adds this hand-back.
- `nix flake check` for the whole hecate flake was not run (the vm checks need KVM); the clippy check above covers the new crates.

## After X1 (2026-12-12)

- Finding 1 (blocking): `meta::read` now stats the path first, so a missing file is an error even where the sandbox refuses xattr calls. `nix build .#checks.x86_64-linux.test` passes on the branch.
- Finding 5: an executable `.desktop` file that is not an installed application is `Decision::Run { kind: RunKind::DesktopFile }`. F2a must ask, and on yes call `Opener::launch_desktop_file`, not `Opener::run`.
