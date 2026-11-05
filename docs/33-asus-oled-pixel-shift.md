# OLED shift implementation boundary

Reconstruction, controls and recovery:
[component README](../desired/host/zenbook/oled/README.md).
The source, tests and pinned Picom API header remain beside the implementation.

The OEM reference is in the pc repository under
pc/zenbook-um3406ga/raw/oled-care-2026-09-26.
Do not copy or execute the Windows binary as an Arch runtime dependency.

Reproduce the static analysis with:

```sh
python3 scripts/analyze-asus-oled-shifter.py /path/to/AsusOLEDShifter.exe --config /path/to/config.ini
```

The analyzer checks the pinned binary hash, timer instructions and offset table.
The captured OEM interval is200s, radius1px and FSE positions:
(0,0), (1,0), (1,1), (0,1), (-1,1), (-1,0), (-1,-1), (0,-1), (1,-1).
Wallpaper/icon and allowlisted-window paths do not prove whole-panel scanout
movement; the FSE table is not the entire Windows desktop algorithm.

Operator policy deliberately uses60s and shifts the whole composed eDP-1 image
through Picom. RandR transform writes were rejected because they caused visible
flicker even without a mode=None transition. Preserve the Picom path and its
ownership/topology checks. Neither implementation proves firmware compensation
or measurable burn-in prevention.