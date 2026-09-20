# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-21
Phase: CLEAN RECONSTRUCTION
Status: RECONSTRUCTION READY / CLEAN RECONSTRUCTION PROOF PENDING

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

Reconstruction-readiness mapping/canonicalization is complete enough to attempt the first clean reconstruction.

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
- canonical/live/receipt identity for `update-pc`: `sha256:04d811cbc6d3a071155f9e42ae773fce32620ea269eeb08be7ee5c07f12242cd`;
- runtime proof on 2026-09-21: blueprint sync PASS, managed drift NONE, package update completed with nothing pending, orphan policy REPORT_ONLY with zero current orphans, pacman cache policy installed:0/uninstalled:0 executed, targeted user-cache cleanup PASS, final `UPDATE_PC=PASS`;
- the six-script host batch (`bat bt maria pc-health sai wifi`) was re-proven canonical=live=receipt at `sha256:596704d1fc8778eecffa4f233497d3b24169f9ac64023dfd328a03bf0c08db73` after the accepted `bat` promotion.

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
- private recovery ownership.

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
- `docs/21-clean-reconstruction-runbook.md`.

## DEFERRED / NON-BLOCKING

These do not block the first clean reconstruction proof:
- current multi-week bulk Drive Sync convergence;
- optional Nix-inspired switch/experiment machinery;
- optional Gentoo-inspired specialization/tuning;
- historical evidence cleanup/privacy publication cleanup;
- obsolete historical dotfile/doc mismatches that are not causal.

## GAP

There is exactly one active project-level GAP:

**The clean reconstruction has not yet been executed against a genuinely fresh Arch installation.**

Repository consistency/readiness is not equivalent to end-to-end reconstruction proof.

## NEXT VALID STEP

Execute `docs/21-clean-reconstruction-runbook.md` on a fresh Arch target.

During that execution:
- follow one gate at a time;
- fail closed on contradictions;
- do not reopen already-closed discovery merely for ceremony;
- persist only decision-bearing reconstruction failures/proof;
- do not introduce experiment/specialization work until the baseline reaches GREEN.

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
RECONSTRUCTION READY
CLEAN RECONSTRUCTION PROOF PENDING
```
