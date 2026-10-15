# UMA allocation intent — Zenbook UM3406GA

Operator decision16October2026: **512MiB dedicated UMA**, public preset `vram 1`.
The operator does not game and chose the initial512MiB baseline over a pending1GiB request. This is a dedicated reservation, not a limit on all GPU-accessible system memory; [amdgpu memory domains](https://docs.kernel.org/gpu/amdgpu/driver-core.html#memory-domains) distinguishes GTT system RAM from BIOS-carved VRAM.

Reconstruction materializes `../bin/vram` to `~/bin/vram` mode0755 through the existing CLI workflow. No package/service/autostart/bootloader hook. Firmware owns allocation persistence; do not copy another machine's generated journal or automatically replay sysfs values.

1. Run `vram` read-only and check host/device/options availability.
2. If requested allocation differs from this approved512MiB intent, explicitly run `vram 1`. The CLI validates exact hardware/options, journals before writing, verifies request readback and attempts bounded recovery on failure. If already selected, it avoids another firmware write.
3. At the operator's next planned reboot, run `vram` again. Require setting1/512MiB and active512MiB; after a recorded request, VERIFIED_AFTER_BOOT confirms the separate boot observation. An immediate MATCH alone cannot prove next-boot retention. Never reboot automatically.

Current proof: an observed pending1GiB request was restored to the approved512MiB request; native active memory remained512MiB and request/effective MATCH. Next-boot retention and operator CLI acceptance are separate pending checks. See CURRENT_STATE.md for the local recovery evidence path.

Recovery: review the private before/request journal and current hardware first; selecting the previous public preset requests its former allocation, effective after reboot. Restoring512MiB (`vram 1`) is the approved baseline. Removing the script does not undo firmware state. On foreign state or RECOVERY_FAILED, stop and resolve ownership rather than overwriting blindly. If a different future allocation prevents OS boot, use available firmware UMA/default setup or ASUS recovery; Linux rollback cannot be promised before Linux boots.
