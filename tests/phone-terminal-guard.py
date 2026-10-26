#!/usr/bin/env python3
"""Focused regression for the real Phone failure; no transport/provider rerun."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts/installer'))
from recovery_phone import termux_foreground, termux_processes, usb_readiness
from recovery_kit import KitError


class PhoneTerminalGuard(unittest.TestCase):
    def test_native_display_focus_selects_only_the_user_zero_terminal(self):
        self.assertTrue(termux_foreground('Display: mDisplayId=0\n  mCurrentFocus=Window{a01c u0 com.termux/com.termux.app.TermuxActivity}\n'))
        self.assertTrue(termux_foreground('  mCurrentFocus=Window{fff u0 com.termux/.app.TermuxActivity}\n'))

    def test_visible_app_or_a_window_title_does_not_establish_input_focus(self):
        for text in ('Window{a01c u0 com.termux/com.termux.app.TermuxActivity}',
                     'mFocusedApp=ActivityRecord{a01c com.termux/.app.TermuxActivity}',
                     'mCurrentFocus=null',
                     'mCurrentFocus=Window{a01c u0 com.android.systemui/.Keyguard}',
                     'mCurrentFocus=Window{a01c u10 com.termux/.app.TermuxActivity}',
                     'mCurrentFocus=Window{a01c u0 com.termux/.app.TermuxActivity EXITING}',
                     'mCurrentFocus=Window{a01c u0 com.termux/.app.TermuxActivity}\nmCurrentFocus=null'):
            with self.subTest(text=text):self.assertFalse(termux_foreground(text))

    def test_numeric_uid_binds_shells_despite_native_username_rendering(self):
        rows=termux_processes('UID PID PPID CMD\n10201 40 2 com.termux\n10201 51 40 bash\n10201 52 51 -zsh\n10202 99 3 bash\n',10201)
        self.assertEqual([r['pid'] for r in rows],['40','51','52'])
        self.assertEqual({r['pid'] for r in rows if r['name'].lstrip('-') in ('bash','zsh')},{'51','52'})

    def test_malformed_rows_and_command_arguments_are_not_shell_evidence(self):
        self.assertEqual(termux_processes('UID PID PPID CMD\n10201 3 2 bash private-argument\n10201 nope 2 bash\n10201 3 nope bash\n',10201),[])

    def test_usb_authorization_selects_only_the_requested_device_without_provider_bodies(self):
        usb_readiness(b'List of devices attached\nselected device\nother unauthorized\n', 'selected')
        for text, tag in ((b'selected unauthorized\n', 'PHONE_USB_AUTHORIZATION_REQUIRED'),
                          (b'other device\n', 'SELECTED_USB_DEVICE_UNAVAILABLE'),
                          (b'selected offline\n', 'SELECTED_USB_DEVICE_UNAVAILABLE'),
                          (b'selected device\nselected device\n', 'SELECTED_USB_DEVICE_AMBIGUOUS')):
            with self.subTest(tag=tag), self.assertRaisesRegex(KitError, '^'+tag+'$'):
                usb_readiness(text, 'selected')


if __name__=='__main__':unittest.main(verbosity=2)
