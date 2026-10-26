#!/usr/bin/python3
"""Permanent Openbox eDP-1 pixel shift. RandR translation; no power/idle writes."""
import contextlib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time


OUTPUT = 'eDP-1'
INTERVAL = 60
IDENTITY = (1., 0., 0., 0., 1., 0., 0., 0., 1.)
# Mathematical positions also present in the captured ASUS FSE table. The
# output-wide Linux adapter is different from ASUS's wallpaper/window paths.
POSITIONS = ((0, 0), (1, 0), (1, 1), (0, 1), (-1, 1),
             (-1, 0), (-1, -1), (0, -1), (1, -1))


class Unavailable(RuntimeError):
    pass


def command(*args):
    result = subprocess.run(args, capture_output=True, text=True, timeout=8,
                            env={**os.environ, 'LC_ALL': 'C'})
    if result.returncode:
        raise Unavailable(f'{args[0]}: {result.stderr.strip() or result.stdout.strip()}')
    return result.stdout


def display_number():
    match = re.fullmatch(r':([0-9]+)(?:\.0)?', os.environ.get('DISPLAY', ''))
    if not match or os.environ.get('XDG_SESSION_TYPE') == 'wayland':
        raise Unavailable('perlu sesi Xorg lokal pada DISPLAY=:N.')
    return match[1]


def session():
    number = display_number()
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as peer:
        peer.settimeout(2)
        peer.connect(f'/tmp/.X11-unix/X{number}')
        pid, _, _ = struct.unpack('3i', peer.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
    start = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()[19]
    return f':{number}:{pid}:{start}'


def server_alive(value):
    try:
        _, pid, start = value.rsplit(':', 2)
        actual = Path(f'/proc/{int(pid)}/stat').read_text().rsplit(')', 1)[1].split()[19]
        return actual == start
    except (OSError, ValueError, IndexError):
        return False


def runtime():
    base = os.environ.get('XDG_RUNTIME_DIR')
    if not base:
        raise Unavailable('XDG_RUNTIME_DIR tidak tersedia.')
    return Path(base) / 'arch-blueprint' / f'oled-shift-{display_number()}'


def proof_path():
    state = Path(os.environ.get('XDG_STATE_HOME') or Path.home() / '.local/state')
    return state / 'arch-blueprint/oled-shift/native-probe.json'


def private_directory(path):
    # Refuse symlink ancestors rather than following them during file writes.
    for parent in (path, *path.parents):
        if parent.is_symlink():
            raise Unavailable(f'direktori berupa symlink: {parent}')
    path.mkdir(parents=True, exist_ok=True, mode=0o700)
    st = path.stat()
    if st.st_uid != os.getuid() or st.st_mode & 0o077:
        raise Unavailable(f'direktori harus privat (0700) milik pengguna: {path}')


def atomic_json(path, value):
    private_directory(path.parent)
    if path.is_symlink():
        raise Unavailable(f'file berupa symlink: {path}')
    fd, name = tempfile.mkstemp(prefix='.' + path.name, dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            json.dump(value, stream, indent=2)
            stream.write('\n')
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def read_json(path):
    if path.is_symlink() or not path.is_file() or path.stat().st_uid != os.getuid():
        raise Unavailable(f'file status bukan file biasa milik pengguna: {path}')
    if path.stat().st_size > 16384:
        raise Unavailable('file status terlalu besar.')
    return json.loads(path.read_text())


@contextlib.contextmanager
def lock():
    root = runtime()
    private_directory(root)
    fd = os.open(root / 'lock', os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, 'w') as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as error:
            raise Unavailable('worker/uji OLED lain masih berjalan.') from error
        yield


def parse_xrandr(text):
    frame = re.search(r'^Screen \d+:.*current (\d+) x (\d+),', text, re.M)
    if not frame:
        raise Unavailable('ukuran framebuffer tidak terbaca.')
    outputs = []
    for match in re.finditer(r'(?ms)^(\S+) connected([^\n]*)\n(.*?)(?=^\S|\Z)', text):
        name, header, body = match.groups()
        geometry = re.search(r'\b(\d+)x(\d+)([+-]\d+)([+-]\d+)\b', header)
        if not geometry:
            continue
        crtc = re.search(r'^\s*CRTC:\s*(\d+)\s*$', body, re.M)
        transform = re.search(r'Transform:\s*([^\n]+)\n\s*([^\n]+)\n\s*([^\n]+)', body)
        edid = re.search(r'EDID:[ \t]*\n((?:[ \t]+[0-9a-fA-F]{32}[ \t]*\n)+)', body)
        filtering = re.search(r'^\s*filter:[ \t]*([^\n]*)$', body, re.M)
        if not crtc or not transform or not edid or filtering is None:
            raise Unavailable(f'identitas/transform/filter {name} tidak lengkap.')
        matrix = tuple(float(number) for row in transform.groups() for number in row.split())
        if len(matrix) != 9:
            raise Unavailable('matriks RandR tidak lengkap.')
        raw = bytes.fromhex(''.join(edid[1].split()))
        if len(raw) < 128:
            raise Unavailable('EDID tidak lengkap.')
        tail = re.sub(r'^\s*\(0x[0-9a-fA-F]+\)\s*', '', header[geometry.end():])
        orientation = ' '.join(tail.split('(', 1)[0].split())
        outputs.append(dict(name=name, geometry=[int(v) for v in geometry.groups()],
                            crtc=int(crtc[1]), edid=hashlib.sha256(raw).hexdigest(),
                            matrix=list(matrix), filter=filtering[1].strip(),
                            panning=bool(re.search(r'^\s*Panning:', body, re.M)),
                            orientation=orientation))
    panel = next((item for item in outputs if item['name'] == OUTPUT), None)
    if panel is None:
        raise Unavailable('panel eDP-1 tidak aktif.')
    return dict(frame=[int(v) for v in frame.groups()], panel=panel,
                active=[item['name'] for item in outputs])


def snapshot():
    return parse_xrandr(command('xrandr', '--current', '--verbose'))


def identity(view):
    panel = view['panel']
    return {key: panel[key] for key in ('name', 'geometry', 'crtc', 'edid', 'orientation', 'panning')}


def matrix(offset):
    x, y = offset
    return (1., 0., float(x), 0., 1., float(y), 0., 0., 1.)


def neutral(view):
    return tuple(view['panel']['matrix']) == IDENTITY and view['panel']['filter'] == ''


def baseline(view):
    panel = view['panel']
    if view['active'] != [OUTPUT] or panel['geometry'][2:] != [0, 0]:
        raise Unavailable('pilot memerlukan satu output aktif eDP-1 di 0,0; layar eksternal tidak diuji.')
    if panel['geometry'][:2] != view['frame'] or panel['panning']:
        raise Unavailable('framebuffer/panning bukan konfigurasi native satu panel.')
    if panel['orientation'] not in ('', 'normal'):
        raise Unavailable('rotasi/refleksi aktif belum didukung.')
    if not neutral(view):
        raise Unavailable('transform/filter yang sudah ada tidak akan ditimpa; jalankan oled off bila milik pilot.')


def screen_on():
    return bool(re.search(r'^\s*Monitor is On\s*$', command('xset', 'q'), re.M))


def transform(view, offset):
    arguments = ['xrandr', '--fb', 'x'.join(map(str, view['frame'])), '--output', OUTPUT]
    if offset == (0, 0):
        arguments += ['--transform', 'none']
    else:
        arguments += ['--transform', ','.join(str(int(v)) for v in matrix(offset)), '--filter', 'nearest']
    command(*arguments)


def lease_path():
    return runtime() / 'lease.json'


def recover():
    path = lease_path()
    if not path.exists():
        return 'NO_LEASE'
    lease = read_json(path)
    try:
        current_session = session()
    except (OSError, Unavailable):
        if not server_alive(lease.get('session', '')):
            path.unlink()
            return 'OLD_SERVER_GONE_NO_DISPLAY_WRITE'
        raise
    if lease.get('session') != current_session:
        if not server_alive(lease.get('session', '')):
            path.unlink()
            return 'OLD_SERVER_GONE_NO_DISPLAY_WRITE'
        raise Unavailable('receipt milik server X lain; tidak mengubah sesi ini.')
    current = snapshot()
    if identity(current) != lease['panel']:
        raise Unavailable('identitas/mode/posisi panel berubah; pemulihan perlu pemeriksaan native.')
    if not neutral(current):
        allowed = [matrix(tuple(offset)) for offset in lease['allowed_offsets']]
        if tuple(current['panel']['matrix']) not in allowed or current['panel']['filter'] != 'nearest':
            raise Unavailable('transform diubah pihak lain; tidak menimpanya.')
        # Preserve the current framebuffer when an external display was added.
        transform(current, (0, 0))
    restored = snapshot()
    if identity(restored) != lease['panel'] or not neutral(restored) or restored['frame'] != current['frame']:
        raise Unavailable('pemulihan posisi awal belum terbukti; receipt dipertahankan.')
    path.unlink()
    return 'RESTORED'


def shift(lease, offset):
    current = snapshot()
    if identity(current) != lease['panel'] or current['frame'] != lease['frame'] or current['active'] != [OUTPUT]:
        raise Unavailable('topologi/mode berubah; worker berhenti untuk pemulihan.')
    previous = tuple(lease['allowed_offsets'][-1])
    expected_filter = '' if previous == (0, 0) else 'nearest'
    if tuple(current['panel']['matrix']) != matrix(previous) or current['panel']['filter'] != expected_filter:
        raise Unavailable('transform diubah pihak lain; worker berhenti.')
    # Write intent before changing RandR so ExecStopPost can recover either side
    # of a failed request or a hard-killed worker.
    lease['allowed_offsets'] = [list(previous), list(offset)]
    atomic_json(lease_path(), lease)
    transform(current, offset)
    actual = snapshot()
    expected_filter = '' if offset == (0, 0) else 'nearest'
    if (identity(actual) != lease['panel'] or actual['frame'] != lease['frame']
            or actual['active'] != [OUTPUT] or tuple(actual['panel']['matrix']) != matrix(offset)
            or actual['panel']['filter'] != expected_filter):
        raise Unavailable('RandR tidak membaca balik translasi/framebuffer yang diminta.')
    lease['allowed_offsets'] = [list(offset)]
    atomic_json(lease_path(), lease)


def source_hash():
    return hashlib.sha256(Path(__file__).read_bytes()).hexdigest()


def require_proof(view):
    proof = read_json(proof_path())
    if (proof.get('api_pass') is not True or proof.get('source_sha256') != source_hash()
            or proof.get('panel') != identity(view) or proof.get('frame') != view['frame']):
        raise Unavailable('jalankan oled test untuk source dan konfigurasi panel ini terlebih dahulu.')


def active_session():
    lease = read_json(lease_path())
    view = snapshot()
    require_proof(view)
    offset = tuple(lease['allowed_offsets'][-1])
    if (lease.get('session') != session() or lease.get('source_sha256') != source_hash()
            or lease.get('panel') != identity(view) or lease.get('frame') != view['frame']
            or view['active'] != [OUTPUT]
            or tuple(view['panel']['matrix']) != matrix(offset)
            or view['panel']['filter'] != ('' if offset == (0, 0) else 'nearest')):
        raise Unavailable('worker bukan pemilik sesi/panel/transform ini.')
    print('OLED_SESSION=ACTIVE')


def execute(probe=False):
    stopped = threading.Event()
    for signum in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(signum, lambda *_: stopped.set())
    with lock():
        if lease_path().exists():
            recover()
        view = snapshot()
        baseline(view)
        if probe and not screen_on():
            raise Unavailable('layar harus menyala untuk memulai uji.')
        if not probe:
            require_proof(view)
        else:
            # Invalidate an old PASS before any new probe, including a failed one.
            atomic_json(proof_path(), dict(api_pass=False, source_sha256=source_hash()))
        lease = dict(schema=1, session=session(), panel=identity(view), frame=view['frame'],
                     source_sha256=source_hash(), interval_seconds=INTERVAL, allowed_offsets=[[0, 0]])
        atomic_json(lease_path(), lease)
        completed = []
        try:
            if probe:
                for offset in POSITIONS[1:] + (POSITIONS[0],):
                    if stopped.is_set() or not screen_on():
                        raise Unavailable('uji dihentikan atau layar tidak lagi menyala.')
                    shift(lease, offset)
                    completed.append(list(offset))
                    print(f'PROBE_OFFSET={offset[0]},{offset[1]}', flush=True)
                    if stopped.wait(1):
                        raise Unavailable('uji dihentikan; memulihkan posisi awal.')
            else:
                index = 0
                last = time.clock_gettime(time.CLOCK_BOOTTIME)
                while not stopped.wait(INTERVAL):
                    if session() != lease['session']:
                        raise Unavailable('server X11 berubah; menunggu startup sesi baru.')
                    now = time.clock_gettime(time.CLOCK_BOOTTIME)
                    elapsed, last = now - last, now
                    # Do not wake an idle display or replay missed shifts after sleep.
                    if not screen_on():
                        continue
                    index = 0 if elapsed > INTERVAL * 1.5 else (index + 1) % len(POSITIONS)
                    shift(lease, POSITIONS[index])
                    print(f'OLED_OFFSET={POSITIONS[index][0]},{POSITIONS[index][1]}', flush=True)
        finally:
            recover()
        if probe:
            atomic_json(proof_path(), dict(schema=1, api_pass=True, source_sha256=source_hash(),
                        panel=identity(view), frame=view['frame'], offsets=completed,
                        interval_seconds=INTERVAL, restored=True,
                        physical_pixels_verified=False, burn_in_benefit_measured=False))
            print('OLED_NATIVE_API=PASS\nOLED_SHIFT=OFF\nVISUAL_ACCEPTANCE=PENDING', flush=True)


def status():
    config = Path(os.environ.get('XDG_CONFIG_HOME') or Path.home() / '.config')
    autostart = config / 'openbox/autostart'
    installed = autostart.is_file() and '# BEGIN arch-blueprint OLED pixel shift\n' in autostart.read_text()
    result = dict(interval_seconds=INTERVAL, radius_px=1,
                  startup='OPENBOX_EVERY_SESSION' if installed else 'NOT_INSTALLED',
                  pc_modes='INDEPENDENT',
                  panel_health='UNMEASURED', native_api='UNVERIFIED')
    try:
        result['display'] = snapshot()
        require_proof(result['display'])
        result['native_api'] = 'PASS_FOR_THIS_SOURCE_AND_PANEL'
    except (Unavailable, OSError, ValueError, subprocess.SubprocessError) as error:
        result['reason'] = str(error)
    print(json.dumps(result, indent=2))


def main(args):
    if args == ['status']:
        status()
    elif args == ['ready']:
        session()
        view = snapshot()
        baseline(view)
        require_proof(view)
        print('OLED_READY=YES')
    elif args == ['probe']:
        execute(probe=True)
    elif args == ['run']:
        execute()
    elif args == ['active-session']:
        active_session()
    elif args == ['recover']:
        with lock():
            print('OLED_RECOVERY=' + recover())
    else:
        raise Unavailable('internal helper: status|ready|probe|run|recover')


if __name__ == '__main__':
    try:
        main(sys.argv[1:])
    except (Unavailable, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(f'UNAVAILABLE: {error}', file=sys.stderr)
        sys.exit(1)
