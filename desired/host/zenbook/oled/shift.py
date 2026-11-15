#!/usr/bin/python3
"""Permanent Openbox eDP-1 pixel shift. Picom render translation; no RandR or power/idle writes."""
import contextlib
import ctypes as C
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
    # Linux Xorg remains reachable through its abstract socket if its pathname
    # disappears. Authenticate the actual peer rather than trusting a lock file.
    for address in ('\0/tmp/.X11-unix/X'+number, '/tmp/.X11-unix/X'+number):
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as peer:
                peer.settimeout(2); peer.connect(address)
                pid, _, _ = struct.unpack('3i', peer.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
            break
        except (FileNotFoundError, ConnectionRefusedError):
            continue
    else:
        raise Unavailable('server X11 lokal tidak dapat dihubungi.')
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


def atomic_text(path, value):
    private_directory(path.parent)
    if path.is_symlink():
        raise Unavailable(f'file berupa symlink: {path}')
    fd, name = tempfile.mkstemp(prefix='.' + path.name, dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            stream.write(value)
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


def kernel_edid(name):
    """Read current identity when Xorg omits the kernel's panel EDID property."""
    if name != OUTPUT:
        raise Unavailable('EDID kernel hanya untuk panel internal yang dimiliki.')
    connectors = [p for p in Path('/sys/class/drm').glob('card[0-9]*-' + name)
                  if re.fullmatch(r'card[0-9]+-' + re.escape(name), p.name)
                  and (p / 'status').read_text().strip() == 'connected']
    if len(connectors) != 1:
        raise Unavailable('konektor panel kernel tidak tunggal/aktif.')
    raw = (connectors[0] / 'edid').read_bytes()
    if (len(raw) < 128 or not raw.startswith(bytes.fromhex('00ffffffffffff00'))
            or len(raw) != 128 * (1 + raw[126])
            or any(sum(raw[i:i + 128]) % 256 for i in range(0, len(raw), 128))):
        raise Unavailable('EDID panel kernel tidak lengkap/valid.')
    return raw


def parse_xrandr(text, edid_reader=None):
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
        if not crtc or not transform or filtering is None:
            raise Unavailable(f'identitas/transform/filter {name} tidak lengkap.')
        matrix = tuple(float(number) for row in transform.groups() for number in row.split())
        if len(matrix) != 9:
            raise Unavailable('matriks RandR tidak lengkap.')
        if edid:
            raw = bytes.fromhex(''.join(edid[1].split()))
        else:
            # Never replace a malformed published property with another identity.
            # The fallback is only for an absent property, using this boot's DRM
            # connector, not a cached EDID or a hardcoded card number.
            if edid_reader is None or re.search(r'^\s*EDID:', body, re.M):
                raise Unavailable(f'identitas/transform/filter {name} tidak lengkap: EDID.')
            try:
                raw = edid_reader(name)
            except (OSError, Unavailable) as exc:
                raise Unavailable(f'identitas/transform/filter {name} tidak lengkap: EDID: {exc}') from exc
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
    return parse_xrandr(command('xrandr', '--current', '--verbose'), edid_reader=kernel_edid)


def initial_snapshot():
    # Xorg may expose the connected panel before all EDID/CRTC properties are
    # populated. Wait only at startup, never substitute guessed panel identity.
    deadline = time.monotonic()+12
    while True:
        try:
            return snapshot()
        except Unavailable as exc:
            if 'identitas/transform/filter' not in str(exc) or time.monotonic() >= deadline:
                raise
            time.sleep(.25)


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


def atomic_json(path, value):
    atomic_text(path, json.dumps(value, indent=2) + '\n')


def plugin_path():
    return Path(__file__).with_name('oled-render.so')


def source_hash():
    return hashlib.sha256(Path(__file__).read_bytes() + plugin_path().read_bytes()).hexdigest()


def process_token(pid):
    try:
        path = Path(f'/proc/{int(pid)}')
        if int(pid) <= 1 or path.stat().st_uid != os.getuid():
            return None
        fields = (path / 'stat').read_text().rsplit(')', 1)[1].split()
        return None if fields[0] == 'Z' else fields[19]
    except (OSError, ValueError, IndexError):
        return None


def renderer_alive(lease):
    owner = lease.get('renderer')
    return bool(owner and process_token(owner['pid']) == owner['start'])


def compositor_owner():
    x = C.CDLL('libX11.so.6')
    x.XOpenDisplay.argtypes = [C.c_char_p]; x.XOpenDisplay.restype = C.c_void_p
    x.XInternAtom.argtypes = [C.c_void_p, C.c_char_p, C.c_int]; x.XInternAtom.restype = C.c_ulong
    x.XGetSelectionOwner.argtypes = [C.c_void_p, C.c_ulong]; x.XGetSelectionOwner.restype = C.c_ulong
    x.XCloseDisplay.argtypes = [C.c_void_p]
    display = x.XOpenDisplay(None)
    if not display:
        raise Unavailable('X11 tidak dapat dibuka.')
    try:
        return x.XGetSelectionOwner(display, x.XInternAtom(display, b'_NET_WM_CM_S0', False))
    finally:
        x.XCloseDisplay(display)


def lease_path():
    return runtime() / 'lease.json'


def render_status(lease):
    if not renderer_alive(lease):
        raise Unavailable('renderer OLED tidak lagi berjalan.')
    ack = read_json(runtime() / 'render-ack.json')
    if ack.get('pid') != lease['renderer']['pid']:
        raise Unavailable('ack bukan dari renderer milik worker ini.')
    return ack


def repaint():
    suffix = re.sub('[^a-zA-Z0-9]', '_', os.environ['DISPLAY'])
    command('busctl', '--user', 'call', 'com.github.chjj.compton.' + suffix,
            '/com/github/chjj/compton', 'com.github.chjj.compton', 'repaint')


def render_offset(lease, offset):
    serial = time.monotonic_ns()
    atomic_text(runtime() / 'render-offset', f'{serial} {offset[0]} {offset[1]}\n')
    end = time.monotonic() + 5
    while time.monotonic() < end:
        if not renderer_alive(lease):
            raise Unavailable('renderer OLED berhenti sebelum present.')
        try:
            repaint()
            ack = render_status(lease)
            if ack.get('serial') == serial and ack.get('offset') == list(offset):
                return
        except (Unavailable, OSError, ValueError):
            pass
        time.sleep(.04)
    raise Unavailable('renderer tidak mengonfirmasi gambar yang diminta.')


def start_renderer(lease):
    if compositor_owner():
        raise Unavailable('compositor lain sudah aktif; tidak menggantikannya.')
    plugin = plugin_path()
    if plugin.is_symlink() or not plugin.is_file():
        raise Unavailable('plugin OLED belum terpasang.')
    env = {**os.environ, 'BP_OLED_OFFSET_FILE': str(runtime() / 'render-offset'),
           'BP_OLED_ACK_FILE': str(runtime() / 'render-ack.json')}
    child = subprocess.Popen(['/usr/bin/picom', '--config=/dev/null', '--backend=xrender',
             '--vsync', '--no-use-damage', '--dbus', '--plugins=' + str(plugin)], env=env,
             stdout=subprocess.DEVNULL)
    lease['renderer'] = dict(pid=child.pid, start=process_token(child.pid))
    atomic_json(lease_path(), lease)
    if not lease['renderer']['start']:
        child.wait(timeout=2)
        raise Unavailable('Picom gagal dimulai.')
    render_offset(lease, (0, 0))


def stop_renderer(lease):
    if not renderer_alive(lease):
        return
    pid = lease['renderer']['pid']
    cmdline = Path(f'/proc/{pid}/cmdline').read_bytes().split(b'\0')
    if b'/usr/bin/picom' not in cmdline or ('--plugins=' + str(plugin_path())).encode() not in cmdline:
        raise Unavailable('identitas proses renderer berubah; tidak mengirim sinyal.')
    os.kill(pid, signal.SIGTERM)
    end = time.monotonic() + 5
    while renderer_alive(lease) and time.monotonic() < end:
        time.sleep(.04)
    if renderer_alive(lease):
        os.kill(pid, signal.SIGKILL)
    try:
        os.waitpid(pid, 0)
    except ChildProcessError:
        pass
    if renderer_alive(lease):
        raise Unavailable('renderer belum berhenti; lease dipertahankan.')


def recover():
    path = lease_path()
    if not path.exists():
        return 'NO_LEASE'
    lease = read_json(path)
    if lease.get('schema') != 2:
        raise Unavailable('lease RandR lama perlu dipulihkan helper versi sebelumnya sebelum upgrade.')
    # Only close our exact owned renderer. XComposite then exposes the original
    # desktop automatically, including after X logout, hotplug or foreign changes.
    stop_renderer(lease)
    path.unlink()
    return 'RESTORED_RENDERER_STOPPED'


def shift(lease, offset):
    current = snapshot()
    if (identity(current) != lease['panel'] or current['frame'] != lease['frame']
            or current['active'] != [OUTPUT] or not neutral(current)):
        raise Unavailable('topologi/mode/transform berubah; worker berhenti tanpa menimpanya.')
    if not lease.get('renderer'):
        start_renderer(lease)
    previous = lease['allowed_offsets'][-1]
    if render_status(lease)['offset'] != previous:
        raise Unavailable('offset renderer diubah pihak lain; worker berhenti.')
    lease['allowed_offsets'] = [previous, list(offset)]
    atomic_json(lease_path(), lease)
    render_offset(lease, offset)
    lease['allowed_offsets'] = [list(offset)]
    atomic_json(lease_path(), lease)


def require_proof(view):
    proof = read_json(proof_path())
    if (proof.get('api_pass') is not True or proof.get('source_sha256') != source_hash()
            or proof.get('backend') != 'PICOM_XRENDER' or proof.get('panel') != identity(view)
            or proof.get('frame') != view['frame']):
        raise Unavailable('jalankan oled test untuk helper/plugin dan panel ini terlebih dahulu.')


def active_session():
    lease = read_json(lease_path())
    view = snapshot()
    require_proof(view)
    if (lease.get('session') != session() or lease.get('source_sha256') != source_hash()
            or lease.get('panel') != identity(view) or lease.get('frame') != view['frame']
            or view['active'] != [OUTPUT] or not neutral(view)):
        raise Unavailable('worker bukan pemilik sesi/panel ini.')
    if lease.get('renderer'):
        if render_status(lease)['offset'] not in lease['allowed_offsets']:
            raise Unavailable('offset renderer tidak cocok dengan lease.')
    elif screen_on():
        raise Unavailable('renderer belum siap untuk layar yang menyala.')
    print('OLED_SESSION=ACTIVE')


def execute(probe=False):
    stopped = threading.Event()
    for signum in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(signum, lambda *_: stopped.set())
    with lock():
        if lease_path().exists():
            recover()
        view = initial_snapshot()
        baseline(view)
        if probe and not screen_on():
            raise Unavailable('layar harus menyala untuk memulai uji.')
        if not probe:
            require_proof(view)
        else:
            atomic_json(proof_path(), dict(api_pass=False, source_sha256=source_hash()))
        lease = dict(schema=2, session=session(), panel=identity(view), frame=view['frame'],
                     source_sha256=source_hash(), interval_seconds=INTERVAL,
                     allowed_offsets=[[0, 0]], renderer=None)
        atomic_json(lease_path(), lease)
        completed = []
        try:
            if screen_on():
                start_renderer(lease)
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
                    if not screen_on():
                        continue
                    index = 0 if elapsed > INTERVAL * 1.5 else (index + 1) % len(POSITIONS)
                    shift(lease, POSITIONS[index])
                    print(f'OLED_OFFSET={POSITIONS[index][0]},{POSITIONS[index][1]}', flush=True)
        finally:
            recover()
        if probe:
            after = snapshot()
            if after != view:
                raise Unavailable('konfigurasi panel berubah selama uji; tidak membuat proof PASS.')
            atomic_json(proof_path(), dict(schema=2, api_pass=True, source_sha256=source_hash(),
                        backend='PICOM_XRENDER', panel=identity(view), frame=view['frame'],
                        offsets=completed, interval_seconds=INTERVAL, restored=True,
                        physical_pixels_verified=False, burn_in_benefit_measured=False))
            print('OLED_NATIVE_API=PASS\nOLED_SHIFT=OFF\nVISUAL_ACCEPTANCE=PENDING', flush=True)


def status():
    config = Path(os.environ.get('XDG_CONFIG_HOME') or Path.home() / '.config')
    autostart = config / 'openbox/autostart'
    installed = autostart.is_file() and '# BEGIN arch-blueprint OLED pixel shift\n' in autostart.read_text()
    result = dict(interval_seconds=INTERVAL, radius_px=1, backend='PICOM_XRENDER',
                  startup='OPENBOX_EVERY_SESSION' if installed else 'NOT_INSTALLED',
                  pc_modes='INDEPENDENT', panel_health='UNMEASURED', native_api='UNVERIFIED')
    try:
        result['display'] = snapshot()
        require_proof(result['display'])
        result['native_api'] = 'PASS_FOR_THIS_SOURCE_AND_PANEL'
        if lease_path().exists():
            lease = read_json(lease_path())
            result['render'] = render_status(lease) if lease.get('renderer') else 'WAIT_FOR_SCREEN'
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
