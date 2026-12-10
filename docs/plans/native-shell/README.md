# Native shell: progress

Plan: [../native-shell.md](../native-shell.md). This folder is the record of how it goes, kept in
git so every change has a commit.

| File | What goes in it |
| --- | --- |
| `README.md` (this file) | one row per task: state, branch, PR, hand-back |
| [`decisions.md`](decisions.md) | David's decisions, newest last, with the date |
| `handbacks/<task-id>.md` | what a task built, how it was checked, what it leaves open ([template](handbacks/TEMPLATE.md)) |
| `reviews/<review-id>.md` | a review's findings, blocking or not, and their fixes ([template](reviews/TEMPLATE.md)) |
| `results/` | measurements and reports (N0 baseline, N1 spike, G0 pad holders) |
| `mockup-src/` | the scripts that drew the gamepad mockups, icons and controller glyphs |

## Rules

- **States**: `not started`, `in progress`, `handed back`, `in review`, `merged`, `dropped`
  (say why in the hand-back or the decisions log).
- A task updates its own row when it starts (state, branch), when it hands back (state, PR,
  hand-back link) and when it merges. The row is the only place a task edits outside the
  paths it owns.
- A wave merges into `feat/native-shell` only when its review has no open blocking finding.
- Screenshots are not committed: they go to the project files (`native-shell/<task-id>/`) and the
  hand-back lists them.
- Commits: author and committer `Kex1016 <cakes@haiiro.moe>`, one conventional-commit subject
  line, no body, no trailers. Branches: descriptive (`native/<what>`, `feat/native-shell`),
  never a bare task id.

## Status

Wave `pad` starts after Wave 3 (G0 runs with Wave 0); `any` can run whenever its needs are met.

| Task | Wave | What | State | Branch | PR | Hand-back / review |
| --- | --- | --- | --- | --- | --- | --- |
| N0 | 0 | Baseline of today's shell | handed back | `plan/native-shell` | [#17](https://github.com/Kex1016/cakeos/pull/17) | [`handbacks/N0.md`](handbacks/N0.md), [`results/N0-baseline.md`](results/N0-baseline.md) |
| N1 | 0 | Two-toolkit spike on hecate | handed back | hecate `native/toolkit-spike` @ `48663ed` | none (throwaway spike) | [`handbacks/N1.md`](handbacks/N1.md), [`results/N1.md`](results/N1.md) |
| R0 | 0 | Review of the spike | handed back | `plan/native-shell` | [#17](https://github.com/Kex1016/cakeos/pull/17) | [`reviews/R0.md`](reviews/R0.md): 2 blocking (N0 typing figure, pad rules before G1) |
| N2 | 1 | Kit (haiiro-iced) | merged (`4a3adcf`); R1 finding 1 fixed | hecate `native/haiiro-iced-kit` @ `4206704` | [hecate #19](https://github.com/Kex1016/hecate/pull/19) (merged via `feat/native-shell`), [hecate #20](https://github.com/Kex1016/hecate/pull/20) | [`handbacks/N2.md`](handbacks/N2.md) |
| N3 | 1 | Shell core | merged (`acbd0bd`); R3 #1/#2 fix merged (`09e5ea3`) | hecate `native/shell-core` @ `1afb12d`, `native/shell-core-redraws` @ `df6f424` | [hecate #20](https://github.com/Kex1016/hecate/pull/20), [hecate #28](https://github.com/Kex1016/hecate/pull/28) | [`handbacks/N3.md`](handbacks/N3.md) |
| N4 | 1 | Services (D-Bus and system) | merged (`d95ddee`) | hecate `native/shell-services` @ `b35bbbe` (R1 #4 fixed) | [hecate #20](https://github.com/Kex1016/hecate/pull/20) | [`handbacks/N4.md`](handbacks/N4.md) |
| N5 | 1 | Nix + CI | merged (`39c1227`); R1 findings 1–3 fixed | hecate `native/nix-ci` @ `4e5f02b` | [hecate #20](https://github.com/Kex1016/hecate/pull/20) | [`handbacks/N5.md`](handbacks/N5.md) |
| R1 | 1 | Wave 1 review | handed back | `plan/native-shell` | [#17](https://github.com/Kex1016/cakeos/pull/17) | [`reviews/R1.md`](reviews/R1.md): 2 blocking, both fixed; Wave 1 merged into hecate `feat/native-shell` @ `4a3adcf` (CI skips the shell and kit tests via `default-members`; packaged shell has no haiiro fonts) |
| N6a | 2 | Image helpers to Rust (no numpy, no opencv) | merged with Wave 1 (`a772898`); call sites not wired yet | hecate `native/image-helpers` @ `8fa072a` | [hecate #20](https://github.com/Kex1016/hecate/pull/20) | [`handbacks/N6a.md`](handbacks/N6a.md) |
| N6 | 2 | Bar, OSD, notification popups | merged (`8c9f217`) | hecate `native/bar-osd-notifications` @ `ebce628` | [hecate #21](https://github.com/Kex1016/hecate/pull/21) | [`handbacks/N6.md`](handbacks/N6.md) |
| N7 | 2 | Launcher, session screen, polkit dialog, share picker, region selector | merged (`86d2843`) | hecate `native/launcher-session-dialogs` @ `4d56527` | [hecate #22](https://github.com/Kex1016/hecate/pull/22) | [`handbacks/N7.md`](handbacks/N7.md): IME passes, key to frame median ~10 ms, RSS 240 MB on lavapipe (over 150 MB); kit: Pixelate blocks focus while animating |
| N8 | 2 | Alt+Tab in hecate (compositor-side, like the overview) | merged (`9b19b91`) (R2 #1 fixed) | hecate `native/alt-tab` @ `1d34400`; the fix adds `crates/hecate-shell/src/panels/alt_tab.rs` + one line in `panels/mod.rs` (N3's) | [hecate #18](https://github.com/Kex1016/hecate/pull/18) | [`handbacks/N8.md`](handbacks/N8.md) |
| R2 | 2 | Wave 2 review | handed back | `plan/native-shell` | [#17](https://github.com/Kex1016/cakeos/pull/17) | [`reviews/R2.md`](reviews/R2.md): 1 blocking, fixed in N8 `1d34400` (listing `altTab` left Alt+Tab dead); Wave 2 merged into hecate `feat/native-shell` @ `9b19b91`; 11 not blocking (RSS ~240 MB, kit focus while pixelating before N13, IME caret, notify/polkit switch-back untested) |
| N9 | 3 | Quick panel, media, equalizer, notifications list, updater | merged (`3c69656`) | hecate `native/quick-media-panels` @ `0480b50` | [hecate #26](https://github.com/Kex1016/hecate/pull/26) | [`handbacks/N9.md`](handbacks/N9.md) |
| N10 | 3 | Desktop widgets, free and windowed, drag, per-monitor lock | merged | hecate `native/desktop-widgets` @ `249861d` (feat/native-shell `bb644ea`) | [hecate #24](https://github.com/Kex1016/hecate/pull/24) | [`handbacks/N10.md`](handbacks/N10.md): 17 widgets both forms + wallpaper; Claude (N11) and Apple widgets not ported; RSS 370–400 MB on lavapipe; R3 #2 fixed (redraws only on change) |
| N11 | 3 | Claude panels and services (Python bridge kept) | merged: panels `f566139`, widgets (#27, reviewed in R3b) `743ed43` | hecate `native/claude-panels` @ `85364b3`; widgets `native/apple-claude-widgets` @ `705820b` | [hecate #25](https://github.com/Kex1016/hecate/pull/25), [hecate #27](https://github.com/Kex1016/hecate/pull/27) (merged via `feat/native-shell`); R3 #3 test race and the ask race fixed on #25 too (two small commits) | [`handbacks/N11.md`](handbacks/N11.md) |
| N12 | 3 | Settings app | merged (`5ebb8fc`) | hecate `native/settings-app` @ `c7804ba` | [hecate #23](https://github.com/Kex1016/hecate/pull/23) | [`handbacks/N12.md`](handbacks/N12.md): 14 pages + home tiles, QML parity test; no screenshots, weather tile open |
| R3 | 3 | Wave 3 review | handed back | plan/native-shell | | [`reviews/R3.md`](reviews/R3.md): 3 blocking (second bar layer at start-up, idle redraws/CPU, flaky Claude tests), all fixed and re-checked on the merge; Wave 3 merged into hecate `feat/native-shell` @ `f566139` (without #27) |
| R3b | 3 | Review of N11's Claude and Apple widgets (hecate #27, R3 #4) | merged | plan/native-shell | | [`reviews/R3b.md`](reviews/R3b.md): 1 blocking (the idle service spins a core while the brief or digest widget watches it, N4's `services/idle.rs`); merge with N10's change-only polling right, 9 other widgets add no idle redraws, tests 6/6 green; blocker fixed in hecate #29 (`506c251`, merged `14dec38`), re-checked: brief + digest on the desk 3012 → 51 CPU ticks in 30 s; #27 merged `743ed43` |
| N13 | 4 | Lock screen + PAM + idle lock | merged (`cfdba16`); R4 fixes in | hecate `native/lock-screen` @ `41ebd0a`; compositor fixes `native/session-lock-owner` @ `c3fd385` | [hecate #30](https://github.com/Kex1016/hecate/pull/30), [hecate #31](https://github.com/Kex1016/hecate/pull/31) (both merged via `feat/native-shell`) | [`handbacks/N13.md`](handbacks/N13.md): session lock on every output, PAM in a subprocess, fprintd/keyring, idle and pre-sleep lock; R3b #1 (idle spin) fixed in `services/idle.rs`; open: hecate lets a second lock client unlock (`handlers/mod.rs:453`), other panels' key handlers see lock keys |
| N14 | 4 | hecate-greetd greeter on the native lock screen | merged (hecate `ec979dc`, hecate-greetd `0f2b488`, relocked to hecate `ec979dc` in `9131d5a`) | hecate-greetd `native/native-greeter` @ `6ceabf2`, hecate `native/lock-greeter-mode` @ `fa642d9` | [hecate-greetd #4](https://github.com/Kex1016/hecate-greetd/pull/4) (merged), [hecate #32](https://github.com/Kex1016/hecate/pull/32) (merged via `feat/native-shell`, PR closed); central draft [hecate-greetd #5](https://github.com/Kex1016/hecate-greetd/pull/5) | [`handbacks/N14.md`](handbacks/N14.md): `hecate-shell greeter` on the session lock (overlay fallback), supervisor does greetd strictly in order over a socket pair, `qml/` and Quickshell gone; open: flake.lock pins unmerged hecate `c06beaa`, real greetd/DRM handover untested, tiny-skia shows black instead of blobs at unveil |
| R4 | 4 | Security review, lock and login | handed back; Wave 4 merged into hecate `feat/native-shell` @ `ec979dc` and hecate-greetd `feat/native-shell` @ `9131d5a` | plan/native-shell | | [`reviews/R4.md`](reviews/R4.md): 4 blocking at review, 2 at the first re-check; after re-check 2: 0 blocking (#4 and #15 hold, as do #1 to #3, #5 and #16 to #18); 13 not blocking (#6 to #14, #19, #20, and new #21: an app's drag icon over the lock screen, #22: a slow QML shell's widgets under the native lock) |
| N15 | 5 | Remove Quickshell, end4-pC, unused Qt modules and Python packages | merged (hecate `5706adb`, cakeos `bb73cdb`) | hecate `native/remove-quickshell` @ `00865c2` (the QML tree deletion is its own commit `a921d48`), cakeos `native/remove-quickshell` @ `0c0b4a1` | none yet | [`handbacks/N15.md`](handbacks/N15.md): closure 4182 to 2651 MiB; 5 groups of QML features have no native counterpart (wallpaper selector, screen translator, appleCards, iCloud Photos/Contacts/Cider library, GreeterSync): needs David; cakeos lock still pins the QML hecate-greetd |
| N16 | 5 | End-to-end VM test in hecate | merged (hecate `5706adb`) | hecate `native/e2e-vm-test` @ `ac30e6e` (8 commits on `feat/native-shell` `ec979dc`; merges cleanly with N15) | none (branch only) | [`handbacks/N16.md`](handbacks/N16.md), [`results/N16-perf.md`](results/N16-perf.md): check `vm-native-shell`, 19 steps, every panel shot; 2 full TCG runs (~2 h): 15 of 19 pass, failures are 2 shell bugs (blob desk draws no widgets, N10, blocking; fields lose keys when their surface comes up late: Claude ask N11, polkit N7) and 2 test races since fixed; perf: bar on both outputs 0.33 s, key to frame 10 ms, idle RSS 278 MB (under N0, over 150 MB), idle redraws not 0 |
| N17 | 5 | Docs (shell.md, CLAUDE.md) | merged (hecate `5706adb`, cakeos `b7b0776`) | hecate `native/shell-docs` @ `b77a3b6`, cakeos `native/shell-docs` @ `bde3c64` | none (branches only) | [`handbacks/N17.md`](handbacks/N17.md): hecate `docs/shell.md` rewritten for the native shell, cakeos CLAUDE.md hecate shell parts updated; open: the end state is not yet true until N15 removes the QML fallback, the greetd sync sentence is unverified |
| N22 | 5 | Port the QML leftovers N15 found, and N16's shell bugs | merged (hecate `5706adb`) | hecate `native/qml-leftovers` @ `084ef0d` (6 commits on `native/remove-quickshell` @ `00865c2`) | none (branch only) | [`handbacks/N22.md`](handbacks/N22.md): wallpaper selector, screen translator (tesseract + trans, not Google Cloud), Apple cards + contacts + Cider library + iCloud Photos, greeter sync, the 27 QML IPC targets; N16's blob desk, focus race and repos redraws fixed; found and ported a missing calendar sync (dav.py + Calendars service); shots in `native-shell/N22/` |
| R5 | 5 | Review of N22 and Wave 5 | handed back; Wave 5 merged (hecate `5706adb`, hecate-greetd `d38d357`, cakeos `59831b9`, draft cakeos #19) | plan/native-shell |  | [`reviews/R5.md`](reviews/R5.md): 3 blocking (shell panels take keys from any shell window, so a polkit password can reach the Claude ask or launcher and a card can send without a press; the QML bar's AirPods, Claude and updates segments lost with no decision; cakeos must relock hecate and hecate-greetd together), 12 not blocking (translator OCR reads only English and `$LANG` by default, `trans` gets screen text without `--`, stale docs); tests 453 pass, clippy and flake check clean, cakeos hecate and gnome presets evaluate with hecate-greetd `9131d5a`; VM run still going at review. Re-check on `native/r5-fixes` @ `c839864`: 1 blocking open (#3, the cakeos relock at the merge); #1, #2 and #5 to #12 hold, #4 partly; new #16 (`trans` still opens `file://` and `http(s)://` texts), #17 and #18, not blocking; tests 466 pass |
| N23 | 5 | Screen translator OCR on PaddleOCR, R5 #16 fix | handed back | hecate `native/paddle-ocr` @ `842ae28` | [hecate #33](https://github.com/Kex1016/hecate/pull/33) (draft, into `feat/native-shell`) | [`handbacks/N23.md`](handbacks/N23.md), [`results/N23.md`](results/N23.md): `hecate-ocr` (PP-OCRv6 small + v5 script recognizers) replaces tesseract, 0.4-0.7 s a 1080p screen vs 2-4 s, near-exact vs 48-89% line similarity, 362 MB vs 1.16 GB closure; R5 #16 fixed |
| G0 | 0 | Who holds the pad, on David's PC | handed back | `plan/native-shell` | #17 | `handbacks/G0.md`, `results/G0/` |
| G1 | pad | Pad service, owner check, mode switch | not started |  |  |  |
| G2 | pad | hecate: input-activity event, pointer hiding | handed back | hecate `native/input-activity` @ `3d1926a` | none yet (merges with the pad wave) | [`handbacks/G2.md`](handbacks/G2.md) |
| G3 | pad | Kit pad layer (part 4) | not started |  |  |  |
| G4 | pad | Games library and art (part 6 sources and art cache) | handed back | hecate `native/games-library` @ `aa5e005` | none yet (merges with the pad wave) | [`handbacks/G4.md`](handbacks/G4.md) |
| G5 | pad | Controller home, games page, launch flow, square menu (parts 6 and 7) | in progress (G1, G3, G4 run alongside; built on a local adapter) | hecate `native/controller-home` |  |  |
| G6 | pad | Pad layouts of the panels, keyboard typing in pad mode | in progress (on G3 `native/kit-pad-layer`; G1 mode API pending) | hecate `native/pad-layouts` | none yet |  |
| G7 | pad | Over a game: shell button, shell menu, binds, settings page | in progress | hecate `native/pad-shell-menu` |  |  |
| RG1 | pad | Gamepad input review | not started |  |  | `reviews/RG1.md` |
| G8 | pad | Gamepad VM test and budgets (part 12) | not started |  |  |  |
| G9 | any | Steam in gamescope, SteamOS mode with shims | PC run done 2026-12-09, fixes 1-2 open (helpers at absolute path, perf overlay) | hecate `native/steam-gamescope` @ `07ffa29` | none yet | [`handbacks/G9.md`](handbacks/G9.md), [`g9/`](g9/README.md), [`results/G9/`](results/G9/README.md) |
| G10 | any | hecate pointer-lock rule and release bind | handed back | hecate `native/pointer-lock-rule` @ `34f0b55` | none yet (merges with RG2) | [`handbacks/G10.md`](handbacks/G10.md) |
| G11 | any | Decky Loader | ready to start (G9 runs on the PC) |  |  |  |
| RG2 | any | Steam and Decky review | not started |  |  | `reviews/RG2.md` |
| N21 | any | CakeOS GUI installer in the native kit | not started |  |  |  |
| N20 | design | Pad designs in the haiiro design system | handed back (design-system move waits for David) | `plan/native-shell` | [#17](https://github.com/Kex1016/cakeos/pull/17) | [`handbacks/N20.md`](handbacks/N20.md) |
| N18 | 5 | Final review | not started |  |  | `reviews/N18.md` |
