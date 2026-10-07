# CURRENT_STATE — Personal Arch v2

Updated: 2026-10-07
Phase: FIRST FRESH RECONSTRUCTION
Status: IN PROGRESS / INPUT + TPM-SSH CLOSED / HARDWARE CAPABILITY PHASE NEXT

This file is the single current operational handoff.
Stable goal/method live in `PROJECT_DOCTRINE.md` and `AGENTS.md`.
Historical evidence/docs do not override this checkpoint.

## GOAL

Prove that a fresh Arch installation can be rebuilt into the accepted Personal Arch v2 workstation from:
- canonical repository intent;
- explicitly classified provider/generated state;
- explicitly classified private recovery inputs;

without depending on undocumented state or chat history.

## CURRENT FACT

A genuinely fresh Arch target is now running on the UM3406GA and the first clean reconstruction is in progress.

Decision-bearing proof already established on this fresh target:
- fresh Arch boots and reaches TTY -> `startx` -> Openbox;
- canonical native/AUR package intent has been installed;
- touchpad tap-to-click is persistent through the canonical Xorg rule;
- accepted touchpad acceleration is `libinput AccelSpeed=0.7`;
- integrated ASUS NumberPad hardware/protocol/service/custom UX is GREEN;
- `desired/host/zenbook/input/reconcile.sh apply` returns `ZENBOOK_INPUT_APPLY=PASS`;
- TPM2-backed SSH passphrase storage + `ssh-agent.socket` autoload is GREEN;
- canonical SSH replay returns `SSH_TPM_CREDENTIAL=REUSED`, `SSH_AGENT_SOCKET=PASS`, `SSH_TPM_CREDENTIAL=PASS`, and `SSH_KEY_AUTOLOAD=PASS`;
- the TPM/SSH replay bug caused by probing a root-only credential directory as the operator was fixed in canonical `main`;
- final reboot/login -> `startx` proof returned `NUMPAD_RUNTIME_SERVICE=PASS`, `ZENBOOK_INPUT_RECONCILE=PASS`, SSH TPM/agent PASS markers, and `ZENBOOK_HOST_VERIFY=PASS`;
- UM3406GA input and TPM-backed SSH autoload are therefore CLOSED.


Canonical package intent:
- 123 native packages;
- 7 AUR packages.

Initial baseline exclusions:
- Steam;
- Waydroid/Android desktop workflow.

Private recovery:
- Bitwarden Secure Notes are the approved initial recovery owner;
- exact root rclone config, user rclone config, and SSH private key are stored there under their file names;
- operator account password is set/regenerated interactively;
- Howdy biometric state is re-enrolled;
- Wi-Fi and provider sessions are re-entered/re-authenticated.

Local database contents:
- MariaDB/PostgreSQL workstation data is seed/dev state;
- regenerate through application migrations/seeds;
- authoritative production data remains owned by deployed environments.

Maintenance/update closure:
- canonical `desired/host/zenbook/bin/update-pc` is materialized to `~/bin/update-pc`;
- `~/bin` is the managed operator-script directory boundary, with explicit historical exclusions and separate live targets for `ds`/`secure-launch`;
- new or modified managed scripts are reported before mutation with interactive actions: `l` detail, `y` promote+validate+commit+push, `n` skip promotion and continue package update;
- a successful `~/bin` promotion refreshes the generated batch receipt only after canonical/live equality is proven;
- runtime proof on 2026-09-21 promoted new `~/bin/laptop-hardware-snapshot` automatically to `desired/host/zenbook/bin/laptop-hardware-snapshot`, pushed commit `ac8a029`, and proved canonical/live/receipt batch identity `sha256:f0ef03580e7908504a79fbc7c187439cc168896f5827cc50821d42eb067d7607`;
- the same runtime completed package update with nothing pending, ORPHANS=0, cache policy installed:0/uninstalled:0, targeted user-cache cleanup PASS, and final `UPDATE_PC=PASS`.

## GREEN / CLOSED OWNERSHIP BOUNDARIES

Do not reopen without contradictory evidence, plausible staleness, or a new causal dependency.

- boot/storage/Secure Boot/direct-UKI reconstruction model;
- operator account + sudo policy;
- native/AUR package reconstruction intent and bootstrap contract;
- Alacritty;
- bashrc/bash_profile;
- xinitrc + Openbox session;
- Openbox rc.xml/autostart;
- local workflow scripts including secure-launch, ss, ds, bat, bt, maria, pc-health, sai, wifi, helpme, and hardened update-pc maintenance workflow;
- Neovim/development-environment ownership;
- Codex/Claude provider ownership;
- Drive Sync reconstruction shell;
- local database-data classification;
- Howdy/PAM reconstruction ownership;
- private recovery ownership;
- UM3406GA touchpad/NumberPad reconstruction contract;
- TPM-backed SSH agent autoload specialization and canonical replay.

Key active docs:
- `docs/11-account-sudo.md`;
- `docs/12-package-reconstruction.md`;
- `docs/13-local-workflow-scripts.md`;
- `docs/14-development-environment.md`;
- `docs/15-ai-coding-provider-ownership.md`;
- `docs/16-drive-sync-reconstruction.md`;
- `docs/17-local-database-data.md`;
- `docs/18-howdy-pam-reconstruction.md`;
- `docs/19-private-recovery.md`;
- `docs/21-clean-reconstruction-runbook.md`;
- `docs/23-zenbook-input-reconstruction-2026-10-07.md`;
- `docs/24-tpm-ssh-agent-autoload-2026-10-07.md`.

## DEFERRED / NON-BLOCKING

These do not block the current reconstruction proof:
- current multi-week bulk Drive Sync convergence;
- broad/generic Nix-style generation machinery beyond the proven host-level composition need;
- optional Gentoo-inspired specialization outside already-proven host-specific requirements;
- historical evidence cleanup/privacy publication cleanup;
- obsolete historical dotfile/doc mismatches that are not causal.

## GAP

The first fresh reconstruction is **in progress**, not merely planned.

Remaining decision-bearing gaps:
- fresh-runtime audio/device-essential proof;
- final maintenance/`update-pc` proof on this fresh reconstruction;
- explicit Steam/Waydroid exclusion proof;
- reconcile the preserved pre-canonical local stash after comparison against current canonical state;
- converge the remaining UM3406GA hardware capability slices captured under Issue #9: battery/power, OLED/display, CPU/GPU/NPU, camera/IR/AI effects, sensors/keyboard, and remaining platform capabilities.

## NEXT VALID STEP

Close the remaining first-fresh-reconstruction baseline proofs, then advance through Issue #9 using preserved `Asyraf2003/pc` Windows/hardware evidence before any new broad discovery.

Next hardware priority after baseline closure:
1. battery + power/platform profile;
2. OLED/display protection and capability;
3. CPU/GPU/NPU capability;
4. camera/IR and AI-effects parity;
5. sensors/keyboard and remaining platform capability.

The host-level reconciler remains the canonical entry point for already-CLOSED specializations:

```bash
bash desired/host/zenbook/reconcile.sh apply
bash desired/host/zenbook/reconcile.sh verify
```

## PROOF REQUIRED TO CLOSE PROJECT BASELINE

The final baseline closes only when a fresh target independently proves:
- boot/storage/security GREEN;
- account/sudo GREEN;
- 123 native + 7 AUR intent satisfied;
- Openbox/session/user-config workflows GREEN;
- network/audio/device essentials GREEN;
- development workflow GREEN;
- Howdy/password authentication GREEN;
- Bitwarden-restored SSH/rclone private inputs functional;
- Drive Sync shell reaches intended execution path;
- accepted provider/application workflows functional;
- excluded Steam/Waydroid state not reintroduced.

Until then:

```text
FIRST FRESH RECONSTRUCTION IN PROGRESS
FINAL CLEAN RECONSTRUCTION PROOF PENDING
```
