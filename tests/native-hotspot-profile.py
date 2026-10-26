#!/usr/bin/env python3
"""Installed libnm API/serialization proof; never contacts NM or changes a radio."""
import importlib.machinery
import importlib.util
from pathlib import Path
import sys
from types import SimpleNamespace
import uuid

sys.dont_write_bytecode = True
import gi
gi.require_version('NM', '1.0')
from gi.repository import NM, GLib, Gio
root = Path(__file__).resolve().parents[1]
loader = importlib.machinery.SourceFileLoader('hotspot', str(root/'desired/host/zenbook/bin/hotspot'))
spec = importlib.util.spec_from_loader(loader.name, loader)
h = importlib.util.module_from_spec(spec); loader.exec_module(h)
n = h.Native.__new__(h.Native)
n.NM, n.GLib, n.Gio = NM, GLib, Gio
connections = []
n.client = SimpleNamespace(get_connections=lambda: connections)
def wait(obj, operation, *args):
    assert operation == 'add_connection_async'
    config = args[0]
    connections.append(config)
    return config
n.wait = wait
state = dict(uuid=str(uuid.uuid4()), token='fixture-owner', phase='PREPARED')
conn = n.configure(None, state, 'fixture-name', 'fixture-password', 'bg', 1)
assert n.profile(state) is conn
assert conn.verify()
wireless = conn.get_setting_wireless()
assert bytes(wireless.get_ssid().get_data()) == b'fixture-name'
assert wireless.get_cloned_mac_address() == 'preserve'
assert list(conn.get_setting_wireless_security().props.proto) == ['rsn']
assert conn.get_setting_ip4_config().props.never_default
assert conn.get_setting_ip6_config().props.method == 'disabled'
conn.get_setting_by_name('user').set_data(h.MARKER, 'foreign-owner')
try: n.profile(state)
except h.Unavailable: pass
else: raise AssertionError('foreign owner accepted')
print('LIBNM_PROFILE_API=PASS; native serialization/metadata/readback/foreign-owner refusal; no daemon mutation')
