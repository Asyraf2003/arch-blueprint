"""Pure, non-root regression tests for local phpMyAdmin reconstruction."""
import importlib.util
from pathlib import Path
import unittest

RECONCILER = Path(__file__).resolve().parents[1] / 'desired/host/zenbook/dev-db/reconcile.py'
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

    def test_sensitive_nginx_denials_come_before_php(self):
        snippet = (RECONCILER.parent / 'phpmyadmin.nginx.conf').read_text()
        self.assertLess(snippet.index('(?:setup|libraries|templates'), snippet.index('(.+\\.php)$'))
        self.assertIn('deny all;', snippet)


if __name__ == '__main__':
    unittest.main()
