# G12 results: David's pad

## Run 1 (2026-12-10), `run1/`

GameSir pad on its 2.4 GHz dongle (`3537:103e`), XInput mode: `xpad` names it "Generic X-Box
pad" (`event30`); the dongle's second USB interface is HID, with a keyboard (`event31`), a mouse
and a vendor node, and `hidraw9`. Kernel 7.3.6-cachyos. A is printed at the bottom.

| Button | Code | Shell default |
| --- | --- | --- |
| + / - / Home | `BTN_START` / `BTN_SELECT` / `BTN_MODE` on `event30` | Menu / View / Guide: right, no map needed |
| A B X Y (bottom, right, left, top) | `BTN_SOUTH`, `BTN_EAST`, `BTN_NORTH`, `BTN_WEST` | xpad's own order, which the default table follows: right |
| L, R, stick clicks | `BTN_TL`, `BTN_TR`, `BTN_THUMBL`, `BTN_THUMBR` | right |
| ZL, ZR | `ABS_Z`, `ABS_RZ` (analog) | right |
| D-pad | `ABS_HAT0X`/`ABS_HAT0Y` | right |
| Capture | `KEY_LEFTMETA` (0x7d) on the dongle's **keyboard** `event31` (the first key of a key combo) | not a pad button: reaches hecate as a keyboard shortcut |
| 4 grips | nothing on any evdev node | not visible to Linux in this mode (see the hidraw run) |

The `hidraw` step found no HID device because it only looked at the pad node (xpad); the script
now looks at every node of the pad, so `hidraw9` gets captured on a re-run.

## Run 2 (2026-12-10), `run2/hidraw.json`

Raw reports of the dongle's HID interface (`hidraw9`) while each button was held 3 s:

- **Capture** = keyboard report `01 08 00 00 46 ...`: modifier Left GUI, key 0x46 PrintScreen,
  i.e. **Super+Print** (Windows' screenshot key). hecate binds `Mod+Print` to the shell's
  `padCapture` (a whole-screen screenshot) on `native/pad-mapping` @ `cfca903`. Pressing it also
  briefly shows the workspace numbers (holding Super does that), since Super goes down first.
- **The four grips**: no report differs from hands-off (only the idle `02 00..` mouse and `06 00..`
  vendor reports). In XInput mode the grips never leave the pad unless they are assigned to
  another button on the pad itself (GameSir's own button-mapping combo or app).
