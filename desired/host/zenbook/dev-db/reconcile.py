#!/usr/bin/env python3
"""Compatibility wrapper; canonical implementation is hardware-independent."""
from pathlib import Path
import runpy

portable = Path(__file__).resolve().parents[3] / 'portable/dev-db/reconcile.py'
runpy.run_path(str(portable), run_name='__main__')
