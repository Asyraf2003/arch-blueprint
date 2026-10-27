"""Guest ownership must not depend on operator glob access to a private home."""
from pathlib import Path
import tempfile
import unittest

from test_installer_contract import post, shell


class GuestOwnership(unittest.TestCase):
    def invoke(self, fail_chown=False):
        with tempfile.TemporaryDirectory(prefix='guest-owner-') as temporary:
            log = Path(temporary) / 'calls'
            result = shell(post(f'''
LOG={str(log)!r}
# Model the native non-expanding private-home glob without touching host users.
set -f
sudo() {{
    local arg
    for arg in "$@"; do
        [[ $arg != *'*'* ]] || return 49
    done
    printf '%s\\n' "$*" >> "$LOG"
    if [[ $1 == tee ]]; then cat >/dev/null; fi
    if [[ $1 == chown && {1 if fail_chown else 0} == 1 ]]; then return 73; fi
    return 0
}}
done_step() {{ printf 'RECEIPT=%s\\n' "$1"; }}
guest_session
'''))
            return result, log.read_text()

    def test_exact_owned_paths_are_passed_after_privilege_boundary(self):
        result, calls = self.invoke()
        self.assertEqual(result.returncode, 0, result.stderr)
        paths = ('/home/guest/.xinitrc /home/guest/.bash_profile '
                 '/home/guest/.config/openbox/rc.xml /home/guest/.config/openbox/autostart')
        self.assertIn('chown guest:guest ' + paths, calls)
        self.assertIn('chmod 0644 ' + paths, calls)
        self.assertIn('chmod 0700 /home/guest', calls)
        self.assertIn('RECEIPT=guest', result.stdout)

    def test_native_ownership_failure_cannot_record_guest_success(self):
        result, _ = self.invoke(fail_chown=True)
        self.assertEqual(result.returncode, 73)
        self.assertNotIn('RECEIPT=guest', result.stdout)


if __name__ == '__main__':
    unittest.main()
