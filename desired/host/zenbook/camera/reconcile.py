#!/usr/bin/env python3
"""Bounded native camera ownership/model apply, verify and drift-guarded rollback."""
import grp
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import uuid

HERE = Path(__file__).resolve().parent
BIN = HERE.parent / 'bin'
RULE_NAME = '71-zenbook-camera-ai.rules'
RULE = Path('/etc/udev/rules.d') / RULE_NAME
ASSETS = Path.home() / 'bin/.ai'
ASSET_NAMES = ('selfie_segmenter_landscape.tflite', 'model.json', 'LICENSE.model',
               'face_detection_yunet_2023mar.onnx', 'LICENSE.yunet', 'framing-model.json',
               'face_landmarker.task','eye_contact.py','eye-model.json','LICENSE.eye-contact','LICENSE.face-landmarker')
STATE = Path(os.environ.get('XDG_STATE_HOME', str(Path.home() / '.local/state'))) / 'arch-blueprint/camera-system'
GROUP = 'blueprint-camera'
RGB = 'pci-0000:63:00.4-usb-0:1:1.0'
IR = 'pci-0000:63:00.4-usb-0:1:1.2'


def command(*args):
    result = subprocess.run(args, capture_output=True, text=True, timeout=12)
    if result.returncode:
        raise RuntimeError(f'{args[0]}: {result.stderr.strip() or result.stdout.strip()}')
    return result.stdout


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def nodes():
    found = []
    for path in sorted(Path('/sys/class/video4linux').glob('video*')):
        props = dict(line.split('=', 1) for line in command(
            'udevadm', 'info', '--query=property', '--path=' + str(path)).splitlines() if '=' in line)
        route = props.get('ID_PATH')
        if props.get('ID_VENDOR_ID') == '3277' and props.get('ID_MODEL_ID') == '0055' and route in (RGB, IR):
            node = Path('/dev') / path.name
            found.append(dict(path=str(node), sysfs=str(path), route=route,
                              index=(path / 'index').read_text().strip(), rdev=node.stat().st_rdev))
    for route in (RGB, IR):
        if len([n for n in found if n['route'] == route and n['index'] == '0']) != 1:
            raise RuntimeError('onboard RGB/IR tidak unik; tidak mengubah device lain.')
    return found


def trigger(items):
    command('sudo', '-n', 'udevadm', 'control', '--reload')
    targets = [item['sysfs'] for item in items]
    for node in Path('/sys/class/video4linux').glob('video*'):
        if (node / 'name').read_text().strip() == 'Camera AI':
            targets.append(str(node))
    for target in targets:
        command('sudo', '-n', 'udevadm', 'trigger', '--action=change', target)
    command('sudo', '-n', 'udevadm', 'settle', '--timeout=5')


def openers(items):
    # Inspect descriptor metadata as root, never image data. Existing streams
    # must be closed by their operator before a new ownership policy is applied.
    probe = '''import json, os, stat, sys
from pathlib import Path
targets=set(json.loads(sys.argv[1])); found=[]
for proc in Path('/proc').iterdir():
 if not proc.name.isdecimal(): continue
 try:
  for fd in (proc/'fd').iterdir():
   try:
    info=fd.stat()
    if stat.S_ISCHR(info.st_mode) and info.st_rdev in targets:
     found.append(dict(pid=int(proc.name), name=(proc/'comm').read_text().strip()))
     break
   except OSError: pass
 except OSError: pass
print(json.dumps(found))
'''
    return json.loads(command('sudo', '-n', '/usr/bin/python3', '-c', probe,
                              json.dumps([item['rdev'] for item in items])))


def install_rule(source):
    temporary = RULE.with_name('.camera-ai.' + uuid.uuid4().hex + '.tmp')
    if temporary.exists():
        raise RuntimeError('candidate rule sudah ada.')
    try:
        command('sudo', '-n', 'install', '-o', 'root', '-g', 'root', '-m', '0644',
                str(source), str(temporary))
        if sha(temporary) != sha(source):
            raise RuntimeError('candidate rule checksum mismatch.')
        command('sudo', '-n', 'mv', '-fT', '--', str(temporary), str(RULE))
    finally:
        if temporary.exists():
            command('sudo', '-n', 'rm', '--', str(temporary))


def preflight():
    if os.getuid() == 0:
        raise RuntimeError('jalankan sebagai operator biasa; sudo dibatasi ke operasi native.')
    for name in ('zenbook-camera',):
        target = Path.home() / 'bin' / name
        if (target.is_symlink() and target.resolve() != (BIN / name).resolve()
                or not target.is_file() or sha(target) != sha(BIN / name)):
            raise RuntimeError('materialisasi CLI canonical dahulu: ' + str(target))
    metadata = json.loads((HERE / 'model.json').read_text())
    if sha(HERE / 'selfie_segmenter_landscape.tflite') != metadata['sha256']:
        raise RuntimeError('checksum model canonical salah.')
    framing = json.loads((HERE / 'framing-model.json').read_text())
    if sha(HERE / 'face_detection_yunet_2023mar.onnx') != framing['sha256']:
        raise RuntimeError('checksum detektor bingkai canonical salah.')
    eye=json.loads((HERE/'eye-model.json').read_text())
    if sha(HERE/'face_landmarker.task')!=eye['model_sha256'] or sha(HERE/'eye_contact.py')!=eye['code_sha256']:
        raise RuntimeError('checksum eye contact canonical salah.')
    if RULE.is_symlink() or RULE.exists() and sha(RULE) != sha(HERE / RULE_NAME):
        raise RuntimeError('rule live berbeda; review drift sebelum apply.')
    if ASSETS.is_symlink():
        raise RuntimeError('direktori model live berupa symlink.')
    for name in ASSET_NAMES:
        target = ASSETS / name
        if target.is_symlink() or target.exists() and sha(target) != sha(HERE / name):
            raise RuntimeError('asset live berbeda; review drift: ' + str(target))
    for tool in ('udevadm', 'getfacl', 'setfacl', 'modinfo', 'v4l2loopback-ctl'):
        if not shutil.which(tool):
            raise RuntimeError('provider native tidak tersedia: ' + tool)
    kernel = os.uname().release
    if command('modinfo', '-F', 'vermagic', 'v4l2loopback').split()[0] != kernel:
        raise RuntimeError('modul v4l2loopback tidak cocok kernel aktif.')
    command('sudo', '-n', 'true')
    return nodes()


def verify(items=None):
    policy=Path(os.environ.get('XDG_CONFIG_HOME',str(Path.home()/'.config')))/'arch-blueprint/pc-mode'
    if policy.exists() and policy.read_text().strip() in ('default','off'):
        expected=BIN.parent/'pc/camera-default.rules'
        if RULE.is_symlink() or sha(RULE)!=sha(expected):raise RuntimeError('rule native belum cocok; pc ai off dahulu.')
        for item in nodes() if items is None else items:
            if os.access(item['path'],os.R_OK|os.W_OK)!=(item['route']==RGB):raise RuntimeError('akses RGB/IR default belum cocok.')
        print('CAMERA_NATIVE_DEFAULT=PASS\nIR_ROOT_ACCESS=UNCHANGED')
        return
    items = preflight() if items is None else items
    group = grp.getgrnam(GROUP)
    if group.gr_mem or group.gr_gid in os.getgroups() or os.getgid() == group.gr_gid:
        raise RuntimeError('group capture harus tanpa anggota/login operator.')
    if not RULE.is_file() or sha(RULE) != sha(HERE / RULE_NAME):
        raise RuntimeError('rule camera canonical belum diterapkan.')
    for name in ASSET_NAMES:
        if not (ASSETS / name).is_file() or sha(ASSETS / name) != sha(HERE / name):
            raise RuntimeError('model/metadata/license belum cocok: ' + name)
    for item in items:
        path = Path(item['path'])
        current = path.stat()
        expected_gid, expected_mode = (group.gr_gid, 0o660) if item['route'] == RGB else (0, 0o600)
        if (current.st_uid, current.st_gid, stat.S_IMODE(current.st_mode)) != (0, expected_gid, expected_mode):
            raise RuntimeError('ownership/mode tidak cocok: ' + str(path))
        try:
            fd = os.open(path, os.O_RDWR | os.O_NONBLOCK)
        except PermissionError:
            pass
        else:
            os.close(fd)
            raise RuntimeError('operator masih bisa melewati Camera AI: ' + str(path))
        if item['route'] == IR:
            command('sudo', '-n', 'test', '-r', str(path))  # root Howdy path, not face-auth proof
    print('CAMERA_MODEL=PASS\nCAMERA_NATIVE_OWNERSHIP=PASS\nIR_ROOT_ACCESS=PASS')


def rollback(directory):
    if directory.is_symlink():
        raise RuntimeError('backup berupa symlink.')
    directory = directory.resolve()
    if directory.parent != STATE.resolve():
        raise RuntimeError('backup bukan snapshot camera-system.')
    metadata = json.loads((directory / 'snapshot.json').read_text())
    if metadata['uid'] != os.getuid():
        raise RuntimeError('snapshot bukan milik operator ini.')
    if metadata['boot'] != Path('/proc/sys/kernel/random/boot_id').read_text().strip():
        raise RuntimeError('snapshot beda boot; jangan restore ACL memakai nomor device lama.')
    current = nodes()
    if current != metadata['nodes']:
        raise RuntimeError('identitas physical device berubah; review recovery.')
    if RULE.exists() and sha(RULE) != metadata['deployed_rule_sha256']:
        raise RuntimeError('rule berubah sesudah apply; tidak menimpa drift.')
    acl = directory / 'acls.before'
    if sha(acl) != metadata['acl_sha256']:
        raise RuntimeError('snapshot ACL rusak; belum memutasi rule.')
    if metadata['rule_before'] != 'ABSENT' and sha(directory / 'rule.before') != metadata['rule_before']:
        raise RuntimeError('backup rule rusak.')
    if metadata['rule_before'] == 'ABSENT':
        if RULE.exists():
            command('sudo', '-n', 'rm', '--', str(RULE))
    else:
        install_rule(directory / 'rule.before')
    trigger(current)
    command('sudo', '-n', 'setfacl', '--restore=' + str(acl))
    if command('getfacl', '--absolute-names', '--', *(n['path'] for n in current)) != acl.read_text():
        raise RuntimeError('ACL recovery readback tidak cocok.')
    print('CAMERA_NATIVE_RECOVERY=RESTORED')


def apply():
    policy=Path(os.environ.get('XDG_CONFIG_HOME',str(Path.home()/'.config')))/'arch-blueprint/pc-mode'
    if policy.exists() and policy.read_text().strip() in ('default','off'):
        verify();print('CAMERA_SYSTEM_APPLY=PASS (pc ai off dipertahankan)');return
    items = preflight()
    try:
        verify(items)
        print('CAMERA_SYSTEM_APPLY=PASS (sudah sesuai)')
        return
    except (RuntimeError, KeyError):
        pass
    busy = openers(items)
    if busy:
        raise RuntimeError('kamera sedang dipakai; tutup pemakai dahulu: ' + json.dumps(busy))
    STATE.mkdir(parents=True, exist_ok=True, mode=0o700)
    backup = Path(tempfile.mkdtemp(prefix='backup.', dir=STATE))
    rule_before = sha(RULE) if RULE.exists() else 'ABSENT'
    if RULE.exists():
        shutil.copy2(RULE, backup / 'rule.before')
    acl = command('getfacl', '--absolute-names', '--', *(n['path'] for n in items))
    (backup / 'acls.before').write_text(acl)
    metadata = dict(uid=os.getuid(), boot=Path('/proc/sys/kernel/random/boot_id').read_text().strip(),
                    nodes=items, rule_before=rule_before, deployed_rule_sha256=sha(HERE / RULE_NAME),
                    acl_sha256=sha(backup / 'acls.before'))
    (backup / 'snapshot.json').write_text(json.dumps(metadata, indent=2) + '\n')
    print('CAMERA_SYSTEM_BACKUP=' + str(backup), flush=True)
    changed = False
    try:
        try:
            group = grp.getgrnam(GROUP)
        except KeyError:
            command('sudo', '-n', 'groupadd', '--system', GROUP)
            group = grp.getgrnam(GROUP)
        if group.gr_mem or group.gr_gid in os.getgroups() or os.getgid() == group.gr_gid:
            raise RuntimeError('group capture tidak private; tidak mengubah keanggotaan user.')
        ASSETS.mkdir(parents=True, exist_ok=True, mode=0o700)
        for name in ASSET_NAMES:
            target = ASSETS / name
            if not target.exists():
                temporary = target.with_name(target.name + '.candidate')
                if temporary.exists() or temporary.is_symlink():
                    raise RuntimeError('candidate asset sudah ada: ' + str(temporary))
                shutil.copyfile(HERE / name, temporary)
                temporary.chmod(0o600)
                temporary.replace(target)
        if os.environ.get('DISPLAY'):
            command(str(Path.home() / 'bin/zenbook-camera'), 'start')
        elif not any(hook in (Path.home()/'.config/openbox/autostart').read_text() for hook in ('"$HOME/bin/zenbook-camera" start &','"$HOME/bin/pc" _session')):
            raise RuntimeError('TTY apply perlu hook canonical Openbox sebelum membatasi kamera.')
        changed = True
        install_rule(HERE / RULE_NAME)
        trigger(items)
        command('sudo', '-n', 'setfacl', '-b', '--', *(n['path'] for n in items))
        verify(items)
        print('CAMERA_SYSTEM_APPLY=PASS')
    except Exception:
        if changed:
            try:
                rollback(backup)
            except Exception as recovery:
                print('RECOVERY_FAILED: ' + str(recovery), file=sys.stderr)
        raise


if __name__ == '__main__':
    try:
        if sys.argv[1:] == ['apply']:
            apply()
        elif sys.argv[1:] == ['verify']:
            verify()
        elif len(sys.argv) == 3 and sys.argv[1] == 'rollback':
            rollback(Path(sys.argv[2]))
        else:
            sys.exit('Usage: reconcile.py apply | verify | rollback <CAMERA_SYSTEM_BACKUP>')
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as exc:
        print('UNAVAILABLE: ' + str(exc), file=sys.stderr)
        sys.exit(1)
