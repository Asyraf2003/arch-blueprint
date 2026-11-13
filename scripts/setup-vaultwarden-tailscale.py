#!/usr/bin/env python3
"""Native Tailscale authentication + private HTTPS for the existing Docker vault."""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

PROXY = 'http://127.0.0.1:8222'


def run(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def read_json(args):
    result = run(args, capture_output=True, text=True)
    return json.loads(result.stdout or 'null') or {}


def node_domain(status):
    if status.get('BackendState') != 'Running':
        raise RuntimeError('Tailscale belum Running; selesaikan login browser.')
    dns = status.get('Self', {}).get('DNSName', '').rstrip('.').lower()
    if not re.fullmatch(r'[a-z0-9-]+\.[a-z0-9.-]+\.ts\.net', dns):
        raise RuntimeError('DNSName Tailscale belum valid; nama/domain tidak ditebak.')
    return dns


def guard_serve(config, dns, require_active=False):
    """Only an empty config or this exact private root proxy is eligible."""
    if not config:
        if require_active:
            raise RuntimeError('Tailscale Serve belum aktif')
        return
    if any(config.get('AllowFunnel', {}).values()):
        raise RuntimeError('Funnel publik terdeteksi; konfigurasi tidak diambil alih.')
    if any(value for key, value in config.items()
           if key not in ('TCP', 'Web', 'AllowFunnel')):
        raise RuntimeError('Serve punya konfigurasi lain; perlu review.')
    tcp = config.get('TCP', {})
    web = config.get('Web', {})
    expected = {dns + ':443': {'Handlers': {'/': {'Proxy': PROXY}}}}
    if (set(tcp) != {'443'} or tcp['443'] != {'HTTPS': True} or web != expected):
        raise RuntimeError('Serve sudah dipakai rute lain; tidak ditimpa/reset.')


def runtime_environment(previous, home, dns):
    values = dict(line.split('=', 1) for line in previous.splitlines() if line)
    if set(values) - {'VAULTWARDEN_DOMAIN', 'VAULTWARDEN_DATA_DIR', 'VAULTWARDEN_IMAGE'}:
        raise RuntimeError('Runtime environment punya field lain; dipertahankan.')
    data = values.get('VAULTWARDEN_DATA_DIR')
    if data is not None and data != str(home / 'projects/infrastructure/vaultwarden/data'):
        raise RuntimeError('Data mount bukan target restore yang dimiliki; dipertahankan.')
    image = values.get('VAULTWARDEN_IMAGE')
    if image not in (None, 'vaultwarden/server@sha256:efb3cde962015fcc036b2ea625242248611943b27212ebf4392841fb30fad055'):
        raise RuntimeError('Image restore berbeda; dipertahankan.')
    content = 'VAULTWARDEN_DOMAIN=https://' + dns + '\n'
    if data is not None:
        content += 'VAULTWARDEN_DATA_DIR=' + data + '\n'
    if image is not None:
        content += 'VAULTWARDEN_IMAGE=' + image + '\n'
    return content


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--signup', action='store_true', help='open first-account registration explicitly')
    args = parser.parse_args()
    if os.geteuid() == 0:
        raise RuntimeError('Jalankan sebagai asyraf, tanpa sudo di depan script.')
    os.umask(0o077)
    repo = Path(__file__).resolve().parents[1]
    run(['sudo', '-v'])
    if not shutil.which('tailscale'):
        # Use existing Arch databases; no -Sy/whole-system upgrade or boot changes.
        run(['sudo', 'pacman', '-S', '--needed', '--noconfirm', 'tailscale'])
    run(['sudo', 'systemctl', 'enable', '--now', 'tailscaled.service'])
    status = read_json(['sudo', 'tailscale', 'status', '--json'])
    if status.get('BackendState') != 'Running':
        run(['sudo', 'tailscale', 'up', '--hostname=zenbook'])
        status = read_json(['sudo', 'tailscale', 'status', '--json'])
    dns = node_domain(status)
    before = read_json(['sudo', 'tailscale', 'serve', 'status', '--json'])
    guard_serve(before, dns)

    config_dir = Path.home() / '.config/arch-blueprint/vaultwarden'
    state_dir = Path.home() / '.local/state/arch-blueprint/vaultwarden-tailscale'
    for directory in (config_dir, state_dir):
        if directory.is_symlink():
            raise RuntimeError('symlink config/state ditolak')
        directory.mkdir(mode=0o700, parents=True, exist_ok=True)
        directory.chmod(0o700)
    backup = Path(tempfile.mkdtemp(prefix='before-', dir=state_dir))
    (backup / 'serve.json').write_text(json.dumps(before) + '\n')
    env_file = config_dir / 'tailscale.env'
    if env_file.is_symlink():
        raise RuntimeError('symlink runtime env ditolak')
    if env_file.exists():
        shutil.copy2(env_file, backup / 'tailscale.env')
    environment = runtime_environment(env_file.read_text() if env_file.exists() else '', Path.home(), dns)
    # All values derive from validated native DNS; no tokens or peer inventories.
    with tempfile.NamedTemporaryFile(mode='w', dir=config_dir, prefix='.tailscale.', delete=False) as stream:
        stream.write(environment)
        staged = Path(stream.name)
    staged.chmod(0o600)
    staged.replace(env_file)

    # Retire only the known temporary localhost proxy; retain its volumes for rollback.
    legacy = run(['sudo', 'docker', 'ps', '-a', '--filter', 'name=^/arch-vaultwarden-caddy-1$',
                  '--format', '{{.Names}} {{.Label "com.docker.compose.project"}}'],
                 capture_output=True, text=True).stdout.strip()
    if legacy:
        if legacy != 'arch-vaultwarden-caddy-1 arch-vaultwarden':
            raise RuntimeError('Proxy Caddy existing bukan milik project ini; ditahan.')
        run(['sudo', 'docker', 'stop', 'arch-vaultwarden-caddy-1'])
    manage = repo / 'desired/host/zenbook/vaultwarden/manage.sh'
    run(['bash', str(manage), 'signup' if args.signup else 'up'])
    # Serve may open Tailscale's browser consent flow if HTTPS is not enabled yet.
    run(['sudo', 'tailscale', 'serve', '--bg', '--https=443', PROXY])
    after = read_json(['sudo', 'tailscale', 'serve', 'status', '--json'])
    guard_serve(after, dns, require_active=True)
    run(['curl', '--fail', '--silent', '--show-error', '--retry', '12',
         '--retry-delay', '2', 'https://' + dns + '/alive'])
    (state_dir / 'verified.json').write_text(json.dumps({
        'domain': dns, 'proxy': PROXY, 'funnel': False,
        'verified_utc': datetime.now(timezone.utc).isoformat()}) + '\n')
    print('\nVAULTWARDEN_TAILSCALE=PASS')
    print('SERVER_URL=https://' + dns)
    print('Gunakan Self-hosted pada client Bitwarden dengan SERVER_URL tersebut.')
    print('RECOVERY_SNAPSHOT=' + str(backup))


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, OSError, ValueError, subprocess.CalledProcessError) as exc:
        print('VAULTWARDEN_TAILSCALE=UNAVAILABLE: ' + str(exc), file=sys.stderr)
        sys.exit(1)
