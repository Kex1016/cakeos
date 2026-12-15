# Portal and system services: progress

Plan: [../hecate-portal.md](../hecate-portal.md). This folder is the record of how it goes, kept
in git so every change has a commit.

| File | What goes in it |
| --- | --- |
| `README.md` (this file) | one row per task: state, branch, PR, hand-back |
| [`decisions.md`](decisions.md) | David's decisions, newest last, with the date |
| `handbacks/<task-id>.md` | what a task built, how it was checked, what it leaves open ([template](handbacks/TEMPLATE.md)) |
| `reviews/<review-id>.md` | a review's findings, blocking or not, and their fixes ([template](reviews/TEMPLATE.md)) |
| `results/` | measurements and reports (P0, F0, V0, H0, H1, T1 budgets) |
| `mockup-src/` | the scripts that draw D0's boards |

## Rules

- **States**: `not started`, `in progress`, `handed back`, `in review`, `merged`, `dropped`
  (say why in the hand-back or the decisions log).
- A task updates its own row when it starts (state, branch), when it hands back (state, PR,
  hand-back link) and when it merges. The row is the only place a task edits outside the
  paths it owns.
- A wave merges into `feat/portal-services` only when its review has no open blocking finding.
- Screenshots are not committed: they go to the project files (`hecate-portal/<task-id>/`) and
  the hand-back lists them.
- Commits: author and committer `Kex1016 <cakes@haiiro.moe>`, one conventional-commit subject
  line, no body, no trailers. Branches: descriptive (`portal/<what>`, `feat/portal-services`),
  never `claude/...` or a bare task id.

## Status

Nothing starts until David approves the plan. P5 is back (2026-12-12: the Sunshine work doesn't cover the RemoteDesktop and InputCapture portals). T4 doesn't depend on anything and can run whenever. L1 (Lua plugins) is a later task with no row yet.

| Task | Wave | What | State | Branch | PR | Hand-back / review |
| --- | --- | --- | --- | --- | --- | --- |
| P0 | 0 | Capture spike | handed back | hecate `portal/capture-spike` | none (spike) | [handbacks/P0.md](handbacks/P0.md), [results/P0.md](results/P0.md) |
| F0 | 0 | Satchel spike (DnD route, yazi crates) | handed back (route (b) on stock iced recommended; question 4 waits for X0) | hecate `portal/files-spike` | none (spike) | [handbacks/F0.md](handbacks/F0.md), [results/F0.md](results/F0.md) |
| D0 | 0 | Design boards | handed back (48 boards on the canvas, approved by David 2026-12-12) | cakeos `plan/hecate-portal` (`mockup-src/`) | [#23](https://github.com/Kex1016/cakeos/pull/23) | [handbacks/D0.md](handbacks/D0.md) |
| H0 | 0 | David's PC script | handed back | plan/hecate-portal | | [handbacks/H0.md](handbacks/H0.md), [results/H0.md](results/H0.md) (video and USB re-run done; only a PIN/passkey pairing is open) |
| V0 | 0 | libmpv-in-iced spike | handed back (route decided: subsurface, software fallback) | hecate `portal/mpv-spike` | none (spike) | [handbacks/V0.md](handbacks/V0.md), [results/V0.md](results/V0.md) |
| X0 | 0 | Wave 0 review | handed back (no blocking finding; route (b), stock iced recommended) | cakeos `plan/hecate-portal` | | [reviews/X0.md](reviews/X0.md) |
| P1a | 1 | Compositor capture work | merged (Wave 1, 2026-12-12); X3b #2 fix (toplevel-export removed) merged 2026-12-14, feat/portal-services ef5be31 | hecate `portal/compositor-capture` @ 3ef349e; fix `portal/drop-toplevel-export` @ 3090a7e (off 01a8fa3) | hecate draft PR #41 (`feat/portal-services`; fix via #44) | [handbacks/P1a.md](handbacks/P1a.md) |
| P1b | 1 | Compositor binds, activity, output state | merged (Wave 1, 2026-12-12) | hecate `portal/compositor-glue` @e849700 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/P1b.md](handbacks/P1b.md) |
| P1c | 1 | Output mirroring | merged (Wave 2, 2026-12-13) | hecate `portal/output-mirroring` @ 95ced28 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/P1c.md](handbacks/P1c.md) |
| C1 | 1 | Lens library (hecate-lens) | merged (Wave 1, 2026-12-12) | hecate `portal/lens-library` @ 16abd06 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/C1.md](handbacks/C1.md) |
| P2 | 1 | Crossroads skeleton + Settings, Inhibit, Notification, AppChooser, Access | merged (Wave 1, 2026-12-12) | hecate `portal/crossroads` @9d15527 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/P2.md](handbacks/P2.md) |
| F1a | 1 | Satchel engine (VFS, tasks, undo, trash, clipboard) | merged (Wave 1, 2026-12-12) | hecate `portal/satchel-engine` @a8c69c0 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/F1a.md](handbacks/F1a.md) |
| F1b | 1 | Satchel model (keys, openers, places, search, tags, git) | merged (Wave 1, 2026-12-12) | hecate `portal/satchel-model` @ 2e3bd2d; XF #4 fix on `portal/yazi26-keymap` @ a2656f9 (not merged) | hecate draft PR #41 (`feat/portal-services`) | [handbacks/F1b.md](handbacks/F1b.md) |
| F1c | 1 | Satchel archive explorer | merged (Wave 2, 2026-12-13) | hecate `portal/satchel-archive` @ b591883 (off `feat/portal-services` 5fd3a62) | hecate draft PR #41 (`feat/portal-services`) | [handbacks/F1c.md](handbacks/F1c.md) |
| S1 | 1 | Clipboard and udisks services | merged (Wave 1, 2026-12-12) | hecate `portal/clipboard-drives-services` @ a24690a | hecate draft PR #41 (`feat/portal-services`) | [handbacks/S1.md](handbacks/S1.md) |
| V1 | 1 | hecate-preview + hecate-mpv crates (Scry, Satchel) | merged (Wave 1, 2026-12-12) | hecate `portal/scry-media-crates` @ 18524f7 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/V1.md](handbacks/V1.md) |
| M1 | 1 | hecate-sysinfo + Wisp helper | merged (Wave 1, 2026-12-12) | hecate `portal/sysinfo` @ a72a48c | hecate draft PR #41 (`feat/portal-services`) | [handbacks/M1.md](handbacks/M1.md) |
| W1 | 1 | Ley services (pairing agent, VPN) | merged (Wave 1, 2026-12-12) | hecate `portal/ley-services` @ 835bf96 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/W1.md](handbacks/W1.md) |
| X1 | 1 | Wave 1 review | handed back (1 blocking: an F1b test fails in the Nix sandbox; gates for F2b and S2; P1c and F1c not reviewed, not started) | cakeos `plan/hecate-portal` | | [reviews/X1.md](reviews/X1.md) |
| E1 | 2 | Scribe widget (embeddable, read-only + edit) | merged (Wave 2, 2026-12-13) | hecate `portal/scribe-widget` @ cdba12c | hecate draft PR #41 (`feat/portal-services`) | [handbacks/E1.md](handbacks/E1.md) |
| V2 | 2 | Scry widget (embeddable) | merged (Wave 2, 2026-12-13) | hecate `portal/scry-widget` @ 3344c67 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/V2.md](handbacks/V2.md) |
| P3 | 2 | ScreenCast + Screenshot portals, live share picker | merged (Wave 2, 2026-12-13) | hecate `portal/screencast-screenshot` @ 8acd02a | hecate draft PR #41 (`feat/portal-services`) | [handbacks/P3.md](handbacks/P3.md) |
| P4 | 2 | GlobalShortcuts, Background, Wallpaper portals | merged (Wave 2, 2026-12-13) | hecate `portal/shortcuts-background-wallpaper` @ ff37157 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/P4.md](handbacks/P4.md) |
| F2a | 2 | Satchel browser | merged (Wave 2, 2026-12-13; X2 #14-#17 fixes d331edd merged too); XF #1 and #3 fixed 2026-12-14, handed back, not merged | hecate `portal/satchel-browser` @ d331edd; XF fixes `portal/satchel-xf-fixes` @ 824bbcc | hecate draft PR #41 (`feat/portal-services`) | [handbacks/F2a.md](handbacks/F2a.md) |
| S2 | 2 | Reliquary panel, drives UI | merged (Wave 2, 2026-12-13) | hecate `portal/reliquary-drives-ui` @ 5370ca0 | hecate draft PR #41 (`feat/portal-services`) | [handbacks/S2.md](handbacks/S2.md) |
| S3 | 2 | Idle and lock rules | merged (Wave 2, 2026-12-13) | hecate `portal/idle-lock-rules` @ afa337b | hecate draft PR #41 (`feat/portal-services`) | [handbacks/S3.md](handbacks/S3.md) |
| X2 | 2 | Wave 2 review (+ X1b: P1c, F1c) | handed back (blocking #1 fixed in P3 8acd02a / P4 ff37157 and E1's `.editorconfig` gate fixed in cdba12c, both re-checked 2026-12-13; P1c and F1c clean; F2a added 2026-12-13, no blocking for the wave, #14 before H1; locked screen-off for captures is David's call) | cakeos `plan/hecate-portal`; trial merge with F2a in project files `portal/X2/x2-trial2-merge.bundle` | | [reviews/X2.md](reviews/X2.md) |
| F2b | 3 | Satchel integration and finish | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/satchel-finish` @ 68b6f77 (off `feat/portal-services` 988f15d); merged as `portal/pad-route-satchel` @ d0bfdf0 (F2b + J1) | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/F2b.md](handbacks/F2b.md) |
| F3 | 3 | FileChooser portal | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/file-chooser` @ c3c2549 (off `feat/portal-services` 988f15d) | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/F3.md](handbacks/F3.md) |
| C2 | 3 | Memento (hecate-memento) | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/memento-recorder` | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/C2.md](handbacks/C2.md) |
| C3 | 3 | Lens panel | merged (2026-12-14, feat/portal-services ef5be31) | hecate `portal/lens-panel` @ ad1ad37 (off `portal/wave3-merge`, PR #43 head 91a1ab8) | hecate draft PR #41 (`feat/portal-services`, via #44) | [handbacks/C3.md](handbacks/C3.md) |
| S4 | 3 | Orrery (display management) | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/orrery-displays` @ dd3cbd0, hecate-greetd `portal/orrery-greetd-sync` @ 09d3b81 | hecate draft PR #41 (`feat/portal-services`, via #43); hecate-greetd draft PR #7 (`feat/portal-services` 0d5dc42) | [handbacks/S4.md](handbacks/S4.md) |
| P5 | 3 | RemoteDesktop + InputCapture | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/remote-input-capture` @ 4cc8300 (off `feat/portal-services` 988f15d) | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/P5.md](handbacks/P5.md) |
| E2 | 3 | Scribe app | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/scribe-app` @ a163c73; merged as `portal/pad-route-scribe` @ 6997418 (E2 + J1) | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/E2.md](handbacks/E2.md) |
| M2 | 3 | Wisp app (process monitor) | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/wisp-app` @ fbc6023; merged as `portal/pad-route-wisp` @ 1a49b19 (M2 + J1) | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/M2.md](handbacks/M2.md) |
| W2 | 3 | Ley pages, pad keyboard | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/ley-pages` @ f470d60 (off `feat/portal-services` 988f15d) | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/W2.md](handbacks/W2.md) |
| V3 | 3 | Scry app | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3); X4 #2 #4 #9 #10 fixes handed back 2026-12-14, not merged | hecate `portal/scry-app` @ c35a6bc; merged as `portal/pad-route-scry` @ b64e26a (V3 + J1); X4 fixes `portal/scry-x4-fixes` @ a91cbd5 | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/V3.md](handbacks/V3.md) |
| X3 | 3 | Wave 3 review | handed back (2026-12-13; 2 blocking: the file chooser accepts on the first Enter (F3), and the merge must stop the chooser overwriting Satchel's session; remote input answering shell dialogs is David's call; C3 not started, so its part waits for an X3b); both blocking findings fixed (F3 c3c2549, merge 3507e68) and the wave merged 2026-12-13 | cakeos `plan/hecate-portal`; trial merge in project files `portal/X3/x3-trial-merge.bundle` | | [reviews/X3.md](reviews/X3.md) |
| X3b | 3 | C3 review (Lens) | handed back (2026-12-14; trial merge on 01a8fa3 clean, Nix checks pass; 2 blocking: #1 C3, apps the shell starts are hidden from who is looking and the bar dot; #2 P1a, hyprland-toplevel-export captures unlisted, before master; 3 low; X3 #6 rerun: P3 e2e with OBS passes); re-check 2026-12-14: #1 (ad1ad37) and #2 (3090a7e) fixed, trial of both on 01a8fa3 passes the Nix checks and the live who-is-looking run, nothing blocks | cakeos `plan/hecate-portal`; shots and harness in project files `portal/X3b/` | | [reviews/X3b.md](reviews/X3b.md) |
| J1 | 3 | Pad route to apps | merged (Wave 3, 2026-12-13, feat/portal-services 01a8fa3) | hecate `portal/pad-route` @ 0554911, app branches `portal/pad-route-{scribe,scry,wisp,satchel}` | hecate draft PR #41 (`feat/portal-services`, via #43) | [handbacks/J1.md](handbacks/J1.md) |
| X4 | 3 | Apps review | handed back (2026-12-14, on feat/portal-services ef5be31; app tests 353/0, vm-scribe-helper 7/7 under TCG, Wisp matches top, Tailscale calls checked on a real tailscaled; 2 blocking: #1 M2, Wisp's root helper still unpackaged (before master); #2 V3, Scry's trash follows a planted per-drive trash folder (before T2 makes Scry the default); 7 not blocking; GPU, NM, BlueZ passkey, real-pad typing, exit node to a real peer and VA-API owed on David's PC); re-checked 2026-12-14 on ef5be31 + portal/wisp-helper fd6d68a + portal/scry-x4-fixes 07af17e: #1 fixed (vm-wisp-helper 9/9 under TCG with the real app), #2 #4 #6 #7 #9 fixed, both branches can merge; new blocking #10, another user's sticky `.Trash` can swap the trash folder mid-move in the shared hecate-trash (before T2 makes Satchel or Scry a default); second re-check 2026-12-14 on portal/scry-x4-fixes a91cbd5: #10 fixed (race re-run, 0 of 3,000 reach the other folder), both fix branches can merge; new blocking #11, Satchel's restore/delete/empty go by path, and "Empty trash" deleted a stand-in home through a planted drive trash folder's link (a stick is enough; before master and T2; don't empty Satchel's trash during H1 with a drive mounted that David didn't format); third re-check 2026-12-14 on portal/satchel-trash-handles 066f209: list, delete and empty fixed (repro lists and deletes nothing), but #11 stays open and blocking because the app's restore (`Job::Restore` -> undo -> `restore(Some(original))`) still follows a link on the drive and dropped a stick's file into a stand-in home; 066f209 can merge; new low #12 (`.`/`..` item names); fourth re-check 2026-12-15 on 23fd888: #11 and #12 fixed (the app's restore goes below the drive top, the stick item stayed in its trash; hecate-trash 13/0, Satchel undo/trash/restore 17/0), the branch can merge, nothing in X4 blocks | cakeos `plan/hecate-portal`; shots and logs in project files `portal/X4/` | | [reviews/X4.md](reviews/X4.md) |
| XF | 3 | Satchel review (Dolphin replacement) | handed back (2026-12-14, on feat/portal-services ef5be31; 4 blocking: #1 F2a/F1a folders shown again are stale until F5, #2 F1a/F2b a paused task can't be resumed, #3 F2a right-click and drop menu items do nothing on a mouse click, #4 F1b a yazi 26 keymap breaks j/k; 12 not blocking; USB stick, sftp, DnD with Dolphin/Zen/kitty, the admin helper and David's own keymap owed to H1); re-checked 2026-12-14 on ef5be31 + portal/satchel-xf-fixes 824bbcc + portal/satchel-pause-resume db9f8f6 + portal/yazi26-keymap a2656f9 (merge clean, crane tests 2,173/0): #1 to #4 fixed, nothing in XF blocks, the three branches can merge; Satchel's default still waits on X4 #10 (trash race) and H1 | cakeos `plan/hecate-portal`; shots and harness in project files `portal/XF/` (re-check in `portal/XF/recheck/`) | | [reviews/XF.md](reviews/XF.md) |
| H1 | 3 | David's Satchel trial | prepared 2026-12-14, waiting for David (build hecate `ef5be31` via `nix run`, XF runs in parallel) | | [h1/README.md](h1/README.md), [results/h1.md](results/h1.md) (his form) |
| T1 | 4 | VM test | merged (2026-12-15, hecate PR #45 into feat/portal-services 6a7d524); handed back (2026-12-14; `vm-portal-services` 31/31 steps pass in CI with KVM; budgets recorded under software rendering, most over, see results/T1.md; found: Crossroads wakes at idle (P2, low), recorder stop while starting (info)) | hecate `portal/vm-portal-services` @ 6d1b05b (off `feat/portal-services` ef5be31) | hecate draft PR #45 | [handbacks/T1.md](handbacks/T1.md) |
| T2 | 4 | cakeos wiring | not started | | | |
| T3 | 4 | Docs | not started | | | |
| T4 | any | Fix $EDITOR (nano on nushell) | merged | | b5c24b4 | [T4](handbacks/T4.md) |
| X9 | 4 | Final review | not started | | | |
