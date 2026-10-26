#!/usr/bin/env python3
"""Native measured first boot for an already validated paired reconstruction."""
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import bootstrap
import recovery_consumer as consumer
import recovery_kit as kit
import runtime

POLICY = Path('/etc/arch-blueprint/boot-policy-v1')
CONFIG = Path('/etc/kernel/uki.conf')


def enabled(folder):
    if not (folder / consumer.MARKER).is_file():
        return False
    bootstrap.validate(folder)
    return True


def config(folder, root=Path('/')):
    if not enabled(folder):
        return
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
    content = ('[UKI]\nPCRBanks=sha256\n\n[PCRSignature:arch-blueprint-first-boot]\n'
               'PCRPrivateKey=' + str(POLICY / 'private.pem') + '\n'
               'PCRPublicKey=' + str(POLICY / 'public.pem') + '\nPhases=enter-initrd\n').encode()
    path = kit.safe(root / CONFIG.relative_to('/'))
    if path.exists():
        kit.require(path.read_bytes() == content, 'UKI_CONFIG_CONFLICT')
    else:
        consumer.private_write(path, content)


def selected_token(metadata, public):
    wanted = base64.b64encode(public).decode()
    matches = []
    for number, token in metadata.get('tokens', {}).items():
        if (token.get('type') == 'systemd-tpm2' and token.get('tpm2-pcrs') == []
                and token.get('tpm2_pubkey_pcrs') == [11] and token.get('tpm2_pubkey') == wanted
                and not token.get('tpm2-pin') and token.get('keyslots')
                and all(slot in metadata.get('keyslots', {}) for slot in token['keyslots'])):
            matches.append(number)
    kit.require(len(matches) <= 1, 'BOOT_POLICY_TOKEN_AMBIGUOUS')
    return matches[0] if matches else None


def device_context(folder, device):
    kit.require(os.geteuid() == 0 and enabled(folder) and Path(device).is_block_device(), 'PAIRED_BOOT_TARGET_REQUIRED')
    expected = Path('/var/lib/arch-blueprint-install/luks-uuid').read_text().strip()
    observed = bootstrap.native(['cryptsetup', 'luksUUID', device]).decode().strip()
    kit.require(observed == expected, 'PAIRED_BOOT_DEVICE_MISMATCH')


def enroll(folder, device):
    if not enabled(folder):
        return
    device_context(folder, device)
    public = kit.safe(POLICY / 'public.pem').read_bytes()
    for name in ('arch-linux.efi', 'arch-linux-lts.efi'):
        path = Path('/boot/EFI/Linux') / name
        kit.require(runtime.pe_section(path, '.pcrpkey').rstrip(b'\0') == public, 'UKI_BOOT_PUBLIC_KEY_MISMATCH')
        signatures = kit.decode(runtime.pe_section(path, '.pcrsig').rstrip(b'\0'))
        kit.require(any(row.get('pcrs') == [11] and row.get('sig') for row in signatures.get('sha256', [])),
                    'UKI_SIGNED_INITRD_POLICY_MISSING')
    metadata = kit.decode(bootstrap.native(['cryptsetup', 'luksDump', '--dump-json-metadata', device]))
    if selected_token(metadata, public) is not None:
        return  # A hard interruption after native enrollment reuses this exact policy.
    kit.require(not metadata.get('tokens'), 'FOREIGN_BOOT_TOKEN_PRESERVED')
    _, values = bootstrap.inputs(folder)
    fd = os.memfd_create('blueprint-first-boot', os.MFD_CLOEXEC)
    try:
        os.write(fd, values['luks_passphrase'].encode());os.lseek(fd, 0, os.SEEK_SET)
        bootstrap.native(['systemd-cryptenroll', '--tpm2-device=auto', '--tpm2-pcrs=',
                          '--tpm2-public-key=' + str(POLICY / 'public.pem'), '--tpm2-public-key-pcrs=11',
                          '--unlock-key-file=/proc/self/fd/' + str(fd), device], pass_fds=(fd,))
    finally:
        os.close(fd)
    observed = kit.decode(bootstrap.native(['cryptsetup', 'luksDump', '--dump-json-metadata', device]))
    kit.require(selected_token(observed, public) is not None, 'BOOT_POLICY_NATIVE_ENROLLMENT_UNPROVEN')


def finish(folder, device):
    device_context(folder, device)
    # Postboot calls this only after proving native Secure Boot active. Native
    # enrollment succeeds before wiping the temporary signed-PCR enrollment;
    # its newly added PCR7 slot and the kit's recovery password remain intact.
    _, values = bootstrap.inputs(folder)
    fd = os.memfd_create('blueprint-final-boot', os.MFD_CLOEXEC)
    try:
        os.write(fd, values['luks_passphrase'].encode());os.lseek(fd, 0, os.SEEK_SET)
        bootstrap.native(['systemd-cryptenroll', '--tpm2-device=auto', '--tpm2-pcrs=7',
                          '--tpm2-public-key=', '--wipe-slot=tpm2',
                          '--unlock-key-file=/proc/self/fd/' + str(fd), device], pass_fds=(fd,))
    finally:
        os.close(fd)


if __name__ == '__main__':
    try:
        if os.geteuid() != 0 or len(sys.argv) not in (3, 4):
            raise ValueError('PAIRED_BOOT_TARGET_REQUIRED')
        if sys.argv[1] == 'config' and len(sys.argv) == 3:
            config(Path(sys.argv[2]))
        elif sys.argv[1] == 'enroll' and len(sys.argv) == 4:
            enroll(Path(sys.argv[2]), sys.argv[3])
        elif sys.argv[1] == 'finish' and len(sys.argv) == 4:
            finish(Path(sys.argv[2]), sys.argv[3])
        else:
            raise ValueError('PAIRED_BOOT_OPERATION_INVALID')
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        print('PAIRED_BOOT=FAIL (native policy/target required; values withheld)', file=sys.stderr)
        raise SystemExit(2)
