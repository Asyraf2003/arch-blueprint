#!/usr/bin/env bash
set -Eeuo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
while IFS= read -r file; do bash -n "$file"; done < <(rg --files -g '*.sh' -g 'install.sh')
for file in desired/host/zenbook/bin/* desired/host/zenbook/libexec/*; do bash -n "$file"; done
python3 tests/test-installer.py
python3 - <<'PY'
from pathlib import Path
import ast
import json
import xml.etree.ElementTree as ET
for path in [*Path('installer').glob('*.py'), *Path('scripts').glob('*.py'), *Path('tests').glob('*.py')]:
    ast.parse(path.read_text())
for path in ('desired/host/zenbook/openbox/rc.xml', 'desired/host/zenbook/gesture/touchegg.conf'):
    ET.parse(path)
json.loads(Path('desired/portable/nvim/lazy-lock.json').read_text())
native=Path('desired/host/zenbook/packages/native.txt').read_text().splitlines()
assert native == sorted(set(native)), 'native manifest duplicates/order'
assert {'zram-generator','systemd-ukify','acpid'} <= set(native)
assert len(native) == 130
print('Payload/static validation: PASS')
PY
if command -v shellcheck >/dev/null; then
    shellcheck -x install.sh installer/*.sh tests/check.sh desired/host/zenbook/reconcile.sh \
        desired/host/zenbook/{input,gesture,ssh-agent}/reconcile.sh
else
    echo 'ShellCheck unavailable: install shellcheck before release validation' >&2
    exit 1
fi
git diff --check
