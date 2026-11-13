"""Guard private Serve ownership and the native-derived server URL without a tailnet."""
import importlib.util
from pathlib import Path
import unittest

SOURCE = Path(__file__).resolve().parents[1] / 'scripts/setup-vaultwarden-tailscale.py'
spec = importlib.util.spec_from_file_location('vaultwarden_tailscale', SOURCE)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class TailscaleBoundary(unittest.TestCase):
    dns = 'zenbook.example.ts.net'

    def owned(self):
        return {'TCP': {'443': {'HTTPS': True}},
                'Web': {self.dns + ':443': {'Handlers': {'/': {'Proxy': module.PROXY}}}}}

    def test_native_dns_is_used_including_duplicate_node_suffix(self):
        self.assertEqual(module.node_domain({'BackendState': 'Running', 'Self':
                         {'DNSName': 'zenbook-1.example.ts.net.'}}), 'zenbook-1.example.ts.net')

    def test_missing_login_or_invalid_dns_never_generates_a_domain(self):
        for value in ({'BackendState': 'NeedsLogin'}, {'BackendState': 'Running'},
                      {'BackendState': 'Running', 'Self': {'DNSName': 'evil.example.com'}}):
            with self.assertRaises(RuntimeError):
                module.node_domain(value)

    def test_only_empty_or_exact_owned_proxy_is_accepted(self):
        module.guard_serve({}, self.dns)
        module.guard_serve(self.owned(), self.dns, require_active=True)
        with self.assertRaises(RuntimeError):
            module.guard_serve({}, self.dns, require_active=True)

    def test_public_funnel_is_refused(self):
        value = self.owned()
        value['AllowFunnel'] = {self.dns + ':443': True}
        with self.assertRaises(RuntimeError):
            module.guard_serve(value, self.dns)

    def test_other_routes_or_ports_are_never_taken_over(self):
        value = self.owned()
        value['Web'][self.dns + ':443']['Handlers']['/other'] = {'Proxy': 'http://127.0.0.1:9000'}
        with self.assertRaises(RuntimeError):
            module.guard_serve(value, self.dns)

    def test_tailscale_retry_preserves_restored_data_selection(self):
        home = Path('/home/example')
        image = 'vaultwarden/server@sha256:efb3cde962015fcc036b2ea625242248611943b27212ebf4392841fb30fad055'
        prior = 'VAULTWARDEN_DOMAIN=https://old.example.ts.net\nVAULTWARDEN_DATA_DIR=/home/example/projects/infrastructure/vaultwarden/data\nVAULTWARDEN_IMAGE=' + image + '\n'
        actual = module.runtime_environment(prior, home, self.dns)
        self.assertIn('VAULTWARDEN_DATA_DIR=/home/example/projects/infrastructure/vaultwarden/data\n', actual)
        self.assertIn('VAULTWARDEN_DOMAIN=https://' + self.dns, actual)
        self.assertIn('VAULTWARDEN_IMAGE=' + image, actual)

    def test_unknown_data_or_runtime_fields_are_refused(self):
        for prior in ('VAULTWARDEN_DATA_DIR=/some/foreign/database\n', 'VAULTWARDEN_DATA_DIR=/home/example/vaultwarden-data\n', 'TOKEN=unreviewed\n'):
            with self.assertRaises(RuntimeError):
                module.runtime_environment(prior, Path('/home/example'), self.dns)
        value = self.owned()
        value['TCP']['8443'] = {'HTTPS': True}
        with self.assertRaises(RuntimeError):
            module.guard_serve(value, self.dns)


if __name__ == '__main__':
    unittest.main()
