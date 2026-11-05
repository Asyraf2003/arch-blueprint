# Zenbook feature policy and recovery

Use [the reconstruction runbook](21-clean-reconstruction-runbook.md) for order,
package installation and host apply/verify. Canonical implementations live under
desired/host/zenbook; command help and component READMEs describe their interfaces.
This file retains operator policy and recovery exceptions, not acceptance logs.

## Power and input

- bat initializes 100% charge limit, balanced platform profile and display-off/
  suspend at 3/30 minutes on its first invocation in a boot (including session
  idle startup). Manual changes survive same-boot session restart/resume.
  Do not add a 24-hour charging timer. The initialized-boot receipt is generated
  state, not a reconstruction input. Rollback must restore script, idle config
  and native values deliberately; deleting a script does not restore hardware.
- epp 1/2/3 selects power/balance_performance/performance for amd-pstate-epp.
  It is runtime-only and must not change governor or platform profile. Review
  ownership if a power manager is introduced; do not run competing writers.
- Hibernation needs a working storage/resume/recovery path and a demonstrated
  need from suspend drain. S0 support alone does not justify allocating swap
  or changing UKIs.
- Keep libinput acceleration 0.7 and the NumberPad policy in
  [input/numberpad-policy.conf](../desired/host/zenbook/input/numberpad-policy.conf).
  Reconstruct through [input instructions](23-zenbook-input-reconstruction-2026-10-07.md).
  Match Linux I2C identity before writes; Windows bus names are not Linux numbers.
- F1-F3 retain volume/mute, F4 manual keyboard lighting. kbd controls automatic
  lighting, not another manual brightness interface. Its ALS thresholds are
  <=10 lux on at level3 and >=30 lux off, with hysteresis; manual F4 takes over.
  Typing inactivity timeout is controlled by the existing kbd implementation.
  OFF preserves the current level. Recovery must not overwrite later manual
  changes or another LED trigger; invalid/ambiguous sensors are unavailable.
- Keep existing gesture/shortcut mappings and system Touchegg ownership.

## Display

- Wallpaper is enabled at startx; OFF is session-local. Use the wallpaper
  reconciler's apply/verify/rollback, which retains three artworks and supports
  old five-asset and current six-asset backups. Never restore stale startup
  or helpme snapshots over newer features.
- malam uses Redshift/RandR, starts AUTO at startx and uses warm4500K.
  Manual ON/OFF is session-local. Do not stack ICC/gamma owners. Normal OFF
  restores the saved LUT; after lost ownership/crash, restart the X session
  rather than guessing a reset from scalar gamma.
- baca grayscale uses the existing CTM/gamma path. Preserve foreign-transform
  refusal and restore only owned state. It is not an OEM gamut calibration.
- [OLED](../desired/host/zenbook/oled/README.md): permanent startx behavior in
  both PC modes, Picom render shift every60s, radius1px/nine positions. Do not
  restore the rejected flickering RandR implementation or claim panel compensation.
- [Fokus](../desired/host/zenbook/fokus/README.md): explicit on/off, default OFF;
  preserve active-window/input behavior and its compositor ownership checks.
- [UMA](../desired/host/zenbook/vram/README.md): operator choice is1GiB.
  Requested allocation and effective postboot allocation are separate. Keep
  device/options guards; Windows AdapterRAM is not a Linux readback.
- HDR, OEM gamut/Splendid and flicker-free dimming have no validated substitute
  in this Xorg baseline. Do not call gamma brightness an equivalent.

## Audio and camera

- vol/mic remain the user controls. [OEM audio](../desired/host/zenbook/audio/README.md)
  preserves physical gain/mute/default routing, guards the speaker port and
  bypasses headphones/other outputs. It is static tuning, not Dolby Atmos.
  Stop the owned worker before file rollback; do not restore runtime PIDs.
- ai mic uses RNNoise on CPU. Preserve native capture-demand routing and
  headset HFP/A2DP follow behavior; source node IDs are runtime values.
  Its recovery receipt is generated local state. Do not remove a filter
  solely by name or silently change gain/default/mute during recovery.
- Camera AI uses one public input and a private physical RGB broker; OFF removes
  blur, not the physical camera. Demand opens the camera, release closes it.
  Preserve RGB private-group and IR root/Howdy permissions, exact USB/path
  guards and password fallback. Reconstruct model assets with camera/reconcile.py.
  Model inference tests do not establish call quality or face-authentication.
- Unmerged candidates already implement AI speaker (#87), framing (#91),
  eye correction (#106), captions (#94/#115), Android transfer/mirror (#85/#96)
  and casting (#100). Inspect those sources before adding a replacement.
  Their review/deployment and physical quality acceptance remain separate
  from main. None establishes NPU acceleration or Windows algorithm equivalence.

## Network and recovery

- [Smart Wi-Fi](../desired/host/zenbook/wifi-smart/README.md) owns optimizer
  policy; NetworkManager owns connections. Preserve trust gates, manual holds,
  hotspot coordination and scoped recovery. Do not force a disconnect for tests.
- BlueZ starts at boot; the radio remains OFF until bt on. The exact replay is
  in the runbook. Do not add an airplane-mode wrapper.
- USB4 authorization, dock/PD/display behavior, 6GHz and Miracast need actual
  peer/device proof. Do not force regulatory settings or open global firewall
  rules from Windows capability flags.
- OEM facts and binaries belong in pc. Current codec/subsystem and normalized
  Dolby XML still match the retained tuning; the Windows CRLF hash differs
  from Git LF without a parameter change. Do not copy Windows services.
- TPM readiness does not prove old sealed credentials can decrypt. Use the
  [SSH recovery procedure](24-tpm-ssh-agent-autoload-2026-10-07.md), including
  interactive re-enrollment when needed. Keep secrets outside Git.