#!/usr/bin/env python3
"""Native workstation maintenance: explicit Git intent, native packages, retained recovery."""
import argparse
import ast
from contextlib import contextmanager
from datetime import datetime, timezone
import fcntl
import gzip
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
import syslog
import tempfile
from urllib.parse import unquote, urlparse
import xml.etree.ElementTree as ET

sys.dont_write_bytecode = True

REPO = Path(os.environ.get('ARCH_BLUEPRINT_REPO', Path(__file__).resolve().parents[4]))
HOME = Path.home()
STATE = Path(os.environ.get('XDG_STATE_HOME', HOME / '.local/state')) / 'arch-blueprint'
COAUTHOR = 'Co-authored-by: Enliani <349168006+enliani01@users.noreply.github.com>'
# During publication from a feature checkout, live links still target the
# operator's active tree. The shadow main worktree is publication-only.
CAPTURE_LINK_REPO = None
LAST_PUBLICATION_REPO = None
STATIC = {
    'desired/host/zenbook/openbox/blueprint-copilot.service': '.config/systemd/user/blueprint-copilot.service',
    'desired/host/zenbook/openbox/blueprint-lock.service': '.config/systemd/user/blueprint-lock.service',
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
# Discover by native directory boundaries, never by registering individual files.
# Existing STATIC/capture-map entries are destination aliases for established owners.
SYSTEM_ROOT = Path('/')
HOME_TREES = (
    ('bin', 'desired/host/zenbook/bin'),
    ('.config', 'desired/host/zenbook/home/.config'),
    ('.local/bin', 'desired/host/zenbook/home/.local/bin'),
    ('.local/libexec', 'desired/host/zenbook/home/.local/libexec'),
    ('.local/share/applications', 'desired/host/zenbook/home/.local/share/applications'),
    ('.local/share/easyeffects', 'desired/host/zenbook/home/.local/share/easyeffects'),
    ('.local/share/themes', 'desired/host/zenbook/home/.local/share/themes'),
    ('.local/share/icons', 'desired/host/zenbook/home/.local/share/icons'),
)
SYSTEM_TREES = (('etc', 'desired/host/zenbook/etc'),
                ('usr/local', 'desired/host/zenbook/usr-local'))
PRIVATE_PARTS = {'secrets', 'credentials', 'keyrings', 'gnupg', '.ssh', '.aws',
                 'rclone', 'wireguard', 'system-connections', 'kdeconnect', 'pulse',
                 'proton', 'bitwarden cli', 'vaultwarden', 'pki', 'ssl', 'private'}
RUNTIME_PARTS = {'__pycache__', 'cache', 'caches', 'logs', 'log', 'history', 'sessions',
                 'session storage', 'local storage', 'indexeddb', 'service worker',
                 'node_modules', '.git', 'gpucache', 'crash reports', 'browsermetrics',
                 'telemetry', 'workspace', 'users'}
PRIVATE_FILES = {'shadow', 'gshadow', 'passwd', 'opasswd', 'group', 'machine-id', '.xauthority',
                 'cookie', 'cookies', 'login data', 'web data', 'trusted_devices',
                 'install.json', '.updated', '.pwd.lock', 'subuid', 'subgid', 'hostid', 'hostnqn',
                 '.netrc', '.git-credentials', '.gitcookies', '.pgpass', '.pypirc'}
PRIVATE_SUFFIXES = {'.env', '.pem', '.key', '.p12', '.pfx', '.kdbx', '.cred'}
RUNTIME_SUFFIXES = {'.lock', '.log', '.sqlite', '.sqlite3', '.db', '.pyc', '.pma', '.pid',
                    '.swp', '.swo', '.bak', '.part', '.journal', '.old', '.so', '.cache', '.pacnew', '.pacsave',
                    '.onnx', '.tflite', '.task', '.bin', '.a'}
GENERATED_PREFIXES = ('etc/howdy/models', 'etc/ca-certificates/extracted',
                      'etc/ca-certificates/trust-source', 'etc/resolv.conf', 'etc/printcap')
ASSET_SUFFIXES = {'.png', '.jpg', '.jpeg', '.webp', '.gif', '.ico', '.ttf', '.otf', '.woff', '.woff2', '.irs'}
SECRET_PATTERN = re.compile(r'(?:gh[pousr]_[A-Za-z0-9]{25,}|github_pat_[A-Za-z0-9_]{25,}|AKIA[A-Z0-9]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----)')
SECRET_FIELD = re.compile(r'(?im)^[ \t]*["\']?(?:[a-z0-9_]*_)?(?:password|passwd|secret|api_key|access_token|refresh_token|oauth_token|client_secret|private_key)["\']?[ \t]*[:=][ \t]*["\']?([^\n,}]+)')


def private_or_runtime(relative):
    parts = [part.lower() for part in Path(relative).parts]
    name = parts[-1] if parts else ''
    return (any(part in PRIVATE_PARTS or part in RUNTIME_PARTS
                or part.lstrip('.') in PRIVATE_PARTS | RUNTIME_PARTS for part in parts)
            or name.rstrip('-') in PRIVATE_FILES or name.startswith(('.env', '.private-', '.bash_history', '.zsh_history'))
            or re.search(r'(?:^|[-_.])(?:credentials?|secrets?|tokens?)(?:$|[-_.])', name)
            or any(str(relative).startswith(prefix) for prefix in GENERATED_PREFIXES)
            or Path(name).suffix in PRIVATE_SUFFIXES | RUNTIME_SUFFIXES
            or name.endswith(('~', '-wal', '-shm', '-journal')) or '.bak' in name
            or re.search(r'\.pre-[^.]*backup\.', name))


def has_secret(content, path=None):
    if SECRET_PATTERN.search(content):
        return True
    if re.search(r'https?://[^\s/:@]+:[^\s/@]+@', content):
        return True
    try:
        document = json.loads(content)
    except (ValueError, TypeError):
        document = None
    def secret_value(value):
        if isinstance(value, dict):
            return any((re.fullmatch(r'(?:.*_)?(?:password|passwd|secret|token|api_key|access_token|refresh_token|oauth_token|client_secret|private_key)', key.lower())
                        and isinstance(item, str) and item and not item.startswith(('$', '%', '<')))
                       or secret_value(item) for key, item in value.items())
        return isinstance(value, list) and any(secret_value(item) for item in value)
    if secret_value(document):
        return True
    first = content.splitlines()[0] if content else ''
    if (path is not None and Path(path).suffix == '.py') or (first.startswith('#!') and 'python' in first):
        try:
            tree = ast.parse(content)
        except SyntaxError:
            return False  # Source validation reports its syntax error separately.
        for node in ast.walk(tree):
            if isinstance(node, (ast.Assign, ast.AnnAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                if (isinstance(node.value, ast.Constant) and isinstance(node.value.value, str)
                        and node.value.value and not node.value.value.startswith(('$', '%', '<'))
                        and any(isinstance(target, ast.Name) and re.fullmatch(
                            r'(?:.*_)?(?:password|passwd|secret|api_key|access_token|refresh_token|oauth_token|client_secret|private_key)',
                            target.id.lower()) for target in targets)):
                    return True
        return False
    if re.search(r'''(?im)^\s*\$[^\n]*\[["'][^"']*(?:secret|password|token)["']\]\s*=\s*["'][^"']+''', content):
        return True
    for match in SECRET_FIELD.finditer(content):
        value = match[1].strip().strip('"\' ;')
        # References and empty/template fields are configuration, not secret values.
        if value and not value.startswith(('$', '%', '<', '{', 'os.', 'self.', 'None', 'null', 'false', '#')):
            return True
    return False


def publishable_configuration(path, data):
    """Separate literal credentials from mixed settings without changing the live file."""
    try:
        content = data.decode('utf-8')
    except UnicodeDecodeError:
        return data if path.suffix.lower() in ASSET_SUFFIXES else None
    if not has_secret(content, path):
        return data
    if path.suffix == '.json':
        try:
            value = json.loads(content)
        except ValueError:
            return None
        def settings(item):
            if isinstance(item, dict):
                return {key: settings(value) for key, value in item.items()
                        if not (re.fullmatch(r'(?:.*_)?(?:password|passwd|secret|token|api_key|access_token|refresh_token|oauth_token|client_secret|private_key)', key.lower())
                                and isinstance(value, str) and value and not value.startswith(('$', '%', '<')))}
            if isinstance(item, list):
                return [settings(value) for value in item]
            return item
        value = settings(value)
        projected = json.dumps(value, indent=2, sort_keys=True) + '\n'
        return projected.encode() if value and not has_secret(projected, path) else None
    if path.suffix in ('.ini', '.conf', '.pref') or path.name.endswith('rc'):
        lines = [line for line in content.splitlines(keepends=True)
                 if not (SECRET_FIELD.match(line) and has_secret(line, path))]
        projected = ''.join(lines)
        useful = [line for line in lines if line.strip() and not line.lstrip().startswith(('#', ';', '['))]
        return projected.encode() if useful and not has_secret(projected, path) else None
    return None  # Authentication stores and source containing actual keys stay private.


def walk_configuration(root):
    if not root.is_dir() or root.is_symlink():
        return
    for directory, folders, files in os.walk(root, followlinks=False):
        base = Path(directory)
        # Browser/Electron profile stores are native private state, not settings trees.
        profile = any((base / name).exists() for name in ('Cookies', 'Local State', 'Login Data', 'Users'))
        folders[:] = sorted(name for name in folders if not profile
                            and not private_or_runtime((base / name).relative_to(root))
                            and not (base / name).is_symlink())
        if profile:
            continue
        for name in sorted(files):
            path = base / name
            if not private_or_runtime(path.relative_to(root)) and (path.is_file() or path.is_symlink()):
                yield path


def package_configuration_hashes():
    """Reuse pacman's installed file metadata; no re-audit or package-owner subprocess per file."""
    hashes = {}
    database = SYSTEM_ROOT / 'var/lib/pacman/local'
    for mtree in database.glob('*/mtree'):
        with gzip.open(mtree, 'rt', errors='replace') as stream:
            for line in stream:
                if not line.startswith(('./etc/', './usr/local/')):
                    continue
                name = re.sub(r'\\([0-7]{3})', lambda m: chr(int(m[1], 8)), line.split(' ', 1)[0][2:])
                match = re.search(r'\bsha256digest=([0-9a-f]{64})', line)
                if match:
                    hashes[name] = match[1]
    return hashes


def capture_aliases():
    aliases = dict(maps())
    registry = REPO / 'desired/host/zenbook/maintenance/capture-map.json'
    if registry.is_file():
        aliases.update(json.loads(registry.read_text()))
    return aliases


def read_configuration(path):
    try:
        return path.read_bytes()
    except PermissionError:
        if SYSTEM_ROOT != Path('/') or not any(path.is_relative_to(SYSTEM_ROOT / root) for root, _ in SYSTEM_TREES):
            raise
        result = subprocess.run(['sudo', '-n', 'cat', '--', str(path)], capture_output=True)
        if result.returncode:
            raise Refused('cannot read system configuration: ' + str(path))
        return result.stdout


def configuration_pairs():
    aliases = capture_aliases()
    reverse = {str(HOME / live) if not Path(live).is_absolute() else str(SYSTEM_ROOT / live.lstrip('/')): canonical
               for canonical, live in aliases.items()}
    pairs = {canonical: HOME / live if not Path(live).is_absolute() else SYSTEM_ROOT / live.lstrip('/')
             for canonical, live in aliases.items()}
    def add(path, canonical):
        if path.is_symlink():
            resolved = path.resolve()
            owner = next((root for root in (REPO, CAPTURE_LINK_REPO)
                          if root is not None and resolved.is_relative_to(root) and resolved.is_file()), None)
            if owner is not None:
                canonical = str(resolved.relative_to(owner))
            elif str(path) not in reverse:
                return  # Native provider links/runtimes retain their lifecycle owner.
        pairs[reverse.get(str(path), canonical)] = path
    for live_root, canonical_root in HOME_TREES:
        for path in walk_configuration(HOME / live_root):
            relative = path.relative_to(HOME / live_root)
            # Native hidden helper/asset directories keep ordinary files, as their
            # component owners require; capture them without turning them into links.
            destination = ('desired/host/zenbook/home/bin' if live_root == 'bin'
                           and any(part.startswith('.') for part in relative.parts[:-1]) else canonical_root)
            add(path, destination + '/' + str(relative))
    # Native shell/X11 dotfiles are configuration; histories/security identities are not.
    for path in sorted(HOME.glob('.*')):
        if path.is_file() and not private_or_runtime(path.name) and (path.name.endswith(('rc', 'profile', '.conf'))
                or path.name in ('.gitconfig', '.Xresources', '.xinitrc', '.inputrc')):
            add(path, 'desired/host/zenbook/home/' + path.name)
    stock = package_configuration_hashes()
    privileged = None
    if SYSTEM_ROOT == Path('/') and os.geteuid() != 0:
        privileged = [Path(name) for name in json.loads(run(
            ['sudo', '-n', '/usr/bin/python3', Path(__file__).resolve(), '_discover-system']).stdout)]
    for live_root, canonical_root in SYSTEM_TREES:
        root = SYSTEM_ROOT / live_root
        paths = (path for path in privileged if path.is_relative_to(root)) if privileged is not None else walk_configuration(root)
        for path in paths:
            if private_or_runtime(path.relative_to(SYSTEM_ROOT)):
                continue
            if path.is_symlink():
                add(path, canonical_root + '/' + str(path.relative_to(root)))
                continue
            relative = str(path.relative_to(SYSTEM_ROOT))
            if str(path) not in reverse and relative in stock:
                if hashlib.sha256(read_configuration(path)).hexdigest() == stock[relative]:
                    continue
            add(path, canonical_root + '/' + str(path.relative_to(root)))
    return dict(sorted(pairs.items()))


# Models, installed runtimes, recovery evidence and application profiles are not disposable.
CACHES = ('thumbnails', 'mesa_shader_cache', 'mesa_shader_cache_db', 'radv_builtin_shaders',
          'go-build', 'composer', 'matplotlib', 'nvim', 'spotify', 'npm',
          'TelegramDesktop', 'gh', 'glycin', 'flameshot',
          'openbox', 'kdeconnect.app', 'kdeconnect.daemon', 'kdeconnect.sms',
          'pip', 'gstreamer-1.0', 'fontconfig')
WEB_CACHES = {'Cache', 'Code Cache', 'GPUCache', 'ShaderCache', 'GrShaderCache',
              'DawnGraphiteCache', 'DawnWebGPUCache', 'Media Cache', 'cache2', 'startupCache'}
WEB_CACHE_ROOTS = ('BraveSoftware', 'chromium', 'google-chrome', 'Codex', 'Proton', 'claude', 'mozilla')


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
    result = {source: live for source, live in STATIC.items() if (REPO / source).is_file()}
    for path in sorted((REPO / 'desired/host/zenbook/bin').rglob('*')):
        if path.is_file() and not private_or_runtime(path.relative_to(REPO / 'desired/host/zenbook/bin')):
            relative = str(path.relative_to(REPO / 'desired/host/zenbook/bin'))
            result[str(path.relative_to(REPO))] = ('.local/bin/' if relative in
                                                    ('ds', 'secure-launch') else 'bin/') + relative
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


def validate(path, content=None):
    if registered_audio_ir(path):
        return
    if path.suffix.lower() in ASSET_SUFFIXES:
        return
    try:
        content = path.read_text() if content is None else content
    except UnicodeDecodeError as exc:
        raise Refused('unclassified binary input: ' + str(path)) from exc
    if path.suffix == '.py' or (content.startswith('#!') and 'python' in content.splitlines()[0]):
        ast.parse(content, filename=str(path))
    elif path.suffix in ('.bash', '.sh') or (content.startswith('#!') and ('bash' in content.splitlines()[0] or
                                       content.splitlines()[0].endswith('/sh'))):
        result = subprocess.run(['bash', '-n'], input=content, text=True, capture_output=True)
        if result.returncode:
            raise Refused('invalid shell syntax: ' + str(path))
    elif path.suffix == '.json':
        json.loads(content)
    elif path.suffix == '.xml':
        ET.fromstring(content)


def capture_native_state():
    """Record complete versions and native startup selections without exporting identities/secrets."""
    failures = []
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
                 if line.strip() and not line.startswith('#')} & set(snapshot['explicit']) & set(snapshot['foreign'])
    providers = {name: value for name, value in providers.items() if name in snapshot['packages']}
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


def retain_managed_links_after_packages(previous):
    """Relink only paths proven canonical before yay; retain overwritten bytes.

    Package-owned binaries/config under /usr are NOT redirected. Native owners
    and drop-ins remain responsible for their own lifecycle.
    """
    changed = []
    for relative, name in previous.items():
        source, live = REPO / relative, Path(name)
        if not source.is_file():
            raise Refused('canonical tuning source disappeared: ' + relative)
        validate(source)
        if live.is_symlink() and live.resolve() == source.resolve():
            continue
        if live.exists() and not (live.is_file() or live.is_symlink()):
            raise Refused('managed tuning path became unsupported: ' + str(live))
        if live.is_symlink():
            raise Refused('managed tuning became foreign symlink: ' + str(live))
        changed.append((relative, source, live))
    if not changed:
        print('LIVE_TUNING_LINKS=PASS restored=0')
        return
    root = STATE / 'update-link-overrides'
    if root.is_symlink():
        raise Refused('unsafe tuning backup root')
    root.mkdir(parents=True, exist_ok=True, mode=0o700)
    backup = Path(tempfile.mkdtemp(prefix='post-pacman-', dir=root))
    for relative, source, live in changed:
        saved = backup / relative
        saved.parent.mkdir(parents=True, exist_ok=True)
        if live.exists():
            shutil.copy2(live, saved, follow_symlinks=False)
        temp = live.with_name('.' + live.name + '.blueprint-restore')
        if temp.exists() or temp.is_symlink():
            raise Refused('pending tuning link restore: ' + str(temp))
        live.parent.mkdir(parents=True, exist_ok=True)
        temp.symlink_to(source)
        try:
            os.replace(temp, live)
        finally:
            temp.unlink(missing_ok=True)
        print('LIVE_TUNING_RELINKED=' + relative)
    print('LIVE_TUNING_LINKS=PASS restored=' + str(len(changed)) + ' backup=' + str(backup))


def capture_live():
    """Explicit live intent wins; discover new native configuration without registration."""
    failures, excluded, captured = [], 0, {}
    for canonical, live in configuration_pairs().items():
        if not canonical.startswith('desired/') or '..' in Path(canonical).parts:
            raise Refused('invalid capture destination')
        source = REPO / canonical
        if not live.exists():
            continue
        if live.is_symlink() and live.resolve() != source.resolve():
            allowed = (CAPTURE_LINK_REPO is not None
                       and live.resolve() == (CAPTURE_LINK_REPO / canonical).resolve()
                       and (CAPTURE_LINK_REPO / canonical).is_file())
            if not allowed:
                raise Refused('foreign link conflicts with canonical destination: ' + str(live))
        try:
            if private_or_runtime(str(live.relative_to(HOME)) if live.is_relative_to(HOME)
                                  else str(live.relative_to(SYSTEM_ROOT))):
                excluded += 1
                continue
            data = publishable_configuration(live, read_configuration(live))
            if data is None:
                excluded += 1
                continue
            try:
                content = data.decode('utf-8')
            except UnicodeDecodeError:
                if live.suffix.lower() not in ASSET_SUFFIXES:
                    excluded += 1
                    continue
            else:
                try:
                    metadata = json.loads(content)
                except ValueError:
                    metadata = None
                if isinstance(metadata, dict) and set(metadata) == {'source_sha256', 'helper_sha256'}:
                    excluded += 1
                    continue  # Native build receipt; regenerate with its provider.
                validate(live, content)
            mode = stat.S_IMODE(live.stat().st_mode)
            if source != live.resolve() and (not source.exists() or source.read_bytes() != data
                    or stat.S_IMODE(source.stat().st_mode) != mode):
                if source.is_symlink():
                    raise Refused('canonical destination is a foreign link: ' + canonical)
                source.parent.mkdir(parents=True, exist_ok=True)
                fd, temporary = tempfile.mkstemp(prefix='.' + source.name, dir=source.parent)
                try:
                    with os.fdopen(fd, 'wb') as stream:
                        stream.write(data)
                        os.fchmod(stream.fileno(), mode)
                    os.replace(temporary, source)
                finally:
                    Path(temporary).unlink(missing_ok=True)
                print('CAPTURED=' + canonical)
            captured[canonical] = str(live)
        except (OSError, ValueError, SyntaxError, subprocess.SubprocessError, Refused) as exc:
            failures.append(str(live) + ': ' + type(exc).__name__ + ': ' + str(exc))
    if failures:
        raise Refused('capture failed; live files preserved: ' + '; '.join(failures))
    receipt = STATE / 'configuration-capture.json'
    previous = json.loads(receipt.read_text()) if receipt.is_file() else {}
    for canonical, live_name in previous.items():
        live = Path(live_name)
        source = REPO / canonical
        if (canonical not in captured and not live.exists() and not live.is_symlink()
                and canonical.startswith('desired/') and '..' not in Path(canonical).parts
                and source.is_file() and not source.is_symlink()):
            source.unlink()
            print('CAPTURED_DELETE=' + canonical)
    receipt.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(prefix='.configuration-capture-', dir=receipt.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            stream.write(json.dumps(captured, indent=2, sort_keys=True) + '\n')
        os.replace(temporary, receipt)
    finally:
        Path(temporary).unlink(missing_ok=True)
    print('CONFIGURATION_DISCOVERY=PASS files=' + str(len(captured)) + ' private_runtime_excluded=' + str(excluded))
    return captured


def _allowed_publication_path(relative):
    """Only repository source/configuration, never caches, credentials or private state."""
    path = Path(relative)
    if path.is_absolute() or '..' in path.parts or not path.parts:
        raise Refused('invalid path from Git: ' + relative)
    if (private_or_runtime(path) or any(part.lower() in
            ('.venv', 'venv', 'dist', 'build', '.tox', '.pytest_cache', '.mypy_cache',
             '.ruff_cache', '.terraform') for part in path.parts)):
        print('SOURCE_EXCLUDED=PRIVATE_OR_RUNTIME ' + relative)
        return False
    return True


def _review_publication_file(path, relative):
    if path.is_symlink():
        roots = (REPO, CAPTURE_LINK_REPO)
        if not any(root is not None and path.resolve().is_relative_to(root) for root in roots):
            raise Refused('external symlink cannot be published: ' + relative)
        return
    if not path.is_file():
        raise Refused('unsupported repository entry: ' + relative)
    if path.stat().st_size > 50 * 1024 * 1024:
        raise Refused('large source file requires review (>50 MiB): ' + relative)
    validate(path)
    if path.suffix.lower() not in ASSET_SUFFIXES:
        text = path.read_text(errors='replace')
        if SECRET_PATTERN.search(text) or (relative.startswith(
                ('desired/host/zenbook/home/', 'desired/host/zenbook/etc/',
                 'desired/host/zenbook/usr-local/')) and has_secret(text, path)):
            raise Refused('potential credential in source; keep it outside Git: ' + relative)


def changed_files():
    """Capture all source changes; an experiment is not excluded by its folder."""
    result = git('-c', 'status.renames=false', 'status', '--porcelain=v1', '-z', '--untracked-files=all').stdout
    paths = []
    for entry in result.split('\0'):
        if not entry:
            continue
        if entry[:2].strip() in ('R', 'C', 'UU', 'AA', 'DD', 'AU', 'UA', 'DU', 'UD'):
            raise Refused('resolve Git rename/conflict explicitly first')
        relative = entry[3:]
        if not _allowed_publication_path(relative):
            continue
        if (REPO / relative).exists() or (REPO / relative).is_symlink():
            _review_publication_file(REPO / relative, relative)
        paths.append(relative)
    return paths


def project_active_checkout():
    """Project current PC files, including committed experiments, onto isolated main.

    Keep unrelated new remote-only files. Honor explicit local deletions
    relative to the feature branch point; never checkout or stage the live tree.
    """
    if CAPTURE_LINK_REPO is None:
        return
    active = CAPTURE_LINK_REPO
    if run(['git', '-C', active, 'ls-files', '-u', '-z']).stdout:
        raise Refused('active repository has unresolved merge conflicts; cannot determine PC intent')
    base = run(['git', '-C', active, 'merge-base', 'HEAD', 'origin/main']).stdout.strip()
    indexed = run(['git', '-C', active, 'ls-files', '-z', '--cached', '--others',
                   '--exclude-standard']).stdout
    candidates = sorted(set(p for p in indexed.split('\0') if p))
    plan = []
    for relative in candidates:
        if not _allowed_publication_path(relative):
            continue
        source = active / relative
        if not source.exists() and not source.is_symlink():
            continue
        _review_publication_file(source, relative)
        dest = REPO / relative
        if dest.is_symlink() and not dest.resolve().is_relative_to(REPO):
            raise Refused('foreign publication destination symlink: ' + relative)
        if source.is_symlink():
            target = os.readlink(source)
            if not dest.is_symlink() or os.readlink(dest) != target:
                plan.append(('symlink', relative))
        elif (not dest.is_file() or dest.is_symlink() or
              source.read_bytes() != dest.read_bytes() or
              stat.S_IMODE(source.stat().st_mode) != stat.S_IMODE(dest.stat().st_mode)):
            plan.append(('copy', relative))
    # Only local deletions that were actually present at the branch point.
    deleted = run(['git', '-C', active, 'diff', '--no-renames', '--name-only', '--diff-filter=D',
                   '-z', base, '--']).stdout
    for relative in sorted(set(p for p in deleted.split('\0') if p)):
        if not _allowed_publication_path(relative):
            continue
        if (active / relative).exists() or (active / relative).is_symlink():
            continue
        if (REPO / relative).exists() or (REPO / relative).is_symlink():
            plan.append(('delete', relative))
    for action, relative in plan:
        source, dest = active / relative, REPO / relative
        if action == 'delete':
            if dest.is_file() or dest.is_symlink():
                dest.unlink()
            else:
                raise Refused('cannot remove non-file publication target: ' + relative)
            continue
        if any(p.is_symlink() for p in (dest.parent, *dest.parent.parents)
               if p.is_relative_to(REPO)):
            raise Refused('symlinked publication parent: ' + relative)
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp = dest.with_name('.' + dest.name + '.blueprint-publication')
        if tmp.exists() or tmp.is_symlink():
            raise Refused('pending publication temp file; review: ' + str(tmp))
        try:
            if action == 'symlink':
                tmp.symlink_to(os.readlink(source))
            else:
                with source.open('rb') as src, tmp.open('xb') as out:
                    shutil.copyfileobj(src, out)
                tmp.chmod(stat.S_IMODE(source.stat().st_mode))
            os.replace(tmp, dest)
        finally:
            tmp.unlink(missing_ok=True)
    print('ACTIVE_CHECKOUT_PROJECTED=PASS changes=' + str(len(plan)) +
          ' branch=' + run(['git', '-C', active, 'branch', '--show-current']).stdout.strip())



@contextmanager
def publication_workspace():
    """Use a persistent detached main worktree; never checkout/reset the live tree."""
    global REPO, CAPTURE_LINK_REPO
    active = REPO
    if git('branch', '--show-current').stdout.strip() == 'main':
        yield True
        return

    git('fetch', 'origin', 'main', timeout=120)
    shadow = STATE / 'publication-main'
    if shadow.is_symlink() or (shadow.exists() and not shadow.is_dir()):
        raise Refused('unsafe canonical publication worktree path: ' + str(shadow))
    if not shadow.exists():
        shadow.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        git('worktree', 'add', '--detach', str(shadow), 'origin/main', timeout=120)
    def in_shadow(*args, **kw):
        return run(['git', '-C', shadow, *args], **kw)
    common_active = git('rev-parse', '--path-format=absolute', '--git-common-dir').stdout.strip()
    common_shadow = in_shadow('rev-parse', '--path-format=absolute', '--git-common-dir').stdout.strip()
    if Path(common_active).resolve() != Path(common_shadow).resolve():
        raise Refused('publication workspace belongs to another Git repository')
    if in_shadow('symbolic-ref', '-q', 'HEAD', check=False).returncode == 0:
        raise Refused('publication worktree must remain detached; preserve its commits for review')
    if in_shadow('diff', '--cached', '--name-only').stdout.strip():
        raise Refused('publication worktree has a staged index; review before continuing')
    head = in_shadow('rev-parse', 'HEAD').stdout.strip()
    remote = git('rev-parse', 'origin/main').stdout.strip()
    if head != remote:
        remote_ancestor = in_shadow('merge-base', '--is-ancestor', remote, head, check=False).returncode == 0
        head_ancestor = in_shadow('merge-base', '--is-ancestor', head, remote, check=False).returncode == 0
        if head_ancestor:
            if in_shadow('status', '--porcelain').stdout.strip():
                raise Refused('canonical main advanced while publication worktree has pending files; review ' + str(shadow))
            in_shadow('merge', '--ff-only', 'origin/main')
        elif not remote_ancestor:
            # Append a merge commit: retain both historical lines without
            # force-push. Our pending local content wins conflicts; the
            # subsequent PC snapshot overlay establishes current intent.
            if in_shadow('status', '--porcelain').stdout.strip():
                raise Refused('publication worktree is dirty while main diverged; preserve it for review: ' + str(shadow))
            merged = in_shadow('-c', 'user.name=Asyraf',
                               '-c', 'user.email=177545839+Asyraf2003@users.noreply.github.com',
                               'merge', '--no-edit', '-X', 'ours', 'origin/main', check=False)
            if merged.returncode:
                in_shadow('merge', '--abort', check=False)
                raise Refused('cannot automatically reconcile pending main publication: ' +
                              (merged.stderr or merged.stdout).strip()[:500])
            print('MAIN_HISTORY_RECONCILED=MERGE_COMMIT')
        # Pending commits ahead of origin/main are resumed by the publisher.
    REPO, CAPTURE_LINK_REPO = shadow, active
    try:
        print('BLUEPRINT_PUBLICATION=ISOLATED_MAIN_WORKTREE ' + str(shadow))
        yield False
    finally:
        REPO, CAPTURE_LINK_REPO = active, None


def _publication_marker():
    return STATE / 'publication-main-head'


def _accepted_main_base():
    """Acknowledge our own earlier pushes, not arbitrary remote edits."""
    marker = _publication_marker()
    if marker.is_symlink() or (marker.exists() and not marker.is_file()):
        raise Refused('unsafe canonical publication receipt: ' + str(marker))
    if marker.exists():
        head = marker.read_text().strip()
        if not re.fullmatch(r'[0-9a-f]{40}', head):
            raise Refused('invalid canonical publication receipt; review ' + str(marker))
        if git('merge-base', '--is-ancestor', head, 'origin/main', check=False).returncode != 0:
            raise Refused('remote main rewound or publication receipt does not match; review ' + str(marker))
        return head
    return run(['git', '-C', CAPTURE_LINK_REPO, 'merge-base', 'HEAD', 'origin/main']).stdout.strip()


def _acknowledge_main(head):
    if CAPTURE_LINK_REPO is None:
        return
    marker = _publication_marker()
    if marker.is_symlink() or (marker.exists() and not marker.is_file()):
        raise Refused('unsafe canonical publication receipt: ' + str(marker))
    marker.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd, temporary = tempfile.mkstemp(prefix='.published-main-', dir=marker.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            stream.write(head + '\n')
        os.replace(temporary, marker)
    finally:
        Path(temporary).unlink(missing_ok=True)


def _check_pending_publication_commit(commit):
    """Do not let a pre-existing locally committed secret bypass file review."""
    paths = git('diff-tree', '--no-commit-id', '--name-only', '-r', commit).stdout.splitlines()
    for relative in paths:
        if not _allowed_publication_path(relative):
            raise Refused('pending main commit includes private/runtime path: ' + relative +
                          '; review local commit before publishing')
        if Path(relative).suffix.lower() in ASSET_SUFFIXES:
            continue
        blob = git('show', commit + ':' + relative, check=False)
        if blob.returncode:
            continue  # A deletion has no new blob to publish.
        if SECRET_PATTERN.search(blob.stdout) or (relative.startswith(
                ('desired/host/zenbook/home/', 'desired/host/zenbook/etc/',
                 'desired/host/zenbook/usr-local/')) and has_secret(blob.stdout)):
            raise Refused('pending main commit contains credential: ' + relative)


def _publish_current(*, deploy=True):
    # Explicit update pc treats the working PC, not a feature branch label,
    # as the accepted intent. The active index and checkout are left untouched.
    project_active_checkout()
    captured = capture_live()
    coverage = capture_native_state()
    paths = changed_files()
    # A newer remote edit does not override the accepted PC state. Publication
    # appends commits on main so the old version remains recoverable via Git.
    git('fetch', 'origin', 'main', timeout=120)
    before = git('rev-parse', 'HEAD').stdout.strip()
    remote = git('rev-parse', 'origin/main').stdout.strip()
    remote_is_ancestor = git('merge-base', '--is-ancestor', remote, before, check=False).returncode == 0
    if before != remote and paths and not remote_is_ancestor:
        raise Refused('remote advanced with local changes; review before update pc')
    if before != remote:
        if remote_is_ancestor:
            current_remote = remote
            for pending in git('rev-list', '--reverse', remote + '..HEAD').stdout.splitlines():
                _check_pending_publication_commit(pending)
                # A divergent-history merge can contain old local commits
                # that are not individually fast-forwardable from main.
                # Publish their merge descendant instead, preserving all parents.
                if git('merge-base', '--is-ancestor', current_remote, pending,
                       check=False).returncode != 0:
                    continue
                git('push', 'origin', pending + ':main', timeout=120)
                _acknowledge_main(pending)
                current_remote = pending
        else:
            git('merge', '--ff-only', 'origin/main')
    for path in paths:
        git('add', '--', path)
        if git('diff', '--cached', '--quiet', 'HEAD', '--', path, check=False).returncode == 0:
            continue  # An old staged edit was reverted in the actual working PC.
        git('-c', 'user.name=Asyraf', '-c', 'user.email=177545839+Asyraf2003@users.noreply.github.com',
            'commit', '--only', '-m', 'chore(pc): retain ' + path, '-m', COAUTHOR, '--', path)
        git('push', 'origin', 'HEAD:main', timeout=120)
        _acknowledge_main(git('rev-parse', 'HEAD').stdout.strip())
        print('PUSHED=' + path, flush=True)
    git('push', 'origin', 'HEAD:main', timeout=120)
    _acknowledge_main(git('rev-parse', 'HEAD').stdout.strip())
    if deploy:
        deploy_links()
    else:
        print('LIVE_LINKS=PRESERVED active checkout unchanged')
    return coverage


def synchronize():
    global LAST_PUBLICATION_REPO
    with publication_workspace() as deploy:
        coverage = _publish_current(deploy=deploy)
        LAST_PUBLICATION_REPO = REPO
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
    # Codex's cache tree mixes browser caches with other app-owned state.
    # Select cache leaves only; cookie/session/storage/profile trees never qualify.
    for browser in (cache / name for name in WEB_CACHE_ROOTS):
        if not browser.is_dir() or browser.is_symlink():
            continue
        for directory, names, _ in os.walk(browser, followlinks=False):
            parent = Path(directory)
            if parent.stat().st_uid != os.getuid():
                names[:] = []
                continue
            names[:] = [name for name in names if not (parent / name).is_symlink()]
            if parent.name in WEB_CACHES:
                result.append(parent)
                names[:] = []
            else:
                names[:] = [name for name in names if name not in
                            {'Local Storage', 'Session Storage', 'IndexedDB', 'Network', 'Service Worker'}]
    for directory in build_cache_roots(cache):
        for name in ('src', 'pkg'):
            path = directory / name
            if path.is_dir() and not path.is_symlink() and path.stat().st_uid == os.getuid():
                result.append(path)
    return sorted(set(result))


def build_cache_roots(cache):
    """Known native package build workspaces; preserve recipes, sources and archives."""
    candidates = [cache / 'arch-blueprint/npu-vtd/package', cache / 'arch-blueprint/voice-vad/package']
    for parent in (cache / 'yay', cache / 'arch-blueprint/package-builds'):
        if parent.is_dir() and not parent.is_symlink():
            candidates.extend(parent.iterdir())
    candidates.extend(p / 'yay' for p in cache.glob('yay-bootstrap.*'))
    result = []
    for path in candidates:
        # Check absolute ancestors through the cache root; no parent symlink traversal.
        chain = [path, *[parent for parent in path.parents if parent.is_relative_to(cache)]]
        if any(p.is_symlink() or not p.is_dir() or p.stat().st_uid != os.getuid() for p in chain):
            continue
        recipe = path / 'PKGBUILD'
        if recipe.is_file() and not recipe.is_symlink():
            result.append(path)
    return sorted(set(result))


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


def human_bytes(value, digits=1):
    if value is None:
        return 'belum dapat dibaca'
    for unit in ('B', 'KiB', 'MiB', 'GiB', 'TiB'):
        if abs(value) < 1024 or unit == 'TiB':
            return (f'{value:.{digits}f}'.replace('.', ',') + ' ' + unit)
        value /= 1024


def measure_caches():
    roots = [Path(os.environ.get('XDG_CACHE_HOME', HOME / '.cache')), Path('/var/cache/pacman/pkg')]
    measured = []; complete = True; breakdown = []
    for root in roots:
        if root.is_symlink():
            complete = False
            continue
        if not root.exists():
            continue
        command = ['du', '-x', '--max-depth=1', '-B1', '--', root]
        try:
            result = run(command, check=False, timeout=45)
        except (OSError, subprocess.SubprocessError):
            complete = False
            continue
        if result.returncode and root == Path('/var/cache/pacman/pkg'):
            # Read-only and noninteractive; fall back to a clearly partial size.
            try:
                elevated = run(['sudo', '-n', *command], check=False, timeout=45)
                if elevated.returncode == 0:
                    result = elevated
            except (OSError, subprocess.SubprocessError):
                pass
        complete &= result.returncode == 0
        sizes = {}
        for line in result.stdout.splitlines():
            fields = line.split('\t', 1)
            if len(fields) == 2 and fields[0].isdigit():
                sizes[fields[1]] = int(fields[0])
        if str(root) in sizes:
            measured.append(sizes[str(root)])
            entries = {str(root): sizes[str(root)]} if root == Path('/var/cache/pacman/pkg') else {p: n for p, n in sizes.items() if p != str(root)}
            breakdown.extend({'path': p, 'bytes': n} for p, n in entries.items())
        else:
            complete = False
    return {'bytes': sum(measured) if measured else None, 'complete': complete,
            'breakdown': sorted(breakdown, key=lambda item: item['bytes'], reverse=True)}


def print_cleanup_summary(before, after, free_before, free_after):
    partial = '' if before['complete'] and after['complete'] else ' (ukuran sebagian)'
    print('\nPEMBERSIHAN SELESAI')
    print('Cache sebelum' + partial + ': ' + human_bytes(before['bytes'], 2))
    print('Cache sesudah' + partial + ': ' + human_bytes(after['bytes'], 2))
    if before['bytes'] is not None and after['bytes'] is not None:
        difference = before['bytes'] - after['bytes']
        if difference >= 0:
            print('Cache berkurang: ' + human_bytes(difference))
        else:
            print('Cache aktif tumbuh kembali: ' + human_bytes(-difference))
    print('Ruang kosong partisi home: ' + human_bytes(free_before, 2) + ' → ' + human_bytes(free_after, 2))
    print('Tetap disimpan: versi paket terpasang dan recovery, model, runtime, profil, serta data pribadi.')
    print('Login browser: cookie, token, penyimpanan situs, profil dan keyring tetap disimpan.')
    print('Efek: file cache aplikasi/build yang dapat dibuat ulang sudah dibersihkan; cache dapat muncul lagi saat dipakai.')
    print('Total di atas mencakup cache buangan serta aset terlindungi yang berada di lokasi cache.')
    reasons = {'yay': 'arsip paket terpasang/recovery dan recipe', 'pkg': 'arsip paket terpasang/recovery',
               'codex-runtimes': 'runtime aplikasi yang masih dipakai',
               'arch-blueprint': 'model, sumber dan arsip paket Blueprint',
               'Codex': 'state aplikasi selain cache web', 'uv': 'cache yang dikelola uv'}
    for entry in after.get('breakdown', [])[:5]:
        if entry['bytes'] >= 16 * 1024**2:
            name = Path(entry['path']).name
            print('Sisa ' + entry['path'] + ': ' + human_bytes(entry['bytes']) + ' • ' + reasons.get(name, 'belum terdaftar sebagai cache buangan'))


def clean(args):
    if Path('/var/lib/pacman/db.lck').exists():
        raise Refused('pacman transaction active; retry later')
    if run(['pgrep', '-x', 'yay'], check=False).returncode == 0:
        raise Refused('yay is running; cache cleanup postponed')
    if run(['pgrep', '-x', 'makepkg'], check=False).returncode == 0:
        raise Refused('makepkg is running; build cache cleanup postponed')
    protected = protected_packages()  # Fail before ANY deletion on malformed recovery state.
    user = user_cache_candidates()
    identities = {p: (p.stat().st_dev, p.stat().st_ino) for p in user}
    cache = Path(os.environ.get('XDG_CACHE_HOME', HOME / '.cache'))
    roots = [Path('/var/cache/pacman/pkg'), cache / 'yay', *build_cache_roots(cache)]
    # De-duplicate nested yay builds already covered by their parent package cache.
    roots = [root for i, root in enumerate(roots) if not any(root.is_relative_to(parent) for parent in roots[:i])]
    uv_cache = cache / 'uv'
    if uv_cache.exists() and not uv_cache.is_symlink() and uv_cache.stat().st_uid != os.getuid():
        raise Refused('foreign uv cache owner')
    uv = shutil.which('uv') if uv_cache.is_dir() and not uv_cache.is_symlink() else None
    packages = []
    sources = yay_source_candidates()
    for root in roots:
        old, keep = package_candidates(root, protected)
        packages.extend(old)
        print(f'PACKAGE_CACHE={root} removable={len(old)} retained={len(keep)}')
    print('USER_CACHES=' + ', '.join(str(p.relative_to(cache)) for p in user))
    print('YAY_DOWNLOADED_SOURCES=' + str(len(sources)))
    print('UV_CACHE=' + ('native uv cache clean' if uv else 'not present / native provider unavailable'))
    print('PRESERVED=installed + CURRENT + PREVIOUS-GREEN archives; models; runtimes; profiles; recovery')
    if args.preview:
        print('CLEAN_PC=PREVIEW; gunakan clean pc --yes untuk menerapkan')
        print('Ini pratinjau. Belum ada file yang dihapus; versi recovery tetap dilindungi.')
        return 0
    if not args.yes:
        if not sys.stdin.isatty() or input('Bersihkan cache di atas? [y/N] ').lower() not in ('y', 'ya'):
            print('CLEAN_PC=CANCELLED')
            print('Dibatalkan. Tidak ada cache yang dihapus.')
            return 0
    if Path('/var/lib/pacman/db.lck').exists():
        raise Refused('pacman started after preview')
    for path in user:
        if path.is_symlink() or (path.stat().st_dev, path.stat().st_ino) != identities[path]:
            raise Refused('cache replaced after preview: ' + str(path))
    before = measure_caches()
    free_before = shutil.disk_usage(HOME).free
    # Root pruning happens first. A sudo failure cannot be reported as a completed cleanup.
    root_old = [p for p in packages if p.is_relative_to(roots[0])]
    if root_old:
        run(['sudo', '/usr/bin/python3', Path(__file__).resolve(), '_clean-packages', '--home', HOME],
            capture=False, timeout=None)
    if uv:
        # The native owner locks its cache and refuses in-use removal; never use --force.
        run([uv, 'cache', 'clean', '--cache-dir', uv_cache, '--no-progress'], capture=False, timeout=120)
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
    print('CLEAN_PC=PASS')
    print_cleanup_summary(before, measure_caches(), free_before, shutil.disk_usage(HOME).free)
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


def battery_snapshot(base=Path('/sys/class/power_supply')):
    def read(path):
        try: return path.read_text().strip()
        except OSError: return None
    def number(path):
        try: return int(read(path))
        except (TypeError, ValueError): return None
    batteries = sorted(p for p in base.glob('*') if read(p / 'type') == 'Battery')
    if not batteries:
        return None
    path = batteries[0]
    online = [number(p / 'online') for p in base.glob('*') if read(p / 'type') != 'Battery']
    online = [value for value in online if value is not None]
    energy = [number(path / name) for name in ('energy_now', 'energy_full', 'energy_full_design')]
    if any(value is None for value in energy):
        voltage = number(path / 'voltage_now')
        charges = [number(path / name) for name in ('charge_now', 'charge_full', 'charge_full_design')]
        fallback = [charge * voltage / 1_000_000 if charge is not None and voltage else None for charge in charges]
        energy = [value if value is not None else other for value, other in zip(energy, fallback)]
    now, full, design = [value / 1_000_000 if value is not None else None for value in energy]
    power = number(path / 'power_now')
    watts = power / 1_000_000 if power is not None else None
    status = read(path / 'status')
    return {'name': path.name, 'percent': number(path / 'capacity'), 'status': status,
            'ac_connected': bool(any(online)) if online else None,
            'energy_wh': now, 'full_wh': full, 'design_wh': design,
            'health_percent': full / design * 100 if full is not None and design else None,
            'watts': watts, 'hours_remaining': now / watts if now is not None and watts and status == 'Discharging' else None,
            'charge_limit_percent': number(path / 'charge_control_end_threshold'),
            'cycles': number(path / 'cycle_count')}


def memory_snapshot(path=Path('/proc/meminfo')):
    values = {}
    for line in path.read_text().splitlines():
        match = re.match(r'^(\w+):\s+(\d+)\s+kB$', line)
        if match:
            values[match[1]] = int(match[2]) * 1024
    total = values.get('MemTotal'); available = values.get('MemAvailable')
    return {'total': total, 'available': available,
            'used': total - available if total is not None and available is not None else None}


def human_pc_summary(report, battery, memory, disk, processor):
    summary = {}
    if battery is None:
        summary['Baterai'] = 'belum dapat dibaca'
    else:
        percent = battery['percent']
        value = f'{percent}%' if percent is not None else 'persentase belum terbaca'
        status = battery['status']; limit = battery['charge_limit_percent']
        if status == 'Charging':
            value += ' • sedang mengisi daya'
        elif status == 'Discharging':
            value += ' • memakai baterai'
        elif battery['ac_connected']:
            value += ' • listrik tersambung'
            value += f', berhenti pada batas {limit}%' if status == 'Not charging' and limit is not None and percent is not None and percent >= limit else ', tidak sedang mengisi'
        else:
            value += ' • ' + {'Full': 'penuh', 'Not charging': 'tidak sedang mengisi'}.get(status, 'status belum terbaca')
        summary['Baterai'] = value
        if battery['health_percent'] is not None:
            summary['Kapasitas baterai'] = (f"{battery['health_percent']:.1f}% dari desain • {battery['full_wh']:.1f}/{battery['design_wh']:.1f} Wh").replace('.', ',')
        if battery['hours_remaining'] is not None:
            minutes = round(battery['hours_remaining'] * 60)
            summary['Perkiraan durasi'] = f'{minutes // 60} jam {minutes % 60} menit pada pemakaian saat ini'
    summary['RAM'] = human_bytes(memory['used']) + ' terpakai dari ' + human_bytes(memory['total']) + ' • tersedia ' + human_bytes(memory['available'])
    summary['Penyimpanan'] = human_bytes(disk.used) + ' terpakai dari ' + human_bytes(disk.total) + ' • ruang kosong ' + human_bytes(disk.free)
    summary['Prosesor'] = processor
    minutes = int(float(report['uptime_seconds']) / 60)
    summary['Lama menyala'] = f'{minutes // 1440} hari {(minutes // 60) % 24} jam {minutes % 60} menit'
    summary['Kernel aktif'] = report['kernel']
    packages = dict(line.split() for line in report['installed_packages'].splitlines() if len(line.split()) == 2)
    if 'linux' in packages:
        summary['Kernel terpasang'] = packages['linux'] + ' (utama)' + (' • ' + packages['linux-lts'] + ' (LTS)' if 'linux-lts' in packages else '')
    summary['Copilot'] = 'pengendali shortcut aktif' if report.get('copilot_service') == 'active' else 'pengendali belum aktif / belum tersedia'
    counts = [re.search(r'(\d+) loaded units listed', report[name]) for name in ('system_failed_units', 'user_failed_units')]
    summary['Layanan bermasalah'] = f'sistem {counts[0][1]}, pengguna {counts[1][1]}' if all(counts) else 'lihat rincian teknis layanan'
    return summary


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
              'copilot_service': probe('systemctl', '--user', 'is-active', 'blueprint-copilot.service'),
              'installed_packages': probe('pacman', '-Q'),
              'updates_from_local_database': probe('pacman', '-Qu'),
              'system_failed_units': probe('systemctl', '--failed', '--no-pager'),
              'user_failed_units': probe('systemctl', '--user', '--failed', '--no-pager'),
              'blueprint_branch': probe('git', '-C', REPO, 'branch', '--show-current'),
              'blueprint_status': probe('git', '-C', REPO, 'status', '--short', '--branch'),
              'managed_links': link_status()}
    report['battery'] = battery_snapshot()
    memory = memory_snapshot()
    processor = next((line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines() if line.startswith('model name')), os.uname().machine)
    report['summary'] = human_pc_summary(report, report['battery'], memory, shutil.disk_usage(HOME), processor)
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
        print('RINGKASAN PC')
        for label, value in report['summary'].items():
            print(label + ': ' + value)
        print('\nDATA TEKNIS — rincian mentah untuk pemeriksaan')
        for key, value in report.items():
            if key == 'summary':
                continue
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
    """Refresh active owners and check the installed camera model and keymap."""
    failures = []
    checks = [
        ('ai:mic', [HOME / 'bin/ai', 'mic', 'refresh'], 45),
        ('ai:speaker', [HOME / 'bin/ai', 'speaker', 'refresh'], 45),
        ('audio', [HOME / 'bin/audio', 'refresh'], 45),
        ('camera-model', [HOME / 'bin/zenbook-camera', '_verify-model'], 20),
    ]
    if os.environ.get('DISPLAY'):
        checks.extend([
            ('copilot-setup', [HOME / 'bin/copilot-mode-watch', '--setup'], 15),
            ('copilot-environment', ['systemctl', '--user', 'import-environment', 'DISPLAY'], 15),
            ('copilot-daemon-reload', ['systemctl', '--user', 'daemon-reload'], 15),
            ('copilot-service', ['systemctl', '--user', 'restart', 'blueprint-copilot.service'], 15),
            ('openbox-keys', ['openbox', '--reconfigure'], 10),
            ('copilot-service', ['systemctl', '--user', 'is-active', 'blueprint-copilot.service'], 10),
            ('copilot-keymap', [HOME / 'bin/copilot-mode-watch', '--verify'], 10),
        ])
    else:
        print('OPENBOX_KEYS=DEFERRED until the next X11 session')
    for feature, command, timeout in checks:
        reason = ''
        try:
            result = run(command, check=False, timeout=timeout)
            if result.stdout:
                print(result.stdout.rstrip())
            if result.stderr:
                print(result.stderr.rstrip(), file=sys.stderr)
            if result.returncode:
                detail = (result.stderr or result.stdout or '').strip()
                reason = f'exit={result.returncode} {detail}'.strip()
        except (OSError, subprocess.SubprocessError) as exc:
            reason = str(exc)
        if reason:
            message = f'FEATURE_REFRESH=FAIL {feature} {reason}'
            print(message, file=sys.stderr)
            syslog.openlog('blueprint-update')
            syslog.syslog(syslog.LOG_ERR, message[:4000])
            if feature not in failures:
                failures.append(feature)
    print('USER_FEATURES=' + ('PARTIAL ' + ','.join(failures) if failures else 'PASS'))
    return failures


def upgrade_packages():
    # Keep yay's normal official/AUR/devel update and native prompts.
    ignored = 'python-dlib,python-dlib-cuda'
    run(['yay', '-Syu', '--devel', '--ignore', ignored], capture=False, timeout=None)
    installed = run(['pacman', '-Q', 'python-dlib'], check=False)
    if installed.returncode:
        return

    # An isolated checkout never depends on manual edits to yay's PKGBUILD.
    with tempfile.TemporaryDirectory(prefix='blueprint-python-dlib-') as tmp:
        run(['git', 'clone', '--depth=1', '--', 'https://aur.archlinux.org/python-dlib.git', tmp],
            timeout=120)
        recipe = Path(tmp) / 'PKGBUILD'
        source = recipe.read_text()
        if not re.search(r'^_build_cpu=1$', source, re.M) or not re.search(
                r'^\s*DLIB_USE_CUDA=OFF\s+python\s+setup\.py\s+build\s*$', source, re.M):
            raise Refused('python-dlib: upstream CPU-only build changed; review PKGBUILD')
        source, count = re.subn(r'^_build_cuda=[01]$', '_build_cuda=0', source, flags=re.M)
        if count != 1:
            raise Refused('python-dlib: upstream CUDA switch changed; review PKGBUILD')
        recipe.write_text(source)

        metadata = {}
        for line in run(['makepkg', '--printsrcinfo'], cwd=tmp).stdout.splitlines():
            key, separator, value = line.strip().partition(' = ')
            if separator:
                metadata.setdefault(key, []).append(value)
        forbidden = {'python-dlib-cuda', 'cuda', 'cudnn', 'ccache-ext'}
        dependencies = {
            re.split(r'[<>=:]', value, maxsplit=1)[0]
            for key, values in metadata.items()
            if key.split('_', 1)[0] in {'depends', 'makedepends', 'checkdepends', 'optdepends'}
            for value in values
        }
        if (metadata.get('pkgname') != ['python-dlib'] or dependencies & forbidden
                or len(metadata.get('pkgver', [])) != 1 or len(metadata.get('pkgrel', [])) != 1):
            raise Refused('python-dlib: CPU-only package metadata check failed')
        version = f"{metadata['pkgver'][0]}-{metadata['pkgrel'][0]}"
        if 'epoch' in metadata:
            version = f"{metadata['epoch'][0]}:{version}"
        current = installed.stdout.split()[1]
        if int(run(['vercmp', version, current]).stdout) <= 0:
            print(f'PYTHON_DLIB_CPU=UP_TO_DATE {current}', flush=True)
            return

        print(f'PYTHON_DLIB_CPU=BUILD {current} -> {version}', flush=True)
        archive_dir = Path(os.environ.get('XDG_CACHE_HOME', HOME / '.cache')) / 'yay/python-dlib-cpu-only'
        archive_dir.mkdir(parents=True, exist_ok=True)
        # All build deps are already present on this baseline. Omitting --syncdeps
        # prevents dependency installation if a future recipe adds new requirements.
        run(['env', f'PKGDEST={archive_dir}', 'makepkg', '--cleanbuild', '--force',
             '--install'], cwd=tmp, capture=False, timeout=None)


def update(args):
    global LAST_PUBLICATION_REPO
    LAST_PUBLICATION_REPO = None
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
        print('BLUEPRINT_PUBLICATION_MODE=' + ('IN_PLACE_MAIN' if branch == 'main' else 'ISOLATED_MAIN'))
        return 0 if (branch != 'main' or not dirty) and all(r['status'] in ('LINKED', 'COPY_MATCH') for r in rows) else 1
    failures = []
    try:
        failures.extend(synchronize())
        print('BLUEPRINT_SYNC=PASS published=' + str(LAST_PUBLICATION_REPO or REPO))
    except (Refused, OSError, subprocess.SubprocessError) as exc:
        print('BLUEPRINT_SYNC=PARTIAL: ' + str(exc), file=sys.stderr)
        failures.append('blueprint')
    if args.git_only:
        print('UPDATE_PC_GIT_ONLY=' + ('PARTIAL' if failures else 'PASS'))
        return 1 if failures else 0
    linked_before = {row['source']: row['target'] for row in link_status()
                     if row['status'] == 'LINKED'}
    provider = REPO / 'desired/host/zenbook/recovery/generations.py'
    # Recovery references the published canonical source, not an unrelated
    # feature HEAD, when main publication succeeded.
    source = LAST_PUBLICATION_REPO or REPO
    run(['python3', provider, '--repo', source, 'capture', '--before-update'], capture=False)
    try:
        upgrade_packages()
    finally:
        # Only reassert paths that were verified canonical before the package run.
        # Back up any replaced regular file; never overwrite an unreviewed symlink.
        try:
            retain_managed_links_after_packages(linked_before)
        finally:
            run(['python3', provider, '--repo', source, 'capture'], capture=False)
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
        print('POST_UPDATE_CAPTURE=PASS published=' + str(LAST_PUBLICATION_REPO or REPO))
    except (Refused, OSError, subprocess.SubprocessError) as exc:
        print('POST_UPDATE_CAPTURE=PARTIAL: ' + str(exc), file=sys.stderr)
        failures.append('post-update-capture')
    # Package/version capture may publish a new HEAD. Recovery must reference
    # that final source too, while the earlier finally protects failed upgrades.
    source = LAST_PUBLICATION_REPO or REPO
    run(['python3', provider, '--repo', source, 'capture'], capture=False)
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
    if argv == ['_discover-system']:
        # Fixed read-only discovery; no private file contents or native mutations.
        print(json.dumps([str(path) for root, _ in SYSTEM_TREES
                          for path in walk_configuration(SYSTEM_ROOT / root)
                          if not private_or_runtime(path.relative_to(SYSTEM_ROOT))]))
        return 0
    if len(argv)==2 and argv[1]=='help':argv[1]='--help'
    parser = argparse.ArgumentParser(prog='pc-maintenance', description=__doc__)
    sub = parser.add_subparsers(dest='command', required=True)
    p = sub.add_parser('update', prog='update pc',
        help='capture/push source, then update native packages',
        description='Publikasikan intent live ke Blueprint main tanpa mengganti checkout feature aktif; '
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
        description='Ringkasan bahasa manusia tampil lebih dulu: baterai, RAM, penyimpanan, prosesor dan layanan. '
        'Rincian teknis mentah menyusul di bawah: CPU/GPU, suhu, perangkat, paket, Blueprint, symlink '
        'dan recovery. Tidak mengubah konfigurasi. Probe yang tidak dapat diakses tetap ditampilkan sebagai '
        'UNAVAILABLE/PARTIAL. Daftar update memakai database lokal pacman yang sudah tersedia.')
    p.add_argument('--json', action='store_true')
    p.add_argument('--full', action='store_true', help='include all package names and native feature status')
    p.add_argument('--features', action='store_true', help='include native feature status')
    p = sub.add_parser('clean', prog='clean pc',
        help='remove disposable caches while preserving recovery',
        description='Tampilkan cakupan lalu minta konfirmasi sebelum menghapus cache aplikasi/build yang terdaftar. '
        'Simpan arsip paket versi terpasang, CURRENT dan PREVIOUS-GREEN beserta signature. '
        'Bersihkan juga cache web terpilih, unduhan uv lewat owner native dan src/pkg build paket lama. '
        'Cookie/token/penyimpanan situs, model/runtime AI, profil, dokumen dan recovery tetap disimpan. '
        'Setelah penghapusan, tampilkan ukuran cache sebelum/sesudah, selisih, ruang kosong dan efeknya. '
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
