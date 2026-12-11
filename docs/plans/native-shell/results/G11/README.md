# G11 results: Decky Loader, David's PC

Run 2026-12-10 (CET evening) with `g11/decky-check.sh` and hecate `native/decky-loader` @
`43b90ec`, Steam in gamescope from G9's `hecate-steam`. Decky ran as the temporary root unit
`decky-g11` with plugins as David's own user (not the option's default `decky` user). Home paths
are `~`, the user name is `<user>`.

| File | What it is |
| --- | --- |
| `env.txt` | step 1: tools, no CEF file yet, no Decky installed, nothing on 1337/8080 |
| `start.txt` | step 2: the build (same store path as the cloud build, `jwrhpyl3...-decky-loader-3.3.1`), CEF file created, unit up on `127.0.0.1:1337` |
| `record.txt` | step 6: unit, processes and their users, plugins, ports, the last 150 lines of Decky's log |

## Per step

| Step | Result | Evidence |
| --- | --- | --- |
| 2 Start | Built from the flake on the PC, unit active, Decky listens on `127.0.0.1:1337` only | `start.txt` |
| 3 Decky in Steam in gamescope | Works: the Decky tab is in the quick access menu (David: "everything seemed to work perfectly") | David's message |
| 4 ProtonDB Badges | Installed from the store and works: badges on game pages; its backend runs as `<user>`; Decky fetches ProtonDB summaries for the library | `record.txt` processes, log |
| 4 SteamGridDB | Installed and works (art applied); its backend runs as `<user>`; Decky fetches from the SteamGridDB API | `record.txt` processes, log |
| 5 Version | v3.3.1 | `record.txt` (process title) |
| Ports | Steam's CEF debugging: `127.0.0.1:8080` (steamwebhelper), localhost only. Decky: `127.0.0.1:1337` | `record.txt` |
| Errors | none in the recorded log (no `ERROR`, no traceback) | `record.txt` |

Both plugins turned out to have a Python backend (ProtonDB Badges' `main.py` is 60 lines,
SteamGridDB's 151); neither asks for the `root` flag. A plugin with no backend at all wasn't
tried; it only needs the frontend injection, which both showed working.
