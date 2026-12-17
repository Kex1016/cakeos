# F1a: Satchel engine

- **Branch / commits**: `portal/satchel-engine` @ `a8c69c0` (repo: hecate, off `feat/portal-services` d422e99). Commits: 86b196b merges V1's `portal/scry-media-crates` @ 53e92d5 (for the shared mime database), 9c4f43b the engine, 5836a91 the property and scheduler tests, c7fbcd6 the per-drive trash test and the copy bench, a8c69c0 the copy speed work.
- **PR**: none (merges into `feat/portal-services` with Wave 1, after X1)
- **Date**: 2026-12-12

## What it built

A new crate `crates/hecate-satchel` (library only, no UI, no binary yet; F2a adds the binary). Everything is in `src/core/`, about 7.5k lines with the tests. New dependencies: `rustix` 1 (`fs`, `process`, `system`), `notify` 8, `percent-encoding` 2, `libc`, `tempfile` (dev). It depends on V1's `hecate-preview` with only its `mime` feature, so Satchel and Scry read one shared-mime-info database.

**`vfs/`**
- `Loc`: `Local(path)`, `Trash(id/rest)`, `Archive { archive, inner }`.
- `Backend` trait: `caps`, `list` (streams batches into a sink and can be cancelled), `stat`, `read`. `Vfs` routes by `Loc`.
- `LocalBackend` reads `/proc/self/mountinfo` for its caps:
  - `writable`;
  - `watch` is inotify, or polling on FUSE and remote mounts;
  - `remote` is set for GVfs, NFS, CIFS and sshfs.
- F1c plugs in with `Vfs::set_archive(Arc<dyn Backend>)` and `Loc::Archive`.
- `Entry` holds the name as `OsString`, and the kind, size, allocated size, mode, owner, times (btime where the filesystem keeps it), and the link target and its kind. Trash entries add their origin and deletion date.
- `list.rs`, `Lister`:
  - runs on its own thread and sends batches of 512 entries;
  - sends a `Slow` event after 1 s, so the UI can show a spinner row;
  - cancels when its handle is dropped.
- `watch.rs`, `Watcher`:
  - inotify through `notify`, debounced 50 ms; `Access` events are ignored;
  - polls FUSE and remote folders every 3 s through a fingerprint, on a worker that never stacks rounds;
  - sends changed names, `Rescan` or `Gone`.
- `sort.rs`: a natural sort key that can be compared bytewise:
  - numbers compare by value, at any length;
  - letters are case-folded;
  - invalid UTF-8 sorts last;
  - the raw name breaks ties, so the order is total.

  `sort_entries` sorts by name, size, mtime, btime, extension or mime, with folders first and a reverse option.
- `mounts.rs`: mountinfo parsing, longest-prefix lookup without `stat` (a stalled server can't hang it), and removable-drive detection through sysfs.
- `gvfs.rs`: lists GVfs FUSE mounts and wraps `gio mount` (credentials go to stdin), `unmount` and `local_path`. Every call has a deadline and kills `gio` when it passes.

**`mime.rs`**: `Mimes` decides a type in this order: the file's kind, then its name (globs), then its content (magic over the first 4 KiB) when the name is ambiguous or unknown, then text versus binary. Content sniffing is off on remote mounts. It reads the database through a `MimeLookup` trait, implemented for `hecate_preview::mime::MimeDb`.

**`ops/`** (file operations, used by tasks and usable as plain calls from F2b's `hecate-satchel-helper`)
- `copy_file`:
  - opens the source with `O_NOFOLLOW` and writes to an unnamed `O_TMPFILE` inode in the destination folder, which is linked in last. Where the filesystem has no `O_TMPFILE`, and for overwrites, it writes to a temp sibling `.satchel-<pid>-<n>.part`, which is renamed in last;
  - tries reflink (`FICLONE`) first, then `copy_file_range` over the data extents only, so sparse files stay sparse, then read/write;
  - checks the size, and optionally the content;
  - copies xattrs, owner (as root), mode (setuid and setgid are dropped when the owner changes), and times;
  - optionally fsyncs, then links the file in (`EEXIST` is a conflict), or renames it with `RENAME_NOREPLACE` unless the user chose overwrite.
  - A cancel or any failure leaves nothing behind. An unnamed copy leaves nothing even after a crash or power loss.
- `Transfer` copies or moves many sources:
  - a move tries `rename`; across filesystems it goes file by file (copy, verify, fsync, then unlink the source, never the other way round);
  - it asks on every conflict: overwrite, skip, keep both (`name (1).ext`, continuing an existing number and keeping `.tar.gz` whole), merge for folders, or cancel;
  - "apply to the rest" is remembered separately for files and for folders;
  - it refuses to put a folder inside itself; pasting onto itself makes a numbered copy;
  - one file that fails (EACCES, a file that vanished) is reported and the rest goes on;
  - ENOSPC, EROFS, EDQUOT and write or rename errors end the transfer, and the report says what was done.
- `fsops`: `rename` (no-replace), `mkdir`, `symlink` (absolute or relative), `hardlink`, `chmod` (set, or add/remove like `u+x`), `chown`, and `remove_tree`. `remove_tree` works relative to an fd with `O_NOFOLLOW`, so a symlink swapped in mid-delete is never followed.
- `fault.rs`: fault injection at ten points (open, create, read, write, sync, attrs, rename, move-rename, unlink, rmdir). It is behind `cfg(test)` or the `fault-injection` feature, and is not in a normal build.

**`trash.rs`**: the freedesktop trash spec.
- The home trash, plus each drive's `$top/.Trash/$uid`. That folder is used only when `.Trash` is a real sticky folder, never a symlink; otherwise `$top/.Trash-$uid`. Trashing on a USB stick stays on the stick and is never copied home.
- Info files are created with `O_EXCL`, before the rename.
- The `directorysizes` cache is kept.
- Paths are written relative to the drive's top folder.
- `list`, `find`, `restore`:
  - a restore makes missing parent folders;
  - it asks on a conflict;
  - when the original folder is now on another filesystem, it moves the file there across filesystems.
- `delete`, `empty`, `size`.
- `TrashBackend` serves `trash:///` through the VFS.

**`undo.rs`**:
- A `Record` is kept for each of: rename, move, copy (created and replaced), create, link, trash, restore, chmod, chown, and batches of those.
- Undo:
  - moves things back;
  - sends copies and created files to the trash, never deletes them;
  - restores trashed files;
  - puts modes and owners back.
- What undo did is itself a record, so redo is undoing that.
- `UndoLog` keeps 100 steps, and a new step clears redo.

**`tasks.rs`**: `Scheduler` with N workers and three priorities.
- Jobs: copy, move, explicit pairs, link, rename, mkdir, create a file, trash, delete, chmod, chown, restore, delete from the trash, empty the trash, undo, redo, and `Custom(Box<dyn CustomJob>)`. `CustomJob` is how F1c's extract and compress plug in.
- Each task:
  - has a state: queued, counting, running, paused, asking, syncing, done, failed, cancelled;
  - reports bytes and files done and total, the current file, a smoothed speed and an ETA, sent four times a second;
  - can be paused, resumed and cancelled.
- A conflict arrives as `TaskEvent::Ask` with a reply handle, and the task waits for it.
- A task whose target is on a removable drive runs `syncfs` before it says done.
- `busy_under` and `wait_idle_under` let eject wait for running tasks.
- `Scheduler::record` lets the admin helper's operations join the undo log.

**`clipboard.rs`**:
- Encodes and decodes `x-special/gnome-copied-files`, `text/uri-list` (CRLF, percent-encoded bytes, so non-UTF-8 names survive), `application/x-kde-cutselection` and `text/plain`, with cut or copy.
- Accepts `file://` URIs with an empty host, `localhost` or our hostname.
- `paste_as_file` picks a type and a file name for clipboard text or an image with no files.

## How it was checked

- `cargo test -p hecate-satchel`: 55 tests pass, and repeated runs show no flakes. They include:
  - `copy_random_trees` (40 seeds): random trees with non-UTF-8 and awkward names, sparse files, symlinks and odd modes. The copy matches the source in content, modes, link targets and sparseness.
  - `move_random_trees_across_filesystems_and_undo` (25 seeds, with EXDEV injected on every rename): the moved tree matches, and undo brings back the original exactly.
  - `copy_with_faults_never_loses_or_half_writes` (150 seeds): one random fault (ENOSPC, EIO, EACCES, ENOENT, EROFS or EDQUOT) at a random point and call. After the copy:
    - the source is unchanged;
    - every destination file is either complete or absent;
    - no `.part` file is left;
    - the report matches what is on disk.
  - `move_with_faults_keeps_every_file_somewhere_and_undo_restores` (200 seeds): every source file exists afterwards at its source or its destination, whole, and undo puts the tree back.
  - Conflict tests: every choice, "apply to the rest" per kind, cancel from a prompt, pasting onto itself and into itself, ENOSPC ending a transfer, EACCES on one file and the rest copied.
  - Trash tests:
    - trash, list, restore with awkward names;
    - a failed rename leaves no info file;
    - the per-drive folders (sticky `.Trash/$uid`, the `.Trash-$uid` fallback, a symlinked `.Trash` ignored, a symlinked `.Trash-$uid` refused, relative paths);
    - info parsing.
  - Scheduler tests: copy then undo then redo; a conflict going to the UI and waiting; pause, resume and cancel mid-copy (the partial file is gone); trash, delete, chmod, link and rename; `busy_under`.
  - Watcher: a new file is seen within 200 ms and reads are ignored; polling sees changes. Listing, sort, mime, clipboard and mount parsing have unit tests.
- `cargo clippy -p hecate-satchel --all-targets -- --deny warnings -A dead_code`: clean.
- Nix: `nix build .#checks.x86_64-linux.{fmt,clippy,test}` with cache.nixos.org as the only substituter. I ran it on a local trial merge of this branch with V1's latest `portal/scry-media-crates` (5b8d62b): fmt, clippy and test all pass. The test check runs as non-root in the sandbox, and all 55 Satchel tests pass there. On this branch alone, the checks fail only in V1's crates as merged at 53e92d5: fmt, and `libheif` missing from `nix/common.nix`. V1 fixed both later, and the wave merge brings in its newer commits. Nothing is pushed for the trial merge.
- Copy speed against `cp -a --reflink=auto`, measured with `cargo run --release --example copy_bench -- <dir>`. It ran on `ext4` in this cloud container, so reflink never applies. Each number is the median of 9 runs, alternating which copy goes first, with a `sync` between runs:
  - One 512 MiB file: the engine is at parity with cp, from 5% faster to 1% slower.
  - A tree of 10,000 small files (1 B to 8 KiB, 100 folders): the engine is 4 to 6% slower as root, and 7 to 17% slower as an unprivileged user. The numbers here are noisy.

  The first cut was 50% slower on the small-file tree. It now:
  - stages each copy as an unnamed `O_TMPFILE` and links it in with `linkat(AT_EMPTY_PATH)`. Kernel 6.18 allows that without privileges; older kernels fall back to `/proc/self/fd`. Before, each copy was a named temp file plus a rename;
  - skips `fchown` when the owner already matches;
  - skips `ftruncate` on dense files.

  Writing straight to the final name measured only 2 to 7% slower than cp. The rest of the gap is the price of never showing a half-written file under its real name. I kept that safety. XF measures on David's btrfs, where a reflink makes big files instant.
- I run as root here, so permission errors are tested by fault injection, not with chmod. Nothing was run on a real USB stick, btrfs or a GVfs mount.

## Left open

- **For F1b**: `core/mod.rs` lists F1a's modules, and F1b adds its own there. The workspace `Cargo.toml` members line also lists `hecate-preview` and `hecate-mpv` (from V1), so the wave merge takes the union of everyone's lines. The plan's "per-folder sort and hidden setting remembered in `$XDG_STATE_HOME/hecate-satchel/`" is not in the engine. `SortOptions` is the value to store, and storing it is F1b's or F2a's job.
- **For F1c**:
  - Implement `vfs::Backend` for archives and install it with `Vfs::set_archive`.
  - Extract and compress run as `Job::Custom(Box<dyn CustomJob>)`. `TaskCtx` gives the progress, the cancel/pause checkpoint and `ask` for conflicts.
  - Write files through `ops::write_new_file` or the temp-and-rename pattern in `ops::copy`, so a cancel leaves nothing half-written.
  - Use `ops::names::keep_both` for numbering.
- **For F2a**:
  - `Lister` and `Watcher` are callback-based, so wrap them in iced subscriptions.
  - `clipboard::ClipFiles` is what route (b)'s data device offers and reads.
  - **Undo applies to the last finished task. While tasks run, disable undo, or say which task it will undo** (`Scheduler::undo_hint`).
  - An overwrite cannot be undone: the replaced file is gone. The prompt should say so.
- **For F2b**: `TaskInfo.as_root` exists but is always false. The admin helper sets it and calls `Scheduler::record` to join undo. The `ops` functions take paths and a `Ctx` and touch no global state, so the helper can call them as plain functions.
- Mime sniffing reads 4 KiB. A few magic rules look further (ISO images at 32 KiB). Raise `mime::SNIFF_BYTES` if XF finds such a file typed wrong.
- **For V1** (told): at 53e92d5 the nix `fmt` check fails on `hecate-preview` and `hecate-mpv` only. clippy 1.97 also flags two lints there.
- **Process note**: on cakeos `plan/hecate-portal`, a push retry made a merge commit with git's default message (a9ce57d, "Merge branch 'plan/hecate-portal' of …"). It breaks the commit-subject rule. I did not rewrite the shared branch's history, so it stays unless David wants that branch rewritten.
- **Copy budget** (plan: within 5% of `cp --reflink=auto`): big files meet it. A tree of 10,000 tiny files lands at about 4 to 17% over, because each copy is staged and then linked in (see above). If XF finds this over budget on David's PC, there are two ways out: write in place, which gives up "never half-written under its name", or relax the budget for tiny files. That choice is David's.
