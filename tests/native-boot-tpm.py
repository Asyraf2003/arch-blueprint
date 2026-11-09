#!/usr/bin/env python3
"""Opt-in real TPM signed-policy proof on a temporary regular-file LUKS image.

sudo python3 -B tests/native-boot-tpm.py --temporary-image-only
Never formats a disk, extends PCRs, clears TPM state, or touches the real root.
"""
import json
import os
from pathlib import Path
import resource
import secrets
import subprocess
import sys
import tempfile

assert os.geteuid() == 0 and sys.argv[1:] == ['--temporary-image-only']
resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
os.umask(0o077)


def run(*args, **kwargs):
    return subprocess.run(args, check=True, capture_output=True, **kwargs)


with tempfile.TemporaryDirectory(prefix='blueprint-tpm-fixture-', dir='/var/tmp') as temp:
    root = Path(temp)
    image = root/'temporary-fixture.luks'
    image.touch(mode=0o600)
    with image.open('r+b') as f:
        f.truncate(32*1024*1024)
    assert image.is_file() and not image.is_block_device() and image.parent == root
    private = root/'key.pem'
    public = root/'public.pem'
    signature = root/'signature.json'
    run('openssl', 'genpkey', '-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:2048', '-out', str(private))
    run('openssl', 'pkey', '-in', str(private), '-pubout', '-out', str(public))
    signature.write_bytes(run('/usr/lib/systemd/systemd-measure', 'sign', '--current', '--phase=:',
                              '--bank=sha256', '--private-key='+str(private), '--public-key='+str(public)).stdout)
    fd = os.memfd_create('temporary-luks-fixture')
    os.fchmod(fd, 0o600)
    mapper = 'blueprint-tpm-fixture-'+secrets.token_hex(4)
    attached = False
    checks = []
    try:
        os.write(fd, secrets.token_bytes(32))
        os.lseek(fd, 0, 0)
        key = '/proc/self/fd/'+str(fd)
        run('cryptsetup', 'luksFormat', '--batch-mode', '--type', 'luks2', '--pbkdf', 'pbkdf2',
            '--pbkdf-force-iterations', '1000', '--key-file', key, str(image), pass_fds=(fd,))
        run('systemd-cryptenroll', str(image), '--unlock-key-file='+key,
            '--tpm2-device=auto', '--tpm2-with-pin=no', '--tpm2-pcrs=7+12',
            '--tpm2-public-key='+str(public), '--tpm2-public-key-pcrs=11',
            '--tpm2-signature='+str(signature), pass_fds=(fd,))
        checks.append('real_TPM_signed_PCR11_policy_enrollment')
        metadata = json.loads(run('cryptsetup', 'luksDump', '--dump-json-metadata', str(image)).stdout)
        token = next(t for t in metadata['tokens'].values() if t.get('type') == 'systemd-tpm2')
        print('POLICY_FIELDS='+json.dumps({k:v for k,v in token.items() if 'pcr' in k and 'blob' not in k}))
        options = 'tpm2-device=auto,tpm2-signature='+str(signature)+',headless,readonly'
        run('/usr/lib/systemd/systemd-cryptsetup', 'attach', mapper, str(image), '-', options, timeout=30)
        attached = True
        assert Path('/dev/mapper', mapper).exists()
        checks.append('real_TPM_unseal_without_password')
        run('/usr/lib/systemd/systemd-cryptsetup', 'detach', mapper)
        attached = False
        policy = json.loads(signature.read_text())
        policy['sha256'][0]['sig'] = 'AAAA'
        signature.write_text(json.dumps(policy))
        bad = subprocess.run(['/usr/lib/systemd/systemd-cryptsetup', 'attach', mapper,
                              str(image), '-', options], capture_output=True, timeout=30)
        assert bad.returncode != 0 and not Path('/dev/mapper', mapper).exists()
        checks.append('tampered_PCR_signature_rejected')
        run('cryptsetup', 'open', '--test-passphrase', '--key-slot', '0', '--key-file', key,
            str(image), pass_fds=(fd,))
        checks.append('original_password_slot_remains_valid')
        print(json.dumps(dict(result='PASS',checks=checks,real_root_modified=False,boot_reboot_proof=False)))
    finally:
        if attached:
            run('/usr/lib/systemd/systemd-cryptsetup', 'detach', mapper)
        os.close(fd)
