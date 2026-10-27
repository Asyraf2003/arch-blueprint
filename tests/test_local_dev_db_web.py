"""Pure, non-root regression tests for local phpMyAdmin reconstruction."""
import importlib.util
from pathlib import Path
import unittest

RECONCILER = Path(__file__).resolve().parents[1] / 'desired/portable/dev-db/reconcile.py'
spec = importlib.util.spec_from_file_location('local_dev_db_web', RECONCILER)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)

NGINX_STOCK = '''http {
    server {
        listen       80;
        server_name  localhost;
        location / {
            root /usr/share/nginx/html;
        }
    }
    #server {
    #    listen 8000;
    #}
}
'''
PMA_STOCK = "<?php\n$cfg['Servers'][$i]['auth_type'] = 'cookie';\n$cfg['Servers'][$i]['AllowNoPassword'] = false;\n"


class LocalDevDbWebTests(unittest.TestCase):
    def test_default_nginx_becomes_local_and_idempotent(self):
        updated = mod.nginx_desired(NGINX_STOCK)
        self.assertIn('listen 127.0.0.1:80;', updated)
        self.assertEqual(updated.count('include /etc/nginx/arch-blueprint-phpmyadmin.conf;'), 1)
        self.assertEqual(mod.nginx_desired(updated), updated)

    def test_legacy_manual_phpmyadmin_block_is_adopted(self):
        original = NGINX_STOCK.replace('        location / {', mod.LEGACY + '        location / {')
        updated = mod.nginx_desired(original)
        self.assertNotIn('location ~ ^/phpmyadmin/(.+\\.php)$', updated)
        self.assertEqual(mod.nginx_desired(updated), updated)

    def test_unknown_existing_routing_fails_closed(self):
        altered = NGINX_STOCK.replace('        location / {', '        location /phpmyadmin/ { root /tmp; }\n        location / {')
        with self.assertRaises(RuntimeError):
            mod.nginx_desired(altered)

    def test_external_listener_fails_closed(self):
        with self.assertRaises(RuntimeError):
            mod.nginx_desired(NGINX_STOCK.replace('listen       80;', 'listen 0.0.0.0:80;'))

    def test_multiple_servers_fail_closed(self):
        with self.assertRaises(RuntimeError):
            mod.nginx_desired(NGINX_STOCK.replace('    #server {', '    server {'))

    def test_pma_cookie_policy_idempotent(self):
        updated = mod.phpmyadmin_desired(PMA_STOCK)
        self.assertIn("['AllowNoPassword'] = true;", updated)
        self.assertEqual(mod.phpmyadmin_desired(updated), updated)

    def test_non_cookie_auth_fails_closed(self):
        with self.assertRaises(RuntimeError):
            mod.phpmyadmin_desired(PMA_STOCK.replace("'cookie'", "'config'"))

    def test_php_ini_enables_arch_defaults_idempotently(self):
        stock = ';extension=mysqli\n;extension=pdo_mysql\n;extension=iconv\n'
        expected = 'extension=mysqli\nextension=pdo_mysql\nextension=iconv\n'
        self.assertEqual(mod.php_ini_desired(stock), expected)
        self.assertEqual(mod.php_ini_desired(expected), expected)

    def test_php_ini_adds_missing_extensions_without_duplicates(self):
        result = mod.php_ini_desired('[PHP]\n')
        self.assertEqual(result.count('extension=mysqli'), 1)
        self.assertEqual(result.count('extension=pdo_mysql'), 1)
        self.assertEqual(result.count('extension=iconv'), 1)

    def test_php_ini_preserves_already_enabled_mysql(self):
        configured = 'extension=mysqli.so\n;extension=pdo_mysql\n'
        result = mod.php_ini_desired(configured)
        self.assertIn('extension=mysqli.so', result)
        self.assertIn('extension=pdo_mysql', result)
        self.assertEqual(mod.php_ini_desired(result), result)

    def test_php_ini_refuses_ambiguous_mysqli(self):
        with self.assertRaises(RuntimeError):
            mod.php_ini_desired('extension=mysqli\nextension=mysqli\n;extension=pdo_mysql\n')

    def test_php_ini_repeated_disabled_examples_enable_only_one_directive(self):
        import re
        stock = ('; Example extensions\n;extension=mysqli\n'
                 '; Native extensions\n;extension=mysqli\n;extension=pdo_mysql\n')
        result = mod.php_ini_desired(stock)
        self.assertEqual(len(re.findall(r'(?m)^extension=mysqli$', result)), 1)
        self.assertEqual(len(re.findall(r'(?m)^;extension=mysqli$', result)), 1)
        self.assertIn('; Native extensions\n;extension=mysqli\n', result)
        self.assertEqual(mod.php_ini_desired(result), result)

    def test_stock_disabled_iconv_is_enabled_without_changing_other_extensions(self):
        stock = 'extension=mysqli\nextension=pdo_mysql\n;extension=iconv\n;extension=pgsql\n'
        result = mod.php_ini_desired(stock)
        self.assertIn('\nextension=iconv\n', result)
        self.assertIn('\n;extension=pgsql\n', result)
        self.assertEqual(mod.php_ini_desired(result), result)

    def test_portable_package_manifest_covers_clean_arch(self):
        packages = (RECONCILER.parent / 'packages.txt').read_text().splitlines()
        self.assertTrue({'mariadb', 'nginx', 'php', 'php-fpm', 'phpmyadmin',
                         'python', 'curl', 'iproute2'} <= set(packages))

    def test_legacy_zenbook_entrypoint_delegates_to_portable(self):
        repo = RECONCILER.parents[3]
        old = (repo / 'desired/host/zenbook/dev-db/reconcile.py').read_text()
        self.assertIn("portable/dev-db/reconcile.py", old)

    def test_existing_root_credential_must_not_be_overwritten(self):
        from types import SimpleNamespace
        from unittest.mock import patch
        responses = [
            SimpleNamespace(returncode=1, stdout=''),
            SimpleNamespace(returncode=0, stdout='{"plugin":"mysql_native_password","authentication_string":"secretHash"}\n'),
        ]
        with patch.object(mod, 'run', side_effect=responses) as command:
            with self.assertRaises(RuntimeError):
                mod.enable_local_root_passwordless()
            self.assertEqual(command.call_count, 2)

    def test_root_already_passwordless_is_not_modified(self):
        from types import SimpleNamespace
        from unittest.mock import patch
        with patch.object(mod, 'run',
                          return_value=SimpleNamespace(returncode=0, stdout='root@localhost\n')) as command:
            mod.enable_local_root_passwordless()
            self.assertEqual(command.call_count, 1)

    def test_existing_mariadb_root_policy_checked_before_web_mutation(self):
        apply_source = RECONCILER.read_text().split('def apply():', 1)[1].split('def main():', 1)[0]
        self.assertLess(apply_source.index('enable_local_root_passwordless()'),
                        apply_source.index('write_if_changed(SNIPPET'))

    def test_sensitive_nginx_denials_come_before_php(self):
        snippet = (RECONCILER.parent / 'phpmyadmin.nginx.conf').read_text()
        self.assertLess(snippet.index('(?:setup|libraries|templates'), snippet.index('(.+\\.php)$'))
        self.assertIn('deny all;', snippet)


if __name__ == '__main__':
    unittest.main()
