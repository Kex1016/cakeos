# F2b: Satchel integration and finish

- **Branch / commits**: hecate `portal/satchel-finish` @ `68b6f77` (off `feat/portal-services` @ 988f15d, which has F2a and its X2 fixes)
- **PR**: none (merges with Wave 3)
- **Date**: 2026-12-13

## What it built

- **Pad keyboard from W2**: W2's kit commit `3fe5fb1` ("add the pad's dual-stick on-screen keyboard", `crates/haiiro-iced/src/pad/keyboard.rs`) is **cherry-picked** as `2117d54`. Nothing else from `portal/ley-pages` is in this branch. When the wave merges, git sees the same change twice; drop one of them.
- **Trash place** (`ui/trash.rs`): in `trash:///`, `r` restores (a conflict asks), `d`/`D` deletes for good after a confirm, `E` empties every trash after a confirm (new `empty_trash` command, bound to `E`). Rows show where each item was and when it was trashed ("today 21:02", "yesterday", "10 dec"). The status line shows the count, the size of all trashes and the keys. Spot adds "was at", "trashed" and "trash of".
- **Task list** (`ui/tasks.rs`, `w`): running, queued and finished tasks (the last 24), each with a bar, its speed and time left or how it ended. Space pauses, `x` cancels, Enter goes to the task's folder. Root's tasks say "as root".
- **Bulk rename** (`core/ops/bulk.rs`, `ui/bulk.rs`): `r` on more than one file opens Scribe's editor widget in a pane, one name per line, with the editor's own keys. The right side lists what will change (old → new), with clashes in red: the same name twice, a name that exists, an empty name, a `/`. `:w` applies, `:wq` applies and closes, `:q` leaves. Renames go through temporary names, so swaps work; it is one task and one undo step, and a failure rolls back.
- **Single instance** (`dbus/mod.rs`): the first Satchel owns `moe.haiiro.Satchel` on the session bus. A second `hecate-satchel PATH` hands the path to it (a new tab, cursor on the file, window focus) and exits. `--new-window` (or the desktop entry's "New window" action) is a separate process. See "Left open" for why it isn't a real second window.
- **FileManager1** (`dbus/mod.rs`): `ShowFolders`, `ShowItems` and `ShowItemProperties` (the last one opens the spot). The name is taken only when it is free, so Dolphin keeps it while it runs. The activation file is packaged but not active (see Packaging).
- **Session restore** (`ui/session.rs`): tabs, cursors and the active tab are saved on quit and restored when Satchel starts with no path (`session.restore`, on by default).
- **`--chooser-file` / `--cwd-file`** (yazi's flags, `main.rs`, `ui/session.rs`): with `--chooser-file`, opening files writes their paths (one per line, written atomically) and quits. `--cwd-file` writes the last folder on quit; `Q` skips it.
- **Templates** (`ui/ops.rs`): in the create prompt (`a`), Tab cycles the files of `~/Templates` (the XDG templates folder). The new file starts as a copy of the chosen one, with the cursor before its extension.
- **Goto places** (`ui/goto.rs`, `ui/hints.rs`), as the SatchelGoto board draws them. After the keymap's own `g` chords come:
  - **Bookmarks** `1` to `9`, read from the bookmarks Dolphin and GTK share (`user-places.xbel` and GTK's `bookmarks`). `b` adds the current folder to both.
  - **Drives**, on `u U i I o O y Y`: mounted ones open, unmounted ones mount, locked LUKS volumes ask for the passphrase. `E` ejects or unmounts the drive the current folder is on, after moving off it. This talks to UDisks2 itself (`dbus/udisks.rs`), using S1's rules for which volumes count, widened to show internal disks that aren't the system's own.
  - **Remotes**, on `s S w W x X`: mounted GVfs locations, then saved remote bookmarks that aren't mounted (choosing one mounts it).
  - Keys are given out only where the keymap left them free, so a user's own `g` chord wins. Hints come in groups with headings.
  - The default `g s` (connect) is now **`g n`**, as on the board.
- **Connect to server** (`ui/connect.rs`, `g n`): the address goes in the prompt line; Tab cycles the saved addresses, which are listed above it with the schemes. A bare host means `sftp://`. GVfs mounts it (`gio mount`, 45 s deadline) and Satchel goes to its folder.
  - If the server wants a password, the next question in the same line asks for it (hidden).
  - "Remember" is on by default (Alt+R turns it off). It adds the address to the shared bookmarks and puts the password in the keyring under GVfs's own schema (`org.gnome.keyring.NetworkPassword`), so later mounts by Satchel, Nautilus or anything else on GVfs don't ask (`dbus/keyring.rs`).
- **Recent files** (`g r`): the 20 newest existing entries of `recently-used.xbel` in a menu. Choosing one goes to its folder with the cursor on it.
- **Terminal here** (`T`): F2a/F1b's code already does this, through `xdg-terminal-exec`, then `$TERMINAL`, then a list of known terminals. F2b only checked it.
- **Admin operations** (`crates/hecate-satchel/helper/`, `src/dbus/admin.rs`), the plan's "Admin" part. How it works:
  - The helper `hecate-satchel-helper` is a system bus service (`org.hecate.SatchelHelper1`), started by the bus on the first call and gone after 30 s idle. It follows Wisp's helper (M1).
  - **One polkit action per verb**: `org.hecate.satchel.{copy,mkdir,rename,delete,chmod,chown}`. All are `auth_admin` (`auth_admin_keep` for an active session, so a batch asks for the password once). Polkit is asked about the bus sender, never about a pid the caller names.
  - **X1 gate (not symlink-steerable)**: every folder is opened with `openat2(RESOLVE_NO_SYMLINKS | RESOLVE_NO_MAGICLINKS)`, and the entry itself through `*at` calls that don't follow it. A link anywhere on the path is refused, never followed (tested by swapping a folder for a link after the caller looked). chmod refuses a link; chown changes the link itself. A tree is removed through the folder descriptors it is walked with, never past a mount point, and checked by device and inode. Copy sources are opened by Satchel, with the user's own rights, and passed as file descriptors (`h`), so the helper only reads what the user could read. Copies are written to a temporary name, synced, then renamed (no-replace unless the user chose to overwrite). setuid, setgid and sticky bits are dropped. New files belong to root.
  - **Nix-managed paths are refused** with the reason: `/nix`, `/etc/static`, links into the store or `/etc/static` under `/etc`, `/bin`, `/usr`, `/run` and the like, the files `/etc/.clean` lists, and `/proc`, `/sys`, `/dev`. `/etc/cakeos` is allowed. Satchel checks this before asking, so no password is asked for nothing.
  - **In Satchel**: before a job is queued, `needs_root` looks at it. Copy or move into a folder you can't write, rename, create, trash or delete where the folder isn't yours, and chmod or chown of files that aren't yours (not recursive) turn into a red confirm: "… as root? it asks for your password; it can't be undone" (or "for good, no trash" for deletes). The job then runs as a task marked "as root". Conflicts ask as usual (overwrite, skip, keep both). A move tries a rename first and copies then removes across disks.
  - A folder you can't write says so in the status line: "root's folder: changes ask for a password".
  - Root's changes have no undo record.
- **Pad layout** (`src/pad/mod.rs`), as the SatchelPad board and the coordinator's instruction: a **pure mapping**, the pad's commands to keymap commands plus the hint strip.
  - A opens, B goes up a folder, X selects, Y opens the actions, Menu the places, View finds, LB/RB switch tabs, LT/RT page, the right stick scrolls the preview. Text prompts take the kit's keyboard (`types`).
  - **No input source is wired**: nothing in the plan sends pad input to a normal app window. David chose (2026-12-13, on E2's card) that the shell forwards pad events to the focused app over IPC, as a follow-up shell task; this mapping is ready for that stream.
  - Tests check that every mapped command parses in Satchel's keymap.
- **Packaging**:
  - `nix/satchel.nix` now builds the app and the helper (`satchelArgs` `-p hecate-satchel -p hecate-satchel-helper`). It installs the desktop entry `share/applications/hecate-satchel.desktop` (`inode/directory`, "New window" action) and the helper's bus service, bus policy, systemd unit (hardened, `CapabilityBoundingSet=CAP_DAC_OVERRIDE CAP_DAC_READ_SEARCH CAP_FOWNER CAP_CHOWN`, `/nix` read-only) and polkit actions.
  - The FileManager1 activation file is kept aside in `share/hecate-satchel/dbus-1/services/`.
  - New NixOS options `programs.hecate.satchel.{enable,package,fileManager1}`. `enable` installs Satchel and turns the helper on (D-Bus and systemd packages). `fileManager1` links the activation file; leave it off while Dolphin is installed, because two activation files for one name clash. T2 sets these.
- **Fixes found by the screenshots, in F2a's code**:
  - Trash rows now resolve to their trash id (`model.rs` `loc_of`, `ops.rs` `row_at`). Before, restoring or deleting from the trash said "that file left the trash". Previewing, spotting or entering a trashed folder read the wrong path.
  - The trash list is listed again after a task ends.
  - Visual mode is cleared after a bulk rename.
- **Outside the owned paths**:
  - `core/tasks.rs`: `CustomJob::as_root`, and `TaskInfo.as_root` filled in.
  - `core/ops/bulk.rs` (new) and `core/ops/mod.rs`.
  - `core/keys/{command.rs,default.toml}` (`empty_trash`, `E`, `g n`).
  - `core/places/mod.rs` (`add_remote`).
  - `ui/*` (the window is F2a's `ui`; new modules `bulk`, `connect`, `goto`, `session`, `tasks`, `trash`).
  - The workspace `Cargo.toml` (new member) and `Cargo.lock`, and `nix/{common,satchel,nixos-module}.nix`.

## How it was checked

- `cargo clippy -p hecate-satchel -p hecate-satchel-helper --all-targets -- --deny warnings` and `cargo fmt --check`: clean.
- `cargo test`, run as root and as `nobody`, all pass:
  - Satchel: 280 library tests (1 ignored) and 54 binary tests. The new ones cover bulk plans and rollback, trash dates, task rows, goto key allocation, the keyring address split, password detection, the pad mapping, and udisks volume rules on a fake object tree.
  - Helper: 9 unit tests (Nix-managed refusals, plain paths and names, copy mode and no-clobber, a link swapped into the path refused, remove not following links, chmod and chown on links, rename no-replace) and 2 D-Bus tests on a private bus with a fake polkit. Those show the source crossing as a descriptor, each verb asking its own action as the sender, a polkit "no" touching nothing, bad paths refused before polkit is asked, and Nix paths refused with the reason.
  - An end-to-end Satchel test runs an admin copy of a tree, then a delete, as a scheduler task through the helper on that bus. The task says "as root", the link in the tree is reported and not copied, and the bytes add up.
- Headless sway (lavapipe), 12 steps, screenshots in project files `portal/F2b/` (`steps.txt` names them): goto with bookmarks and a remote, a bookmark jump, bulk rename with its change list, the result, the task list, the trash with origin and date, restore, the connect prompt with a saved address, the recent files, and a template in the create prompt.
- Nix on 68b6f77 (`--max-jobs 1 --cores 3`): `checks.fmt`, `checks.clippy`, `checks.test` (1,877 pass, 0 fail, 23 ignored) and `packages.hecate-satchel` pass. The package holds both binaries, the desktop entry, the FileManager1 activation file, the helper's D-Bus system service and policy, its systemd unit and the polkit actions. The first run failed one helper test only in the Nix sandbox (it refuses setuid bits on chmod); 68b6f77 makes that test fall back, the code is unchanged. `nix flake check --no-build` passes. VM tests not run.

## Left open

- **Real second windows**: the app is one iced window. A second call opens a tab in the running instance, and `--new-window` is a second process. The plan says "a window (or a tab, a setting)"; a real multi-window app would mean moving F2a's `App` to iced's multi-window `daemon`, which is a bigger change than this task.
- **Pad input**: the shell's IPC pad stream is a follow-up shell task (David's choice on E2's card). When it lands, the app needs a `Message::Pad` that runs `pad::act` and opens the keyboard on text prompts.
- **Merging with F3** (`portal/file-chooser`, agreed with F3):
  - `--portal` stays the first argument checked in `main` and skips single instance.
  - `ui::run(start, chooser)` and `App::new(start, chooser)` take F3's chooser next to this branch's `Start` fields (`restore`, `chooser_file`, `cwd_file`, `single_instance`).
  - F3's hook at the top of `App::open` goes before the `--chooser-file` one.
  - Expect conflicts in `main.rs`, `ui/mod.rs` and `ui/ops.rs`; keep both sides.
- **Admin**:
  - Symlinks and special files are not copied as root; they are reported.
  - Recursive chmod and chown as root aren't offered; spot's own edits aren't recursive.
  - The helper does a long copy on its bus executor, so a second caller waits.
  - Root's changes aren't undoable.
  - Not tried against a real polkit agent (the shell's) or as a packaged system service: that needs a VM or the PC.
- **Drives**:
  - The passphrase isn't offered to the keyring (the shell's drives UI does that).
  - Eject doesn't wait for tasks still writing to the drive, but udisks refuses a busy unmount.
  - Not tried against a real udisks (none in the container).
- **Connect**: not tried against a real server (no GVfs daemon in the container). The password goes to `gio mount` on its stdin; `gio` asks user, domain, password in that order.
- **Recent files** are a menu, not a listing like search results.
- The black preview pane after the last trashed item is restored (empty folder) is F2a's Scry surface staying up; cosmetic.

## XF #2 fix: a paused task resumes (2026-12-14)

- **Branch**: hecate `portal/satchel-pause-resume` @ `db9f8f6` (off `feat/portal-services` @ ef5be31). Not merged. issuedb `Kex1016/hecate/satchel-pause-cannot-resume` (fixed, 591ef30).
- **What changed** (F1a's `core/tasks.rs`, F2b's `ui/tasks.rs`):
  - The pause gate decides what the task list shows: a queued, counting or running task with the gate set shows Paused, so the worker moving on (Counting -> Running) can't hide a pause, and a task paused before it started shows paused too.
  - `Scheduler::pause`/`resume` send a `Progress` event. New `toggle_pause(id) -> Option<bool>` decides on the scheduler's own gate; Space in the task list calls it, so it no longer acts on the UI's copy.
  - Snapshots are taken and sent under one `emit` lock (ticker, state changes, pause/resume, finish), so a "running" tick taken just before a pause can't arrive after it. A scheduler callback must not call back into the scheduler.
  - Speed restarts at the resume rather than averaging over the pause.
- **Checked**:
  - New test `a_running_copy_pauses_and_resumes_with_events`: a 128 MiB copy paused once counted, a Paused event, no "running" event and no byte moved for a second, toggled again, a Running event, Done with the full size. 30/30 runs; the Satchel lib suite (281) 15/15 with three runs in parallel, as `nobody`.
  - Headless (new harness steps `pause-*`, `harness/headless.sh <out> pause`): a 6 GiB copy, Space shows "paused at 28%", still 28% two seconds later, Space again and it finishes. Shots in project files `portal/F2b/xf2/`.
  - Nix on db9f8f6 (`--max-jobs 1 --cores 3`): `checks.fmt`, `checks.clippy`, `checks.test` (2,160 pass, 0 fail, 25 ignored; the new test among them) and `packages.hecate-satchel` pass. VM tests not run.

## X4 #11 fix: the trash place goes through checked handles (2026-12-14)

- **Branch**: hecate `portal/satchel-trash-handles` @ `066f209` (off `portal/scry-x4-fixes` @ a91cbd5, which has the shared `hecate-trash`). Not merged. issuedb `Kex1016/hecate/satchel-trash-empty-follows-planted-folder` (fixed, f8bd320).
- **What changed**:
  - `hecate-trash` gained the listing side of its handles. It reopens existing trash folders without making them, with the same checks as trashing: no link anywhere, real folders that are the user's, and `.Trash` only when root's and sticky. Only our own trash folder names are reopened. It reads info files through the `info` descriptor (regular, 64 KiB at most), rewrites `directorysizes` in the folder's descriptor, and restores out of `files_fd` with `renameat2`.
  - A drive item is restored below the drive top's descriptor, folder by folder, without following a link or leaving the drive. A drive's `Path=` must be relative plain names; an absolute or `..` one isn't listed.
  - Satchel's `core/trash.rs` lists, restores, deletes, empties and watches through those handles. Delete and empty remove from the `files`/`info` descriptors (`ops::remove_at`), never `remove_tree` on a path.
- **Checked**:
  - New Satchel tests: a planted `files`/`info`/folder link, a non-sticky `.Trash`, a forged item, a planted link on the way back, absolute and `..` paths, and a `files` swapped for a link after listing. None of them touches the stand-in home. New hecate-trash tests: nothing is made by opening, info files aren't followed, `directorysizes` isn't written through a link. The trash tests passed 30/30 runs. The Satchel, Scry and hecate-trash suites pass as `nobody`.
  - The X4 re-check's scratch test, run as root on this branch: nothing is listed or emptied, and the stand-in home stays whole. That holds for the `nobody`-owned `.Trash-0` and for one owned by the user (a stick formatted with their uid).
  - Headless: trash a folder, open the trash place, preview inside it, and restore still work.
  - Nix on 066f209 (`--max-jobs 1 --cores 3`): `checks.fmt`, `checks.clippy`, `checks.test` (2,178 pass, 0 fail, 25 ignored, the new trash tests among them) and the `hecate-satchel` and `hecate-scry` packages pass. VM tests not run.
- **Left as is**: browsing inside a trashed folder and the size walk still stat and read through `<dir>/files/<name>` by path after the check (read-only).

## X4 #11 third re-check and #12 fixes (2026-12-14)

- **Branch**: hecate `portal/satchel-trash-handles` @ `23fd888` (on 066f209). Not merged. issuedb `satchel-trash-empty-follows-planted-folder` and `trash-items-dot-names` (both fixed, 7b14126).
- **#11, restore from the app**: the trash place's `r` runs `Job::Restore`, then `undo`, then `restore(Some(original))`, and that path took the place as given. Now every item of a drive's trash goes back through `restore_beneath`, wherever the place came from: its `Path=`, undo's `Some(original)`, or a keep-both name. The place must lie below the drive's top, or the restore is refused. Only the home trash takes a place as given.
- **#12**: `hecate_trash::plain_name` refuses empty, `.`, `..`, `/` and NUL names. `items()` skips them, the restore and forget calls refuse them, and so do Satchel's delete, restore and `ops::remove_at`.
- **Checked**:
  - New test `the_ui_restore_path_never_follows_a_drive_link` runs through `undo::undo` on a `Record::Trash`, as the app does. A planted link on the way back is refused and the item stays in the trash; a place off the drive is refused; a conflicting item goes back beside the one in the way, below the top.
  - New test `dot_names_are_not_items`.
  - The re-check's scratch tests (`portal/X4/recheck3/`) as root: `restore(Some(original))` is refused, nothing lands in the stand-in home, and only `real` is listed.
  - The Satchel lib (285) and hecate-trash (13) suites pass as `nobody`; the trash tests pass as root.
  - Nix on 23fd888 (`--max-jobs 1 --cores 3`): `checks.fmt`, `checks.clippy`, `checks.test` (2,180 pass, 0 fail, 25 ignored, the new tests among them) and the `hecate-satchel` and `hecate-scry` packages pass. VM tests not run.
