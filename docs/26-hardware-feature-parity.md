# UM3406GA: feature parity dan bukti

Evidence Windows dibaca langsung dari clone lokal `Asyraf2003/pc/pc/zenbook-um3406ga/`: capability/feature-stack/OEM capture 2026-09-25, capability map, touchpad/audio, post-service, OLED Care 2026-09-26, serta referensi XML Dolby. Tidak ada binary/ICC OEM yang diimpor ke blueprint.

Status pada tabel menyatakan kualitas **implementasi/bukti yang telah tersedia**, bukan hasil otomatis target install baru. `IMPLEMENTED_VERIFIED` hanya berlaku pada fresh-target terdahulu yang proof-nya dipersist di `CURRENT_STATE.md`; semua target berikutnya harus membuktikan ulang perilaku. Report installer dapat memiliki PASS untuk artifact yang cocok sekaligus GAP untuk perilaku.

| Capability Windows / komponen | Status | Arch implementation/evidence | Proof/backlog yang tersisa |
|---|---|---|---|
| UEFI/LUKS/ext4/direct UKI | IMPLEMENTED_VERIFIED | Path boot sebelumnya terbukti; installer menghasilkan identity/UKI baru | Fresh boot, BootCurrent, kernel/UKI, passphrase recovery |
| Secure Boot + LUKS TPM | IMPLEMENTED_UNVERIFIED | Gate native sbctl + signed initrd PCR; security final belum GREEN | Firmware enrollment, enabled reboot, auto-unlock dan recovery |
| Wi-Fi MT7922 / 6E | IMPLEMENTED_VERIFIED | mt7921e exposure + network baseline; NM automatic | Fresh connectivity; Linux 6 GHz throughput/channel belum dibuktikan |
| Bluetooth manual | IMPLEMENTED_VERIFIED | BlueZ service boot, radio OFF, canonical bt; reboot proof terdahulu | Installer boot-policy replay harus diuji fresh |
| OLED DPMS protection | IMPLEMENTED_VERIFIED | bat + xset: display-off 180 detik terbukti | Fresh X DPMS/persistence; tidak mengklaim pixel shift |
| Pixel Shift / Pixel Refresh OEM | GAP | Windows helper/timer/window-moving dan screensaver terbukti; interface Linux belum ada | Cadence/offset/native interface reliable sebelum implementasi; jangan jalankan EXE/SCR Windows |
| Flicker-Free Dimming | UNSUPPORTED | Tidak ada mekanisme native 1:1 terbukti | brightnessctl tidak membuktikan PWM/flicker equivalence |
| Color profile / Splendid / gamut | GAP | Windows ICC tersedia sebagai reference di pc; tidak didistribusikan | Lisensi, kalibrasi panel dan loader X11; preset Vivid/Eye Care bukan equivalence otomatis |
| Refresh/resolution | IMPLEMENTED_UNVERIFIED | Kernel/Xorg native memilih mode; Windows capture 1920x1200 60 Hz | xrandr/EDID pada target; jangan memaksa mode generic 120 Hz |
| Target Mode/night light/grayscale | OPTIONAL | Kandidat userspace; bukan canonical config yang diterima | Pilihan UX/capability dan proof sebelum paket tambahan |
| Realtek ALC294 + Cirrus amp | IMPLEMENTED_VERIFIED | PipeWire/WirePlumber speaker/mic behavior; firmware loaded terdahulu | Fresh speaker/mic, kernel firmware diagnostics. Windows CSC3551/CS35L51 tidak diganti dengan asumsi nama driver Linux CS35L41 |
| Dolby Atmos OEM | GAP | XML menyatakan DAX3 Windows/DolbyAtmos, intelliGo/Realtek DSP wrapper | Tidak ada licensed Linux Atmos runtime proven. XML memuat security-key OEM, tidak dipublish/disalin. Speaker audible bukan Dolby PASS |
| DSP/noise cancellation | OPTIONAL | EasyEffects/LSP/Calf/noise-suppression packages canonical | Preset/workload/difference audible belum accepted; jangan otomatis meniru tuning OEM proprietary |
| Radeon 840M GPU | IMPLEMENTED_VERIFIED | amdgpu device binding proved; vulkan-radeon canonical | Fresh driver/render node; Vulkan/OpenGL workload actual belum dibuktikan |
| GPU video encode/decode / OBS | IMPLEMENTED_UNVERIFIED | Mesa/PipeWire/OBS capability packages, native drivers | Codec-specific VA-API decode/encode output + CPU/GPU utilization/result quality; device node bukan workload proof |
| Streaming DRM | GAP | Chromium/Brave providers tersedia | Provider CDM licensing/auth, supported streaming test dan resolution; jangan bundel Widevine binary Windows |
| RGB/IR camera | IMPLEMENTED_VERIFIED | UVC video0/1 RGB + video2/3 IR topology proved | Fresh capture/IR identity; installer menolak binding Howdy bila IR identity tidak cocok |
| Howdy | IMPLEMENTED_UNVERIFIED | Exact config/browser-auth + semantic PAM owner accepted | Re-enroll locally, face attempt, failed-face password fallback dan native nologin gate |
| Camera Studio Effects / AI | GAP | Windows auto framing/eye contact/blur proven | Linux runtime/workload, model licensing dan actual processing proof; RGB/NPU presence tidak cukup |
| AMD XDNA NPU 1022:17f0 | IMPLEMENTED_UNVERIFIED | amdxdna exposure dan accel0 proven; firmware native | Linux runtime compatible Krackan2, runnable licensed model/workload, numerical result + accelerator utilization. Tidak install guessed AUR/runtime |
| Battery Care native limit | IMPLEMENTED_VERIFIED | BAT0 charge_control_end_threshold + canonical bat | bat mobile/desk/full effect/persistence; tidak memaksakan limit preference baru |
| 24-hour Instant Full-Charge return | OPTIONAL | OEM Windows policy; canonical bat memiliki manual full/mobile | Timer bukan accepted baseline; tidak menambah daemon otomatis |
| Platform profile | IMPLEMENTED_VERIFIED | quiet/balanced/performance interface + bat | Native control target fresh; tidak install asusctl berdasarkan branding |
| Suspend / Sleep Assistant | IMPLEMENTED_UNVERIFIED | s2idle exposed; bat idle suspend request 10 menit | Actual suspend/resume/drain measurement. Hibernate/suspend-to-hibernate tidak ada swap disk, bukan baseline |
| Touchpad / NumberPad | IMPLEMENTED_VERIFIED | ASUP1415 exact topology, tap/accel0.7, pinned v7.2.3/custom UX, group/service lifecycle | Full relogin/startx + service + numeric UX; another touchpad path harus diadaptasi |
| Gestures | IMPLEMENTED_UNVERIFIED | natural scroll/3-finger behavior observed; Touchégg canonical | New reconciler persistence + 4-finger desktop switching belum closed |
| Keyboard backlight / ALS | IMPLEMENTED_VERIFIED | asus::kbd_backlight 0..3, IIO als actionable exposed | Fresh interfaces; ambient automation/timeout/power-source preference OPTIONAL |
| Fn lock | GAP | No checked native fnlock interface | Firmware/ACPI exposure required; do not assume toggle support |
| USB4 | IMPLEMENTED_VERIFIED | thunderbolt domain0 security=user + ucsi_acpi exposure | Real dock/authorization/link throughput is workload-specific OPTIONAL |
| CPU AMD EPP / shared GPU allocation | OPTIONAL | amd-pstate-epp exposed; baseline stock policy | No speculative optimization; OEM memory-allocation control requires interface evidence |
| TaskFirst / SmartConnect / hotspot | OPTIONAL | Native NM priority/roaming and Linux networking candidates | Actual use case before QoS layer; credentials remain local |
| Wireless display / sharing / captions / geolocation | OPTIONAL | Windows UX reference; no dedicated GPS proven | Linux provider/capability proof per use case; do not infer GPS hardware |

Backlog order: installer fresh critical boot/storage/account/network/session proof first; then independent audio/camera/GPU video/DRM behavior; then signed security closure and measured NPU workload if a workload is selected. Optional parity never becomes a false PASS or blocks unrelated base installation.
