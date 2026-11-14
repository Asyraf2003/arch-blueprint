# AI coding provider ownership

Current provider intent follows the applied workstation and
`desired/host/zenbook/packages/toolchains.json`. Private authentication belongs
to [recovery ownership](19-private-recovery.md).

## Active Codex CLI

The 15 November native interactive-shell proof resolves `codex` to
`~/projects/development/nvm/versions/node/v24.20.0/bin/codex`.
Node is `v24.20.0` and npm is `11.19.0`. The captured global npm inventory owns
`@openai/codex` 0.169.0, corepack 0.35.0 and npm 11.19.0; the NVM Git revision is
recorded in `toolchains.json`. These are current reconstruction inputs, not a
permanent freeze on future operator-approved updates.

Restore NVM from its upstream repository at the captured revision, install the
recorded Node version with its native checksum verification, then install each
recorded global npm package/version through npm. Verify the actual login-shell
PATH, executable and version. Keep system pacman Node separate from the selected
user NVM runtime. The canonical shell already sources
`~/projects/development/nvm/nvm.sh` when available.

The older standalone 0.155.1 installation recorded in Git history is historical
provider evidence. It does not override the current applied npm/NVM route.
Provider-managed runtimes, npm caches and authentication/session state stay
outside Blueprint; Git records their installer/version intent and shell route.

## Claude and other recorded applications

Current `packages/foreign.txt` and `providers.json` include the applied Claude
Desktop and Antigravity AUR providers. Restore those recorded applications via
their reviewed native/AUR recipes. Claude Desktop and Claude Code are separate
providers. A historical accepted capability or an absent CLI is not sufficient
intent to install another tool: report an apparently unused feature first.

Re-authenticate required providers through their native login flow. Do not copy
tokens, OAuth sessions, authentication databases or private prompts/history into
Git. A version/launch check proves installation; authenticated remote behavior
requires its own scoped proof. Active reconstruction results belong in
[CURRENT_STATE.md](../CURRENT_STATE.md).
