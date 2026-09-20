# AI Coding Tool Provider Ownership

Status: CLOSED — provider ownership classified; private authentication recovery is owned by docs/19-private-recovery.md.

## Codex CLI

Live evidence:
- executable: `~/.local/bin/codex`;
- live entry type: symlink;
- symlink target: `~/.codex/packages/standalone/current/bin/codex`;
- resolved release:
  `~/.codex/packages/standalone/releases/0.155.1-x86_64-unknown-linux-musl/bin/codex`;
- version: `codex-cli 0.155.1`;
- pacman owner: none.

Classification:
- provider-managed standalone installation;
- `~/.local/bin/codex` is provider-created launcher state, not operator-authored payload;
- `~/.codex/packages/standalone/releases/*` is provider/install state and must not be copied into Git;
- authentication/session/private configuration is outside this boundary.

Official reconstruction source:
- OpenAI's current Codex CLI documentation for macOS/Linux uses the standalone installer:
  `curl -fsSL https://chatgpt.com/codex/install.sh | sh`;
- the same installer path is used to update the standalone installation.

Reconstruction intent:
- install Codex from the official standalone provider;
- verify that the resulting `codex` launcher resolves into provider-managed standalone state;
- version pinning is not elevated to permanent policy merely because the current live version is `0.155.1`;
- current version `0.155.1` is evidence of the observed workstation state, not a requirement to freeze all future reconstruction to that release.

## Claude Code

Live evidence:
- `claude` command: ABSENT;
- `~/.claude`: ABSENT;
- `~/.local/bin/claude`: ABSENT.

Classification:
- there is no current local installation state to copy or migrate;
- Claude Code remains an accepted workstation capability from the package/workstation reconstruction decision;
- provider lifecycle must be reconstructed from the official provider rather than inferred from absent local files.

Official reconstruction source:
- Anthropic documents a native installation path for Linux using its official installer;
- existing Claude Code installations can also use `claude install` / `claude update` according to the provider workflow.

Reconstruction intent:
- install Claude Code from Anthropic's official provider during reconstruction when the accepted AI-coding capability is materialized;
- do not invent or preserve nonexistent local payload;
- authentication and private Claude state remain part of the later secrets/private-recovery boundary.

## Boundary Rule

For both tools:

```text
official provider installer
→ provider-managed executable/package state
→ verify executable/version/ownership
```

Do not copy provider-managed installation trees into `arch-blueprint`.

Do not inspect or commit:
- tokens;
- OAuth/session state;
- authentication databases;
- private prompts/history;
- private tool configuration unless explicitly classified later.

Codex provider ownership is CLOSED from live evidence.
Claude provider ownership is CLOSED as an accepted-but-currently-absent capability with official reconstruction ownership.

Authentication/session recovery is CLOSED at the policy level by `docs/19-private-recovery.md`: Codex/Claude are re-authenticated with their providers rather than copying live session state.
