# Clean Reconstruction Checkpoint — 2026-10-06

Status: FIRST FRESH RECONSTRUCTION IN PROGRESS

This is a small decision-bearing checkpoint, not a full execution transcript.

## Proven GREEN today

- Fresh Arch boots on the ASUS Zenbook UM3406GA.
- Operator session `asyraf` works.
- Network/Wi-Fi works.
- sudo/elevation works with the accepted NOPASSWD policy.
- Native package manifest: 123/123 installed.
- AUR/foreign manifest: 7/7 installed.
- TTY -> `startx` -> Openbox works.
- Alacritty and Chromium launch from the accepted Openbox shortcuts.
- Canonical shell/Openbox/session payloads are materialized.
- Canonical local workflow scripts match live.
- Neovim canonical config/lock match live.
- NVM v0.40.7 reconstructed; Node v24.20.0 / npm v11.19.0 active.
- Neovim generated Lazy/Mason state regenerated successfully.
- Howdy/PAM structure is active for `sudo` and `login`.
- Howdy face authentication succeeds.
- Password fallback succeeds after Howdy timeout/failure.
- Drive Sync shell is materialized and runtime path was proven.
- User/root rclone configs were restored and Google Drive OAuth reconnected; `ArchBackupCrypt:` resolves for both.
- SSH private recovery rotated to a new ED25519 key because the old key passphrase was unavailable.
- New SSH key authenticates to GitHub.
- Bitwarden recovery note was updated with the new SSH private key and its passphrase.
- New SSH fingerprint: `SHA256:bkvGAdIa2Kg2iZi0PPbWie23352St4NE9Qbz09RX8M8`.
- Codex CLI reconstructed; `codex exec` returned `CODEX_GREEN`.
- GlassPos clone completed; schoolai clone was in progress at the last checkpoint.

## Remaining before end-to-end GREEN

- Finish project source/bootstrap needed for normal work.
- Refresh Bitwarden copies of both rclone configs after OAuth reconnect.
- Final boot/storage/security proof: encrypted root, direct UKI, Secure Boot/signature state, recovery path.
- Final audio/device essentials proof.
- Final `update-pc` runtime proof and accepted app/workflow checks.
- Verify Steam/Waydroid remain excluded.
- Record final proof in `CURRENT_STATE.md`.
- Build a reconstruction executor so the next same-machine rebuild approaches:
  `clone -> run -> provide external secrets/logins -> prove -> READY`.

## UX / policy items still to settle

- Desired login UX: keep TTY/Howdy authentication, then optionally auto-start X/Openbox after successful login. This is distinct from unconditional getty autologin.
- App credential UX: recurring GNOME Keyring/password prompts must not remain as normal accepted workstation behavior. The exact app/keyring implementation should be canonicalized only after the intended baseline behavior is selected and proven.

