# H1: your week with Satchel

You use Satchel (`hecate-satchel`) as your file manager for a week, on your PC, next to Dolphin.
Nothing is installed and no default changes: you start it by hand, and everything else
(double-clicking a folder in another app, "Show in folder", Zen's save dialog) keeps going to
Dolphin and the GTK dialog. Your word at the end decides whether T2 makes it the default.

## Before you start

- **Version**: hecate `feat/portal-services` at `ef5be31` (Waves 1 to 3 plus Lens). CI is green on it.
- **XF** (the independent Satchel review) is running at the same time. You don't have to wait for
  it to start the trial: the day-to-day parts (browsing, preview, tabs, search, rename, trash,
  archives, drag and drop) don't depend on it. **Wait for XF before** moving or deleting things you
  can't get back, using drives and remote servers for anything that matters, and anything that asks
  for a password (root operations aren't in the `nix run` build anyway, see below). Until then
  delete with the default key, which goes to the trash.
- It does real file operations. Keep your usual backups, and for the first days try copy, move and
  bulk rename on a throwaway folder before real data.

## Get it

1. Update your checkout and copy the script somewhere on your `PATH`:

   ```
   cd ~/cakeos && git pull            # branch plan/hecate-portal
   cp docs/plans/hecate-portal/h1/satchel-trial ~/.local/bin/
   ```

2. Run it:

   ```
   satchel-trial            # opens where you left off, else at home
   satchel-trial ~/Pictures # opens a folder
   ```

   The first run builds Satchel (a few minutes if the Attic cache has it, longer if it has to
   compile; your machine uses the `cakeos` cache already). After that it starts at once. It is
   `nix run github:Kex1016/hecate/<rev>#hecate-satchel`, so nothing lands in your profile or your
   launcher, and `nix-collect-garbage` removes it when you're done.

3. A second `satchel-trial PATH` opens a new tab in the running window. `--new-window` makes a
   separate one.

## What is not in this build (on purpose)

- **Root operations** (copy, rename, delete in folders you don't own): they need the admin helper,
  which is a system service. It arrives with T2. Satchel will ask for root and fail. Note it if it
  fails in a confusing way, but it isn't a trial item.
- **Being the default**: no `inode/directory` association, no file chooser for
  other apps (the portal part comes with T2 as well). Use "Open with" or the terminal when you want
  Satchel from another app. One exception: while Satchel is running and no other file manager
  holds `org.freedesktop.FileManager1`, it takes over "Show in folder" (Zen's downloads, Discord).
  It goes back to Dolphin when you quit Satchel.
- **Pad control** isn't connected to Satchel yet (the shell's pad route comes later).

## Known problems: work around them (from the XF review)

Bugs the independent reviews found. Fixes are under way in F2a, F2b and F1b; until you hear
they're in, please:

- **Pick right-click and drop menu items with the keyboard**, not the mouse. Clicking an item does nothing.
- **Don't pause a task** in the task list (`w`, Space). A paused copy can't be resumed.
- **Press F5 when a folder looks stale.** A folder you come back to can show old contents.
- **Don't empty or restore from Satchel's trash while a drive you didn't format yourself is plugged
  in** (a USB stick from someone else, a borrowed disk). A trash folder planted on such a drive can
  make Satchel delete your own files (X4 #11). Deleting into the trash is fine.
- **If your yazi keymap replaces whole sections** (for example you copied yazi 26's own preset to
  `~/.config/yazi/keymap.toml`) and j/k stop moving, set this in `~/.config/hecate-satchel/hecate-satchel.toml`:

  ```
  [keys]
  use_yazi_keymap = false
  ```

Twelve smaller findings are open too, none blocking: [reviews/XF.md](../reviews/XF.md). If you hit
one of the four anyway, just note it in the form; no need to stop.

## What to try

Use it for what you'd open Dolphin for. Press `~` or F1 for the key list (yazi's keys). Make sure
you've touched each of these at least once:

1. **Daily browsing**: your own folders, hidden files, sorting, a folder with thousands of files
   (Downloads, a game folder): is it fast, does it scroll cleanly?
2. **Preview**: images (incl. HEIC/RAW if you have them), PDFs, video and audio, text and code,
   archives. Tab opens the details.
3. **File work**: copy, move, rename, create folder and file (`a`, with a template from `~/Templates`),
   bulk rename (select several, `r`), undo, the task list (`w`).
4. **Trash**: delete, restore (`r` in the trash), empty (`E`).
5. **Tabs and places**: tabs, your Dolphin bookmarks (`g 1` to `g 9`; `b` adds one), recent files
   (`g r`), typed path (Ctrl+L).
6. **Archives**: open a zip or 7z like a folder, extract one, one with a password if you have one.
7. **Drag and drop**: drag files from Satchel into Zen (an upload), Discord, Dolphin, Kate or any
   GTK or Qt app, and from those into Satchel.
8. **Open with**: Enter on an image, a video, a text file, a `.desktop` file, a script. Is the
   right app chosen, is the prompt for programs clear?
9. **Drives** (after XF): plug a USB stick, `g u`, mount, copy a file, eject with `E`.
10. **Servers** (after XF): `g n` with an SSH or SMB address you use.
11. **Terminal here** (`T`), copy path (`c` chords), the zoxide jump (`z`) if you use it.
12. **Settings and keys**: change something in `~/.config/hecate-satchel/hecate-satchel.toml`; if you know
    yazi, try your own keys in `~/.config/hecate-satchel/keymap.toml`.

## Keep notes as you go

Open `results/h1.md` in your checkout (a form, one line per day is enough) and write while you use
it. Write down:

- what you reached for Dolphin to do, and why;
- anything slow, ugly or confusing, with the key you pressed;
- anything that lost, damaged or misplaced a file, **at once**, and tell me in the thread
  straight away: that one blocks the default whatever else happens.

## Report

At the end (day 7, or earlier if you're sure), run:

```
satchel-trial --report
```

and paste its output plus your filled-in `results/h1.md` into the H1 thread, or commit the file
yourself. I'll record it in `docs/plans/hecate-portal/results/h1.md`, send each problem back to the
task that owns the code (F1a to F2b) with an issuedb record, and ask you for the verdict: **make
Satchel the default, make it the default after fixes, or not yet.** Dolphin stays installed in
every case.
