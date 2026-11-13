#!/usr/bin/env python3
"""Report reconstruction input coverage; never install, restore or change a generation."""
import argparse
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
sys.dont_write_bytecode=True
REPO=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--archives',action='store_true',help='also inspect exact CURRENT/PREVIOUS-GREEN package archive availability')
a=p.parse_args()
host=REPO/'desired/host/zenbook'
snapshot=json.loads((host/'packages/installed.json').read_text())
def names(file):return {line.strip() for line in file.read_text().splitlines() if line.strip() and not line.startswith('#')}
native=names(host/'packages/native.txt');aur=names(host/'packages/foreign.txt')
source=set()
for recipe in host.rglob('PKGBUILD'):
    result=subprocess.run(['makepkg','--printsrcinfo'],cwd=recipe.parent,capture_output=True,text=True,timeout=15)
    if result.returncode==0:
        source.update(line.split('=',1)[1].strip() for line in result.stdout.splitlines() if line.strip().startswith('pkgname ='))
explicit=set(snapshot['explicit'])
missing_native=sorted(explicit.intersection(snapshot['native'])-native)
providers=json.loads((host/'packages/providers.json').read_text())
unknown_foreign=sorted(explicit.intersection(snapshot['foreign'])-aur-source-set(providers))
print('CAPTURED_PACKAGES='+str(len(snapshot['packages'])))
print('EXPLICIT_NATIVE_WITHOUT_RECIPE='+','.join(missing_native))
print('FOREIGN_WITHOUT_CLASSIFIED_PROVIDER='+','.join(unknown_foreign))
manager_missing=[scope for scope in ('system','user') if not (host/f'maintenance/{scope}-enabled-units.json').is_file()]
print('NATIVE_MANAGER_CAPTURE_MISSING='+','.join(manager_missing))
pin_mismatch=sorted(name for name,value in providers.items() if value.get('kind')=='native-release' and name in snapshot['packages'] and value.get('version')!=snapshot['packages'][name])
print('NATIVE_PROVIDER_PIN_MISMATCH='+','.join(pin_mismatch))
print('PRIVATE_INPUTS=existing encrypted recovery and personal Drive; not imported into Blueprint')
if a.archives:
    spec=importlib.util.spec_from_file_location('generations',host/'recovery/generations.py')
    g=importlib.util.module_from_spec(spec);spec.loader.exec_module(g)
    state=g.load(Path.home()/'.local/state/arch-blueprint/recovery')
    for slot in g.SLOTS:
        item=state[slot]
        if item:
            plan=g.plan(item,g.packages(),[Path('/var/cache/pacman/pkg'),Path.home()/'.cache/yay'],REPO,fresh=True)
            print(slot+'_MISSING_ARCHIVES='+str(len(plan['missing'])))
print('RECONSTRUCTION_COVERAGE='+('PARTIAL' if missing_native or unknown_foreign or manager_missing or pin_mismatch else 'REGISTERED_INPUTS_CAPTURED'))
print('FRESH_MACHINE_PARITY=REQUIRES_INDEPENDENT_RESTORE_PROOF')
sys.exit(1 if missing_native or unknown_foreign or manager_missing or pin_mismatch else 0)
