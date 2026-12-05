#!/usr/bin/env python3
"""Mock-only tests for Copilot+S unified dev stack controls (R2).

Verifies:
- ON starts MariaDB/PHP-FPM/Nginx via maria start + PostgreSQL.
- OFF stops user dev sessions, non-Vaultwarden dev containers via `docker stop`
  (never `down`, `down -v`, `rm`, `prune`), maria stop, and ~/bin/auth off.
- Docker daemon and arch-vaultwarden-vaultwarden-1 remain untouched.
- Restart=unless-stopped dev containers (e.g. mustaqbal-school-local-mysql-1)
  are explicitly stopped with `docker stop`.
- ~/bin/auth PostgreSQL client guard is preserved without duplicating SQL logic.
"""
import contextlib
import importlib.machinery
import importlib.util
import io
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

REPO = Path(__file__).resolve().parents[1]
SHORTCUT_PATH = REPO / 'desired/host/zenbook/bin/zenbook-shortcut'


def load_shortcut():
    loader = importlib.machinery.SourceFileLoader('zenbook_shortcut_dev', str(SHORTCUT_PATH))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class DevStackControlsTests(unittest.TestCase):
    def setUp(self):
        self.mod = load_shortcut()
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)
        for rel in ('bin/auth', 'bin/project/school', '.local/bin/idn'):
            p = self.home / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text('#!/bin/sh\nexit 0\n')
            p.chmod(0o755)
        self.auth_root = self.home / 'projects/idn/idn-one-erp-auth-mvp'
        self.auth_root.mkdir(parents=True)
        self.erp_root = self.home / 'projects/idn/idn-one-erp'
        self.erp_root.mkdir(parents=True)

    def test_vaultwarden_container_is_excluded_from_dev_state(self):
        def fake_call(*args, query=False, limit=None, cwd=None):
            if args[0] == 'systemctl' and '--user' not in args:
                unit = args[2]
                return 'active' if unit == 'docker.service' else 'inactive'
            if args[:2] == ('systemctl', '--user'):
                return ''
            if args[:4] == ('sudo', '-n', 'docker', 'ps'):
                return 'arch-vaultwarden-vaultwarden-1\tarch-vaultwarden\n'
            raise AssertionError(args)

        with patch.object(self.mod, 'call', side_effect=fake_call):
            self.assertEqual(self.mod.dev_running_containers(), [])
            self.assertFalse(self.mod.dev_stack_active())

    def test_copilot_s_on_starts_maria_and_postgresql(self):
        sys_units = {
            'mariadb.service': 'inactive',
            'php-fpm.service': 'inactive',
            'nginx.service': 'inactive',
            'postgresql.service': 'inactive',
            'docker.service': 'active',
        }
        calls = []
        notes = []

        def fake_call(*args, query=False, limit=None, cwd=None):
            calls.append((tuple(str(a) for a in args), cwd))
            if args[0] == 'systemctl' and '--user' not in args and args[1] == 'show':
                return sys_units[args[2]]
            if args[:2] == ('systemctl', '--user'):
                return ''
            if args[:4] == ('sudo', '-n', 'docker', 'ps'):
                return 'arch-vaultwarden-vaultwarden-1\tarch-vaultwarden\n'
            if Path(args[0]).name == 'maria' and args[1:] == ('start',):
                for u in ('mariadb.service', 'php-fpm.service', 'nginx.service'):
                    sys_units[u] = 'active'
                return 'STACK_START=PASS'
            if args == ('sudo', '-n', 'systemctl', 'start', 'postgresql.service'):
                sys_units['postgresql.service'] = 'active'
                return ''
            raise AssertionError(args)

        with patch.object(self.mod, 'call', side_effect=fake_call), \
                patch.object(self.mod, 'notify', side_effect=notes.append), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            self.mod.toggle('server')

        self.assertTrue(all(sys_units[u] == 'active' for u in self.mod.DEV_SYSTEM_UNITS))
        self.assertIn('Dev stack ON', out.getvalue())
        self.assertEqual(len(notes), 1)
        # Never starts/stops Docker or Vaultwarden
        for argv, _ in calls:
            self.assertNotIn('docker.service', argv[2:] if 'stop' in argv else ())

    def test_copilot_s_off_stops_all_dev_services_and_containers_without_touching_vault(self):
        sys_units = {
            'mariadb.service': 'active',
            'php-fpm.service': 'active',
            'nginx.service': 'active',
            'postgresql.service': 'active',
            'docker.service': 'active',
        }
        user_units = {
            'mustaqbal-school-web.service',
            'idn-erp-2f503dd828522b59-web.service',
            'idn-auth-web.service',
            'idn-auth-queue.service',
            'idn-auth-vite.service',
            'blueprint-copilot.service',  # non-dev, must never be stopped
        }
        containers = {
            'arch-vaultwarden-vaultwarden-1': 'arch-vaultwarden',
            'mustaqbal-school-local-mysql-1': 'mustaqbal-school-local',
            'idn-erp-2f503dd828522b59-minio-1': 'idn-erp-2f503dd828522b59',
            'idn-auth-mvp-redis-cache-1': 'idn-auth-mvp',
            'idn-automation-n8n-1': 'idn-automation',
        }
        calls = []

        def fake_call(*args, query=False, limit=None, cwd=None):
            argv = tuple(str(a) for a in args)
            calls.append((argv, str(cwd) if cwd else None))
            if argv[0] == 'systemctl' and '--user' not in argv and argv[1] == 'show':
                return sys_units[argv[2]]
            if argv[:3] == ('systemctl', '--user', 'list-units'):
                return '\n'.join(f'{u} loaded active running desc' for u in sorted(user_units))
            if argv[:3] == ('systemctl', '--user', 'show') and argv[3] == 'idn-erp-2f503dd828522b59-web.service':
                return str(self.erp_root)
            if argv[:4] == ('sudo', '-n', 'docker', 'ps'):
                return '\n'.join(f'{k}\t{v}' for k, v in containers.items())
            if Path(argv[0]).name == 'school' and argv[1:] == ('off',):
                user_units.discard('mustaqbal-school-web.service')
                # Simulate mysql still needing explicit docker stop or stopped by school
                return ''
            if Path(argv[0]).name == 'idn' and argv[1:] == ('off',):
                self.assertEqual(str(cwd), str(self.erp_root))
                user_units.discard('idn-erp-2f503dd828522b59-web.service')
                containers.pop('idn-erp-2f503dd828522b59-minio-1', None)
                return ''
            if argv[:4] == ('sudo', '-n', 'docker', 'stop'):
                for name in argv[4:]:
                    self.assertNotEqual(name, 'arch-vaultwarden-vaultwarden-1')
                    containers.pop(name, None)
                return ''
            if Path(argv[0]).name == 'maria' and argv[1:] == ('stop',):
                for u in ('mariadb.service', 'php-fpm.service', 'nginx.service'):
                    sys_units[u] = 'inactive'
                return 'STACK_STOP=PASS'
            if Path(argv[0]).name == 'auth' and argv[1:] == ('off',):
                self.assertEqual(str(cwd), str(self.auth_root))
                for u in ('idn-auth-web.service', 'idn-auth-queue.service', 'idn-auth-vite.service'):
                    user_units.discard(u)
                containers.pop('idn-auth-mvp-redis-cache-1', None)
                sys_units['postgresql.service'] = 'inactive'
                return 'AUTH STOPPED'
            raise AssertionError((argv, cwd))

        with patch.object(self.mod.Path, 'home', return_value=self.home), \
                patch.object(self.mod, 'call', side_effect=fake_call), \
                patch.object(self.mod, 'notify'), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            self.mod.toggle('server')

        # Vaultwarden container and Docker daemon remain active!
        self.assertEqual(containers, {'arch-vaultwarden-vaultwarden-1': 'arch-vaultwarden'})
        self.assertEqual(sys_units['docker.service'], 'active')
        self.assertIn('blueprint-copilot.service', user_units)
        self.assertEqual(sys_units['mariadb.service'], 'inactive')
        self.assertEqual(sys_units['postgresql.service'], 'inactive')
        self.assertIn('Dev stack OFF', out.getvalue())

        # Forbidden commands must NEVER appear
        for argv, _ in calls:
            joined = ' '.join(argv)
            self.assertNotIn(' down', joined)
            self.assertNotIn(' prune', joined)
            self.assertNotIn(' docker rm', joined)
            self.assertNotIn('arch-vaultwarden-vaultwarden-1', joined)
            self.assertNotIn('stop docker', joined)

        # Explicit docker stop was called on unless-stopped dev container
        docker_stops = [argv[4:] for argv, _ in calls if argv[:4] == ('sudo', '-n', 'docker', 'stop')]
        stopped_names = [n for batch in docker_stops for n in batch]
        self.assertIn('mustaqbal-school-local-mysql-1', stopped_names)
        self.assertIn('idn-automation-n8n-1', stopped_names)

    def test_copilot_s_off_preserves_auth_postgresql_client_guard(self):
        sys_units = {
            'mariadb.service': 'active',
            'php-fpm.service': 'active',
            'nginx.service': 'active',
            'postgresql.service': 'active',
            'docker.service': 'active',
        }
        containers = {'arch-vaultwarden-vaultwarden-1': 'arch-vaultwarden'}

        def fake_call(*args, query=False, limit=None, cwd=None):
            argv = tuple(str(a) for a in args)
            if argv[0] == 'systemctl' and '--user' not in argv and argv[1] == 'show':
                return sys_units[argv[2]]
            if argv[:3] == ('systemctl', '--user', 'list-units'):
                return ''
            if argv[:4] == ('sudo', '-n', 'docker', 'ps'):
                return 'arch-vaultwarden-vaultwarden-1\tarch-vaultwarden\n'
            if Path(argv[0]).name == 'maria' and argv[1:] == ('stop',):
                for u in ('mariadb.service', 'php-fpm.service', 'nginx.service'):
                    sys_units[u] = 'inactive'
                return 'STACK_STOP=PASS'
            if Path(argv[0]).name == 'auth' and argv[1:] == ('off',):
                raise self.mod.Unavailable('ERROR: PostgreSQL masih memiliki koneksi client. Tidak dihentikan.')
            raise AssertionError((argv, cwd))

        with patch.object(self.mod.Path, 'home', return_value=self.home), \
                patch.object(self.mod, 'call', side_effect=fake_call), \
                patch.object(self.mod, 'notify'):
            with self.assertRaisesRegex(self.mod.Unavailable, 'PostgreSQL tetap aktif.*koneksi client'):
                self.mod.toggle('server')

        # MariaDB stopped cleanly, PostgreSQL protected by auth guard
        self.assertEqual(sys_units['mariadb.service'], 'inactive')
        self.assertEqual(sys_units['postgresql.service'], 'active')
        self.assertEqual(containers, {'arch-vaultwarden-vaultwarden-1': 'arch-vaultwarden'})

    def test_copilot_s_off_fails_closed_without_auth_script(self):
        (self.home / 'bin/auth').unlink()
        sys_units = {
            'mariadb.service': 'inactive',
            'php-fpm.service': 'inactive',
            'nginx.service': 'inactive',
            'postgresql.service': 'active',
            'docker.service': 'inactive',
        }

        def fake_call(*args, query=False, limit=None, cwd=None):
            argv = tuple(str(a) for a in args)
            if argv[0] == 'systemctl' and '--user' not in argv and argv[1] == 'show':
                return sys_units[argv[2]]
            if argv[:3] == ('systemctl', '--user', 'list-units'):
                return ''
            raise AssertionError((argv, cwd))

        with patch.object(self.mod.Path, 'home', return_value=self.home), \
                patch.object(self.mod, 'call', side_effect=fake_call), \
                patch.object(self.mod, 'notify'):
            with self.assertRaisesRegex(self.mod.Unavailable, 'auth tidak ditemukan'):
                self.mod.toggle('server')
        self.assertEqual(sys_units['postgresql.service'], 'active')


if __name__ == '__main__':
    unittest.main(verbosity=2)
