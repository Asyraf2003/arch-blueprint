# Zenbook Openbox minimal OSD (2026-10-09)

Scope: OSD satu kotak kiri atas, ringkas: angka volume/screen (tanpa %), × untuk mute/off, ○ untuk unmute, dan 1–3 untuk lampu keyboard. Stack tag mengganti notifikasi sebelumnya; timeout 800ms.

## Ownership
- `desired/host/zenbook/bin/zenbook-osd`: pengendali tombol Openbox.
- `desired/host/zenbook/dunst/dunstrc`: tema Dunst adaptif, global posisi kiri atas (notifikasi app lain ikut berubah posisi tetapi tetap bisa melebar).
- `desired/host/zenbook/openbox/rc.xml`: keybind XF86 volume, mic, screen, keyboard.
- `desired/host/zenbook/openbox/autostart`: memulai Dunst jika belum jalan.
- `scripts/apply-zenbook-osd.sh`: deployment runtime dengan preflight, salinan pemulihan, dan pilot untuk Openbox.

## Hardware assumptions and proof
- Audio through `wpctl` with `-l 1.0` on volume up/down, delta +/-5%, bounded 100%; prevents software amplification over nominal, not physical speaker safety guarantee.
- Screen backlight: `amdgpu_bl1` runtime seen, relative +/-5% of driver brightness, not measured nits.
- Keyboard LED: `asus::kbd_backlight`, levels 0..3 seen. Linux LED exposure does not prove Fn scan codes reach Openbox; verify separately.
- Dunst notifications must be tested in user X11 session; terminal/status tests are not visual proof.

## Fresh deployment without affecting installer feature branch
```bash
cd ~/projects/arch/arch-blueprint
git fetch origin main
git worktree add --detach ~/projects/arch-blueprint-osd-preview origin/main
bash ~/projects/arch-blueprint-osd-preview/scripts/apply-zenbook-osd.sh
```

The deployment script must not reset, stash, switch, or merge the original working branch. It checks other canonical `~/bin` entries for drift before touching the OSD slice, preserves backups under `~/.local/state/arch-blueprint-osd/`, and uses existing Openbox pilots (with rollback/receipt).

## Runtime proof
Press media keys then confirm the OSD in upper-left. Verify `zenbook-osd volume status`, `zenbook-osd screen status`, `zenbook-osd keyboard status`. If keyboard Fn keys are handled in firmware, the X11 bindings may not fire; do not infer success from the existence of `asus::kbd_backlight`.

## Remote verification
`python3 tests/test-zenbook-cli.py` and `python3 tests/test-zenbook-osd.py` require no pytest. Actual hardware/visual testing is intentionally deferred to device owner.

## Keyboard Fn OSD watcher (2026-10-10)
Runtime proof (UM3406GA): `xev -event keyboard` detects other Fn actions but not keyboard backlight Fn. Direct `zenbook-osd keyboard status` showed its indicator. Read-only polling `/sys/class/leds/asus::kbd_backlight/brightness` every 100 ms detected changes `3→0→1→2→3→0→1` during Fn presses and successfully triggered the Dunst popup.

Canonical `desired/host/zenbook/bin/zenbook-kbd-osd-watch` is a read-only singleton watcher. It takes its initial LED reading silently, shows OSD only on level changes, polls every 100 ms, and uses `flock` to avoid duplicate processes. `openbox/autostart` launches it at session start. The deployment script also starts it immediately in the current session.

If preview worktree already exists, update **only that worktree** (not the installer Codex branch):

```bash
git -C ~/projects/arch-blueprint-osd-preview fetch origin main
git -C ~/projects/arch-blueprint-osd-preview switch --detach origin/main
bash ~/projects/arch-blueprint-osd-preview/scripts/apply-zenbook-osd.sh
```

Proof: `KEYBOARD_WATCHER=RUNNING`, then press Fn keyboard-backlight and observe `×/1/2/3` upper-left. The watcher does not set LED levels. Mock suite: `python3 tests/test-zenbook-kbd-osd-watcher.py`.

This implements the keyboard OSD **in the canonical configuration**; the separate installer branch must still incorporate the updated `main` before fresh-install coverage can be claimed. The mountain wallpaper is not included in this change.
