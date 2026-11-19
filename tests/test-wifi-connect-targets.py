#!/usr/bin/env python3
"""Mocked nmcli contracts for duplicate SSIDs, BSSID, and UUID selection."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "desired/host/zenbook/bin/wifi"
AP = "02:11:22:33:44:55"
U1 = "11111111-2222-4333-8444-555555555555"
U2 = "66666666-7777-4888-8999-aaaaaaaaaaaa"


class WifiConnectTargets(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.log = self.root / "calls"
        nmcli = self.root / "nmcli"
        nmcli.write_text("#!" + sys.executable + "\n" + '''
import json, os, sys
from pathlib import Path
a=sys.argv[1:]
with Path(os.environ["CALLS"]).open("a") as f: f.write(json.dumps(a)+"\\n")
if a==["-t","--escape","no","-f","BSSID","device","wifi","list","--rescan","yes"]:
    if os.environ.get("SCAN_FAIL") == "1": sys.exit(18)
    print(os.environ.get("BSSIDS",""),end="")
elif a==["-t","--escape","no","-f","SSID","device","wifi","list"]:
    print(os.environ.get("SCAN",""),end="")
elif a==["-t","-f","UUID,TYPE","connection","show"]:
    print(os.environ.get("PROFILES",""),end="")
elif len(a)==6 and a[:4]==["-g","802-11-wireless.ssid","connection","show"] and a[4]=="uuid":
    print(json.loads(os.environ.get("SSIDS","{}")).get(a[5],""))
elif len(a)==6 and a[:4]==["-g","802-11-wireless.bssid","connection","show"] and a[4]=="uuid":
    print(json.loads(os.environ.get("PINS","{}")).get(a[5],""))
elif len(a)==6 and a[:4]==["-g","connection.uuid","connection","show"] and a[4]=="id":
    sys.exit(10)
elif ("connection" in a and "up" in a) or ("wifi" in a and "connect" in a):
    sys.exit(int(os.environ.get("CONNECT_FAIL","0")))
''')
        nmcli.chmod(0o755)
        (self.root / "id").write_text("#!/bin/sh\nprintf '%s\\n' \"${WIFI_USER:-owner}\"\n")
        (self.root / "id").chmod(0o755)
        self.env = {**os.environ, "PATH": str(self.root)+os.pathsep+os.environ["PATH"],
                    "CALLS": str(self.log), "WIFI_USER": "owner", "SCAN": "Sample\n",
                    "BSSIDS": AP + "\n",
                    "PROFILES": "", "SSIDS": "{}", "PINS": "{}"}

    def run_wifi(self, *args, **env):
        return subprocess.run(["bash", str(SCRIPT), "connect", *args],
                              env={**self.env, **env}, capture_output=True, text=True, timeout=8)

    def actions(self):
        if not self.log.exists(): return []
        calls=[json.loads(x) for x in self.log.read_text().splitlines()]
        return [x for x in calls if ("connection" in x and "up" in x)
                or ("wifi" in x and "connect" in x)]

    def test_unique_ssid_prompts_privately(self):
        result=self.run_wifi("Sample")
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","device","wifi","connect","Sample"]])

    def test_multi_ap_same_ssid_uses_networkmanager_roaming(self):
        result=self.run_wifi("MeshLab",SCAN="MeshLab\nMeshLab\n",
                             PROFILES=U1+":wifi\n",SSIDS=json.dumps({U1:"MeshLab"}))
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","connection","up","uuid",U1]])

    def test_multi_ap_new_ssid_does_not_force_radio(self):
        result=self.run_wifi("MeshLab",SCAN="MeshLab\nMeshLab\n")
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","device","wifi","connect","MeshLab"]])


    def test_saved_ssid_uses_uuid(self):
        result=self.run_wifi("Sample",PROFILES=U1+":wifi\n",
                             SSIDS=json.dumps({U1:"Sample"}))
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","connection","up","uuid",U1]])

    def test_bssid_pins_saved_profile_radio(self):
        result=self.run_wifi("MeshLab","--bssid",AP,
                             PROFILES=U1+":wifi\n",SSIDS=json.dumps({U1:"MeshLab"}))
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","connection","up","uuid",U1,"ap",AP]])

    def test_exact_bssid_credential_profile_wins_over_generic(self):
        result=self.run_wifi("MeshLab","--bssid",AP,
                             PROFILES=U1+":wifi\n"+U2+":wifi\n",
                             SSIDS=json.dumps({U1:"MeshLab",U2:"MeshLab"}),
                             PINS=json.dumps({U2:AP.lower()}))
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","connection","up","uuid",U2,"ap",AP]])

    def test_credential_pinned_to_different_ap_must_not_be_reused(self):
        result=self.run_wifi("MeshLab","--bssid",AP,
                             PROFILES=U1+":wifi\n",SSIDS=json.dumps({U1:"MeshLab"}),
                             PINS=json.dumps({U1:"02:11:22:33:44:56"}))
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","device","wifi","connect","MeshLab","bssid",AP]])

    def test_generic_profile_applies_only_if_no_exact_match(self):
        result=self.run_wifi("MeshLab","--bssid",AP,
                             PROFILES=U1+":wifi\n"+U2+":wifi\n",
                             SSIDS=json.dumps({U1:"MeshLab",U2:"MeshLab"}),
                             PINS=json.dumps({U2:"02:11:22:33:44:56"}))
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","connection","up","uuid",U1,"ap",AP]])

    def test_colliding_profile_display_name_does_not_redirect_ssid(self):
        result=self.run_wifi("Sample",PROFILES=U1+":wifi\n",
                             SSIDS=json.dumps({U1:"DifferentNetwork"}))
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","device","wifi","connect","Sample"]])

    def test_duplicate_profiles_refuse_wrong_credentials(self):
        result=self.run_wifi("Sample",PROFILES=U1+":wifi\n"+U2+":wifi\n",
                             SSIDS=json.dumps({U1:"Sample",U2:"Sample"}))
        self.assertEqual(result.returncode,2)
        self.assertIn(U1,result.stderr)
        self.assertIn(U2,result.stderr)
        self.assertEqual(self.actions(),[])

    def test_uuid_plus_bssid(self):
        result=self.run_wifi("--uuid",U2,"--bssid",AP)
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","connection","up","uuid",U2,"ap",AP]])

    def test_direct_bssid(self):
        result=self.run_wifi(AP)
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","device","wifi","connect",AP]])

    def test_new_ssid_with_bssid(self):
        result=self.run_wifi("MeshLab","--bssid",AP)
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(self.actions(),[["--ask","device","wifi","connect","MeshLab","bssid",AP]])

    def test_invalid_bssid_and_failure_propagation(self):
        self.assertEqual(self.run_wifi("Sample","--bssid","no").returncode,2)
        self.assertEqual(self.actions(),[])
        self.assertEqual(self.run_wifi("Sample",CONNECT_FAIL="25").returncode,25)

    def test_ap_out_of_range_does_not_activate_or_drop_existing_network(self):
        for args in [
            ("--uuid", U2, "--bssid", AP),
            ("MeshLab", "--bssid", AP),
            (AP,),
        ]:
            self.log.unlink(missing_ok=True)
            result = self.run_wifi(*args, BSSIDS="")
            self.assertEqual(result.returncode, 4, result.stderr)
            self.assertIn("WIFI_AP_CHECK=NOT_VISIBLE", result.stderr)
            self.assertIn(AP, result.stderr)
            self.assertEqual(self.actions(), [])

    def test_failed_scan_is_not_misreported_as_absent_ap(self):
        result = self.run_wifi("--uuid", U2, "--bssid", AP, SCAN_FAIL="1")
        self.assertEqual(result.returncode, 1)
        self.assertIn("WIFI_AP_CHECK=SCAN_FAILED", result.stderr)
        self.assertNotIn("NOT_VISIBLE", result.stderr)
        self.assertEqual(self.actions(), [])

    def test_legacy_password_and_guest_private_contract(self):
        self.assertEqual(self.run_wifi("Sample","password").returncode,0)
        self.assertEqual(self.actions()[-1],["device","wifi","connect","Sample","password","password"])
        self.assertEqual(self.run_wifi("Sample",WIFI_USER="guest").returncode,0)
        self.assertEqual(self.actions()[-1],["--ask","device","wifi","connect","Sample","private","yes"])


if __name__=="__main__": unittest.main()
