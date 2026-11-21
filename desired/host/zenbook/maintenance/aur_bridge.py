#!/usr/bin/env python3
"""Preflight native SONAME transitions and stage reviewed AUR rebuilds atomically.

An AUR binary tied to the previous SONAME must not prevent Arch's full upgrade,
nor may it be removed while its PAM consumer is active. Build against the new
native repository set in a disposable Arch root; stage through a temporary
pacman repository so the rebuilt AUR package and -Syu share one ALPM transaction.
Unsupported providers fail CLOSED before installed-package mutation.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


class BridgeError(RuntimeError):
    pass


YAY_UNATTENDED = [
    'yay', '-Syu', '--devel', '--noconfirm',
    '--answerupgrade', 'None', '--answerclean', 'None',
    '--answerdiff', 'None', '--answeredit', 'None', '--noremovemake',
]

# Only previously inspected/reviewed source recipes may execute unattended.
# Add another recipe only with an explicit build policy and regression proof.
SUPPORTED = {
    'python-dlib': {
        'source': 'https://aur.archlinux.org/python-dlib.git',
        'cpu_only': True,
        'packages': (
            'base', 'base-devel', 'git', 'python', 'boost', 'cmake',
            'python-setuptools', 'sqlite', 'cblas', 'lapack', 'libx11',
            'giflib', 'libjpeg-turbo', 'libjxl', 'libpng', 'libwebp',
        ),
    },
}


def execute(command, *, capture=True):
    try:
        return subprocess.run([str(x) for x in command], check=True, text=True,
                              stdout=subprocess.PIPE if capture else None,
                              stderr=subprocess.PIPE if capture else None)
    except subprocess.CalledProcessError as exc:
        detail = (exc.stderr or '').strip() if capture else ''
        raise BridgeError(f'{command[0]} exited {exc.returncode}: {detail[-500:]}') from exc


def package_info(data):
    """Parse pacman's multi-line -Qi/-Si output without losing wrapped deps."""
    results = {}
    fields = {}
    field = None

    def finish():
        if fields.get('Name'):
            results[fields['Name']] = dict(fields)

    for line in data.splitlines() + ['']:
        if not line.strip():
            if fields:
                finish()
            fields, field = {}, None
            continue
        item = re.match(r'^([A-Za-z][A-Za-z ]*?)\s+:\s*(.*)$', line)
        if item:
            field = item.group(1).strip()
            fields[field] = item.group(2).strip()
        elif field:
            fields[field] += ' ' + line.strip()
    return results


def abi_transitions(installed, foreign, query_sync):
    """Return AUR packages relying on a SONAME the upgraded repo drops."""
    provider = {}
    for name, info in installed.items():
        if name in foreign:
            continue
        for token in info.get('Provides', '').split():
            if '.so=' in token:
                provider.setdefault(token, set()).add(name)

    affected = {}
    sync_cache = {}
    for name in sorted(foreign & installed.keys()):
        deps = {d for d in installed[name].get('Depends On', '').split()
                if re.fullmatch(r'[A-Za-z0-9_.+-]+\.so=[A-Za-z0-9_.+-]+', d)}
        for dep in deps:
            for native in provider.get(dep, ()):
                if native not in sync_cache:
                    sync_cache[native] = query_sync(native)
                current = installed[native]
                target = sync_cache[native]
                if (target and target.get('Version') != current.get('Version')
                        and dep not in target.get('Provides', '').split()):
                    affected.setdefault(name, set()).add((dep, native))
    return affected


def scan():
    installed = package_info(execute(['pacman', '-Qi']).stdout)
    foreign = set(execute(['pacman', '-Qmq']).stdout.split())

    def sync(name):
        result = package_info(execute(['pacman', '-Si', name]).stdout)
        return result.get(name)

    return abi_transitions(installed, foreign, sync)


def pinned_source(repo, name):
    records = json.loads((repo / 'desired/host/zenbook/packages/providers.json').read_text())
    entry = records.get(name, {})
    expected = SUPPORTED[name]['source']
    # An observed yay checkout is NOT approval to execute that PKGBUILD.
    commit = entry.get('reviewed_build_commit')
    if entry.get('source') != expected or not isinstance(commit, str) or not re.fullmatch(r'[a-f0-9]{40}', commit):
        raise BridgeError(f'no reviewed AUR commit for {name}; refusing unattended build')
    return expected, commit


def select_main_archive(directory, name):
    """Select the exact pacman package ID, not a glob-matching split -debug package."""
    matches = []
    for path in sorted(directory.glob(f'{name}-*.pkg.tar.*')):
        if path.name.endswith(('.sig', '.part')) or not path.is_file() or path.is_symlink():
            continue
        fields = execute(['pacman', '-Qp', path]).stdout.split()
        if len(fields) != 2:
            raise BridgeError('unparseable built package archive: ' + path.name)
        if fields[0] == name:
            matches.append(path)
    if len(matches) != 1:
        raise BridgeError(f'expected exactly one {name} main archive; got {len(matches)}')
    return matches[0]


def copy_built_candidate(work, archive):
    target = work / archive.name
    execute(['sudo', '-n', 'cp', '--', archive, target], capture=False)
    execute(['sudo', '-n', 'chown', f'{os.getuid()}:{os.getgid()}', target], capture=False)
    return target


def build_in_clean_root(work, repo, name):
    policy = SUPPORTED[name]
    url, commit = pinned_source(repo, name)
    source = work / 'source'
    execute(['git', 'clone', '--quiet', url, source], capture=False)
    execute(['git', '-C', source, 'checkout', '--quiet', '--detach', commit], capture=False)
    actual = execute(['git', '-C', source, 'rev-parse', 'HEAD']).stdout.strip()
    if actual != commit:
        raise BridgeError('AUR revision mismatch')
    recipe = source / 'PKGBUILD'
    data = recipe.read_text()
    if policy['cpu_only']:
        if data.count('_build_cpu=1\n') != 1 or data.count('_build_cuda=1\n') != 1:
            raise BridgeError('reviewed CPU-only recipe contract changed')
        data = data.replace('_build_cuda=1\n', '_build_cuda=0\n', 1)
        # Different ABI, different package bytes: never reuse the old version
        # identity. Recovery rejects distinct archives with an identical name/version.
        if data.count('pkgver=20.0.1\n') != 1 or data.count('pkgrel=2\n') != 1:
            raise BridgeError('reviewed dlib version changed; require a new build policy')
        data = data.replace('pkgrel=2\n', 'pkgrel=2.1\n', 1)
        data += '\n# Local Blueprint CPU-only build avoids oversized LTO.\noptions=(!lto)\n'
    recipe.write_text(data)

    root = work / 'root'
    root.mkdir()
    # The isolated root upgrades its *own* packages, never the physical host.
    # Copy host's known-working Arch mirrorlist; -M would skip this.
    execute(['sudo', '-n', 'pacstrap', '-K', root, *policy['packages']], capture=False)
    execute(['sudo', '-n', 'arch-chroot', root, 'useradd', '-m',
             '-s', '/bin/bash', 'builder'], capture=False)
    dest = root / 'home/builder/build'
    execute(['sudo', '-n', 'cp', '-a', source, dest], capture=False)
    execute(['sudo', '-n', 'arch-chroot', root, 'chown', '-R',
             'builder:builder', '/home/builder/build'], capture=False)
    execute(['sudo', '-n', 'arch-chroot', root, 'runuser', '-u', 'builder', '--',
             'bash', '-c', 'cd /home/builder/build && MAKEFLAGS=-j2 makepkg --noconfirm --cleanbuild'],
            capture=False)
    return copy_built_candidate(work, select_main_archive(dest, name))


def verify_archive(path, changed):
    data = package_info(execute(['pacman', '-Qip', path]).stdout)
    if len(data) != 1 or next(iter(data)) != 'python-dlib':
        raise BridgeError('unexpected local archive identity')
    deps = set(data['python-dlib'].get('Depends On', '').split())
    old = {token for token, _ in changed}
    if old & deps:
        raise BridgeError('rebuild still depends on obsolete SONAME')
    for _, provider in changed:
        native = package_info(execute(['pacman', '-Si', provider]).stdout).get(provider)
        if native is None:
            raise BridgeError('new provider metadata unavailable')
        new = {p for p in native.get('Provides', '').split() if '.so=' in p}
        if not new & deps:
            raise BridgeError('rebuilt archive lacks updated native SONAME dependency')
    print('AUR_ABI_ARCHIVE=VERIFIED', flush=True)


def temporary_pacman_config(work):
    config = Path('/etc/pacman.conf').read_text()
    token = '[core]'
    if config.count(token) != 1:
        raise BridgeError('cannot safely insert temporary repository')
    entry = (f'[blueprint-aur-bridge]\nSigLevel = Optional\n'
             f'Server = file://{work / "repo"}\n\n')
    path = work / 'pacman.conf'
    path.write_text(config.replace(token, entry + token, 1))
    return path


def staged_native_upgrade(work, archive, *, dry_run=False):
    directory = work / 'repo'
    directory.mkdir(mode=0o755)
    destination = directory / archive.name
    shutil.copy2(archive, destination)
    execute(['repo-add', directory / 'blueprint-aur-bridge.db.tar.gz', destination],
            capture=False)
    config = temporary_pacman_config(work)
    # Only this ephemeral local AUR repository permits unsigned local packages.
    # All official/vendor signature policy is inherited unchanged.
    command = ['sudo', '-n', 'pacman', '--config', config, '-Syu',
               '--noconfirm', 'blueprint-aur-bridge/python-dlib']
    execute(['sudo', '-n', 'pacman', '--config', config, '-Sy', '--noconfirm'],
            capture=False)
    execute(command[:5] + ['--print', *command[5:]], capture=False)
    if dry_run:
        print('AUR_ABI_TRANSACTION_PLAN=PASS installed_packages_unchanged=1', flush=True)
        return
    execute(command, capture=False)
    # Never claim success from ALPM alone if the PAM dependency cannot import.
    installed = package_info(execute(['pacman', '-Qi', 'python-dlib']).stdout)
    if any(token in installed.get('python-dlib', {}).get('Depends On', '').split()
           for token in ('libjxl.so=0.12-64', 'libjxl_threads.so=0.12-64')):
        raise BridgeError('obsolete SONAME still installed after native transaction')
    execute(['python', '-c', 'import dlib'], capture=False)
    print('AUR_ABI_ATOMIC_NATIVE_UPGRADE=PASS', flush=True)


def prepared_location():
    """Durable local build receipt outside Git and the package manager database."""
    return Path.home() / '.local/state/arch-blueprint/maintenance/aur-abi'


def prepared_candidate(repo, changed):
    base = prepared_location()
    receipt = base / 'receipt.json'
    if not receipt.exists():
        return None
    if base.is_symlink() or receipt.is_symlink():
        raise BridgeError('prepared candidate path is a symlink')
    info = json.loads(receipt.read_text())
    source, commit = pinned_source(repo, 'python-dlib')
    if (info.get('source') != source or info.get('commit') != commit
            or info.get('changed') != sorted([list(item) for item in changed])):
        print('AUR_ABI_PREPARED=STALE', flush=True)
        return None
    filename = info.get('filename')
    digest = info.get('sha256')
    if (not isinstance(filename, str) or filename != Path(filename).name
            or not filename.startswith('python-dlib-')
            or not filename.endswith('.pkg.tar.zst')
            or not isinstance(digest, str) or not re.fullmatch('[0-9a-f]{64}', digest)):
        raise BridgeError('invalid prepared artifact manifest')
    path = base / filename
    if path.is_symlink() or not path.is_file():
        raise BridgeError('prepared artifact missing or replaced')
    actual = hashlib.sha256(path.read_bytes()).hexdigest()
    if actual != digest:
        raise BridgeError('prepared archive hash mismatch')
    verify_archive(path, changed)
    print('AUR_ABI_PREPARED=REUSED', flush=True)
    return path


def retain_candidate(repo, archive, changed):
    base = prepared_location()
    if base.is_symlink():
        raise BridgeError('prepared directory is a symlink')
    base.mkdir(parents=True, exist_ok=True, mode=0o700)
    if base.stat().st_uid != os.getuid():
        raise BridgeError('prepared directory has foreign owner')
    for path in (base / archive.name, base / 'receipt.json'):
        if path.is_symlink():
            raise BridgeError('prepared file is a symlink')
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    destination = base / archive.name
    if destination.exists():
        if not destination.is_file() or hashlib.sha256(destination.read_bytes()).hexdigest() != digest:
            raise BridgeError('existing archive version has different bytes; refusing overwrite')
    else:
        shutil.copy2(archive, destination)
    source, commit = pinned_source(repo, 'python-dlib')
    info = {'source': source, 'commit': commit, 'filename': archive.name,
            'sha256': digest, 'changed': sorted([list(item) for item in changed])}
    with tempfile.NamedTemporaryFile(mode='w', prefix='.aur-receipt-',
                                     dir=base, delete=False) as staged:
        json.dump(info, staged, sort_keys=True)
        staged.write('\n')
        tmp = Path(staged.name)
    os.replace(tmp, base / 'receipt.json')
    print('AUR_ABI_ARCHIVE_RETAINED=' + str(destination), flush=True)
    return destination


def remove_scratch(work):
    """Only delete our own temporary unmounted workspace after success."""
    mounted = []
    for line in Path('/proc/self/mountinfo').read_text().splitlines():
        fields = line.split()
        if len(fields) > 4:
            point = Path(fields[4].replace('\\040', ' '))
            if point == work or work in point.parents:
                mounted.append(str(point))
    if mounted:
        raise BridgeError('scratch root still has mounted paths: ' + ','.join(mounted))
    if (work.parent != Path('/var/tmp') or
            not work.name.startswith('blueprint-aur-bridge-') or work.is_symlink()):
        raise BridgeError('scratch identity changed; refusing cleanup')
    execute(['sudo', '-n', 'rm', '-rf', '--', work], capture=False)


def plan(repo):
    """Resolve the exact full ALPM transaction with staged AUR package, but do not install."""
    affected = scan()
    if set(affected) != {'python-dlib'}:
        raise BridgeError('expected python-dlib ABI transition; got ' + str(sorted(affected)))
    archive = prepared_candidate(repo, affected['python-dlib'])
    if archive is None:
        raise BridgeError('verified prepared archive missing; run prepare before plan')
    work = Path(tempfile.mkdtemp(prefix='blueprint-aur-bridge-', dir='/var/tmp'))
    work.chmod(0o755)
    try:
        staged_native_upgrade(work, archive, dry_run=True)
    finally:
        remove_scratch(work)


def prepare(repo, *, resume_scratch=None):
    """Build or resume a prepared archive; never mutate host installed packages."""
    affected = scan()
    if set(affected) != {'python-dlib'}:
        raise BridgeError('expected python-dlib ABI transition; got ' + str(sorted(affected)))
    if not shutil.which('pacstrap') or not shutil.which('arch-chroot'):
        raise BridgeError('native clean-root tools are unavailable')
    cached = prepared_candidate(repo, affected['python-dlib'])
    if cached:
        print('AUR_ABI_PREPARE=PASS cached=' + str(cached), flush=True)
        return
    if resume_scratch is not None:
        # Resume ONLY the explicitly reported scratch from an interrupted build.
        # Identity and archive ABI must still match the approved source and repo.
        work = resume_scratch
        if (not work.is_absolute() or work.parent != Path('/var/tmp') or
                not work.name.startswith('blueprint-aur-bridge-') or
                work.is_symlink() or not work.is_dir() or
                work.stat().st_uid != os.getuid()):
            raise BridgeError('invalid scratch directory; refusing resume')
        source, commit = pinned_source(repo, 'python-dlib')
        actual = execute(['git', '-C', work / 'source', 'rev-parse', 'HEAD']).stdout.strip()
        if actual != commit:
            raise BridgeError('scratch source commit does not match reviewed build')
        recipe = (work / 'source/PKGBUILD').read_text()
        if ('_build_cpu=1\n' not in recipe or '_build_cuda=0\n' not in recipe
                or 'pkgrel=2.1\n' not in recipe):
            raise BridgeError('scratch CPU-only build settings do not match approved policy')
        package = select_main_archive(work / 'root/home/builder/build', 'python-dlib')
        archive = copy_built_candidate(work, package)
        verify_archive(archive, affected['python-dlib'])
        retain_candidate(repo, archive, affected['python-dlib'])
        remove_scratch(work)
        print('AUR_ABI_PREPARE=PASS resumed=1 installed_packages_unchanged=1', flush=True)
        return
    work = Path(tempfile.mkdtemp(prefix='blueprint-aur-bridge-', dir='/var/tmp'))
    work.chmod(0o755)
    success = False
    try:
        archive = build_in_clean_root(work, repo, 'python-dlib')
        verify_archive(archive, affected['python-dlib'])
        retain_candidate(repo, archive, affected['python-dlib'])
        remove_scratch(work)
        success = True
        print('AUR_ABI_PREPARE=PASS installed_packages_unchanged=1', flush=True)
    finally:
        if not success:
            print('AUR_ABI_RETAINED_SCRATCH=' + str(work), flush=True)


def upgrade(repo):
    # Refresh pacman's repository snapshot before comparing future providers.
    # Never install any individual repo package into the old host.
    execute(['sudo', '-n', 'pacman', '-Sy', '--noconfirm'], capture=False)
    affected = scan()
    if not affected:
        execute(YAY_UNATTENDED, capture=False)
        return
    print('AUR_ABI_REBUILD_REQUIRED=' + ','.join(sorted(affected)), flush=True)
    if set(affected) != {'python-dlib'}:
        raise BridgeError(f'unsupported AUR ABI rebuild set: {sorted(affected)}')
    if not shutil.which('pacstrap') or not shutil.which('arch-chroot'):
        raise BridgeError('native arch-install-scripts clean-root tools are unavailable')

    cached = prepared_candidate(repo, affected['python-dlib'])
    work = Path(tempfile.mkdtemp(prefix='blueprint-aur-bridge-', dir='/var/tmp'))
    work.chmod(0o755)  # pacman's unprivileged download user must read file://
    completed = False
    try:
        if cached:
            archive = cached
        else:
            archive = build_in_clean_root(work, repo, 'python-dlib')
            verify_archive(archive, affected['python-dlib'])
            retain_candidate(repo, archive, affected['python-dlib'])
        staged_native_upgrade(work, archive)
        # Repo update is complete. Continue normal AUR/devel updates without
        # a second repo upgrade that might no longer see the temporary provider.
        execute(['yay', '-Sua', '--devel', '--noconfirm',
                 '--answerupgrade', 'None', '--answerclean', 'None',
                 '--answerdiff', 'None', '--answeredit', 'None', '--noremovemake'],
                capture=False)
        completed = True
    finally:
        # Only remove our own scratch tree when all stages passed. Never remove
        # a mounted chroot or any directory outside this exact temporary scope.
        if completed:
            remove_scratch(work)
        else:
            print('AUR_ABI_RETAINED_SCRATCH=' + str(work), flush=True)


if __name__ == '__main__':
    import argparse
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('action', choices=['prepare', 'plan'])
    cli.add_argument('--repo', type=Path,
                     default=Path(__file__).resolve().parents[4])
    cli.add_argument('--resume-scratch', type=Path)
    args = cli.parse_args()
    try:
        if args.action == 'plan':
            if args.resume_scratch is not None:
                raise BridgeError('--resume-scratch is only valid for prepare')
            plan(args.repo)
        else:
            prepare(args.repo, resume_scratch=args.resume_scratch)
    except (BridgeError, OSError, subprocess.SubprocessError) as exc:
        print('AUR_ABI_PREPARE=FAILED: ' + str(exc), flush=True)
        raise SystemExit(1)
