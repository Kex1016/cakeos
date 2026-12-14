# XF: Satchel review (Dolphin replacement)

- **Reviewed**: hecate `feat/portal-services` @ `ef5be31` (F1a, F1b, F1c, F2a, F2b and F3 merged),
  the `hecate-satchel` package from the Attic cache, against plan part 8 (the yazi feel and the
  Dolphin parity table, row by row) and the XF row's daily-driver script. F3's chooser was X3's and
  was not reviewed again.
- **Reviewer**: a fresh agent that wrote none of this code and changed none of it
- **Date**: 2026-12-14

How it was checked, in the cloud container (4 cores, no GPU, no KVM, no udisks, GVfs or polkit,
no system bus, a kernel without vfat):

- CI on `ef5be31` is green (`CI pull_request` run 49212146319, `check` and `cakeos-build`);
  `nix build .#hecate-satchel` came from Attic. Unit tests were not run again (the wave CI ran
  crane's tests on this tree).
- Live runs on headless sway (pixman, lavapipe), keys through `wtype`, the mouse through F2a's
  `vpointer.py`, with a fixture home: odd names (spaces, `Ünïcode`, `\xff` names and folders), a
  100,000-file folder, 6 × 1000 MiB files with conflicting names in the target, a 64 MB ext4 loop
  mount (per-mount trash, ENOSPC), zip-slip archives (`../../`, an absolute entry, a symlink out
  with a file through it, a setuid file), a normal zip/tar.gz, a header-encrypted 7z, a git repo,
  KDE tag/rating/comment xattrs, `~/Templates`, and yazi 26.9.1's own default keymap as
  `~/.config/yazi/keymap.toml`. A session bus was started for the FileManager1 and single
  instance checks.
- 84 screenshots, the harness and a shot-by-finding list are in project files `portal/XF/`
  (`steps.txt`).

## Findings

| # | Severity | Where | Finding | Blocking | Fixed in |
| --- | --- | --- | --- | --- | --- |
| 1 | high | `ui/nav.rs:122` `ensure`, `ui/nav.rs:628` `settle_watch` (F2a); `core/vfs/watch.rs:164` (F1a) | **Folders you come back to are stale.** Only the folders on screen are watched, and `ensure` shows a cached folder (48 kept) as it was, with no reload when it comes back on screen; `Watcher::set` starts a new watch without a rescan. Reproduced: `g d` (empty Downloads), `g D`, a file lands in `~/Downloads`, `g d` shows "nothing here", 0/0 (shot 18); a restore from the trash into `~/project` isn't listed until F5 (15-17); the home listing kept "Downloads 0 items". A downloaded file or another app's output looks missing until F5. Fix: rescan (or diff) a cached folder when it is shown again or re-watched; the item counts with it. issuedb `satchel-cached-folders-go-stale` | yes, before H1 is judged | fixed 2026-12-14, F2a hecate `portal/satchel-xf-fixes` 7eaa884 (relisted when re-watched, watcher changes replayed, item counts), harness steps `stale-*` 824bbcc; re-checked, not merged yet |
| 2 | high | `core/tasks.rs:500-515` (F1a); `ui/tasks.rs:255` (F2b) | **A paused task can't be resumed.** `Scheduler::pause`/`resume` change the handle's state without sending a `TaskEvent`, and the ticker only reports Running and Counting tasks, so the list keeps the old "running 75%, 1.6 s left"; Space then looks at that stale state and calls `pause` again. Reproduced on a 5.9 GiB copy: Space three times, no byte moved, the task stuck until `x` (shots 21-24). Cancel then worked and left no partial file, and undo trashed the copies (25, 26). Fix: emit the state change, and decide pause/resume on the scheduler's state, not the UI's copy; a test that pauses and resumes a running copy. issuedb `satchel-pause-cannot-resume` | yes | fixed 2026-12-14, F2b hecate `portal/satchel-pause-resume` db9f8f6 (`Handle::shown_state`, `Scheduler::toggle_pause`, events under an emit lock, test `a_running_copy_pauses_and_resumes_with_events`); re-checked, not merged yet |
| 3 | high | `ui/menu.rs:180-200` (F2a) | **The right-click menu and the drop menu can't be used with the mouse.** The full-window `catcher` under the panel takes the press (`on_press` → `MenuClose`) because the panel reports no mouse interaction, so iced's `stack` never levitates the cursor for the layer below; the item's `on_release` then finds no menu. Hover highlights, a click closes the menu and does nothing: "extract here" (33, 34), "copy the path" (42, 43; clipboard unchanged), and a drop's "copy here" (75, 76; nothing copied). Keys work (35, 78). Extract and compress are only in that menu, and a drag from Dolphin or Zen into Satchel ends in it. Fix: an `interaction` on the panel (or items on press, or a catcher that ignores presses inside the panel); a harness test that clicks a menu item. issuedb `satchel-menu-clicks-do-nothing` | yes | fixed 2026-12-14, F2a hecate `portal/satchel-xf-fixes` fa0219b (panel reports an interaction), harness steps `menu-click-extract`, `dropped-copy` 824bbcc; re-checked, not merged yet |
| 4 | high | `core/keys/command.rs` (`parse_move` and the command tables), `crates/hecate-keys` (F1b) | **A yazi 26 keymap breaks moving.** Loading yazi 26.9.1's own preset as `~/.config/yazi/keymap.toml` (the usual starting point of a personal keymap) gives 86 diagnostics: `arrow prev`/`arrow next` are rejected (Satchel only reads the older `arrow -1`/`1`), so `j`, `k`, Up and Down do nothing (shot 5); `tasks:show`, `copy dirpath`/`url`, `sort random`, `plugin trash`, `suspend`, `follow`, `bulk_create`, `tab_rename` and the input section's `insert`/`visual`/`recall`/`replace`/`casefy`/`yank`/`help`/`input:close` are unknown. Only the first diagnostic is shown, "(and 85 more)", and the rest are listed nowhere, not even in the log; help's "/ to filter" hint is fixed text. A `prepend_keymap` file keeps the defaults and is fine, and `[keys] use_yazi_keymap = false` skips the yazi file. David's own dotfiles weren't available here: check his file on H1's first day. Fix: accept yazi 26's command names (current release, then the older forms), list every diagnostic in help and the log. issuedb `satchel-yazi26-keymap-rejected` | yes, before H1 is judged | hecate `portal/yazi26-keymap` @ a2656f9 (re-checked, not merged): both yazi presets load with 0 diagnostics, j/k work, the prompt keeps typing, every diagnostic is logged |
| 5 | medium | `ui/nav.rs:122` `ensure`, `ui/nav.rs:179` `reload_unwatched`, `ui/nav.rs:211` (F2a) | **The archive password is asked at the wrong time.** Hovering a header-encrypted 7z lists it for the preview ("a password is needed"); entering it then shows that cached failure and never asks (52). Instead, every finished task reloads every cached archive listing, so a nameless "» password" prompt pops up after an unrelated extract, compress or paste (36, 40), hiding that task's own error line and taking the keys typed next (13 command keys went into it, 47). F5 inside the archive asks, and the wrong and right passwords then behave (55-57). Fix: never return a cached failed listing on entry, ask on entry, name the archive in the prompt, and don't reload off-screen archives after tasks. issuedb `satchel-password-prompt-unasked` | no | open |
| 6 | medium | `main.rs:50`, `:90`, `:120` (F2a, F2b) | **Start arguments**: a `file://` URI is stripped but not percent-decoded, so `file:///…/My%20Folder` opens its parent, at start and through the hand-over to a running Satchel (shots 1, 67); two paths or URIs (the desktop entry's `%U` with two folders) exit 2 with "one PATH at most"; a non-UTF-8 argument panics in `std::env::args()`. `dbus::paths_of` already decodes URIs (FileManager1 `ShowItems` with `%20` worked, 65). Fix: one URI/path parser for argv, hand-over and D-Bus; `args_os`; a tab per argument. issuedb `satchel-start-uri-not-decoded` | no, before T2 makes it the default | open |
| 7 | medium | `ui/model.rs:219` `apply`, `:251` `resort` (F2a) | **Big busy folders lag.** In the 100,000-file folder Satchel idles at 0 % CPU and answers a key in about 40 ms (RSS 260 MB), but while 5,000-7,500 files appear over 7 s it uses a full core and a key takes 1.5-3.3 s to show: each 50 ms batch does a linear `position` per change plus a full resort and `by_name` rebuild (27, 28). A download or build folder that churns will feel stuck. Fix: merge sorted changes instead of resorting, coalesce more under load. issuedb `satchel-watch-churn-slow-in-big-folders` | no | open |
| 8 | medium | `ui/spot.rs` (F2a) | **The spot is short of the parity rows.** No folder size (parity: "Folder size: spot, background count"; 7), only SHA-256 on `s` (the core has MD5, SHA-1 and SHA-512), no git status (marks show in the list, 84), no filesystem/free space, opener or media details; `meta::read` runs on the UI thread. Tags, rating and comment written by KDE read correctly (83). issuedb `satchel-spot-missing-parity-fields` | no | open |
| 9 | medium | `ui/ops.rs:973-1130` (F2a); `core/open/actions.rs`, `core/config/file.rs` (F1b) | **Service-menu parity (decision 22) is half there.** User `[[action]]` entries are parsed but nothing in `ui/` reads `cfg.actions`, so they never show or run; the builtins "open in Scribe", "open in Scry", "set as wallpaper" and checksums aren't in the menu; extract and compress have no key; an archive row (or a selection that includes one) offers no "compress". issuedb `satchel-service-menu-parity-gaps` | no | open |
| 10 | medium | `ui/goto.rs:38` (F2b) | **Eject doesn't wait for running tasks** (F2b disclosed it; part 8 says eject waits): it moves the tab off the drive and asks UDisks2 to unmount at once, so a copy to the stick fails between files, or the unmount fails busy. Read from the code; no udisks here. issuedb `satchel-eject-does-not-wait-for-tasks` | no, before drives are used in H1 | open |
| 11 | medium | `crates/hecate-satchel/helper`, `nix/tests` (F2b, T1) | **The admin helper has never run with real polkit and a system bus**: there is no `vm-satchel-helper` beside `vm-scribe-helper`, and T1's row doesn't cover it. H1's `nix run` build has no helper on purpose; T2 turns on `programs.hecate.satchel`. issuedb `satchel-helper-untested-with-polkit` | no, before T2 enables it | open |
| 12 | low | `ui/ops.rs:217` (F2a) | **Paste as a file never asks the name** (part 8: "asks for the name") and always makes "Pasted text (1).txt", even with no "Pasted text.txt" there: it goes through `keep_both_on_disk` (61). issuedb `satchel-paste-as-file-no-name` | no | open |
| 13 | low | `core/clipboard.rs` (F1a) | **`text/plain;charset=utf-8` and `UTF8_STRING` carry raw bytes** for a non-UTF-8 name (`bad-\xff-name.txt`), which isn't UTF-8; `text/uri-list` encodes it right (`%FF`). issuedb `satchel-clipboard-text-not-utf8` | no | open |
| 14 | low | `core/ops/copy.rs` (F1a) | **No free-space check before a copy**: copying 1000 MiB onto the 64 MB drive ran until ENOSPC, then ended cleanly with the reason and no partial file (29); Dolphin says up front. issuedb `satchel-no-free-space-check` | no | open |
| 15 | low | `core/tasks.rs:146` (F1a) | **"restore 1 items"** in the task list (the undo hint gets the singular right). issuedb `satchel-restore-title-plural` | no | open |
| 16 | info | cakeos `docs/plans/hecate-portal/h1/README.md` | **H1's README says the trial has no FileManager1**, but a running Satchel takes `org.freedesktop.FileManager1` whenever nobody holds it (`dbus/mod.rs` `serve`), so Zen's "Show in folder" goes to Satchel while it runs (it worked here, 65). Harmless, but tell David. issuedb `Kex1016/cakeos/h1-readme-filemanager1-claim` | no | fixed 2026-12-14, cakeos `plan/hecate-portal` ecc9245 (H1 README names the takeover) |

## Checked and fine

- **Safety of archives**: extracting `slip.zip` refused `../../escaped.txt` and the absolute entry
  ("not extracted: its path in the archive leaves the folder") and extracted the good file;
  `slip.tar.gz` refused the symlink out, put the file meant to go through it in a real folder, and
  dropped the setuid bit. Nothing landed outside `~/arch`. Browsing the zip shows the sanitised
  tree (30). Extract here picks a folder for many top entries and none for one (34, 40).
- **Archives as folders**: compress a folder to `.tar.zst` (24 entries, listed by bsdtar), paste
  into a zip and delete inside it (the archive is rewritten and `unzip -t` is clean), the 7z
  password once asked (wrong then right).
- **Copy, conflicts, cancel, undo**: the conflict prompt with sizes, dates and "for all"
  (19, 20), keep-both numbering, cancel removes the partial file, undo of a cancelled copy trashes
  what it made, ENOSPC ends cleanly (29), bulk rename with live preview, clash refusal and one undo
  (68-71).
- **Trash**: a file on the loop mount goes to that drive's `.Trash-0` (rename, not a copy), the
  trash place lists origin and date, restore works (8, 12-14); read in `core/trash.rs`, the
  per-drive trash refuses symlinked and foreign folders (the check X4 #2 asks Scry to reuse).
- **Clipboard with other apps**: a yank offers `text/uri-list` (percent-encoded, `%20`, `%FF`),
  `x-special/gnome-copied-files`, `application/x-kde-cutselection` and text; a uri-list put by
  another client pastes (60); clipboard text pastes as a file (with #12).
- **Desktop integration**: `FileManager1.ShowItems` with a `%20` URI opens a tab on the file (65);
  a second start hands over to the running window as a new tab (66); session restore brings back
  both tabs (62-64).
- **Daily browsing**: 100k folder lists and scrolls, non-UTF-8 names shown with escapes, Unicode
  names, Ctrl+L with `~/` (9, 10), find, filter, name and content search as a folder (72, 73, 82),
  templates through `a` + Tab (79, 80), rubber band (81), spring-loaded folders while dragging,
  the drop menu's keys (78), KDE tags/ratings/comments (83), git marks in the list (84), help (2).

**Not run here** (no hardware, daemons or apps in the cloud): the 20 GB copy (6 GB was the
container's limit), a USB stick from plug to eject (no udisks; see #10), an sftp share (no GVfs),
drag and drop with Dolphin, Zen and kitty themselves (formats checked by `wl-paste`/`wl-copy`, an
in-app drop checked; X0 covered GTK3/GTK4 DnD), the admin helper (#11), a case-only rename on FAT
(no vfat in this kernel), `T` terminal here, pad control (X3 #9 still open), and David's own yazi
keymap (#4). These are H1's on his PC.

## Re-check (2026-12-14, the four blocking fixes)

The fixes were checked together on a trial merge with `--no-ff`: `feat/portal-services` ef5be31 +
`portal/satchel-xf-fixes` 824bbcc (#1, #3) + `portal/satchel-pause-resume` db9f8f6 (#2) +
`portal/yazi26-keymap` a2656f9 (#4). All three merged clean (git merged F2a's and F2b's harness
steps in `headless.sh` by itself). Nothing in hecate or cakeos was changed. Satchel was built from
the trial tree and run on the same bench and fixture home as above. 24 shots and the steps are in
project files `portal/XF/recheck/` (`steps.txt`).

- **Checks on the trial**: crane's workspace test check (`checks.x86_64-linux.test`, `cargo test --release
  --workspace`) on the trial tree: 2,173 passed, 0 failed, 25 ignored. That includes the fixes' new
  tests (a running copy pauses and resumes with events, a watcher change during a reload
  survives, yazi 26's presets load and the cursor still moves). A first run failed one Wisp test
  only because the reviewer had started the build at nice 19 (the test renices a child to 10,
  which then needs privilege); at normal priority it passes.
- **#1 (stale folders): fixed.** A file that lands in `~/Downloads` while Satchel shows another
  folder is listed when you go back (r01). A file removed and another added in `~/Documents`
  while away are both right on return (r02), and home's item counts follow (r03). Going back to
  the 100,000-file folder costs 46-58 ms a key.
- **#2 (pause): fixed.** A 2 GiB copy paused at 9% shows "paused at 9%" and moved no byte in 3 s
  (184 MiB both times). Space resumed it (14%, 288 MiB), and both 1000 MiB copies finished equal
  to their sources (`cmp`) (r04-r07). Cosmetic, not blocking: the task list's hint still reads
  "space pause" while the selected task is paused (F2b; issuedb `satchel-pause-hint-while-paused`).
- **#3 (menu clicks): fixed.** A click on "copy the path" put the file's path on the clipboard, a
  click on "compress..." made `docs.tar.zst`, a mouse drag of `notes.txt` onto `My Folder` and a
  click on the drop menu's "copy here" copied it, and a click outside still closes the menu
  (r09-r14, r23, r24).
- **#4 (yazi 26 keymap): fixed.** With yazi 26.9.1's preset as `~/.config/yazi/keymap.toml` there
  is no diagnostic at start and none in the log. `j` three times, then `k` and Down twice, move
  (4/15, then 5/15). The create prompt takes `high-five_xdbwu0.txt` as typed (yazi's vi keys
  don't eat it), and one Esc cancels it. `w` opens the tasks, `g t` the trash, and help lists the
  yazi bindings (r15-r22). David's own keymap is still for H1's first day.
- The rest are unchanged and stay open: #5 to #15 (#16 was fixed in the H1 README, ecc9245).
  Outside this review, X4 #10 (another user's sticky `.Trash` can swap the trash folder mid-move) notes that
  Satchel's own trash code has the same race. It is tracked there and blocks before T2 makes
  Satchel a default.

**Verdict**: none of the four blocks any more, and the three branches can merge into
`feat/portal-services` (they merge clean together). What still stands between Satchel and being
David's default is X4 #10 and H1.

## Summary for David

Satchel is safe where data is at stake: zip-slip and link escapes are refused, cancel and undo clean up, per-drive trash and a full disk behave, and its clipboard formats match Dolphin's.
Four things block: folders you come back to stay stale until F5, a paused copy can't be resumed, clicking a right-click or drop menu item does nothing, and a yazi 26 keymap kills j/k.
Until they're fixed, pick menu items with keys, don't pause tasks, press F5 when a folder looks wrong, and if your yazi keymap replaces sections set `[keys] use_yazi_keymap = false` in `~/.config/hecate/hecate-satchel.toml` (12 smaller findings are open, none blocking).

After the re-check: all four are fixed on their branches and work together on one trial merge (folders refresh when you come back, pause and resume work, menu clicks work, yazi 26's keymap loads clean), so they can merge.
The pause hint still says "space pause" on a paused task (cosmetic), and the 11 smaller findings stay open.
Before Satchel becomes your default, the shared-drive trash race from X4 (#10) still has to be fixed, and H1 is yours to run.
