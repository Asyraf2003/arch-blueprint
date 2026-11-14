#!/usr/bin/env python3
"""Native workstation maintenance: explicit Git intent, native packages, retained recovery."""
import argparse
import ast
from contextlib import contextmanager
from datetime import datetime, timezone
import fcntl
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from urllib.parse import unquote, urlparse
import xml.etree.ElementTree as ET

sys.dont_write_bytecode = True

REPO = Path(os.environ.get('ARCH_BLUEPRINT_REPO', Path(__file__).resolve().parents[4]))
HOME = Path.home()
STATE = Path(os.environ.get('XDG_STATE_HOME', HOME / '.local/state')) / 'arch-blueprint'
COAUTHOR = 'Co-authored-by: Enliani <349168006+enliani01@users.noreply.github.com>'
STATIC = {
    'desired/host/zenbook/audio/audio-settings.json': '.config/arch-blueprint/audio-settings.json',
    'desired/host/zenbook/audio/blueprint-easyeffects.service': '.config/systemd/user/blueprint-easyeffects.service',
    'desired/host/zenbook/audio/easyeffectsrc': '.config/easyeffects/db/easyeffectsrc',
    'desired/host/zenbook/drive-sync/mypc-sync': '.local/bin/mypc-sync',
    'desired/host/zenbook/drive-sync/mypc-watch': '.local/bin/mypc-watch',
    'desired/host/zenbook/bash/bashrc': 'bin/.bashrc',
    'desired/portable/bash/bash_profile': '.bash_profile',
    'desired/portable/openbox/xinitrc': '.xinitrc',
    'desired/portable/openbox/openbox-session-start': '.local/bin/openbox-session-start',
    'desired/portable/alacritty/alacritty.toml': '.config/alacritty/alacritty.toml',
    'desired/portable/nvim/init.lua': '.config/nvim/init.lua',
    'desired/portable/nvim/lazy-lock.json': '.config/nvim/lazy-lock.json',
    'desired/host/zenbook/openbox/rc.xml': '.config/openbox/rc.xml',
    'desired/host/zenbook/openbox/autostart': '.config/openbox/autostart',
    'desired/host/zenbook/desktop/rofi/emoji-grid.rasi': '.config/rofi/emoji-grid.rasi',
    'desired/host/zenbook/desktop/rofi/emoji-named.rasi': '.config/rofi/emoji-named.rasi',
    'desired/host/zenbook/dunst/dunstrc': '.config/dunst/dunstrc',
    'desired/host/zenbook/xdg/user-dirs.dirs': '.config/user-dirs.dirs',
}
# Models, installed runtimes, recovery evidence and application profiles are not disposable.
CACHES = ('thumbnails', 'mesa_shader_cache', 'mesa_shader_cache_db', 'radv_builtin_shaders',
          'go-build', 'composer', 'matplotlib', 'nvim', 'spotify', 'npm',
          'BraveSoftware', 'chromium', 'TelegramDesktop', 'gh', 'glycin', 'flameshot',
          'openbox', 'Proton', 'claude', 'kdeconnect.app', 'kdeconnect.daemon', 'kdeconnect.sms')


class Refused(RuntimeError):
    pass


def run(argv, *, check=True, timeout=30, capture=True, cwd=None):
    result = subprocess.run(list(map(str, argv)), text=True, capture_output=capture,
                            timeout=timeout, cwd=cwd)
    if check and result.returncode:
        raise Refused(f'{argv[0]} failed ({result.returncode}): ' + (result.stderr or '')[:700].strip())
    return result


def git(*args, **kw):
    return run(['git', '-C', REPO, *args], **kw)


@contextmanager
def locked():
    runtime = Path(os.environ.get('XDG_RUNTIME_DIR', '/tmp'))
    path = runtime / f'personal-arch-v2-update-pc-{os.getuid()}.lock'
    fd = os.open(path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, 'w') as stream:
        item = os.fstat(stream.fileno())
        if not stat.S_ISREG(item.st_mode) or item.st_uid != os.getuid():
            raise Refused('foreign maintenance lock')
        try:
            fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise Refused('maintenance lain sedang berjalan')
        yield


def maps():
    result = dict(STATIC)
    for path in sorted((REPO / 'desired/host/zenbook/bin').iterdir()):
        if path.is_file() and not path.name.startswith('.'):
            result[str(path.relative_to(REPO))] = ('.local/bin/' if path.name in
                                                    ('ds', 'secure-launch') else 'bin/') + path.name
    for source in (REPO/'desired/host/zenbook/audio/presets').rglob('*.json'):
        result[str(source.relative_to(REPO))]='.local/share/easyeffects/'+str(source.relative_to(REPO/'desired/host/zenbook/audio/presets'))
    return result


def registered_audio_ir(path):
    directory = REPO / 'desired/host/zenbook/audio/irs'
    if path.parent != directory or path.suffix != '.irs':
        return False
    manifest = directory / 'manifest.json'
    expected = json.loads(manifest.read_text()).get('files', {}).get(path.name) if manifest.is_file() else None
    data = path.read_bytes()
    if (not expected or hashlib.sha256(data).hexdigest() != expected or len(data) > 16 * 1024 * 1024
            or data[:4] != b'RIFF' or data[8:12] != b'WAVE'):
        raise Refused('unreviewed/corrupt audio impulse: ' + str(path))
    return True


def validate(path):
    if registered_audio_ir(path):
        return
    try:
        content = path.read_text()
    except UnicodeDecodeError as exc:
        raise Refused('unclassified binary input: ' + str(path)) from exc
    if content.startswith('#!') and 'python' in content.splitlines()[0]:
        ast.parse(content, filename=str(path))
    elif content.startswith('#!') and ('bash' in content.splitlines()[0] or
                                       content.splitlines()[0].endswith('/sh')):
        run(['bash', '-n', path])
    elif path.suffix == '.json':
        json.loads(content)
    elif path.suffix == '.xml':
        ET.fromstring(content)


def capture_native_state():
    """Record complete versions and native startup selections without exporting identities/secrets."""
    module = recovery_module()
    snapshot = {'schema': 1, 'architecture': os.uname().machine,
                'packages': module.packages(), 'explicit': sorted(module.packages('-e')),
                'native': sorted(module.packages('-n')), 'foreign': sorted(module.packages('-m'))}
    target = REPO / 'desired/host/zenbook/packages/installed.json'
    target.write_text(json.dumps(snapshot, indent=2, sort_keys=True) + '\n')
    if shutil.which('npm') and shutil.which('node'):
        result = run(['npm', 'list', '--global', '--depth=0', '--json'], check=False)
        if result.returncode == 0:
            npm = json.loads(result.stdout)
            tools = {'node': run(['node', '--version']).stdout.strip(),
                     'npm_global': {name: info.get('version') for name, info in npm.get('dependencies', {}).items()},
                     'restore': 'Use the recorded Node version through nvm, then npm install -g NAME@VERSION; authentication remains private.'}
            nvm = HOME / 'projects/development/nvm'
            if (nvm / '.git').exists():
                tools['nvm_commit'] = run(['git', '-C', nvm, 'rev-parse', 'HEAD']).stdout.strip()
            if shutil.which('go'):
                tools['go'] = run(['go', 'version']).stdout.strip()
            (target.parent / 'toolchains.json').write_text(json.dumps(tools, indent=2, sort_keys=True) + '\n')
        else:
            failures.append('npm-global-tool-inventory')
    native = sorted(set(snapshot['explicit']).intersection(snapshot['native']))
    (target.parent / 'native.txt').write_text('\n'.join(native) + '\n')
    provider_file = target.parent / 'providers.json'
    providers = json.loads(provider_file.read_text())
    aur_names = {line.strip() for line in (target.parent / 'foreign.txt').read_text().splitlines()
                 if line.strip() and not line.startswith('#')}
    for name in snapshot['foreign']:
        cache = HOME / '.cache/yay' / name
        if not (cache / '.git').exists() or cache.is_symlink():
            continue
        origin = run(['git', '-C', cache, 'remote', 'get-url', 'origin'], check=False)
        expected = 'https://aur.archlinux.org/' + name + '.git'
        if origin.returncode == 0 and origin.stdout.strip() == expected:
            revision = run(['git', '-C', cache, 'rev-parse', 'HEAD']).stdout.strip()
            if re.fullmatch('[0-9a-f]{40}', revision):
                providers[name] = {'kind': 'aur', 'source': expected, 'captured_commit': revision,
                                   'observed_package_version': snapshot['packages'][name]}
                if name in snapshot['explicit']:
                    aur_names.add(name)
    provider_file.write_text(json.dumps(providers, indent=2, sort_keys=True) + '\n')
    (target.parent / 'foreign.txt').write_text('\n'.join(sorted(aur_names)) + '\n')
    failures = []
    # /etc intent already has explicit component owners. Capture those exact files,
    # but let their native installer materialize them (never symlink /etc wholesale).
    etc_root = REPO / 'desired/host/zenbook/etc'
    for canonical in sorted(etc_root.rglob('*')):
        if canonical.is_file() and not canonical.is_symlink():
            live = Path('/etc') / canonical.relative_to(etc_root)
            if live.is_file() and not live.is_symlink():
                try:
                    validate(live)
                    if canonical.read_bytes() != live.read_bytes():
                        canonical.write_bytes(live.read_bytes())
                except PermissionError:
                    failures.append('etc:' + str(canonical.relative_to(etc_root)))
    # Additional non-secret mappings may be registered as capabilities are added.
    registry = REPO / 'desired/host/zenbook/maintenance/capture-map.json'
    for canonical, live_relative in json.loads(registry.read_text()).items():
        if not canonical.startswith('desired/') or '..' in Path(canonical).parts:
            raise Refused('invalid capture registry source')
        live = HOME / live_relative if not live_relative.startswith('/') else Path(live_relative)
        target = REPO / canonical
        if (canonical.startswith('desired/host/zenbook/vaultwarden/vaultwarden-backup')
                and (HOME / 'vaultwarden-data').exists()
                and not (HOME / 'projects/infrastructure/vaultwarden/data').exists()):
            failures.append('vault-data-migration-pending')
            continue  # Do not overwrite the approved new destination with the old live path.
        if live.is_symlink():
            if live.resolve() != target.resolve():
                raise Refused('unclassified capture link: ' + str(live))
        elif live.is_file():
            try:
                validate(live)
                target.parent.mkdir(parents=True, exist_ok=True)
                if not target.exists() or target.read_bytes() != live.read_bytes():
                    shutil.copy2(live, target)
            except PermissionError:
                failures.append('unreadable:' + live_relative)
    for scope, options in (('system', []), ('user', ['--user'])):
        result = run(['systemctl', *options, 'list-unit-files', '--state=enabled', '--no-legend', '--no-pager'],
                     check=False)
        if result.returncode:
            failures.append(scope + '-enabled-units')
            continue  # Never overwrite a previous successful capture with an empty failure.
        units = sorted(line.split()[0] for line in result.stdout.splitlines() if line.strip())
        dest = REPO / f'desired/host/zenbook/maintenance/{scope}-enabled-units.json'
        dest.write_text(json.dumps(units, indent=2) + '\n')
    failures = sorted(set(failures))
    print('NATIVE_CAPTURE=' + ('PARTIAL ' + ','.join(failures) if failures else 'PASS'))
    return failures


def link_status():
    rows = []
    for canonical, target in maps().items():
        src, dst = REPO / canonical, HOME / target
        if not src.is_file():
            state = 'SOURCE_MISSING'
        elif dst.is_symlink() and dst.resolve() == src.resolve():
            state = 'LINKED'
        elif dst.is_file() and dst.read_bytes() == src.read_bytes():
            state = 'COPY_MATCH'
        elif not dst.exists() and not dst.is_symlink():
            state = 'MISSING'
        else:
            state = 'DRIFT'
        rows.append({'source': canonical, 'target': str(dst), 'status': state})
    return rows


def deploy_links():
    """No clobber: only identical copies or links into this repository may be replaced."""
    rows = link_status()
    bad = [r for r in rows if r['status'] in ('SOURCE_MISSING', 'DRIFT')]
    if bad:
        raise Refused('review/capture drift before linking: ' + ', '.join(r['target'] for r in bad))
    for row in rows:
        src, dst = REPO / row['source'], Path(row['target'])
        validate(src)
        dst.parent.mkdir(parents=True, exist_ok=True)
        temporary = dst.with_name('.' + dst.name + '.blueprint-link')
        if temporary.exists() or temporary.is_symlink():
            raise Refused('temporary link already exists: ' + str(temporary))
        temporary.symlink_to(src)
        os.replace(temporary, dst)
    print('MANAGED_LINKS=PASS count=' + str(len(rows)))


def capture_live():
    """Only the explicit source/style boundary; never import secrets or runtime directories."""
    mapping = maps()
    for path in (HOME / 'bin').iterdir():
        if path.name.startswith('.') or path.name == '__pycache__' or path.name.endswith(('~', '.bak', '.swp')):
            continue
        if path.is_dir():
            raise Refused('unclassified visible directory in bin: ' + path.name)
        if not path.is_file() or not os.access(path, os.X_OK):
            raise Refused('unclassified non-executable bin entry: ' + path.name)
        mapping.setdefault('desired/host/zenbook/bin/' + path.name, 'bin/' + path.name)
    # Saved native presets are operator intent. Generated fallback copies are
    # rebuilt from audio policy and never become a second source of truth.
    for pipeline in ('input', 'output'):
        live_root = HOME / '.local/share/easyeffects' / pipeline
        for path in sorted(live_root.glob('*.json')):
            if path.name in ('Blueprint Input Fallback.json', 'Blueprint Output Fallback.json'):
                continue
            value = json.loads(path.read_text())
            if pipeline not in value or not isinstance(value[pipeline].get('plugins_order'), list):
                raise Refused('unclassified EasyEffects preset: ' + path.name)
            mapping.setdefault('desired/host/zenbook/audio/presets/' + pipeline + '/' + path.name,
                               '.local/share/easyeffects/' + pipeline + '/' + path.name)
    for canonical, target in mapping.items():
        src, live = REPO / canonical, HOME / target
        if live.is_symlink():
            if live.resolve() != src.resolve():
                raise Refused('old/foreign link requires review: ' + str(live))
            continue
        if not live.exists():
            continue  # New canonical file is deployed after a successful Git sync.
        if not live.is_file():
            raise Refused('not a regular live file: ' + str(live))
        validate(live)
        if not src.exists() or src.read_bytes() != live.read_bytes():
            src.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(live, src)
            print('CAPTURED=' + canonical)


def changed_files():
    result = git('status', '--porcelain=v1', '-z', '--untracked-files=all').stdout
    paths = []
    for entry in result.split('\0'):
        if not entry:
            continue
        if entry[:2].strip() in ('R', 'C', 'UU', 'AA', 'DD', 'AU', 'UA', 'DU', 'UD'):
            raise Refused('resolve Git rename/conflict explicitly first')
        path = entry[3:]
        if path not in maps() and not path.startswith(('desired/', 'scripts/', 'tests/', 'pilot/', 'docs/', '.github/')) and path not in (
                'CURRENT_STATE.md', 'AGENTS.md', 'PROJECT_DOCTRINE.md', 'README.md'):
            raise Refused('unclassified repository change: ' + path)
        if any(part.startswith('.') and part != '.github' for part in Path(path).parts) or any(
                part in ('data', 'secrets', 'credentials', '__pycache__') for part in Path(path).parts):
            raise Refused('private/runtime path cannot be auto-published: ' + path)
        if (REPO / path).is_file():
            validate(REPO / path)
            if not registered_audio_ir(REPO / path) and re.search(r'(?:gh[pousr]_[A-Za-z0-9]{25,}|github_pat_[A-Za-z0-9_]{25,}|AKIA[A-Z0-9]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----)',
                         (REPO / path).read_text()):
                raise Refused('possible secret; review before publication: ' + path)
        if Path(path).suffix in ('.env', '.pem', '.key', '.sqlite', '.sqlite3'):
            raise Refused('private input cannot be auto-published: ' + path)
        paths.append(path)
    return paths


def synchronize():
    if git('branch', '--show-current').stdout.strip() != 'main':
        raise Refused('maintenance requires canonical main; feature checkout was left unchanged')
    if git('diff', '--cached', '--name-only').stdout.strip():
        raise Refused('review the existing Git index before one-file publication')
    capture_live()
    coverage = capture_native_state()
    paths = changed_files()
    git('diff', '--check')
    # Inspect the remote before committing; never reset, rebase or force-push.
    git('fetch', 'origin', 'main', timeout=120)
    before = git('rev-parse', 'HEAD').stdout.strip()
    remote = git('rev-parse', 'origin/main').stdout.strip()
    remote_is_ancestor = git('merge-base', '--is-ancestor', remote, before, check=False).returncode == 0
    if before != remote and paths and not remote_is_ancestor:
        raise Refused('remote advanced with local changes; merge/review before update pc')
    if before != remote:
        git('merge', '--ff-only', 'origin/main')
    for path in paths:
        git('add', '--', path)
        git('-c', 'user.name=Asyraf', '-c', 'user.email=177545839+Asyraf2003@users.noreply.github.com',
            'commit', '-m', 'chore(pc): retain ' + path, '-m', COAUTHOR)
        git('push', 'origin', 'HEAD:main', timeout=120)
        print('PUSHED=' + path, flush=True)
    git('push', 'origin', 'HEAD:main', timeout=120)
    deploy_links()
    return coverage


def recovery_module():
    spec = importlib.util.spec_from_file_location('blueprint_generations',
        REPO / 'desired/host/zenbook/recovery/generations.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def protected_packages(directory=None):
    directory = directory or STATE / 'recovery'
    module = recovery_module()
    if not (directory / 'state.json').is_file():
        raise Refused('recovery manifest missing; no package archive is deleted')
    state = module.load(directory)
    if not state['CURRENT'] or not state['PREVIOUS-GREEN']:
        raise Refused('CURRENT/PREVIOUS-GREEN incomplete; no package archive is deleted')
    protected = set()
    for slot in module.SLOTS:
        protected.update(state[slot]['snapshot']['packages'].items())
    protected.update(module.packages().items())
    return protected


def package_candidates(root, protected):
    """Unparseable, partial and symlink archives are retained, never guessed from names."""
    candidates, retained = [], []
    for base, dirs, files in os.walk(root, followlinks=False):
        dirs[:] = [d for d in dirs if not (Path(base) / d).is_symlink() and not d.startswith('download-')]
        for name in files:
            path = Path(base) / name
            if '.pkg.tar.' not in name or name.endswith(('.sig', '.part')) or path.is_symlink():
                continue
            result = run(['pacman', '-Qp', path], check=False)
            fields = result.stdout.split()
            if result.returncode or len(fields) != 2 or tuple(fields) in protected:
                retained.append(path)
            else:
                candidates.append(path)
                sig = path.with_name(path.name + '.sig')
                if sig.is_file() and not sig.is_symlink():
                    candidates.append(sig)
    return candidates, retained


def remove_regular(path):
    # An anchored parent fd prevents a replaced final directory from redirecting unlink.
    fd = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        item = os.stat(path.name, dir_fd=fd, follow_symlinks=False)
        if not stat.S_ISREG(item.st_mode):
            raise Refused('archive changed type: ' + str(path))
        os.unlink(path.name, dir_fd=fd)
    finally:
        os.close(fd)


def user_cache_candidates():
    cache = Path(os.environ.get('XDG_CACHE_HOME', HOME / '.cache'))
    if cache.is_symlink() or not cache.is_dir() or cache.stat().st_uid != os.getuid():
        raise Refused('cache root must be a real owned directory')
    result = []
    for name in CACHES:
        path = cache / name
        if path.is_symlink() or not path.exists():
            continue
        if not path.is_dir() or path.stat().st_uid != os.getuid():
            raise Refused('foreign cache: ' + str(path))
        result.append(path)
    return result


def yay_source_candidates():
    """Only declared, Git-ignored downloaded source files; never recovery packages."""
    root = HOME / '.cache/yay'
    result = []
    if root.is_symlink():
        return result
    for manifest in root.glob('*/.SRCINFO'):
        directory = manifest.parent
        if (directory.is_symlink() or manifest.is_symlink() or
                directory.stat().st_uid != os.getuid() or not (directory / '.git').is_dir()):
            continue
        for line in manifest.read_text().splitlines():
            if not re.match(r'^\s*source(?:_[A-Za-z0-9_]+)?\s*=', line):
                continue
            source = line.split('=', 1)[1].strip()
            name = source.split('::', 1)[0] if '::' in source else unquote(Path(urlparse(source).path).name)
            if (not name or name != Path(name).name or name in ('.', '..') or '.pkg.tar.' in name):
                continue
            path = directory / name
            if path.is_symlink() or not path.is_file():
                continue
            ignored = run(['git', '-C', directory, 'check-ignore', '--quiet', '--', name], check=False)
            if ignored.returncode == 0:
                result.append(path)
    return sorted(set(result))


def clean(args):
    if Path('/var/lib/pacman/db.lck').exists():
        raise Refused('pacman transaction active; retry later')
    if run(['pgrep', '-x', 'yay'], check=False).returncode == 0:
        raise Refused('yay is running; cache cleanup postponed')
    protected = protected_packages()  # Fail before ANY deletion on malformed recovery state.
    user = user_cache_candidates()
    identities = {p: (p.stat().st_dev, p.stat().st_ino) for p in user}
    roots = [Path('/var/cache/pacman/pkg'), HOME / '.cache/yay']
    packages = []
    sources = yay_source_candidates()
    for root in roots:
        old, keep = package_candidates(root, protected)
        packages.extend(old)
        print(f'PACKAGE_CACHE={root} removable={len(old)} retained={len(keep)}')
    print('USER_CACHES=' + ', '.join(p.name for p in user))
    print('YAY_DOWNLOADED_SOURCES=' + str(len(sources)))
    print('PRESERVED=installed + CURRENT + PREVIOUS-GREEN archives; models; runtimes; profiles; recovery')
    if args.preview:
        print('CLEAN_PC=PREVIEW; gunakan clean pc --yes untuk menerapkan')
        return 0
    if not args.yes:
        if not sys.stdin.isatty() or input('Bersihkan cache di atas? [y/N] ').lower() not in ('y', 'ya'):
            print('CLEAN_PC=CANCELLED')
            return 0
    if Path('/var/lib/pacman/db.lck').exists():
        raise Refused('pacman started after preview')
    for path in user:
        if path.is_symlink() or (path.stat().st_dev, path.stat().st_ino) != identities[path]:
            raise Refused('cache replaced after preview: ' + str(path))
    # Root pruning happens first. A sudo failure cannot be reported as a completed cleanup.
    root_old = [p for p in packages if p.is_relative_to(roots[0])]
    if root_old:
        run(['sudo', '/usr/bin/python3', Path(__file__).resolve(), '_clean-packages', '--home', HOME],
            capture=False, timeout=None)
    for path in packages:
        if not path.is_relative_to(roots[0]):
            remove_regular(path)
    for path in sources:
        remove_regular(path)
    for path in user:
        if path.is_symlink() or path.stat().st_uid != os.getuid():
            raise Refused('cache changed; retry: ' + str(path))
        mode = stat.S_IMODE(path.stat().st_mode)
        shutil.rmtree(path)
        path.mkdir(mode=mode)  # Preserve cache roots used by native applications/compatibility links.
        print('REMOVED=' + str(path), flush=True)
    # yay build trees: remove only disposable src/pkg directories. Keep archives and build recipes.
    yay = HOME / '.cache/yay'
    if yay.is_dir() and not yay.is_symlink():
        for project in yay.iterdir():
            if project.is_dir() and not project.is_symlink():
                for name in ('src', 'pkg'):
                    path = project / name
                    if path.is_dir() and not path.is_symlink():
                        shutil.rmtree(path)
    print('CLEAN_PC=PASS')
    return 0


def root_clean(args):
    if os.geteuid() != 0 or args.home != Path('/home/asyraf'):
        raise Refused('fixed owner/root invocation required')
    if Path('/var/lib/pacman/db.lck').exists():
        raise Refused('pacman is running')
    protected = protected_packages(args.home / '.local/state/arch-blueprint/recovery')
    candidates, keep = package_candidates(Path('/var/cache/pacman/pkg'), protected)
    for path in candidates:
        remove_regular(path)
    print(f'PACMAN_CACHE=PASS removed={len(candidates)} retained={len(keep)}')
    return 0


def info(args):
    def probe(*argv, timeout=12):
        try:
            result = run(argv, check=False, timeout=timeout)
            output = result.stdout.strip()
            if argv == ('pacman', '-Qu') and result.returncode == 1 and not result.stderr.strip():
                return '0 updates (existing local database)'
            return output if result.returncode == 0 else output + '\nPARTIAL/UNAVAILABLE: ' + result.stderr.strip()[:250]
        except (OSError, subprocess.SubprocessError) as exc:
            return 'UNAVAILABLE: ' + str(exc)[:200]
    report = {'time': datetime.now(timezone.utc).isoformat(), 'kernel': os.uname().release,
              'uptime_seconds': Path('/proc/uptime').read_text().split()[0],
              'cpu': probe('lscpu'), 'memory': probe('free', '-h'),
              'storage': probe('lsblk', '-o', 'NAME,TYPE,SIZE,FSTYPE,MOUNTPOINTS,MODEL'),
              'filesystems': probe('df', '-hT', str(HOME), '/boot'),
              'gpu_devices': probe('lspci'), 'usb_devices': probe('lsusb'),
              'network': probe('nmcli', '-t', '-f', 'DEVICE,TYPE,STATE', 'device'),
              'audio': probe('wpctl', 'status'), 'sensors': probe('sensors'),
              'installed_packages': probe('pacman', '-Q'),
              'updates_from_local_database': probe('pacman', '-Qu'),
              'system_failed_units': probe('systemctl', '--failed', '--no-pager'),
              'user_failed_units': probe('systemctl', '--user', '--failed', '--no-pager'),
              'blueprint_branch': probe('git', '-C', REPO, 'branch', '--show-current'),
              'blueprint_status': probe('git', '-C', REPO, 'status', '--short', '--branch'),
              'managed_links': link_status()}
    path = STATE / 'recovery/state.json'
    try:
        state = recovery_module().load(path.parent)
        current_head = probe('git', '-C', REPO, 'rev-parse', 'HEAD')
        current_packages = dict(line.split() for line in report['installed_packages'].splitlines()
                                if len(line.split()) == 2)
        report['recovery'] = {
            slot: {'id': item['id'], 'recorded_green': item['green'],
                   'captured_at': item.get('captured_at'),
                   'blueprint_commit': item['snapshot']['blueprint']['commit'],
                   'matches_live_source': item['snapshot']['blueprint']['commit'] == current_head,
                   'matches_live_packages': item['snapshot']['packages'] == current_packages}
            if item else None for slot, item in state.items() if slot != 'schema'}
    except (OSError, ValueError, KeyError):
        report['recovery'] = 'UNAVAILABLE'
    if args.features or args.full:
        report['features'] = probe(str(HOME / 'bin/pc-health'), '--features', timeout=60)
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for key, value in report.items():
            if key == 'installed_packages' and not args.full:
                print('INSTALLED_PACKAGES=' + str(len(value.splitlines())))
            elif key == 'managed_links':
                from collections import Counter
                print('MANAGED_LINKS=' + json.dumps(dict(Counter(r['status'] for r in value))))
            else:
                print('\n' + key.upper() + '\n' + (value if isinstance(value, str) else json.dumps(value, indent=2)))
        print('\nINFO_PC=READ_ONLY; update availability uses the existing pacman database')
    return 0


def refresh_features():
    """Refresh only owned active effects; re-read keys without enabling an OFF effect."""
    failures = []
    for command in (('ai', 'mic', 'refresh'), ('ai', 'speaker', 'refresh'), ('audio', 'refresh')):
        try:
            result = run([HOME / 'bin' / command[0], *command[1:]],
                         check=False, capture=False, timeout=45)
            if result.returncode:
                failures.append(':'.join(command[:-1]))
        except (OSError, subprocess.SubprocessError) as exc:
            print('FEATURE_REFRESH=PARTIAL ' + ':'.join(command) + ': ' + str(exc), file=sys.stderr)
            failures.append(':'.join(command[:-1]))
    if os.environ.get('DISPLAY'):
        try:
            result = run(['openbox', '--reconfigure'], check=False, capture=False, timeout=10)
            if result.returncode:
                failures.append('openbox-keys')
        except (OSError, subprocess.SubprocessError) as exc:
            print('OPENBOX_KEYS=PARTIAL: ' + str(exc), file=sys.stderr)
            failures.append('openbox-keys')
    else:
        print('OPENBOX_KEYS=DEFERRED until the next X11 session')
    print('USER_FEATURES=' + ('PARTIAL ' + ','.join(failures) if failures else 'PASS'))
    return failures


def update(args):
    if args.features_only:
        return 1 if refresh_features() else 0
    if args.repo_preflight or args.check:
        branch = git('branch', '--show-current').stdout.strip()
        rows = link_status()
        print(f'MAINTENANCE_REPO={REPO}\nMAINTENANCE_BRANCH={branch}')
        dirty = bool(git('status', '--porcelain').stdout)
        print('BLUEPRINT_STATUS=' + ('DIRTY' if dirty else 'CLEAN'))
        for row in rows:
            if row['status'] != 'LINKED':
                print(row['status'] + '=' + row['target'])
        return 0 if not dirty and branch == 'main' and all(r['status'] in ('LINKED', 'COPY_MATCH') for r in rows) else 1
    failures = []
    try:
        failures.extend(synchronize())
    except (Refused, OSError, subprocess.SubprocessError) as exc:
        print('BLUEPRINT_SYNC=PARTIAL: ' + str(exc), file=sys.stderr)
        failures.append('blueprint')
    if args.git_only:
        return 1 if failures else 0
    provider = REPO / 'desired/host/zenbook/recovery/generations.py'
    run(['python3', provider, '--repo', REPO, 'capture', '--before-update'], capture=False)
    try:
        # yay invokes pacman for the official repositories and then handles AUR/devel.
        # No --noconfirm: native package prompts remain the operator's decision.
        run(['yay', '-Syu', '--devel'], capture=False, timeout=None)
    finally:
        run(['python3', provider, '--repo', REPO, 'capture'], capture=False)
    # Native owners verify their own adapters. Package updates never reset custom state.
    for component in ('input', 'gesture'):
        script = REPO / f'desired/host/zenbook/{component}/reconcile.sh'
        for action in ('apply', 'verify'):
            result = run(['bash', script, action], check=False, capture=False, timeout=120)
            if result.returncode:
                failures.append(component + ':' + action)
    if Path('/etc/arch-blueprint/guest-features.json').exists():
        result = run(['sudo', '/usr/bin/python3', REPO / 'desired/host/zenbook/guest/manage.py', 'apply'],
                     check=False, capture=False, timeout=120)
        if result.returncode:
            failures.append('guest-reconcile')
    result = run(['sudo', 'install', '-Dm0755', REPO / 'desired/host/zenbook/openbox/autostart-shared',
                  '/usr/local/libexec/arch-blueprint-openbox-shared'], check=False, capture=False)
    if result.returncode:
        failures.append('shared-startup')
    failures.extend(refresh_features())
    # Capture the NEW versions and adapter changes after their native owners finish.
    try:
        failures.extend(synchronize())
    except (Refused, OSError, subprocess.SubprocessError) as exc:
        print('POST_UPDATE_CAPTURE=PARTIAL: ' + str(exc), file=sys.stderr)
        failures.append('post-update-capture')
    # Package/version capture may publish a new HEAD. Recovery must reference
    # that final source too, while the earlier finally protects failed upgrades.
    run(['python3', provider, '--repo', REPO, 'capture'], capture=False)
    print('ORPHANS_REPORT_ONLY=' + run(['pacman', '-Qdtq'], check=False).stdout.strip().replace('\n', ' '))
    audit = run(['python3', '-B', REPO / 'scripts/audit-workstation-capture.py'], check=False, capture=False, timeout=120)
    if audit.returncode:
        failures.append('reconstruction-input-coverage')
    if args.journal_days:
        result = run(['sudo', 'journalctl', '--vacuum-time=' + str(args.journal_days) + 'd'],
                     check=False, capture=False, timeout=120)
        if result.returncode:
            failures.append('journal-cleanup')
    print('RECOVERY_POLICY=PREVIOUS-GREEN preserved; CURRENT never auto-attested GREEN')
    print('UPDATE_PC=' + ('PARTIAL ' + ','.join(failures) if failures else 'PASS'))
    return 1 if failures else 0


def main(argv=None):
    argv=list(sys.argv[1:] if argv is None else argv)
    if len(argv)==2 and argv[1]=='help':argv[1]='--help'
    parser = argparse.ArgumentParser(prog='pc-maintenance', description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)
    p = sub.add_parser('update', prog='update pc',
        help='capture/push source, then update native packages',
        description='Catat script bin, tampilan, konfigurasi terdaftar dan versi paket ke Blueprint main; '
        'commit/push satu file setiap langkah dengan Liya sebagai co-author. Jalankan pacman/AUR melalui yay, '
        'verifikasi adapter native, lalu catat versi baru. Recovery dipertahankan; GREEN tidak ditetapkan otomatis. '
        'Kegagalan pencatatan dilaporkan PARTIAL, sementara pembaruan paket tetap memiliki tahap recovery sendiri.')
    p.add_argument('--check', '--repo-preflight', dest='check', action='store_true', help='read-only Git/link preflight')
    p.set_defaults(repo_preflight=False)
    p.add_argument('--git-only', action='store_true', help='sync source without changing packages')
    p.add_argument('--features-only', action='store_true', help='refresh active owned audio and reload X11 keys; no packages or Git writes')
    p.add_argument('--journal-days', type=int, metavar='N', help='optional journal cleanup; retain the last N days')
    p = sub.add_parser('info', prog='info pc',
        help='read current hardware, software and recovery state',
        description='Laporan PC saat ini: CPU/GPU, RAM, disk, suhu, perangkat, paket, layanan, Blueprint, symlink '
        'dan recovery. Tidak mengubah konfigurasi. Probe yang tidak dapat diakses tetap ditampilkan sebagai '
        'UNAVAILABLE/PARTIAL. Daftar update memakai database lokal pacman yang sudah tersedia.')
    p.add_argument('--json', action='store_true')
    p.add_argument('--full', action='store_true', help='include all package names and native feature status')
    p.add_argument('--features', action='store_true', help='include native feature status')
    p = sub.add_parser('clean', prog='clean pc',
        help='remove disposable caches while preserving recovery',
        description='Tampilkan cakupan lalu minta konfirmasi sebelum menghapus cache aplikasi/build yang terdaftar. '
        'Simpan arsip paket versi terpasang, CURRENT dan PREVIOUS-GREEN beserta signature. '
        'Model/runtime AI, profil aplikasi, dokumen dan state recovery tetap disimpan. '
        'Manifest recovery tidak valid atau transaksi paket aktif membatalkan pembersihan.')
    p.add_argument('--preview', action='store_true', help='show scope without deleting')
    p.add_argument('--yes', action='store_true', help='apply the displayed fixed cleanup policy without a prompt')
    sub.add_parser('links', help='link identical live scripts/styles to the canonical repository')
    p = sub.add_parser('_clean-packages', help=argparse.SUPPRESS)
    p.add_argument('--home', required=True, type=Path)
    args = parser.parse_args(argv)
    if args.command == 'update' and args.journal_days is not None and args.journal_days <= 0:
        parser.error('--journal-days requires an integer greater than zero')
    try:
        if args.command == 'info':
            return info(args)
        if args.command == '_clean-packages':
            return root_clean(args)
        if os.geteuid() == 0:
            raise Refused('jalankan sebagai asyraf; hanya cache paket membutuhkan sudo')
        with locked():
            return {'update': update, 'clean': clean, 'links': lambda a: deploy_links() or 0}[args.command](args)
    except (Refused, OSError, ValueError, SyntaxError, subprocess.SubprocessError) as exc:
        print('MAINTENANCE=REFUSED: ' + str(exc), file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
