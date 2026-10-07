# TPM-backed SSH Agent Autoload — 2026-10-07

Status: LIVE GREEN / CANONICAL SPECIALIZATION IMPLEMENTED

## Goal

Keep the encrypted SSH private key protected at rest while removing repeated manual entry of its long passphrase during normal Git/SSH work on the ASUS Zenbook 14 UM3406GA.

## Proven live facts

- systemd 262 provides TPM2 and user-service support;
- `systemd-analyze has-tpm2` returns yes;
- `/run/user/1000/ssh-agent.socket` works;
- TPM2 system-scoped `systemd-creds encrypt/decrypt` was proven on this laptop;
- the real SSH passphrase was sealed successfully;
- `ssh-key-autoload.service` loaded `~/.ssh/id_ed25519` into the agent;
- GitHub SSH access worked without re-entering the passphrase.

The attempted `systemd-creds --user --with-key=tpm2` path is intentionally not used: systemd 262 rejects TPM2 as a key in UID-scoped credential mode.

Canonical replay bug found during first `setup` proof on 2026-10-07: the initial reconciler tested the root-only credential path with an unprivileged shell `[[ -f ... ]]`. Because `/etc/credstore.encrypted` is `root:root 0700`, that test falsely reported the valid credential as absent and triggered unnecessary reenrollment. The fix moves credential existence/decrypt validation across the existing non-interactive sudo boundary; TPM encryption itself was not the failure.

## Decision

Use the smallest replayable host specialization:

```text
package-owned ssh-agent.socket
        +
/usr/local/libexec/arch-ssh-askpass
        +
ssh-key-autoload.service
        +
TPM2-sealed local credential
```

Canonical files:

- `desired/host/zenbook/libexec/arch-ssh-askpass`;
- `desired/host/zenbook/systemd/user/ssh-key-autoload.service`;
- `desired/host/zenbook/ssh-agent/reconcile.sh`.

The existing canonical Bash configuration already exports:

```bash
SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/ssh-agent.socket"
```

No custom daemon and no pacman hook are required.

## Secret ownership

The passphrase itself and the TPM-encrypted credential are **not Git payloads**.

Live credential:

```text
/etc/credstore.encrypted/ssh-id-ed25519-passphrase.cred
root:root 0600
```

It is regenerated locally with TPM2 after a fresh installation. On the same laptop this costs one secure passphrase entry, then normal Git/SSH work returns to zero typing.

If the SSH passphrase changes, the TPM is cleared/replaced, or the credential becomes unusable:

```bash
bash desired/host/zenbook/ssh-agent/reconcile.sh reenroll
```

## Fresh-install path

After the SSH private key has been restored to `~/.ssh/id_ed25519` with mode 0600:

```bash
cd ~/projects/arch/arch-blueprint
bash desired/host/zenbook/ssh-agent/reconcile.sh setup
```

`setup` is idempotent:

- exact-host guard requires UM3406GA;
- validates TPM2 and non-interactive sudo;
- reuses a working TPM credential when present;
- otherwise asks for the SSH passphrase once and seals it with TPM2;
- materializes the askpass helper and user service;
- enables the package-owned `ssh-agent.socket`;
- loads the private key into the agent;
- derives the public-key file from the agent only if it is absent;
- ends with fingerprint/service/credential proof.

Later proof only:

```bash
bash desired/host/zenbook/ssh-agent/reconcile.sh verify
```

Expected final markers:

```text
SSH_AGENT_SOCKET=PASS
SSH_TPM_CREDENTIAL=PASS
SSH_KEY_AUTOLOAD=PASS
```

## Security boundary

This design prevents a copied encrypted credential from being useful away from the laptop's TPM and keeps the plaintext passphrase out of Git and persistent plaintext files.

It does **not** attempt to protect the SSH identity from a process that has already compromised the logged-in operator session. The accepted workstation policy grants the operator non-interactive sudo, and an active SSH agent is itself usable by that session. Adding more machinery would not materially improve that threat boundary for this workstation.

## Closure

The live workflow is GREEN. Canonical replay is implemented.

The remaining project-level proof is the normal clean-reconstruction gate: after a genuinely fresh install, `setup` must reproduce the same zero-typing SSH workflow from the restored private key plus one local TPM enrollment.
