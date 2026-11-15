#!/usr/bin/env python3
"""Rebuild the local-only MariaDB/phpMyAdmin stack on compatible personal Arch PCs."""

import argparse
import datetime
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

BASE = Path(__file__).resolve().parent
NGINX = Path('/etc/nginx/nginx.conf')
SNIPPET = Path('/etc/nginx/arch-blueprint-phpmyadmin.conf')
MARIA_CNF = Path('/etc/my.cnf.d/99-local-only.cnf')
PMA_CONFIG = Path('/etc/webapps/phpmyadmin/config.inc.php')
PHP_INI = Path('/etc/php/php.ini')
PHP_EXTENSIONS = ('mysqli', 'pdo_mysql', 'iconv')
DATA_DIR = Path('/var/lib/mysql')
MARIA_CONTENT = '[mysqld]\nbind-address=127.0.0.1\n'
INCLUDE = '        include /etc/nginx/arch-blueprint-phpmyadmin.conf;\n'

# Exact temporary block installed manually on this host on 2026-10-12.
# Only this recognized variant may be automatically adopted.
LEGACY = r'''        location = /phpmyadmin {
            return 301 /phpmyadmin/;
        }

        location /phpmyadmin/ {
            alias /usr/share/webapps/phpMyAdmin/;
            index index.php;
        }

        location ~ ^/phpmyadmin/(.+\.php)$ {
            alias /usr/share/webapps/phpMyAdmin/$1;
            fastcgi_pass unix:/run/php-fpm/php-fpm.sock;
            fastcgi_index index.php;
            include fastcgi_params;
            fastcgi_param SCRIPT_FILENAME /usr/share/webapps/phpMyAdmin/$1;
        }

        location ~ ^/phpmyadmin/(libraries|templates|setup)/ {
            deny all;
        }

'''


def fail(message):
    raise RuntimeError(message)


def run(*argv, check=True):
    return subprocess.run(argv, check=check, text=True, capture_output=True)


def nginx_desired(current):
    """Change only the proven single localhost dev server, not arbitrary vhosts."""
    active_servers = re.findall(r'(?m)^\s*server\s*\{', current)
    if len(active_servers) != 1:
        fail('nginx.conf must have exactly one active server; review vhosts manually')
    listens = re.findall(r'(?m)^\s*listen\s+([^;]+);', current)
    if len(listens) != 1 or listens[0].strip() not in ('80', '127.0.0.1:80'):
        fail('nginx listener differs from verified default single port 80 server')
    current = re.sub(r'(?m)^([ \t]*)listen\s+(?:80|127\.0\.0\.1:80);',
                     r'\g<1>listen 127.0.0.1:80;', current, count=1)
    if LEGACY in current:
        current = current.replace(LEGACY, '', 1)
    if INCLUDE not in current:
        if re.search(r'(?m)^\s*(?:location|include)\b[^\n]*phpmyadmin', current, re.I):
            fail('unknown pre-existing phpMyAdmin Nginx config; refuse to duplicate it')
        anchor = '        location / {\n'
        if current.count(anchor) != 1:
            fail('Nginx default location anchor missing or ambiguous')
        current = current.replace(anchor, INCLUDE + '\n' + anchor, 1)
    if current.count(INCLUDE) != 1:
        fail('duplicate managed Nginx include')
    return current


def phpmyadmin_desired(current):
    if not re.search(r"\['auth_type'\]\s*=\s*'cookie'\s*;", current):
        fail('phpMyAdmin auth_type is not cookie; refusing to change unknown config')
    pattern = r"(\['AllowNoPassword'\]\s*=\s*)(?:false|true)(\s*;)"
    if len(re.findall(pattern, current)) != 1:
        fail('phpMyAdmin AllowNoPassword setting missing or ambiguous')
    return re.sub(pattern, r'\g<1>true\2', current, count=1)


def php_ini_desired(current):
    """Enable phpMyAdmin's required extensions on stock Arch PHP."""
    for name in PHP_EXTENSIONS:
        active = re.compile(
            rf'(?m)^[ \t]*extension[ \t]*=[ \t]*{name}(?:\.so)?[ \t]*(?:;[^\n]*)?$'
        )
        if len(active.findall(current)) > 1:
            fail(f'duplicate enabled PHP extension: {name}')
        if active.search(current):
            continue
        disabled = re.compile(
            rf'(?m)^([ \t]*);[ \t]*(extension[ \t]*=[ \t]*{name}(?:\.so)?)([ \t]*(?:;[^\n]*)?)$'
        )
        matches = list(disabled.finditer(current))
        if len(matches) == 1:
            current = disabled.sub(
                lambda m: m.group(1) + m.group(2) + m.group(3), current, count=1
            )
        else:
            # Stock php.ini also documents extension syntax in commented examples.
            # With multiple disabled lines, preserve them and add one active directive.
            current = current.rstrip('\n') + f'\nextension={name}\n'
    return current


def write_if_changed(path, desired):
    if path.is_symlink():
        fail(f'write target is symlink, refusing: {path}')
    old = path.read_text() if path.exists() else None
    if old == desired:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    if old is not None:
        suffix = datetime.datetime.now().strftime('%Y%m%d%H%M%S')
        backup = path.with_name(path.name + f'.bak-blueprint-{suffix}')
        if backup.exists():
            fail(f'backup already exists: {backup}')
        shutil.copy2(path, backup)
        print(f'BACKUP={backup}')
    fd, name = tempfile.mkstemp(prefix='.arch-blueprint-', dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as file:
            file.write(desired)
        if old is not None:
            shutil.copymode(path, name)
        else:
            os.chmod(name, 0o644)
        os.replace(name, path)
    finally:
        if os.path.exists(name):
            os.unlink(name)
    print(f'UPDATED={path}')
    return True


def listener_only_loopback(port):
    output = run('/usr/bin/ss', '-lntH', '(', 'sport', '=', f':{port}', ')').stdout
    addresses = [line.split()[3] for line in output.splitlines() if line.strip()]
    if not addresses or any(addr != f'127.0.0.1:{port}' for addr in addresses):
        fail(f'port {port} is not exclusively on 127.0.0.1: {addresses}')


def init_if_empty():
    if (DATA_DIR / 'mysql').is_dir():
        return
    if DATA_DIR.exists() and any(DATA_DIR.iterdir()):
        fail(f'{DATA_DIR} not initialized but nonempty: manual recovery required')
    run('mariadb-install-db', '--user=mysql', '--basedir=/usr', '--datadir=/var/lib/mysql')
    print('MARIADB_INITIALIZED=PASS')


def enable_local_root_passwordless():
    check = run('mariadb', '--no-defaults', '-h', '127.0.0.1', '-u', 'root',
                '-NBe', 'SELECT CURRENT_USER()', check=False)
    if check.returncode == 0:
        return
    # mysql.user may mask auth_or alternatives. Inspect the complete record
    # so an existing root password is never silently replaced.
    raw = run('mariadb', '--no-defaults', '-NBe',
              "SELECT Priv FROM mysql.global_priv WHERE User='root' AND Host='localhost'").stdout.strip()
    try:
        privilege = json.loads(raw)
    except (json.JSONDecodeError, TypeError) as error:
        fail(f'unrecognized root privilege record: {error}')
    if not isinstance(privilege, dict) or privilege.get('plugin') not in (
        'unix_socket', 'mysql_native_password'
    ):
        fail('unknown MariaDB root authentication policy')
    alternatives = privilege.get('auth_or', [])
    if not isinstance(alternatives, list) or any(not isinstance(x, dict) for x in alternatives):
        fail('unknown MariaDB root authentication alternatives')
    records = [privilege, *alternatives]
    if any(x.get('authentication_string') not in (None, '', 'invalid') for x in records):
        fail('root already has a credential; refusing to overwrite it')
    run('mariadb', '--no-defaults', '-e',
        "ALTER USER 'root'@'localhost' IDENTIFIED VIA mysql_native_password USING PASSWORD('')")
    print('LOCAL_ROOT_PASSWORDLESS=CONFIGURED')


def verify():
    for path in (NGINX, SNIPPET, MARIA_CNF, PMA_CONFIG, PHP_INI):
        if not path.is_file():
            fail(f'missing configuration: {path}')
    if nginx_desired(NGINX.read_text()) != NGINX.read_text():
        fail('nginx.conf differs from expected local-only intent')
    if SNIPPET.read_text() != (BASE / 'phpmyadmin.nginx.conf').read_text():
        fail('managed phpMyAdmin Nginx locations differ')
    if MARIA_CNF.read_text() != MARIA_CONTENT:
        fail('MariaDB bind config differs')
    if phpmyadmin_desired(PMA_CONFIG.read_text()) != PMA_CONFIG.read_text():
        fail('phpMyAdmin passwordless cookie policy differs')
    if php_ini_desired(PHP_INI.read_text()) != PHP_INI.read_text():
        fail('PHP MariaDB extensions are not configured')
    php_modules = set(run('php', '-m').stdout.lower().splitlines())
    missing_modules = set(PHP_EXTENSIONS) - php_modules
    if missing_modules:
        fail('required PHP modules are not available: ' + ', '.join(sorted(missing_modules)))

    defaults = run('my_print_defaults', 'mysqld').stdout.splitlines()
    binds = [x for x in defaults if x.startswith('--bind-address=')]
    if not binds or binds[-1] != '--bind-address=127.0.0.1':
        fail('effective MariaDB bind-address configuration is not localhost')
    listener_only_loopback(3306)
    listener_only_loopback(80)
    run('mariadb', '--no-defaults', '-h', '127.0.0.1', '-u', 'root',
        '-NBe', 'SELECT CURRENT_USER()')
    page = run('curl', '-fsS', '--max-time', '8', 'http://127.0.0.1/phpmyadmin/').stdout
    if '<!doctype html>' not in page.lower() or 'phpmyadmin' not in page.lower():
        fail('phpMyAdmin HTML login page proof failed')
    response = run('curl', '-sS', '-o', '/dev/null', '-w', '%{http_code}',
                   'http://127.0.0.1/phpmyadmin/config.inc.php').stdout.strip()
    if response not in ('403', '404'):
        fail(f'phpMyAdmin sensitive config exposed: HTTP {response}')
    print('LOCAL_DEV_DB_WEB=PASS')


def apply():
    if os.geteuid() != 0:
        fail('apply requires sudo')
    for path in (NGINX, PMA_CONFIG, PHP_INI, BASE / 'phpmyadmin.nginx.conf'):
        if not path.is_file():
            fail(f'missing required installed/canonical file: {path}')
    desired_nginx = nginx_desired(NGINX.read_text())
    desired_pma = phpmyadmin_desired(PMA_CONFIG.read_text())
    desired_php = php_ini_desired(PHP_INI.read_text())
    if MARIA_CNF.exists() and MARIA_CNF.read_text() != MARIA_CONTENT:
        fail('MariaDB local-only drop-in differs; review before replacing')
    init_if_empty()
    changed_db = write_if_changed(MARIA_CNF, MARIA_CONTENT)
    run('systemctl', 'restart' if changed_db else 'start', 'mariadb')
    listener_only_loopback(3306)
    # Check/create the approved blank root login *before* mutating the web stack.
    # Existing protected accounts stop the apply at this boundary.
    enable_local_root_passwordless()
    changed_php = write_if_changed(PHP_INI, desired_php)
    changed_nginx = write_if_changed(SNIPPET, (BASE / 'phpmyadmin.nginx.conf').read_text())
    changed_nginx |= write_if_changed(NGINX, desired_nginx)
    try:
        run('nginx', '-t')
    except subprocess.CalledProcessError as error:
        fail(f'NGINX_TEST=FAIL: {error.stderr}')
    run('systemctl', 'restart' if changed_php else 'start', 'php-fpm')
    # Restart, not reload: previous wildcard listener survived reload on 2026-10-12.
    run('systemctl', 'restart' if changed_nginx else 'start', 'nginx')
    listener_only_loopback(80)
    # Allow blank cookie logins only after both network listeners are local-only.
    write_if_changed(PMA_CONFIG, desired_pma)
    verify()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('apply', 'verify'))
    args = parser.parse_args()
    try:
        if args.action == 'apply':
            apply()
        else:
            verify()
    except (RuntimeError, OSError, subprocess.CalledProcessError) as error:
        print(f'LOCAL_DEV_DB_WEB=FAIL: {error}', file=sys.stderr)
        sys.exit(1)


if __name__ == '__main__':
    main()
