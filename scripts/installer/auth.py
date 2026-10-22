#!/usr/bin/env python3
"""Finite native face-auth files; preserve package PAM and owned recovery."""
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import identity
import payloads
import runtime

REPO = Path(__file__).resolve().parents[2]
MODEL_NAMES = ('shape_predictor_5_face_landmarks.dat', 'mmod_human_face_detector.dat',
               'dlib_face_recognition_resnet_model_v1.dat')
PAM_INCLUDES = {'sudo': 'system-auth', 'login': 'system-local-login'}


def native(*args):
    return subprocess.check_output(args, stderr=subprocess.PIPE)


def ir_device():
    source = REPO / 'desired/host/zenbook/camera/reconcile.py'
    spec = importlib.util.spec_from_file_location('camera_owner', source)
    owner = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(owner)
    node, = [n for n in owner.nodes() if n['route'] == owner.IR and n['index'] == '0']
    stable = Path('/dev/v4l/by-path') / (owner.IR + '-video-index0')
    if stable.stat().st_rdev != Path(node['path']).stat().st_rdev:
        raise ValueError('Native IR identity differs; no auth changes')
    return str(stable)


def pam_candidate(text, included, login=False):
    if any('pam_howdy.so' in line and not line.lstrip().startswith('#') for line in text.splitlines()):
        if not runtime.pam_valid(text, included, login):
            raise ValueError('Unexpected existing Howdy PAM position')
        return text.encode()
    lines = text.splitlines(keepends=True)
    anchors = [i for i, line in enumerate(lines)
               if re.fullmatch(r'\s*auth\s+include\s+' + re.escape(included) + r'\s*', line)]
    if len(anchors) != 1:
        raise ValueError('Ambiguous native PAM anchor')
    lines.insert(anchors[0], 'auth        sufficient      pam_howdy.so\n')
    candidate = ''.join(lines)
    if not runtime.pam_valid(candidate, included, login):
        raise ValueError('Native login gate/password path must remain')
    return candidate.encode()


def package_config(home):
    """Compare fresh config to the exact package archive retained by job5."""
    receipt = home / '.local/state/arch-blueprint-install/packages/howdy-git/installed.json'
    record = json.loads(receipt.read_text())
    artifact = Path(record['artifact'])
    if (not payloads.no_symlinks(artifact) or not artifact.is_relative_to(receipt.parent)
            or payloads.sha(artifact.read_bytes()) != record['artifact_sha256']
            or native('pacman', '-Q', 'howdy-git').decode().split() != ['howdy-git', record['version']]):
        raise ValueError('Native Howdy package baseline unavailable')
    return native('bsdtar', '-xOf', str(artifact), 'etc/howdy/config.ini')


def file_plan(repo, root, device):
    config = (repo / 'desired/host/zenbook/howdy/config.ini').read_text()
    if config.count('device_path = /dev/video2') != 1:
        raise ValueError('Canonical IR anchor changed')
    config = config.replace('device_path = /dev/video2', 'device_path = ' + device).encode()
    configs = [(root / 'etc/howdy/config.ini', config),
               (root / 'etc/pam.d/browser-auth', (repo / 'desired/host/zenbook/pam/browser-auth').read_bytes())]
    pam = []
    for name, included in PAM_INCLUDES.items():
        path = root / 'etc/pam.d' / name
        before = payloads.snapshot(path)
        if not before or (before['uid'], before['gid'], before['mode']) != (*payloads.ROOT_OWNER, 0o644):
            raise ValueError('Native PAM ownership/type differs')
        pam.append((path, pam_candidate(path.read_text(), included, name == 'login')))
    return {'config': configs, 'pam': pam}


def lifecycle(mode, operator, repo=REPO, root=Path('/'), revision=None, device=None):
    root = root.absolute()
    home = root / Path(operator['home']).relative_to('/')
    revision = revision or native('git', '-c', 'safe.directory=' + str(repo), '-C', str(repo), 'rev-parse', 'HEAD').decode().strip()
    state = root / 'var/lib/arch-blueprint-install/auth'
    if not payloads.no_symlinks(state):
        raise ValueError('Auth recovery path conflict')
    context = {'revision': revision, 'operator': operator, 'root': str(root)}
    journals = {}
    for stage in ('config', 'pam'):
        path = state / (stage + '.json')
        if not payloads.no_symlinks(path):
            raise ValueError('Auth journal conflict')
        data = json.loads(path.read_text()) if path.exists() else None
        if data and data['context'] != context:
            raise ValueError('Auth source/target differs; original state retained')
        journals[stage] = (path, data)
    if mode == 'rollback':
        for path, data in reversed(list(journals.values())):
            if data and data['status'] != 'ROLLED_BACK':
                payloads.recover(path, data)
        return
    for path, data in journals.values():
        if data and data['status'] in ('APPLYING', 'RECOVERY_REQUIRED'):
            if mode in ('plan', 'verify'):
                raise ValueError('Interrupted auth write requires same-source retry')
            payloads.recover(path, data)
    plan = file_plan(repo, root, device or ir_device())  # All PAM anchors before any write.
    for stage, rows in plan.items():
        _, journal = journals[stage]
        if journal and journal['status'] == 'COMMITTED':
            for record in journal['changes']:
                if payloads.snapshot(Path(record['target'])) != record['after']:
                    raise ValueError('Auth file changed after apply; preserved')
        for path, content in rows:
            observed = payloads.snapshot(path)
            expected = {'sha256': payloads.sha(content), 'uid': payloads.ROOT_OWNER[0],
                        'gid': payloads.ROOT_OWNER[1], 'mode': 0o644}
            if stage == 'config' and observed and not payloads.same(observed, expected):
                if (path != root / 'etc/howdy/config.ini' or journal and journal['status'] != 'ROLLED_BACK'
                        or path.read_bytes() != package_config(home)
                        or (observed['uid'], observed['gid'], observed['mode']) != (*payloads.ROOT_OWNER, 0o644)):
                    raise ValueError('Existing auth config differs from native baseline; preserved')
            if mode == 'verify' and not payloads.same(observed, expected):
                raise ValueError('Auth file is not installed')
    if mode in ('plan', 'verify'):
        return
    if mode not in plan:
        raise ValueError('Unknown auth stage')
    # Reuse the file owner's durable journal and guarded rollback.
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    state.chmod(0o700)
    path, previous = journals[mode]
    if previous and previous['status'] == 'COMMITTED':
        return
    data = {'schema': 1, 'context': context, 'status': 'APPLYING', 'changes': []}
    payloads.save(path, data)
    try:
        for target, content in plan[mode]:
            before = payloads.snapshot(target)
            expected = {'sha256': payloads.sha(content), 'uid': payloads.ROOT_OWNER[0],
                        'gid': payloads.ROOT_OWNER[1], 'mode': 0o644}
            if not payloads.same(before, expected):
                payloads.change({'target': target, 'content': content, 'before': before, 'expected': expected},
                                home, operator, path, data)
        data['status'] = 'COMMITTED'
        payloads.save(path, data)
    except Exception:
        payloads.recover(path, data)
        raise


def enrolled(username):
    result = subprocess.run(['howdy', '--plain', '--user', username, 'list'],
                            capture_output=True, text=True, env={**os.environ, 'LC_ALL': 'C'}, timeout=15)
    if result.returncode == 1 and not result.stderr and (not result.stdout.strip()
            or 'Face models have not been initialized yet' in result.stdout):
        return False
    if result.returncode or result.stderr:
        raise ValueError('Native Howdy list failed; output withheld')
    lines = result.stdout.strip().splitlines()
    if any(not re.fullmatch(r'[0-9]+,[^,]+,[^,]*', line) for line in lines):
        raise ValueError('Native Howdy model-list contract changed')
    return bool(lines)


def validate_models(folder):
    # Native provider imports validate the actual downloaded data before use.
    code = ('import dlib,sys; from pathlib import Path; p=Path(sys.argv[1]); '
            'dlib.shape_predictor(str(p/"shape_predictor_5_face_landmarks.dat")); '
            'dlib.cnn_face_detection_model_v1(str(p/"mmod_human_face_detector.dat")); '
            'dlib.face_recognition_model_v1(str(p/"dlib_face_recognition_resnet_model_v1.dat"))')
    subprocess.run(['python3', '-c', code, str(folder)], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=60)


def models():
    # The reviewed AUR recipe installs all three public data files natively;
    # it is the download/checksum owner. Never run a second model installer.
    files = native('pacman', '-Qlq', 'howdy-git').decode().splitlines()
    paths = []
    for name in MODEL_NAMES:
        path, = [Path(p) for p in files if p.endswith('/' + name)]
        if not payloads.no_symlinks(path) or not path.is_file() or not path.stat().st_size:
            raise ValueError('Required package-owned Howdy model missing')
        paths.append(path)
    if len({p.parent for p in paths}) != 1:
        raise ValueError('Native Howdy model layout changed')
    validate_models(paths[0].parent)


def main(args):
    if len(args) != 1 or args[0] not in ('plan', 'config', 'pam', 'verify', 'rollback', 'models', 'enrolled'):
        return 64
    operator = identity.load()
    if os.geteuid() != 0 or int(os.environ.get('SUDO_UID', '-1')) != operator['uid']:
        raise ValueError('Auth worker requires selected operator sudo')
    revision = native('git', '-c', 'safe.directory=' + str(REPO), '-C', str(REPO), 'rev-parse', 'HEAD').decode().strip()
    if Path('/var/lib/arch-blueprint-install/revision').read_text().strip() != revision:
        raise ValueError('Auth worker requires the recorded target source')
    if args == ['enrolled']:
        return 0 if enrolled(operator['username']) else 3
    if args == ['models']:
        models()
    else:
        if args[0] in ('pam', 'verify') and not enrolled(operator['username']):
            raise ValueError('Enroll the selected local face before PAM activation')
        lifecycle(args[0], operator, revision=revision)
    print('NATIVE_AUTH_' + args[0].upper() + '=PASS')
    return 0


if __name__ == '__main__':
    try:
        raise SystemExit(main(sys.argv[1:]))
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        print('NATIVE_AUTH=FAIL: native password path/recovery retained; values omitted', file=sys.stderr)
        raise SystemExit(1)
