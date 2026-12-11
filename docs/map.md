# Map (PATH -> Doc -> Criticality -> Restore)

## Mapped

| PATH | Doc | Criticality | Notes |
|------|-----|-------------|-------|
| /etc | docs/41b-etc-inventory.md | Critical | /etc inventory; evidence is not automatically desired state |
| / | docs/01-root-fhs.md | High | FHS + merged-/usr |
| cleanup ADR | adr/0005-cleanup-policy.md | Medium | Decision log for cleanup approach |
| vpn ADR | adr/0006-vpn-baseline-and-secrets.md | High | Decision log for VPN + incident remediation |
| systemd enabled units | docs/10-services-baseline.md | High | Baseline service state |
| account / sudo | docs/11-account-sudo.md | Critical | Zenbook operator identity + unrestricted NOPASSWD reconstruction contract |
| package reconstruction | docs/12-package-reconstruction.md | Critical | Zenbook Model A manifests + pacman/AUR reconstruction contract |
| audio stack | docs/20-audio.md | High | PipeWire + WirePlumber + Rust `blueprint-media` engine |
| smart media architecture | docs/79-rust-smart-media-architecture.md | High | Pure-Rust Camera/Mic/Audio context & device engine + manual acceptance matrix |
| cleanup policy | docs/30-cleanup-policy.md | Medium | Rules for removing orphans safely |
| cleanup orphans | docs/31-cleanup-orphans.md | Medium | Decisions for orphan removal candidates |
| orphan packages (KEEP set) | docs/31-cleanup-orphans.md | Medium | pacman -Qdtq snapshot tracked; do not remove without new evidence |
| /etc baseline snapshot | docs/40a-etc-baseline.md | Critical | Historical/reference snapshot; current boundary docs decide restore intent |
| boot baseline | docs/60-boot-baseline.md | High | UEFI + direct UKI + Secure Boot on ESP (/boot) |
| network baseline | docs/61-network-baseline.md | High | NetworkManager + dns=none + pinned /etc/resolv.conf |
| storage baseline | docs/62-storage-baseline.md | High | target-specific storage identities + direct-UKI boot handoff |
| vpn baseline | docs/63-vpn-baseline.md | High | WireGuard usage + secrets policy + migration rules |
| home manifest | docs/70-home-manifest.md | Critical | /home structure + foreign packages inventory + safety rules |
| local workflow scripts | docs/13-local-workflow-scripts.md | Critical | critical scripts promoted; Android/Waydroid and Steam excluded from initial baseline |

## TBD

| PATH | Doc | Criticality | Notes |
|------|-----|-------------|-------|
