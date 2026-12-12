# Portal and system services: decisions

David's decisions, newest last. Add an entry the day a decision is made, and change the plan in
the same commit when it moves the plan.

## 2026-12-11

- Asked for a plan (not code): a hecate portal backend (file picker, screen cast, screenshot,
  open URI, settings, inhibit, global shortcuts and more), idle and lock rules, clipboard
  history, auto-mounting removable drives, screen recording, display management, a native file
  manager after yazi, and "the screencast program".
- Carried over from the native shell: iced + haiiro-iced, the haiiro design system, no QML, Rust
  in hecate's workspace.
- Added four native iced apps to this plan (part 10, tasks V0-V2, M1-M2, W1-W2, E1, X4): a text
  editor with the file manager's keys, a btop-like process monitor with a Game Mode view, a
  network and Bluetooth manager usable from the pad, and an image and media viewer sharing
  preview code with the file manager.
- The viewer may use libmpv ("Image viewer can use mpv after all"), but "should not draw
  everything with mpv": stills are drawn natively in iced; libmpv draws video, audio, animated
  and HDR images, and formats the native decoder can't read.
- The viewer and the text editor are embeddable widgets (E1, V2) with apps around them (E2,
  V3), so the file manager previews images and media with the viewer and text with the editor
  (read-only, open question 19). The editor has syntax highlighting.
- The embedded editor in the file manager's preview is read-only (open question 19).
- The file manager replaces Dolphin for David, so it must be polished, but it is not a Dolphin
  clone: it feels like yazi. Part 8 was rewritten around that: yazi decides the feel, Dolphin's
  capabilities are the checklist (a parity table), and F1/F2 were split into F1a/F1b/F2a/F2b with
  a Dolphin-replacement review (XF) and a trial on David's PC (H1) before it becomes the default.

## 2026-12-12

- Names: the portal backend is **Crossroads**, the capture library and capture panel **Lens**,
  the screen recorder **Memento**, display management **Orrery**, the file manager **Satchel**,
  the text editor **Scribe**, the image and media viewer **Scry**, the network and Bluetooth pages
  **Ley**. Crates are `hecate-<name>`; the old names are mapped in the plan's Names table. The
  process monitor (Familiar and Cauldron turned down) and the clipboard history are not named yet
  (open question 13).
- The last two names: the process monitor is **Wisp** (`hecate-wisp`, was `hecate-top`) and the
  clipboard history is **Reliquary** (panel `panels/reliquary`). Open question 13 is closed.
