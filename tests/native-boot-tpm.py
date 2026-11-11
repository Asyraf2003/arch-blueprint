#!/usr/bin/env python3
"""Opt-in real TPM signed-policy proof on a temporary regular-file LUKS image.

sudo python3 -B tests/native-boot-tpm.py --temporary-image-only
Never formats a disk, extends PCRs, clears TPM state, or touches the real root.
"""
import base64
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
        # Reproduce the failed older policy in this image only, with a distinct
        # signer. Prove automatic token selection can retain that failed slot.
        old_private, old_public, old_signature = root/'old-key.pem', root/'old-public.pem', root/'old-signature.json'
        run('openssl', 'genpkey', '-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:2048', '-out', str(old_private))
        run('openssl', 'pkey', '-in', str(old_private), '-pubout', '-out', str(old_public))
        old_signature.write_bytes(run('/usr/lib/systemd/systemd-measure', 'sign', '--current', '--phase=:',
                                      '--bank=sha256', '--private-key='+str(old_private),
                                      '--public-key='+str(old_public)).stdout)
        run('systemd-cryptenroll', str(image), '--unlock-key-file='+key,
            '--tpm2-device=auto', '--tpm2-with-pin=no', '--tpm2-pcrs=7:sha256+12:sha256='+'0'*64,
            '--tpm2-public-key='+str(old_public), '--tpm2-public-key-pcrs=11',
            '--tpm2-signature='+str(old_signature), pass_fds=(fd,))
        old_options = 'tpm2-device=auto,tpm2-signature='+str(old_signature)+',headless,readonly'
        failed = subprocess.run(['/usr/lib/systemd/systemd-cryptsetup', 'attach', mapper,
                                 str(image), '-', old_options], capture_output=True, timeout=30)
        attached = Path('/dev/mapper', mapper).exists()
        assert failed.returncode != 0 and not attached, 'requires the proven nonzero-PCR12 boot'
        checks.append('older_zero_PCR12_token_cannot_unseal')
        before = json.loads(run('cryptsetup', 'luksDump', '--dump-json-metadata', str(image)).stdout)
        run('systemd-cryptenroll', str(image), '--unlock-key-file='+key,
            '--tpm2-device=auto', '--tpm2-with-pin=no', '--tpm2-pcrs=7:sha256+12:sha256',
            '--tpm2-public-key='+str(public), '--tpm2-public-key-pcrs=11',
            '--tpm2-signature='+str(signature), pass_fds=(fd,))
        checks.append('real_TPM_signed_PCR11_policy_enrollment')
        metadata = json.loads(run('cryptsetup', 'luksDump', '--dump-json-metadata', str(image)).stdout)
        assert all(metadata['keyslots'][s]==v for s,v in before['keyslots'].items())
        assert all(metadata['tokens'][t]==v for t,v in before['tokens'].items())
        assert len(metadata['tokens'])==len(before['tokens'])+1
        checks.append('old_token_and_all_original_keyslots_unchanged')
        token = metadata['tokens'][next(iter(set(metadata['tokens'])-set(before['tokens'])))]
        print('POLICY_FIELDS='+json.dumps({k:v for k,v in token.items() if 'pcr' in k and 'blob' not in k}))
        options = 'tpm2-device=auto,tpm2-signature='+str(signature)+',headless,readonly'
        # A policy mismatch is retryable; the real old RSA3072 token instead
        # raises EUCLEAN/0x2c4 and aborts automatic selection. Reproduce that
        # fatal public-key import on this image only, without copying SSD data.
        bad_private,bad_public=root/'unsupported-key.pem',root/'unsupported-public.pem'
        run('openssl','genpkey','-algorithm','RSA','-pkeyopt','rsa_keygen_bits:3072','-out',str(bad_private))
        run('openssl','pkey','-in',str(bad_private),'-pubout','-out',str(bad_public))
        old_id=next(iter(before['tokens']))
        broken=json.loads(json.dumps(metadata['tokens'][old_id]))
        broken['tpm2_pubkey']=base64.b64encode(bad_public.read_bytes()).decode()
        broken_path=root/'unsupported-token.json';broken_path.write_text(json.dumps(broken))
        run('cryptsetup','token','import','--token-id',old_id,'--token-replace',
            '--json-file',str(broken_path),str(image))
        failed=subprocess.run(['/usr/lib/systemd/systemd-cryptsetup','attach',mapper,
                               str(image),'-',options],capture_output=True,timeout=30)
        attached=Path('/dev/mapper',mapper).exists()
        assert failed.returncode!=0 and not attached and b'0x000002c4' in failed.stderr
        checks.append('fatal_RSA3072_token_blocks_automatic_selection')
        baseline=json.loads(run('cryptsetup','luksDump','--dump-json-metadata',str(image)).stdout)
        slot=token['keyslots'][0]
        run('cryptsetup','config',str(image),'--key-slot',slot,'--priority','prefer')
        after=json.loads(run('cryptsetup','luksDump','--dump-json-metadata',str(image)).stdout)
        expected=json.loads(json.dumps(baseline));expected['keyslots'][slot]['priority']=2
        assert after==expected
        checks.append('only_owned_new_slot_priority_changed')
        run('/usr/lib/systemd/systemd-cryptsetup', 'attach', mapper, str(image), '-', options, timeout=30)
        attached = True
        assert Path('/dev/mapper', mapper).exists()
        checks.append('automatic_token_selection_unseals_with_old_failed_token_retained')
        run('/usr/lib/systemd/systemd-cryptsetup', 'detach', mapper)
        attached = False
        policy = json.loads(signature.read_text())
        policy['sha256'][0]['sig'] = 'AAAA'
        signature.write_text(json.dumps(policy))
        bad = subprocess.run(['/usr/lib/systemd/systemd-cryptsetup', 'attach', mapper,
                              str(image), '-', options], capture_output=True, timeout=30)
        attached = Path('/dev/mapper', mapper).exists()
        assert bad.returncode != 0 and not attached
        checks.append('tampered_PCR_signature_rejected')
        run('cryptsetup', 'open', '--test-passphrase', '--key-slot', '0', '--key-file', key,
            str(image), pass_fds=(fd,))
        checks.append('original_password_slot_remains_valid')
        print(json.dumps(dict(result='PASS',checks=checks,real_root_modified=False,boot_reboot_proof=False)))
    finally:
        if attached:
            run('/usr/lib/systemd/systemd-cryptsetup', 'detach', mapper)
        os.close(fd)
