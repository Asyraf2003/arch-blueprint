#!/usr/bin/env python3
"""Typed manifests and native package evidence. Builds run as the target user."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
DLIB_AUR_REVISION = '84910843274aa2989f0ebb3cba3347ba7c78f6b8'
LOCAL = {
    'gnome-network-displays-blueprint': 'desired/host/zenbook/cast/package',
    'python-mediapipe-blueprint': 'desired/host/zenbook/camera/eye-package',
    'qrcp-blueprint': 'desired/host/zenbook/transfer/package',
}


def run(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def output(args, **kwargs):
    return run(args, stdout=subprocess.PIPE, text=True, **kwargs).stdout.strip()


def names(path):
    result = [line.strip() for line in path.read_text().splitlines()
              if line.strip() and not line.lstrip().startswith('#')]
    if not result or len(result) != len(set(result)) or any(
            not re.fullmatch(r'[a-z0-9][a-z0-9@._+-]*', name) for name in result):
        raise ValueError('invalid or duplicate package name')
    return result


def plan(root=ROOT):
    base = root / 'desired/host/zenbook/packages'
    native, foreign = names(base / 'native.txt'), names(base / 'foreign.txt')
    if set(native) & set(foreign) or 'yay' not in foreign:
        raise ValueError('ambiguous package owner or missing yay')
    if any(name.endswith('-blueprint') and name not in LOCAL for name in foreign):
        raise ValueError('local recipe owner missing')
    aur = [name for name in foreign if name not in LOCAL and name != 'yay']
    if 'howdy-git' in aur and 'python-dlib' not in aur:
        raise ValueError('Howdy requires the declared dlib build first')
    if 'python-dlib' in aur:
        aur.remove('python-dlib')
        aur.insert(0, 'python-dlib')
    if 'howdy-git' in aur:
        aur.remove('howdy-git')
        aur.append('howdy-git')
    jobs = [re.sub(r'[^a-zA-Z0-9_]', '_', name) for name in foreign]
    if len(jobs) != len(set(jobs)):
        raise ValueError('ambiguous package report name')
    return {'native': native, 'aur': aur, 'local': [name for name in foreign if name in LOCAL]}


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def recipe_hash(folder):
    value = hashlib.sha256()
    for path in sorted(folder.rglob('*')):
        if path.is_symlink() or not path.is_file():
            raise ValueError('recipe must contain regular files only')
        value.update(str(path.relative_to(folder)).encode() + b'\0' + path.read_bytes())
    return value.hexdigest()


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd, temporary = tempfile.mkstemp(dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            json.dump(data, stream, indent=2)
            stream.write('\n')
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        Path(temporary).unlink(missing_ok=True)


def installed(name):
    fields = output(['pacman', '-Q', '--', name]).split()
    if len(fields) != 2 or fields[0] != name:
        raise ValueError('installed package identity mismatch')
    return fields[1]


def smoke(name):
    run(['pacman', '-Qk', '--', name], stdout=subprocess.DEVNULL)
    if name == 'python-dlib':
        run(['python3', '-c', 'import dlib; assert not dlib.DLIB_USE_CUDA'])
    elif name == 'python-mediapipe-blueprint':
        run(['python3', '-c', 'from mediapipe.tasks.python import vision'])
    elif name == 'qrcp-blueprint':
        run(['/usr/bin/qrcp', '--help'], stdout=subprocess.DEVNULL)
    elif name in ('howdy-git', 'gnome-network-displays-blueprint', 'pamtester'):
        target = {'howdy-git': '/usr/lib/security/pam_howdy.so',
                  'gnome-network-displays-blueprint': '/usr/bin/gnome-network-displays',
                  'pamtester': '/usr/bin/pamtester'}[name]
        if output(['pacman', '-Qqo', '--', target]) != name:
            raise ValueError('native file owner mismatch')
        if 'not found' in output(['ldd', target], env={**os.environ, 'LC_ALL': 'C'}):
            raise ValueError('native shared library dependency missing')


def local_package(name, state, root=ROOT):
    if os.geteuid() == 0:
        raise ValueError('makepkg must run as the target user')
    if name not in plan(root)['local']:
        raise ValueError('not a declared local recipe')
    recipe = root / LOCAL[name]
    fingerprint = recipe_hash(recipe)
    base = state / 'packages' / name
    receipt = base / 'installed.json'
    try:
        previous = json.loads(receipt.read_text())
        if (previous['recipe_sha256'] == fingerprint
                and previous['version'] == installed(name)
                and digest(Path(previous['artifact'])) == previous['artifact_sha256']):
            smoke(name)
            print('PACKAGE_REUSED=' + name)
            return
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError):
        pass
    builds = base / fingerprint
    builds.mkdir(parents=True, exist_ok=True, mode=0o700)
    # A failed attempt and previous artifacts are retained. Never overwrite an
    # artifact that might be needed to recover an earlier native installation.
    build = Path(tempfile.mkdtemp(prefix='build-', dir=builds))
    for path in recipe.iterdir():
        destination = build / path.name
        if destination.exists() and destination.read_bytes() != path.read_bytes():
            raise ValueError('existing recipe copy differs; preserved')
        shutil.copyfile(path, destination)
    env = {**os.environ, 'PKGDEST': str(build)}
    run(['makepkg', '--syncdeps', '--noconfirm', '--cleanbuild', '--clean'], cwd=build, env=env)
    paths = [Path(line) for line in output(['makepkg', '--packagelist'], cwd=build, env=env).splitlines()]
    artifacts = []
    for path in paths:
        fields = output(['pacman', '-Qp', '--', str(path)]).split()
        if len(fields) == 2 and fields[0] == name:
            artifacts.append((path, fields[1]))
        elif len(fields) != 2 or fields[0] != name + '-debug':
            raise ValueError('unexpected recipe output package')
    if len(artifacts) != 1:
        raise ValueError('expected one primary local package')
    artifact, version = artifacts[0]
    # A rebuilt extension can keep the same pkgver/pkgrel after a Python/native
    # ABI change. --needed would silently retain the broken earlier build.
    run(['sudo', 'pacman', '-U', '--noconfirm', '--', str(artifact)])
    if installed(name) != version:
        raise ValueError('installed local version differs from built artifact')
    smoke(name)
    save(receipt, {'name': name, 'kind': 'local', 'version': version,
                   'recipe_sha256': fingerprint, 'artifact': str(artifact),
                   'artifact_sha256': digest(artifact),
                   'source_revision': output(['git', '-C', str(root), 'rev-parse', 'HEAD'])})


def aur_evidence(name):
    data = {'name': name, 'kind': 'aur', 'version': installed(name)}
    if name in ('python-dlib', 'howdy-git'):
        import sysconfig
        data['python_abi'] = sysconfig.get_config_var('SOABI')
    smoke(name)
    return data


def aur_ready(name, state):
    try:
        previous = json.loads((state / 'packages' / name / 'installed.json').read_text())
        return all(previous.get(key) == value for key, value in aur_evidence(name).items())
    except (OSError, ValueError, subprocess.CalledProcessError):
        return False


def record_aur(name, state, root=ROOT):
    if name not in ['yay', *plan(root)['aur']]:
        raise ValueError('not a declared AUR package')
    data = aur_evidence(name)
    checkout = (state / 'packages' / name / 'source' if name in ('yay', 'python-dlib') else
                Path(os.environ.get('XDG_CACHE_HOME', str(Path.home() / '.cache'))) / 'yay' / name)
    if (checkout / '.git').is_dir() and (checkout / 'PKGBUILD').is_file():
        data['aur_revision'] = output(['git', '-C', str(checkout), 'rev-parse', 'HEAD'])
        data['pkgbuild_sha256'] = digest(checkout / 'PKGBUILD')
    else:
        data['origin_evidence'] = 'installed-package-only'
    if name == 'python-dlib':
        data['build_option'] = '_build_cuda=0 (upstream CPU variant)'
        candidates = checkout.parent.glob('cpu-build-*/*.pkg.tar.*')
    else:
        candidates = checkout.glob('*.pkg.tar.*')
    for artifact in candidates:
        if artifact.name.endswith('.sig'):
            continue
        if output(['pacman', '-Qp', '--', str(artifact)]).split() != [name, data['version']]:
            continue
        fingerprint = digest(artifact)
        destination = state / 'packages' / name / 'artifacts' / fingerprint / artifact.name
        destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        shutil.copyfile(artifact, destination)
        data['artifact'] = str(destination)
        data['artifact_sha256'] = fingerprint
        break
    save(state / 'packages' / name / 'installed.json', data)


def cpu_dlib(state):
    if os.geteuid() == 0:
        raise ValueError('makepkg must run as the target user')
    source = state / 'packages/python-dlib/source'
    url = 'https://aur.archlinux.org/python-dlib.git'
    if not source.exists():
        source.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        run(['git', 'clone', url, str(source)])
        run(['git', '-C', str(source), 'checkout', '--detach', DLIB_AUR_REVISION])
    if (output(['git', '-C', str(source), 'remote', 'get-url', 'origin']) != url
            or output(['git', '-C', str(source), 'rev-parse', 'HEAD']) != DLIB_AUR_REVISION
            or output(['git', '-C', str(source), 'status', '--porcelain'])):
        raise ValueError('unexpected dlib AUR source; preserved')
    recipe = (source / 'PKGBUILD').read_text()
    if recipe.count('\n_build_cuda=1\n') != 1 or recipe.count('\n_build_cpu=1\n') != 1:
        raise ValueError('upstream dlib build options changed')
    build = Path(tempfile.mkdtemp(prefix='cpu-build-', dir=source.parent))
    (build / 'PKGBUILD').write_text(recipe.replace('\n_build_cuda=1\n', '\n_build_cuda=0\n'))
    run(['makepkg', '--syncdeps', '--install', '--noconfirm'], cwd=build)


def kernels():
    import runtime
    main_release = ''
    for package, image in [('linux', 'arch-linux.efi'), ('linux-lts', 'arch-linux-lts.efi')]:
        installed(package)
        installed(package + '-headers')
        matches = [p.parent for p in Path('/usr/lib/modules').glob('*/pkgbase')
                   if p.read_text().strip() == package]
        if len(matches) != 1:
            raise ValueError('kernel module directory is ambiguous')
        directory = matches[0]
        release = directory.name
        if package == 'linux':
            main_release = release
        if (directory / 'build/include/config/kernel.release').read_text().strip() != release:
            raise ValueError('kernel headers do not match')
        if output(['modinfo', '-k', release, '-F', 'vermagic', 'v4l2loopback']).split()[0] != release:
            raise ValueError('DKMS module does not match the kernel')
        uki = Path('/boot/EFI/Linux') / image
        if runtime.pe_section(uki, '.uname').rstrip(b'\0\n').decode() != release:
            raise ValueError('UKI does not match the installed kernel')
        if hashlib.sha256(runtime.pe_section(uki, '.linux')).hexdigest() != digest(directory / 'vmlinuz'):
            raise ValueError('UKI kernel bytes differ from the native package')
    print('PACKAGE_KERNEL_HEADERS_DKMS_UKI=PASS')
    print('PACKAGES_REBOOT=' + ('NOT_REQUIRED' if os.uname().release == main_release else 'REQUIRED'))


def main(args):
    action = args[0]
    if action == 'plan':
        print(json.dumps(plan(), sort_keys=True))
    elif action == 'list':
        print('\n'.join(plan()[args[1]]))
    elif action == 'local':
        local_package(args[1], Path(args[2]))
    elif action == 'aur-ready':
        return 0 if aur_ready(args[1], Path(args[2])) else 1
    elif action == 'record-aur':
        record_aur(args[1], Path(args[2]))
    elif action == 'cpu-dlib':
        cpu_dlib(Path(args[1]))
    elif action == 'kernels':
        kernels()
    else:
        return 64
    return 0


if __name__ == '__main__':
    try:
        raise SystemExit(main(sys.argv[1:]))
    except (OSError, ValueError, KeyError, IndexError, subprocess.CalledProcessError):
        sys.exit('PACKAGE=FAIL; native error/build artifacts retained; follow the private guide to resume.')
