> **RETIRED / HISTORICAL RECORD (2026-10-10):** ChatGPT Desktop was installed from OpenAI's signed Arch package but Super+G led to a severe user-observed display malfunction and restart. Root cause was not established by the journal. The operator decided to remove `chatgpt-bin` and exclude ChatGPT Desktop from active package manifests, Openbox, and helpme. **Do not execute installation commands in this historical record.** Retirement: `scripts/retire-chatgpt-desktop.sh`; current package contract: `docs/12-package-reconstruction.md`. ChatGPT Web and Codex CLI remain in scope.

---

# ChatGPT Desktop official OpenAI Arch distribution (UM3406GA, 2026-10-10)

## GOAL
Remove the previously accepted AUR `chatgpt-desktop` provider; use the official ChatGPT Linux preview supplied by OpenAI for Arch Linux. Preserve the existing face/password-gated `secure-launch chatgpt` path and support a discoverable Openbox shortcut `Super+G`.

## FACT / upstream
- Official docs: https://learn.chatgpt.com/docs/linux/linux-app
- Linux desktop preview supports Arch Linux x86_64; vendor installer URL:
  `https://persistent.oaistatic.com/codex-app-prod/linux/install-arch.sh`.
- Upstream instructions download that script over HTTPS and run `sudo bash install-arch.sh`. It configures/verifies signed **OpenAI** package source metadata, installs pacman package **`chatgpt-bin`** (CLI **`chatgpt`**), and performs a full system upgrade.
- This provider repository is **not** an Arch core/extra native repository and is **not** AUR.
- Old local package observed 2026-10-10: `chatgpt-desktop 26.1007.21434-1` via AUR; `update pc` already completed successfully.
- Existing `secure-launch` routes `chatgpt)` to `/usr/bin/chatgpt` and requires PAM face or password first. Keep that UX/security; do not change its implementation.
- Old Openbox binding `W-S-0xC9` is retained. New `W-g` (Super+G) targets the same secure launcher.

## DECISION / package intent
- `desired/host/zenbook/packages/foreign.txt`: **6** AUR names, with `chatgpt-desktop` removed.
- `desired/host/zenbook/packages/openai.txt`: `chatgpt-bin`, installed from upstream signed OpenAI Arch bootstrap; runtime CLI is `chatgpt`.
- Do not put `chatgpt-bin` in Arch `native.txt` until the installer supports vendor repository bootstrap before package-manifest resolution.
- The separate active `feat/zenbook-reconstruction-installer` branch has not yet integrated this gate. Fresh installer replay is a GAP until its owner merges the decision.

## One-time live migration
Use the existing detached OSD preview worktree. Update it from `main`, then execute the reviewed canonical migration script:

```bash
git -C ~/projects/arch-blueprint-osd-preview fetch origin main
git -C ~/projects/arch-blueprint-osd-preview switch --detach origin/main
bash ~/projects/arch-blueprint-osd-preview/scripts/migrate-chatgpt-official-arch.sh
```

Execution is intentionally interactive for the pacman package removal and the official vendor installer. The script:
1. Refuses source drift/unknown checkout, missing launcher prerequisites and a concurrent `update pc` run.
2. Checks that canonical/live `secure-launch` matches, preserving the accepted face/password gate.
3. Fetches the vendor HTTPS installer into a private local-state directory, checks Bash syntax and stores the downloaded script hash **before** removing AUR.
4. Removes only the old `chatgpt-desktop` package with `pacman -R`; never uses `-Rns`, removes user sessions, or clears vendor data.
5. Runs the vendor script, which includes a full system upgrade and interactive confirmation. A failed installer leaves a **provider recovery decision**, not an invented successful migration.
6. Proves installed pacman package `chatgpt-bin`, absence of old AUR name, executable `/usr/bin/chatgpt` and file ownership by `chatgpt-bin`. `pacman -Si` is deliberately not a live-install gate because vendor sync metadata may be missing just after bootstrap.
7. Applies `rc.xml` and `helpme` through existing pilots with rollback artifacts and refreshes the directory-batch receipt.

## Proof / scope boundary
Success requires `OFFICIAL_CHATGPT_PACKAGE=PASS`, pilot apply and receipts PASS, and `OFFICIAL_CHATGPT_MIGRATION=PASS`. Press **Super+G** and verify the existing face/password gate and desktop app window. There is no automatic installation proof until the physical workstation runs this script.

If upstream installation fails after AUR removal, consult local `~/.local/state/arch-blueprint/chatgpt-official/previous-aur-version.txt`. Recovery is a deliberate `yay -S chatgpt-desktop` if the operator chooses to revert; never silently restore third-party AUR as accepted canonical intent. The script is idempotent for an already correctly installed official `chatgpt-bin` package.

Use `pacman -Syu`/normal `update pc` for subsequent official package updates; do not re-run installer per release. Authentication and account sessions remain local/private and are not copied to Git.

## Runtime regression and correction (2026-10-10)

**FACT:** The first migration attempted to run on UM3406GA printed `OFFICIAL_CHATGPT=ALREADY_INSTALLED` while AUR `chatgpt-desktop` was still present. The `pacman -R chatgpt-desktop` transaction succeeded, but the official install did not run: the earlier package probe had suppressed downloading the upstream script, so `sudo bash` was given an empty `mktemp` placeholder and exited without installing anything. The final gate correctly detected that `chatgpt` was absent. Openbox/helpme pilots were never reached. The user now has no desktop ChatGPT provider; their data/accounts were not intentionally modified.

**DECISION:** distinguish exact installed pacman package name from virtual provider with `pacman -Qq` **without a target**, followed by exact full-line comparison. Validate `installer` is nonempty and syntax-valid immediately before invocation. Make the same script resumable when old AUR is already absent. Add mock regression tests for an AUR package that provides `chatgpt` and the empty-installer guard. Upstream is still the official OpenAI installer; do not revert to AUR. Recovery: fetch patched `main` into the detached OSD preview and rerun `scripts/migrate-chatgpt-official-arch.sh`. This skips AUR removal and should fetch and execute vendor installer before OSD/helpme deployments. Actual proof requires `OFFICIAL_CHATGPT_MIGRATION=PASS`.

## Second runtime attempt: upstream installed successfully; wrong package name (2026-10-10)

**FACT:** Upstream `install-arch.sh` downloaded 492.2 MB and verified vendor signatures; pacman successfully installed `vulkan-swrast` and **`chatgpt-bin 26.1007.21434-1`**. Pacman then warned `database file for 'openai-chatgpt' does not exist (use '-Sy' to download)`, a missing *sync database* warning, not an installed-package rollback. Migrator exited with `ERROR: official chatgpt package not installed` because it expected the installed package name `chatgpt`. The command/launcher is named `chatgpt`, while the actual package is `chatgpt-bin`. The old AUR is absent; Openbox/helpme pilots were not reached.

**DECISION:** Set exact installed-package and ownership checks to `chatgpt-bin`. Drop `pacman -Si chatgpt` as a gate because it assumes vendor sync metadata is cached. With `chatgpt-bin` already installed, migration must skip upstream download and installation, applying only canonical Openbox/helpme through bounded pilots. Avoid another 492 MB download, reinstall, or standalone `pacman -Sy` partial-upgrade workaround. Runtime proof remains required: real package/file ownership and face/password-gated Super+G app launch. Vendor repository update lifecycle has separate GAP until proven; upstream documentation alone is not runtime proof.
