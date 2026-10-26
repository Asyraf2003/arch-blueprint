#!/usr/bin/env python3
"""Build real UKI sections with native ukify/measure and packaged kernels.

Explicit userspace tools and kernels only; synthetic initrd, no boot/disk/TPM
acceptance. Does not invoke config/enroll/finish against the source PC.
"""
import argparse
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/installer'))
import paired_boot as boot


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--tools', type=Path, required=True)
    parser.add_argument('--kernel', type=Path, required=True)
    parser.add_argument('--lts-kernel', type=Path, required=True)
    args = parser.parse_args()
    tools = args.tools.resolve()
    env = {**os.environ, 'LD_LIBRARY_PATH': str(tools / 'usr/lib/systemd'),
           'PYTHONPATH': str(tools / 'usr/lib/python3.14/site-packages'), 'PYTHONDONTWRITEBYTECODE': '1'}

    def native(argv, **kwargs):
        result = subprocess.run(argv, capture_output=True, env=env, **kwargs)
        if result.returncode:
            raise RuntimeError(Path(argv[0]).name + ' failed with exit ' + str(result.returncode))
        return result.stdout

    with tempfile.TemporaryDirectory(prefix='native-paired-uki-') as temporary:
        root = Path(temporary)
        view = root / 'view'; view.mkdir()
        (view / boot.consumer.MARKER).write_text('{}')
        with patch.object(boot.bootstrap, 'validate'):
            boot.config(view, root)
        policy = root / boot.POLICY.relative_to('/')
        public = (policy / 'public.pem').read_bytes()
        # Resolve the chroot's absolute key paths inside this disposable fixture.
        content = (root / boot.CONFIG.relative_to('/')).read_text()
        config = root / 'uki.conf'
        config.write_text(content.replace(str(boot.POLICY), str(policy)))
        initrd = root / 'fixture-initrd'; initrd.write_bytes(b'NONBOOTABLE initrd fixture\n')
        osrel = root / 'os-release'; osrel.write_bytes(b'ID=arch\nNAME=Arch\n')
        passed = []
        for name, kernel in (('linux', args.kernel), ('linux-lts', args.lts_kernel)):
            image = root / (name + '.efi')
            native([sys.executable, '-B', str(tools / 'usr/bin/ukify'), 'build',
                    '--config=' + str(config), '--linux=' + str(kernel), '--initrd=' + str(initrd),
                    '--stub=' + str(tools / 'usr/lib/systemd/boot/efi/linuxx64.efi.stub'),
                    '--tools=' + str(tools / 'usr/lib/systemd'), '--uname=fixture-' + name,
                    '--os-release=@' + str(osrel), '--cmdline=rd.luks.name=fixture=cryptroot',
                    '--output=' + str(image)])
            assert boot.runtime.pe_section(image, '.pcrpkey').rstrip(b'\0') == public
            signatures = json.loads(boot.runtime.pe_section(image, '.pcrsig').rstrip(b'\0'))
            assert set(signatures) == {'sha256'}
            rows = signatures['sha256']
            assert len(rows) == 1 and rows[0]['pcrs'] == [11]
            row = rows[0]
            signature = root / 'signature.bin'
            signature.write_bytes(base64.b64decode(row['sig'], validate=True))
            verified = native(['openssl', 'dgst', '-sha256', '-verify', str(policy / 'public.pem'),
                               '-signature', str(signature)], input=bytes.fromhex(row['pol']))
            assert verified.strip() == b'Verified OK'
            passed.append({'kernel': name, 'kernel_sha256': boot.kit.sha(kernel),
                           'pcrpkey': 'MATCH', 'pcrsig': 'SHA256_PCR11_ENTER_INITRD',
                           'native_rsa_signature': 'VERIFIED', 'uki_sha256': boot.kit.sha(image)})
        print(json.dumps({'result': 'PASS', 'cases': passed,
                          'scope': 'native UKI construction/sections/RSA verification; synthetic initrd, no boot/TPM/disk acceptance'}))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
