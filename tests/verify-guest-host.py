#!/usr/bin/python3
"""Opt-in real-host PAM/desktop proof; never switches VT or stops the operator.

Run as root after apply. Password comes from a hidden prompt. Xvfb is optional;
provide --xvfb PATH to test the existing Openbox/browser in a private X server.
"""
import argparse
import ctypes as C
import ctypes.util
import getpass
import hashlib
import os
from pathlib import Path
import pwd
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET


def wait_for(predicate, message, timeout=20):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.1)
    raise RuntimeError(message)


def verify_bluetooth_policy(policy_path, username='guest'):
    """Exercise the deployed policy on a private bus; never powers a radio."""
    user = pwd.getpwnam(username)
    echo = shutil.which('dbus-test-tool')
    if echo is None:
        raise RuntimeError('dbus-test-tool is required for the private-bus proof')
    with tempfile.TemporaryDirectory(prefix='arch-guest-dbus-') as temporary:
        root = Path(temporary)
        root.chmod(0o755)
        address = 'unix:path=' + str(root / 'bus.sock')
        config = ET.Element('busconfig')
        ET.SubElement(config, 'type').text = 'system'
        ET.SubElement(config, 'listen').text = address
        ET.SubElement(config, 'auth').text = 'EXTERNAL'
        default = ET.SubElement(config, 'policy', context='default')
        for key in ('user', 'own', 'send_destination', 'receive_sender'):
            ET.SubElement(default, 'allow', {key: '*'})
        policy = ET.parse(policy_path).getroot().find("policy[@user='guest']")
        policy.set('user', username)
        config.append(policy)
        path = root / 'bus.conf'
        path.write_bytes(ET.tostring(config))
        daemon = subprocess.Popen(['/usr/bin/dbus-daemon', '--nofork', '--nopidfile', '--config-file=' + str(path)],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        server = None
        try:
            wait_for(lambda: (root / 'bus.sock').exists(), 'private bus did not start')
            server = subprocess.Popen([echo, 'echo', '--name=org.bluez'],
                                      env={**os.environ, 'DBUS_SESSION_BUS_ADDRESS': address},
                                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            def listed():
                return 'org.bluez' in subprocess.run(['/usr/bin/busctl', '--address=' + address, 'list'],
                                                    capture_output=True, text=True).stdout
            wait_for(listed, 'private BlueZ fixture did not acquire its name')
            def call(interface, member, as_guest):
                kw = dict(user=user.pw_uid, group=user.pw_gid, extra_groups=[]) if as_guest else {}
                return subprocess.run(['/usr/bin/busctl', '--address=' + address, 'call', 'org.bluez', '/org/bluez/test', interface, member],
                                      capture_output=True, text=True, timeout=5, **kw)
            for rule in policy.findall('deny'):
                interface, member = rule.get('send_interface'), rule.get('send_member')
                if call(interface, member, False).returncode:
                    raise RuntimeError('private root BlueZ fixture is not reachable')
                result = call(interface, member, True)
                if result.returncode == 0 or not any(word in result.stderr for word in ('AccessDenied', 'Access denied', 'Rejected send message')):
                    raise RuntimeError('guest Bluetooth mutation was not denied: ' + member)
            if call('org.freedesktop.DBus.Properties', 'Get', True).returncode:
                raise RuntimeError('Bluetooth read access was unintentionally denied')
            print('BLUETOOTH_PRIVATE_BUS_POLICY=PASS', flush=True)
        finally:
            for process in (server, daemon):
                if process is not None:
                    process.terminate()
                    process.wait(timeout=5)


class PamSession:
    def __init__(self, password, tty):
        self.pam = C.CDLL(ctypes.util.find_library('pam'))
        libc = C.CDLL(None)
        class Message(C.Structure):
            _fields_ = [('style', C.c_int), ('msg', C.c_char_p)]
        class Response(C.Structure):
            _fields_ = [('resp', C.c_void_p), ('code', C.c_int)]
        callback = C.CFUNCTYPE(C.c_int, C.c_int, C.POINTER(C.POINTER(Message)), C.POINTER(C.POINTER(Response)), C.c_void_p)
        libc.calloc.argtypes = [C.c_size_t, C.c_size_t]
        libc.calloc.restype = C.c_void_p
        libc.strdup.argtypes = [C.c_char_p]
        libc.strdup.restype = C.c_void_p
        @callback
        def converse(count, messages, response, _data):
            replies = C.cast(libc.calloc(count, C.sizeof(Response)), C.POINTER(Response))
            for index in range(count):
                style = messages[index].contents.style
                if style in (1, 2):
                    replies[index].resp = libc.strdup(password.encode() if style == 1 else b'guest')
            response[0] = replies
            return 0
        class Conversation(C.Structure):
            _fields_ = [('conv', callback), ('data', C.c_void_p)]
        self.callback, self.conv = converse, Conversation(converse, None)
        self.handle = C.c_void_p()
        self.pam.pam_start.argtypes = [C.c_char_p, C.c_char_p, C.POINTER(Conversation), C.POINTER(C.c_void_p)]
        self.pam.pam_set_item.argtypes = [C.c_void_p, C.c_int, C.c_void_p]
        self.pam.pam_strerror.argtypes = [C.c_void_p, C.c_int]
        self.pam.pam_strerror.restype = C.c_char_p
        for name in ('pam_authenticate', 'pam_acct_mgmt', 'pam_open_session', 'pam_close_session', 'pam_end'):
            getattr(self.pam, name).argtypes = [C.c_void_p, C.c_int]
        self.check(self.pam.pam_start(b'login', b'guest', C.byref(self.conv), C.byref(self.handle)))
        self.check(self.pam.pam_set_item(self.handle, 3, C.c_char_p(tty.encode())))
        self.opened = False

    def check(self, status):
        if status:
            raise RuntimeError(self.pam.pam_strerror(self.handle, status).decode())

    def __enter__(self):
        self.check(self.pam.pam_authenticate(self.handle, 0))
        self.check(self.pam.pam_acct_mgmt(self.handle, 0))
        self.check(self.pam.pam_open_session(self.handle, 0))
        self.opened = True
        print('HOST_GUEST_PASSWORD_PAM=PASS', flush=True)
        return self

    def __exit__(self, *_args):
        try:
            if self.opened:
                self.check(self.pam.pam_close_session(self.handle, 0))
        finally:
            self.pam.pam_end(self.handle, 0)


def cycle(args, password):
    guest = pwd.getpwnam('guest')
    home = Path(guest.pw_dir)
    env = {'HOME': str(home), 'USER': 'guest', 'LOGNAME': 'guest', 'PATH': str(home / 'bin') + ':' + str(home / '.local/bin') + ':/usr/bin',
           'XDG_RUNTIME_DIR': f'/run/user/{guest.pw_uid}', 'DBUS_SESSION_BUS_ADDRESS': f'unix:path=/run/user/{guest.pw_uid}/bus',
           'XDG_SESSION_TYPE': 'x11', 'LC_ALL': 'C.UTF-8', 'LIBGL_ALWAYS_SOFTWARE': '1'}
    def run(*command, **kwargs):
        return subprocess.run(command, user=guest.pw_uid, group=guest.pw_gid, extra_groups=[], cwd=home,
                              env=env, capture_output=True, text=True, check=True, **kwargs)
    with PamSession(password, args.tty):
        mounted = subprocess.check_output(['findmnt', '-nro', 'FSTYPE,SOURCE', '--mountpoint', str(home)], text=True).strip()
        if mounted != 'tmpfs arch-guest' or home.stat().st_uid != guest.pw_uid:
            raise RuntimeError('guest HOME is not its new tmpfs')
        marker = home / 'Downloads/.guest-host-probe'
        profile = home / '.config/BraveSoftware'
        configuration = home / '.config/openbox/rc.xml'
        spool = Path('/var/spool/mail') / f'.arch-guest-proof-{guest.pw_uid}'
        if marker.exists() or profile.exists() or spool.exists():
            raise RuntimeError('previous session data survived')
        if configuration.read_bytes() != Path('/usr/local/share/arch-blueprint/guest-home/.config/openbox/rc.xml').read_bytes():
            raise RuntimeError('previous guest configuration survived')
        print('HOST_GUEST_BASELINE_CLEAN=PASS', flush=True)
        options = subprocess.check_output(['findmnt', '-nro', 'OPTIONS', '--mountpoint', str(home)], text=True)
        if 'noswap' not in options.strip().split(','):
            raise RuntimeError('guest tmpfs can swap to persistent storage')
        run('/usr/bin/python3', '-c', 'import resource;assert resource.getrlimit(resource.RLIMIT_CORE)==(0,0)')
        print('HOST_GUEST_NO_SWAP_OR_CORE=PASS', flush=True)
        subprocess.run(['/usr/bin/systemctl', 'is-active', '--quiet', f'user@{guest.pw_uid}.service'], check=True)
        print('HOST_GUEST_USER_MANAGER=PASS', flush=True)
        run('/usr/bin/python3', '-c', 'from pathlib import Path; import sys; '
            'exec("try:\\n list(Path(\\\"/home/asyraf\\\").iterdir())\\n raise RuntimeError(\\\"operator readable\\\")\\nexcept PermissionError: pass"); '
            'Path(sys.argv[1]).write_text("temporary guest data"); '
            'p=Path(sys.argv[2]); p.write_text("temporary mail state") if __import__("os").access(p.parent,__import__("os").W_OK) else None', str(marker), str(spool))
        print('HOST_OPERATOR_FILE_DENIAL=PASS', flush=True)
        reset = subprocess.run(['/usr/local/libexec/arch-guest-session', 'reset'], capture_output=True, text=True)
        if reset.returncode == 0 or not marker.exists():
            raise RuntimeError('active guest reset was not refused')
        print('HOST_ACTIVE_GUEST_RESET_REFUSED=PASS', flush=True)
        children = []
        log = None
        try:
            if args.xvfb:
                display = f':{args.display}'
                env.update(DISPLAY=display, XAUTHORITY=str(home / '.Xauthority'))
                run('/usr/bin/xauth', '-f', env['XAUTHORITY'], 'source', '-', input=f'add {display} . {secrets.token_hex(16)}\n')
                log = (home / '.cache/verify-x11.log').open('w')
                children.append(subprocess.Popen([args.xvfb, display, '-screen', '0', '1280x720x24', '-nolisten', 'tcp', '-auth', env['XAUTHORITY']],
                                                 user=guest.pw_uid, group=guest.pw_gid, extra_groups=[], cwd=home, env=env, stdout=log, stderr=log))
                wait_for(lambda: Path(f'/tmp/.X11-unix/X{args.display}').exists(), 'guest X server did not start')
                children.append(subprocess.Popen(['/usr/bin/openbox-session'], user=guest.pw_uid, group=guest.pw_gid,
                                                 extra_groups=[], cwd=home, env=env, stdout=log, stderr=log))
                wait_for(lambda: run('/usr/bin/xprop', '-root', '_NET_SUPPORTING_WM_CHECK').stdout.find('window id #') >= 0,
                         'guest Openbox did not start')
                print('HOST_GUEST_OPENBOX_X11=PASS', flush=True)
                def visible(pattern):
                    result = subprocess.run(['/usr/bin/xdotool', 'search', '--onlyvisible', '--class', pattern],
                                            user=guest.pw_uid, group=guest.pw_gid, extra_groups=[], cwd=home, env=env, capture_output=True, text=True)
                    return result.stdout.splitlines() if result.returncode == 0 else []
                for key, pattern in [('super+Return', 'Alacritty'), ('super+f', 'Thunar')]:
                    run('/usr/bin/xdotool', 'key', '--clearmodifiers', key)
                    wait_for(lambda: bool(visible(pattern)), 'shared shortcut did not open ' + pattern)
                receipt = Path(env['XDG_RUNTIME_DIR']) / 'arch-blueprint/wp/last.tsv'
                wait_for(receipt.exists, 'shared wallpaper did not initialize')
                print('HOST_GUEST_SHARED_SHORTCUTS_WALLPAPER=PASS', flush=True)
                browser = subprocess.Popen(['/usr/bin/brave', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
                                            '--disable-background-networking', 'data:text/html,<title>Guest verification</title><body>Ephemeral guest desktop verification</body>'],
                                           user=guest.pw_uid, group=guest.pw_gid, extra_groups=[], cwd=home, env=env, stdout=log, stderr=log)
                children.append(browser)
                def browser_ready():
                    result = subprocess.run(['/usr/bin/xdotool', 'search', '--onlyvisible', '--class', 'brave-browser'],
                                            user=guest.pw_uid, group=guest.pw_gid, extra_groups=[], cwd=home, env=env, capture_output=True)
                    return result.returncode == 0 and (profile / 'Brave-Browser/Local State').exists()
                wait_for(browser_ready, 'guest browser did not create its own profile', timeout=40)
                run(str(home / '.local/bin/secure-launch'), 'brave', timeout=10)
                run('/usr/bin/magick', 'import', '-window', 'root', str(home / 'Pictures/guest-verification.png'))
                args.artifacts.mkdir(parents=True, exist_ok=True, mode=0o700)
                shutil.copyfile(home / 'Pictures/guest-verification.png', args.artifacts / f'guest-session-{args.cycle}.png')
                print('HOST_GUEST_BROWSER_GUI_PROFILE=PASS', flush=True)
            else:
                result = run('/usr/bin/brave', '--headless=new', '--disable-gpu', '--no-first-run', '--disable-background-networking',
                             '--dump-dom', 'data:text/html,<body>Guest verification</body>', timeout=40)
                if 'Guest verification' not in result.stdout or not profile.exists():
                    raise RuntimeError('guest browser fixture failed')
                print('HOST_GUEST_BROWSER_HEADLESS_PROFILE=PASS', flush=True)
        finally:
            for child in reversed(children):
                if child.poll() is None:
                    child.terminate()
                    try:
                        child.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        child.kill()
                        child.wait(timeout=5)
            if log is not None:
                log.close()
        run('/usr/bin/python3', '-c', 'from pathlib import Path;import sys; p=Path(sys.argv[1]);p.write_text(p.read_text()+"\\n<!-- temporary guest change -->\\n")', str(configuration))
        print('HOST_GUEST_SESSION_DATA_WRITTEN=PASS', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--xvfb')
    parser.add_argument('--display', type=int, default=91)
    parser.add_argument('--artifacts', type=Path, default=Path('/var/lib/arch-blueprint/guest/host-proof'))
    parser.add_argument('--cycle', type=int, choices=(1, 2))
    parser.add_argument('--tty')
    args = parser.parse_args()
    if os.geteuid() != 0 or not Path('/etc/arch-release').exists():
        raise RuntimeError('requires root on the provisioned Arch host')
    if args.xvfb and not Path(args.xvfb).is_file():
        raise RuntimeError('Xvfb executable missing')
    if args.cycle:
        cycle(args, sys.stdin.readline().rstrip('\n'))
        return
    if Path(f'/tmp/.X11-unix/X{args.display}').exists():
        raise RuntimeError('verification display is already in use')
    password = getpass.getpass('Guest password for real PAM verification: ')
    verify_bluetooth_policy(Path('/etc/dbus-1/system.d/80-arch-guest-bluetooth.conf'))
    tty = os.ttyname(sys.stdin.fileno())
    env = {key: value for key, value in os.environ.items() if key not in
           ('DISPLAY', 'XAUTHORITY', 'XDG_SESSION_ID', 'XDG_RUNTIME_DIR', 'DBUS_SESSION_BUS_ADDRESS')}
    digest = hashlib.sha256(Path('/usr/local/libexec/arch-guest-session').read_bytes()).hexdigest()
    report = ['GUEST_HELPER_SHA256=' + digest, 'BLUETOOTH_PRIVATE_BUS_POLICY=PASS']
    for number in (1, 2):
        command = ['/usr/bin/systemd-run', '--quiet', '--wait', '--pipe', '--collect',
                   '--unit', f'arch-guest-proof-{os.getpid()}-{number}', '--property=Type=exec',
                   sys.executable, str(Path(__file__).resolve()), '--cycle', str(number), '--tty', tty,
                   '--display', str(args.display), '--artifacts', str(args.artifacts)]
        if args.xvfb:
            command += ['--xvfb', args.xvfb]
        result = subprocess.run(command, env=env, input=password + '\n', text=True, capture_output=True)
        print(result.stdout, end='', flush=True)
        if result.returncode:
            raise RuntimeError(result.stderr.strip() or 'guest verification worker failed')
        report.extend(line for line in result.stdout.splitlines() if line.startswith('HOST_'))
    del password
    subprocess.run(['/usr/local/libexec/arch-guest-session', 'reset'], check=True)
    print('HOST_GUEST_LOGOUT_RELOGIN=PASS')
    report.append('HOST_GUEST_LOGOUT_RELOGIN=PASS')
    args.artifacts.mkdir(parents=True, exist_ok=True, mode=0o700)
    output = args.artifacts / 'report.txt'
    output.write_text('\n'.join(report) + '\n')
    output.chmod(0o600)


if __name__ == '__main__':
    try:
        main()
    except Exception as error:
        print(f'HOST_GUEST_VERIFY_ERROR: {error}', file=sys.stderr)
        sys.exit(1)
