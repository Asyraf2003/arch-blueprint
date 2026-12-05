#!/usr/bin/env python3
"""Safe CLI/shell tests: every provider is a temporary mock, including update-pc.

Run: python3 tests/test-zenbook-cli.py
No live hardware, user configuration, Git operation, pilot apply or receipt writes.
"""

import json
import os
from pathlib import Path
import shlex
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest


REPO = Path(__file__).resolve().parents[1]
BIN = REPO / "desired/host/zenbook/bin"
BASHRC = REPO / "desired/host/zenbook/bash/bashrc"
BASH = shutil.which("bash")
AUDIO = {"vol": "@DEFAULT_AUDIO_SINK@", "mic": "@DEFAULT_AUDIO_SOURCE@"}
CONTROLS = (*AUDIO, "light")

# An isolated PATH contains only Bash and these mocks. No fallback to real tools.
MOCK = r'''
import json
import os
from pathlib import Path
import sys

name = Path(sys.argv[0]).name
args = sys.argv[1:]
with open(os.environ["MOCK_LOG"], "a") as log:
    log.write(json.dumps({"tool": name, "args": args,
                          "lc_time": os.environ.get("LC_TIME")}) + "\n")
if os.environ.get("MOCK_EXIT"):
    print("ERROR: mock provider unavailable", file=sys.stderr)
    sys.exit(int(os.environ["MOCK_EXIT"]))
if name in ("wpctl", "brightnessctl"):
    path = Path(os.environ["MOCK_STATE"])
    state = json.loads(path.read_text())
    if name == "wpctl":
        operation = args[0]
        if operation == "set-volume":
            limit = args.index("-l")
            assert args[limit + 1] == "1.0"
            node, percent = args[-2:]
            assert percent.endswith("%") and 0 <= int(percent[:-1]) <= 100
            state["audio"][node]["volume"] = int(percent[:-1])
        elif operation == "set-mute":
            node, value = args[1:]
            assert value in ("0", "1")
            state["audio"][node]["muted"] = value == "1"
        elif operation == "get-volume":
            audio = state["audio"][args[1]]
            print(f'Volume: {audio["volume"] / 100:.2f}' +
                  (" [MUTED]" if audio["muted"] else ""))
            sys.exit(0)
        else:
            raise AssertionError(args)
    else:
        assert args[:2] == ["-d", "amdgpu_bl1"]
        if args[2:] == ["info"]:
            print(f"Device 'amdgpu_bl1': Current brightness: "
                  f'{state["brightness"]} ({state["brightness"]}%)')
            sys.exit(0)
        assert args[2:4] == ["--min-value=0", "set"]
        assert args[4].endswith("%") and 0 <= int(args[4][:-1]) <= 100
        state["brightness"] = int(args[4][:-1])
    path.write_text(json.dumps(state))
elif name == "zoxide":
    assert args == ["init", "bash"]
    print("export MOCK_ZOXIDE_READY=1")
elif name == "fzf":
    assert args == ["--bash"]
    print("export MOCK_FZF_READY=1")
elif name in ("git", "github-audit", "update-pc", "date"):
    pass
else:
    raise AssertionError(name)
'''


class MockEnvironment(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="zenbook-cli-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.home = self.root / "home"
        self.tools = self.root / "mock-bin"
        self.tools.mkdir()
        (self.tools / "bash").symlink_to(BASH)
        (self.home / "bin").mkdir(parents=True)
        (self.home / ".local/bin").mkdir(parents=True)
        self.log = self.root / "calls.jsonl"
        self.state = self.root / "state.json"
        self.state.write_text(json.dumps({
            "audio": {node: {"volume": 50, "muted": False} for node in AUDIO.values()},
            "brightness": 50,
        }))
        self.env = {
            "HOME": str(self.home), "PATH": str(self.tools),
            "XDG_RUNTIME_DIR": str(self.root / "runtime"),
            "TERM": "dumb", "LC_ALL": "C",
            "MOCK_LOG": str(self.log), "MOCK_STATE": str(self.state),
        }
        for name in ("wpctl", "brightnessctl", "git", "date", "zoxide", "fzf"):
            self.write_mock(self.tools / name)
        self.write_mock(self.home / "bin/update-pc")
        self.write_mock(self.home / ".local/bin/github-audit")
        # Operator shell configuration may source non-executable companion files.
        for source in BIN.glob('*.bash'):
            shutil.copy2(source, self.home / 'bin' / source.name)

    def write_mock(self, path):
        path.write_text(f"#!{sys.executable}\n" + MOCK)
        path.chmod(0o755)

    def calls(self):
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def run_control(self, name, *args, env=None):
        return subprocess.run([str(BIN / name), *args], env=env or self.env,
                              text=True, capture_output=True, timeout=10)

    def run_shell(self, script, *args, interactive=True, env=None):
        command = [BASH, "--noprofile", "--norc", "-ic" if interactive else "-c",
                   f"source {shlex.quote(str(BASHRC))}\n{script}", "test-shell", *args]
        return subprocess.run(command, env=env or self.env, text=True,
                              capture_output=True, timeout=10)

    def assert_call(self, tool, args):
        self.assertEqual(self.calls()[-1]["tool"], tool)
        self.assertEqual(self.calls()[-1]["args"], args)


class ControlsTests(MockEnvironment):
    def test_syntax_and_executable_modes(self):
        for name in (*CONTROLS, "helpme"):
            with self.subTest(name=name):
                path = BIN / name
                self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o755)
                result = subprocess.run([BASH, "-n", str(path)], capture_output=True)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_every_integer_in_range(self):
        for name in CONTROLS:
            for percent in range(101):
                with self.subTest(name=name, percent=percent):
                    result = self.run_control(name, str(percent))
                    self.assertEqual(result.returncode, 0, result.stderr)
                    if name in AUDIO:
                        self.assert_call("wpctl", ["set-volume", "-l", "1.0",
                                                   AUDIO[name], f"{percent}%"])
                    else:
                        self.assert_call("brightnessctl", ["-d", "amdgpu_bl1",
                                                           "--min-value=0", "set",
                                                           f"{percent}%"])

    def test_leading_zeros_are_decimal(self):
        for name in CONTROLS:
            for value in ("000", "008", "010", "099"):
                with self.subTest(name=name, value=value):
                    result = self.run_control(name, value)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(self.calls()[-1]["args"][-1], f"{int(value)}%")

    def test_invalid_input_never_calls_provider(self):
        invalid = ("", "-1", "+1", "101", "999", "1000", "0000", "9" * 1000,
                   "1.5", "1e2", "0x10", "NaN", "50%", "50%+", "50-", " 50",
                   "50 ", "50\n", "status\n", "STATUS", "toggle", "--device=x",
                   "1; touch sentinel", "$(touch sentinel)", "`touch sentinel`",
                   "a[0]=100", "０", "١")
        before = self.state.read_bytes()
        for name in CONTROLS:
            for value in invalid:
                with self.subTest(name=name, value=value):
                    result = self.run_control(name, value)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertIn("Usage:", result.stderr)
                    self.assertEqual(self.calls(), [])
        self.assertEqual(self.state.read_bytes(), before)

    def test_extra_arguments_rejected_before_any_provider_call(self):
        for name in CONTROLS:
            for args in (("50", "60"), ("status", "extra"), ("mute", "extra"),
                         ("--help", "extra")):
                with self.subTest(name=name, args=args):
                    result = self.run_control(name, *args)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertEqual(self.calls(), [])

    def test_status_and_default_are_read_only(self):
        before = self.state.read_bytes()
        for name in CONTROLS:
            for args in ((), ("status",)):
                with self.subTest(name=name, args=args):
                    result = self.run_control(name, *args)
                    self.assertEqual(result.returncode, 0, result.stderr)
                    if name in AUDIO:
                        self.assert_call("wpctl", ["get-volume", AUDIO[name]])
                        self.assertEqual(result.stdout, "Volume: 0.50\n")
                    else:
                        self.assert_call("brightnessctl", ["-d", "amdgpu_bl1", "info"])
                        self.assertIn("50 (50%)", result.stdout)
                    self.assertEqual(self.state.read_bytes(), before)

    def test_mute_unmute_are_idempotent_and_status_preserves_marker(self):
        for name, node in AUDIO.items():
            for action, value in (("mute", "1"), ("unmute", "0")):
                for _ in range(2):
                    with self.subTest(name=name, action=action):
                        result = self.run_control(name, action)
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assert_call("wpctl", ["set-mute", node, value])
                        status = self.run_control(name, "status")
                        self.assertEqual(status.returncode, 0, status.stderr)
                        self.assertEqual("[MUTED]" in status.stdout, value == "1")
                        self.assertIn("Volume: 0.50", status.stdout)

    def test_setting_volume_keeps_mute_state(self):
        for name in AUDIO:
            self.assertEqual(self.run_control(name, "mute").returncode, 0)
            self.assertEqual(self.run_control(name, "80").returncode, 0)
            result = self.run_control(name, "status")
            self.assertEqual(result.stdout, "Volume: 0.80 [MUTED]\n")

    def test_light_rejects_audio_subcommands(self):
        for action in ("mute", "unmute"):
            self.assertEqual(self.run_control("light", action).returncode, 2)
            self.assertEqual(self.calls(), [])

    def test_help_does_not_require_or_call_provider(self):
        (self.tools / "wpctl").unlink()
        (self.tools / "brightnessctl").unlink()
        for name in CONTROLS:
            for option in ("-h", "--help"):
                result = self.run_control(name, option)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn(f"Usage: {name}", result.stdout)
        self.assertEqual(self.calls(), [])

    def test_missing_provider_is_diagnostic_and_input_validated_first(self):
        (self.tools / "wpctl").unlink()
        (self.tools / "brightnessctl").unlink()
        for name in CONTROLS:
            for args in ((), ("50",)):
                result = self.run_control(name, *args)
                self.assertEqual(result.returncode, 127)
                self.assertIn("requires", result.stderr)
            self.assertEqual(self.run_control(name, "101").returncode, 2)

    def test_provider_errors_propagate_without_false_success(self):
        before = self.state.read_bytes()
        env = dict(self.env, MOCK_EXIT="37")
        for name in CONTROLS:
            actions = ("0", "100", "status", "mute", "unmute") if name in AUDIO else (
                "0", "100", "status")
            for action in actions:
                with self.subTest(name=name, action=action):
                    result = self.run_control(name, action, env=env)
                    self.assertEqual(result.returncode, 37)
                    self.assertIn("mock provider unavailable", result.stderr)
                    self.assertEqual(result.stdout, "")
                    self.assertEqual(self.state.read_bytes(), before)


class BashHygieneTests(MockEnvironment):
    def test_syntax_and_noninteractive_guard(self):
        result = subprocess.run([BASH, "-n", str(BASHRC)], capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = self.run_shell("type -t git; type -t update", interactive=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "file\n")
        self.assertEqual(self.calls(), [])

    def test_essential_shell_integrations(self):
        nvm = self.home / "projects/development/nvm"
        nvm.mkdir(parents=True)
        (nvm / "nvm.sh").write_text("export MOCK_NVM_READY=1\n")
        (nvm / "bash_completion").write_text("export MOCK_NVM_COMPLETION_READY=1\n")
        result = self.run_shell(
            'printf "%s\\n" "$PATH" "$SSH_AUTH_SOCK" "$NVM_DIR" '
            '"$MOCK_ZOXIDE_READY:$MOCK_FZF_READY:$MOCK_NVM_READY:$MOCK_NVM_COMPLETION_READY"; '
            "alias ls; alias grep")
        self.assertEqual(result.returncode, 0, result.stderr)
        lines = result.stdout.splitlines()
        self.assertEqual(lines[:4], [
            f"{self.home}/projects/development/go/bin:{self.home}/.local/bin:{self.home}/bin:{self.tools}",
            f'{self.env["XDG_RUNTIME_DIR"]}/ssh-agent.socket', str(nvm), "1:1:1:1"])
        self.assertIn("--color=auto", lines[4])
        self.assertIn("--color=auto", lines[5])

    def test_optional_providers_may_be_absent(self):
        (self.tools / "zoxide").unlink()
        (self.tools / "fzf").unlink()
        result = self.run_shell("type -t git; type -t update")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "function\nfunction\n")
        self.assertNotIn("command not found", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_update_pc_dispatch_only_to_temporary_mock(self):
        # The real update-pc is never invoked. This fake is inside TemporaryDirectory.
        args = ["--journal-days", "7", "a value", "--"]
        result = self.run_shell('update pc "$@"', *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_call("update-pc", args)
        result = self.run_shell('update pc "$@"', *args,
                                env=dict(self.env, MOCK_EXIT="37"))
        self.assertEqual(result.returncode, 37)
        for args in ((), ("other",), ("PC",)):
            before = len([call for call in self.calls() if call["tool"] == "update-pc"])
            result = self.run_shell('update "$@"', *args)
            self.assertEqual(result.returncode, 2)
            self.assertIn("Usage: update pc", result.stderr)
            self.assertEqual(before, len([call for call in self.calls()
                                         if call["tool"] == "update-pc"]))

    def test_date_alias_locale_and_format(self):
        result = self.run_shell("date")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_call("date", ["+%H:%M:%S %Z %A %d %B %Y"])
        self.assertEqual(self.calls()[-1]["lc_time"], "id_ID.UTF-8")

    def test_regular_git_arguments_pass_unchanged(self):
        cases = ((), ("status", "--short"),
                 ("-C", "a path with spaces", "log", "--format=%h %s", "--"),
                 ("01", "10", "/", "02", "10"),
                 ("001", "10", "-", "02", "10"),
                 ("01", "10", "-", "02", "10", "extra"),
                 ("config", "--get", "a key", "$(literal)", "`literal`"))
        for args in cases:
            with self.subTest(args=args):
                result = self.run_shell('git "$@"', *args)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assert_call("git", list(args))
        result = self.run_shell('git "$@"', "status",
                                env=dict(self.env, MOCK_EXIT="37"))
        self.assertEqual(result.returncode, 37)
        self.assert_call("git", ["status"])

    def test_git_audit_dispatch_preserves_arguments_and_exit_code(self):
        for args in (("1", "9", "-", "2", "10"), ("01", "09", "-", "02", "10")):
            result = self.run_shell('git "$@"', *args)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assert_call("github-audit", list(args))
        result = self.run_shell('git "$@"', *args,
                                env=dict(self.env, MOCK_EXIT="37"))
        self.assertEqual(result.returncode, 37)
        self.assert_call("github-audit", list(args))

    def test_missing_audit_provider_does_not_fall_through_to_git(self):
        (self.home / ".local/bin/github-audit").unlink()
        result = self.run_shell('git "$@"', "1", "9", "-", "2", "10")
        self.assertEqual(result.returncode, 127)
        self.assertNotIn("git", [call["tool"] for call in self.calls()])
        result = self.run_shell("git status")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_call("git", ["status"])

    def test_helpme_uses_physical_keys_and_collapses_copilot_firmware_modifiers(self):
        config = self.home / ".config/openbox/rc.xml"
        config.parent.mkdir(parents=True)
        shutil.copyfile(BIN.parent / "openbox/rc.xml", config)
        shutil.copyfile(BIN.parent / "openbox/autostart", config.with_name("autostart"))
        result = subprocess.run([str(BIN / "helpme")], text=True, capture_output=True,
                                env={**os.environ, "HOME": str(self.home)}, timeout=10)
        self.assertEqual(result.returncode, 0, result.stderr)
        for text in ("SHORTCUT AKTIF", "F9", "F10", "Mic: matikan/mute",
                     "Super + Enter", "Super + Copilot", "Copilot + C", "Copilot + A",
                     "Copilot + H", "HP: KDE Connect (clipboard, notif, media, kontrol) + layar Wi-Fi",
                     "Copilot + S", "Dev stack lokal (MariaDB, PostgreSQL, project dev)",
                     "Pilih aplikasi AI", "F1 (speaker bisu)", "F4 (lampu keyboard)",
                     "F5 (kecerahan −)", "F6 (kecerahan +)"):
            self.assertIn(text, result.stdout)
        for text in ("Win", "Super_L", "Super_R", "XF86", "Mod3", "F21",
                     "Tombol lagu", "Tombol putar",
                     "Super + Shift + Copilot", "GoToDesktop", "MoveResizeTo", "zenbook-shortcut"):
            self.assertNotIn(text, result.stdout)
        self.assertNotIn("MANUAL PERINTAH", result.stdout)
        self.assertNotIn("vol --help", result.stdout)
        for route in ("audio help", "wifi help", "mic help", "clean pc --help", "helpme commands",
                      "app-lifecycle help", "Saklar HP", "Pulih reboot", "hp recover", "Dev stack"):
            self.assertIn(route, result.stdout)

    def test_helpme_command_index_needs_no_desktop_and_starts_no_features(self):
        result = subprocess.run([str(BIN / "helpme"), "commands"], text=True, capture_output=True,
                                env={**os.environ, "HOME": str(self.home)}, timeout=5)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("wifi help", result.stdout)
        self.assertIn("audio help", result.stdout)
        self.assertIn("76-command-reference.md", result.stdout)
        self.assertNotIn("SHORTCUT AKTIF", result.stdout)



if __name__ == "__main__":
    unittest.main(verbosity=2)
