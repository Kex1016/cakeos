# F1c: Satchel archive explorer

- **Branch / commits**: hecate `portal/satchel-archive` @ `b591883` (4 commits off `feat/portal-services` @ 5fd3a62)
- **PR**: none yet (merge into `feat/portal-services` after the Wave 1 follow-up review)
- **Date**: 2026-12-12

## What it built

All of it in `crates/hecate-satchel/src/core/archive/`, no UI and no Ark.

- **`mod.rs`**: `Archives`, F1a's `vfs::Backend` for `Loc::Archive`. `caps`, `list`, `stat`, `read`. Listing streams: the first call scans the headers and hands the target folder's children over in batches of 512 as they arrive (symlinks once their target is known), and the same pass builds an index; later calls list from the index (an LRU of 8, keyed by dev, inode, size, mtime and ctime, so a changed archive is read again). Nested archives (`Loc::Archive` inside `Loc::Archive`) are spooled to an O_TMPFILE under `$XDG_CACHE_HOME/hecate-satchel/archives` (8 kept) and opened from there. Passwords: `set_password(&archive, pw)`, `forget_password`; `problem(&Error)` and `io_problem(&io::Error)` turn errors into `Problem::{NeedsPassword, WrongPassword, EncryptionUnsupported, NameNotStorable, Absolute, ParentDir, LinkOutside, Special, InTheWay, Bomb, ReadOnlyFormat, Nested, ChangedMeanwhile}` for F2a's dialogs. `Limits` holds the bomb guards.
- **`ffi.rs`**: a hand-written libarchive binding (no bindgen). Formats and filters are enabled one by one, never `support_format_all`/`filter_all`: those bring in mtree (an archive that reads local files by name) and filters that run external programs. Names go through a per-thread `uselocale(C.UTF-8)`.
- **`sevenz.rs`, `engine.rs`**: password-protected 7z through `sevenz-rust2` 0.20.2 (decision 2026-12-12; libarchive can't read or write encrypted 7z). It sits behind the same `Source`/`Sink` as libarchive, on a thread with a bounded channel; its panics become errors.
- **`beneath.rs`, `extract.rs`**: `Extract::{new, here, to}` with `Selection::{All, Items}` and `Layout::{AsIs, Smart}` (Smart: one top folder or file stays as it is, anything else goes into a folder named after the archive). Writing is descriptor-only from the target's fd (`openat` with `O_NOFOLLOW`, `mkdirat`, `O_TMPFILE` + `linkat`, `renameat2(NOREPLACE)`, `symlinkat`, `fchmod`, `futimens`), so the symlink-steerable path ops X1 found in F1a are not used for archive contents. Refused: absolute names, any `..`, link targets that leave the target, hard links to anything this task didn't extract, devices, fifos and sockets; setuid, setgid and sticky bits are dropped and the umask applies. Conflicts use F1a's `TaskCtx::ask` (overwrite, skip, keep both, merge, apply to all). A bomb (more than 1000x the archive's size past a 2 GiB floor, or too many entries) stops the job and removes everything it created. The job records `Record::Copy` so F1a's undo can take it back.
- **`create.rs`**: `Compress::new(sources, dest, CompressOpts { level, password })`: zip (AES-256 with a password), 7z (sevenz-rust2 with a password, header encrypted), tar with gz, xz, zst, bz2 or lz4, and cpio. A password with tar or cpio is refused. Sources are read with `O_NOFOLLOW`; special files and, for 7z, non-UTF-8 names are reported and left out.
- **`change.rs`**: `Change::new(archive, Edit::{Add { sources, into }, Delete { paths }})` rewrites the archive into a temp file next to it (copying the untouched entries header by header, keeping its password and mode), checks that the archive did not change meanwhile, then renames over it. Only top-level archives in a writable format.
- **`format.rs`, `index.rs`, `path.rs`, `spool.rs`**: format names and MIME types (`is_archive_name`, `is_archive_mime`, `MIME_TYPES`, `stem`), the index tree, path rules, spools.
- Outside the owned path: `pub mod archive;` in `core/mod.rs`, `sevenz-rust2` in the crate's `Cargo.toml` and `Cargo.lock`, and `nix/common.nix` + `flake.nix`: `libarchiveLz4` (nixpkgs' libarchive is built without liblz4 and would run the external `lz4` program) in the workspace's build inputs and the dev shell.

## How it was checked

- `cargo test -p hecate-satchel`: 274 pass, 24 of them the archive tests (`core/archive/tests.rs`): every writable format round trips (compress, list, read, extract), streaming batches, nested archives, passwords (zip AES, 7z made by Satchel, 7z made by 7-Zip with and without encrypted headers: needs, wrong and right password), iso and deb read-only, hostile tar and zip entries (absolute, `..`, links out, `d -> .` then `x -> d/..`, device nodes, hard links out), a symlink already in the target, a folder swapped for a symlink mid-extract, three kinds of bomb, Smart layout, conflicts, add and delete in zip, tar.xz, 7z and an encrypted zip, a changed archive, and a fuzz test that mutates 8 seed archives (`SATCHEL_FUZZ_ITERATIONS`, default 60; 2000 per seed passed in about 15 s, release build). Fixtures libarchive can't write (encrypted 7z by 7zz, iso, deb) are in `archive/testdata/`.
- Local runs linked Ubuntu's libarchive 3.7.2 (the nix-built one needs nix's glibc); Nix uses 3.8.9.
- `cargo clippy -p hecate-satchel --all-targets -- -D warnings` and `cargo fmt`: clean.
- Listing 100 000 entries in a tar.zst (release, ignored test `big_tarball`): first batch after 2.2 ms, all of it in 201 ms, listing again from the index 147 ms.
- Nix checks on `b591883`: `nix build .#checks.x86_64-linux.{fmt,clippy,test}` pass (`--max-jobs 1 --cores 2 --option substituters https://cache.nixos.org/`; two jobs ran out of memory in the cloud). The first run caught one failure that a root run can't: the fuzz test read back a fuzzed file with mode 000 as the sandbox's build user. Fixed in the test (b591883) and re-checked as `nobody` locally (400 iterations per seed). VM tests not run: archives don't touch them.

## Left open

- **For F2a**: change in place can't be undone, so deleting inside an archive is for good and F2a must confirm it. Extract's undo is F1a's path-based undo of a `Record::Copy`. Satchel's package must put `common.libarchiveLz4` in its build inputs. A `Problem::NeedsPassword` / `WrongPassword` is F2a's cue to ask and call `set_password`.
- Archives in the trash can't be browsed (`Loc::Trash` inside `Loc::Archive` is `Unsupported`).
- sevenz-rust2 has no memory cap: a hostile 7z can ask for a huge dictionary. Panics are caught, an allocation failure is not.
- Non-UTF-8 names: zip stores them raw (written in the C locale), legacy CP437 names show as raw bytes, and 7z only keeps UTF-8 names (others are reported and left out).
- `total_size` counts a name that appears twice in an archive twice; it only feeds progress.
- The limits' defaults (ratio 1000x, floor 2 GiB, entries max(200 000, size/16) up to 5 million) are guesses; `Archives::set_limits` and `Extract::limits` change them.
