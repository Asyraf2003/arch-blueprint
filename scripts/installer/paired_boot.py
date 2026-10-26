#!/usr/bin/env python3
"""Native measured first boot for an already validated paired reconstruction."""
import base64
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

import bootstrap
import recovery_consumer as consumer
import recovery_kit as kit
import runtime

POLICY = Path('/etc/arch-blueprint/boot-policy-v1')
CONFIG = Path('/etc/kernel/uki.conf')
STATE = Path('/var/lib/arch-blueprint-install')
UKIS = Path('/boot/EFI/Linux')
EFIVARS = Path('/sys/firmware/efi/efivars')


def enabled(folder):
    if not (folder / consumer.MARKER).is_file():
        return False
    bootstrap.validate(folder)
    return True


def config(folder, root=Path('/')):
    if not enabled(folder):
        return
    content = ('[UKI]\nPCRBanks=sha256\n\n[PCRSignature:arch-blueprint-first-boot]\n'
               'PCRPrivateKey=' + str(POLICY / 'private.pem') + '\n'
               'PCRPublicKey=' + str(POLICY / 'public.pem') + '\nPhases=enter-initrd\n').encode()
    config_path = kit.safe(root / CONFIG.relative_to('/'))
    if config_path.exists():
        kit.require(config_path.is_file() and config_path.read_bytes() == content, 'UKI_CONFIG_CONFLICT')
    policy = kit.safe(root / POLICY.relative_to('/'))
    kit.private_directories(policy.parent)
    if not policy.exists():
        with tempfile.TemporaryDirectory(prefix='.boot-policy-', dir=policy.parent) as temporary:
            stage = Path(temporary) / 'policy';stage.mkdir(mode=0o700)
            bootstrap.native(['openssl', 'genpkey', '-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:2048',
                              '-out', str(stage / 'private.pem')])
            (stage / 'private.pem').chmod(0o600)
            public = bootstrap.native(['openssl', 'pkey', '-in', str(stage / 'private.pem'), '-pubout'])
            consumer.private_write(stage / 'public.pem', public)
            consumer.publish_directory(stage, policy)
    kit.require({p.name for p in policy.iterdir()} == {'private.pem', 'public.pem'}
                and policy.stat().st_mode & 0o077 == 0, 'BOOT_POLICY_LAYOUT_CONFLICT')
    for name in ('private.pem', 'public.pem'):
        path = kit.safe(policy / name)
        kit.require(path.is_file() and path.stat().st_mode & 0o077 == 0, 'BOOT_POLICY_NOT_PRIVATE')
    public = bootstrap.native(['openssl', 'pkey', '-in', str(policy / 'private.pem'), '-pubout'])
    kit.require(public == (policy / 'public.pem').read_bytes(), 'BOOT_POLICY_KEY_MISMATCH')
    if not config_path.exists():
        consumer.private_write(config_path, content)


def selected_token(metadata, public=None):
    """Select exactly our signed-PCR11 token, or the final PCR7-only token."""
    kit.require(isinstance(metadata, dict) and isinstance(metadata.get('tokens'), dict)
                and isinstance(metadata.get('keyslots'), dict), 'BOOT_POLICY_METADATA_INVALID')
    wanted = base64.b64encode(public).decode() if public is not None else None
    matches = []
    for number, token in metadata['tokens'].items():
        kit.require(isinstance(token, dict), 'BOOT_POLICY_METADATA_INVALID')
        slots = token.get('keyslots')
        signed = (token.get('tpm2-pcrs') == [] and token.get('tpm2_pubkey_pcrs') == [11]
                  and token.get('tpm2_pubkey') == wanted) if public is not None else (
                      token.get('tpm2-pcrs') == [7] and not token.get('tpm2_pubkey_pcrs')
                      and not token.get('tpm2_pubkey'))
        if (token.get('type') == 'systemd-tpm2' and signed
                and token.get('tpm2-pcr-bank') == 'sha256'
                and not token.get('tpm2-pin') and not token.get('tpm2_pcrlock')
                and not token.get('tpm2_pubkey_ref') and token.get('tpm2-blob')
                and token.get('tpm2-policy-hash') and isinstance(slots, list) and len(slots) == 1
                and isinstance(slots[0], str) and slots[0] in metadata['keyslots']
                and metadata['keyslots'][slots[0]].get('type') == 'luks2'):
            matches.append(number)
    kit.require(len(matches) <= 1, 'BOOT_POLICY_TOKEN_AMBIGUOUS')
    return matches[0] if matches else None


def device_context(folder, device):
    kit.require(os.geteuid() == 0 and enabled(folder) and Path(device).is_block_device(), 'PAIRED_BOOT_TARGET_REQUIRED')
    expected = kit.safe(STATE / 'luks-uuid').read_text().strip()
    observed = bootstrap.native(['cryptsetup', 'luksUUID', device]).decode().strip()
    kit.require(bool(expected) and observed == expected, 'PAIRED_BOOT_DEVICE_MISMATCH')


def metadata(device):
    return kit.decode(bootstrap.native(['cryptsetup', 'luksDump', '--dump-json-metadata', device]))


def recovery_slots(value):
    owned = {slot for token in value['tokens'].values() for slot in token.get('keyslots', [])}
    slots = {number: slot for number, slot in value['keyslots'].items() if number not in owned}
    kit.require(bool(slots), 'BOOT_RECOVERY_SLOT_REQUIRED')
    return slots


def secure_boot_active():
    for name, expected in (('SecureBoot', 1), ('SetupMode', 0)):
        path = EFIVARS / (name + '-8be4df61-93ca-11d2-aa0d-00e098032b8c')
        data = path.read_bytes()
        kit.require(len(data) == 5 and data[4] == expected, 'PAIRED_BOOT_SECURE_BOOT_REQUIRED')


def enroll(folder, device):
    if not enabled(folder):
        return
    device_context(folder, device)
    public = kit.safe(POLICY / 'public.pem').read_bytes()
    for name in ('arch-linux.efi', 'arch-linux-lts.efi'):
        path = UKIS / name
        kit.require(runtime.pe_section(path, '.pcrpkey').rstrip(b'\0') == public, 'UKI_BOOT_PUBLIC_KEY_MISMATCH')
        signatures = kit.decode(runtime.pe_section(path, '.pcrsig').rstrip(b'\0'))
        kit.require(any(row.get('pcrs') == [11] and row.get('sig') for row in signatures.get('sha256', [])),
                    'UKI_SIGNED_INITRD_POLICY_MISSING')
    before = metadata(device)
    token = selected_token(before, public)
    kit.require(set(before['tokens']) == ({token} if token is not None else set()), 'FOREIGN_BOOT_TOKEN_PRESERVED')
    recovery = recovery_slots(before)
    if token is not None:
        return  # A hard interruption after native enrollment reuses this exact policy.
    _, values = bootstrap.inputs(folder)
    fd = os.memfd_create('blueprint-first-boot', os.MFD_CLOEXEC)
    try:
        os.write(fd, values['luks_passphrase'].encode());os.lseek(fd, 0, os.SEEK_SET)
        bootstrap.native(['systemd-cryptenroll', '--tpm2-device=auto', '--tpm2-pcrs=',
                          '--tpm2-public-key=' + str(POLICY / 'public.pem'), '--tpm2-public-key-pcrs=11',
                          '--tpm2-with-pin=no', '--tpm2-pcrlock=',
                          '--unlock-key-file=/proc/self/fd/' + str(fd), device], pass_fds=(fd,))
    finally:
        os.close(fd)
    observed = metadata(device)
    token = selected_token(observed, public)
    kit.require(token is not None and set(observed['tokens']) == {token}, 'BOOT_POLICY_NATIVE_ENROLLMENT_UNPROVEN')
    kit.require(all(observed['keyslots'].get(n) == slot for n, slot in recovery.items()), 'BOOT_RECOVERY_SLOT_CHANGED')


def finish(folder, device):
    device_context(folder, device)
    secure_boot_active()
    public = kit.safe(POLICY / 'public.pem').read_bytes()
    before = metadata(device)
    initial, final = selected_token(before, public), selected_token(before)
    owned = {number for number in (initial, final) if number is not None}
    kit.require(bool(owned) and set(before['tokens']) == owned, 'FOREIGN_BOOT_TOKEN_PRESERVED')
    recovery = recovery_slots(before)
    if initial is None and final is not None:
        return  # Native replacement completed before the postboot checkpoint.
    # Native cryptenroll enrolls successfully before wiping the previous TPM
    # slots, excluding the newly enrolled slot. The recovery slot is never wiped.
    _, values = bootstrap.inputs(folder)
    fd = os.memfd_create('blueprint-final-boot', os.MFD_CLOEXEC)
    try:
        os.write(fd, values['luks_passphrase'].encode());os.lseek(fd, 0, os.SEEK_SET)
        bootstrap.native(['systemd-cryptenroll', '--tpm2-device=auto', '--tpm2-pcrs=7:sha256',
                          '--tpm2-public-key=', '--tpm2-pcrlock=', '--tpm2-with-pin=no', '--wipe-slot=tpm2',
                          '--unlock-key-file=/proc/self/fd/' + str(fd), device], pass_fds=(fd,))
    finally:
        os.close(fd)
    observed = metadata(device)
    final = selected_token(observed)
    kit.require(final is not None and set(observed['tokens']) == {final}, 'BOOT_FINAL_NATIVE_ENROLLMENT_UNPROVEN')
    kit.require(all(observed['keyslots'].get(n) == slot for n, slot in recovery.items()), 'BOOT_RECOVERY_SLOT_CHANGED')


def main(argv=None):
    args = sys.argv[1:] if argv is None else argv
    try:
        if os.geteuid() != 0 or len(args) not in (2, 3):
            raise ValueError('PAIRED_BOOT_TARGET_REQUIRED')
        if args[0] == 'config' and len(args) == 2:
            config(Path(args[1]))
        elif args[0] == 'enroll' and len(args) == 3:
            enroll(Path(args[1]), args[2])
        elif args[0] == 'finish' and len(args) == 3:
            finish(Path(args[1]), args[2])
        else:
            raise ValueError('PAIRED_BOOT_OPERATION_INVALID')
        return 0
    except (OSError, ValueError, KeyError, TypeError, AttributeError, struct.error, subprocess.SubprocessError):
        print('PAIRED_BOOT=FAIL (native policy/target required; values withheld)', file=sys.stderr)
        return 2


if __name__ == '__main__':
    raise SystemExit(main())
